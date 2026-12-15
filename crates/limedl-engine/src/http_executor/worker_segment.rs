//! Segment fetching, streaming, micro-batched flushing, and piece verification
//! for [`ChunkWorkerCtx`].

use bytes::Bytes;
use futures_util::StreamExt;
use reqwest::Response;

use super::chunk_steal_sync::{FlushOutcome, claim_clamped_batch_len};
use super::worker::{ChunkWorkerCtx, FetchSegmentError, SegmentBody, current_allocation};
use super::{BatchLimiter, MICRO_BATCH_MAX_INTERVAL, ProgressThrottle};
use crate::checksum::hash_slices;
use crate::download::{
    ChunkWorkerOutcome, cancellation_chunk_outcome, record_durable_bytes,
    record_progress_on_managed,
};
use crate::error::{DownloadError, Result};
use crate::file_ops::{read_all_at, write_all_at};
use crate::http::{build_segment_request, if_range_header, is_too_many_requests_error};
use crate::manifest::ChunkManifest;
use crate::now_ms;
use crate::retry::request_with_retry;
use crate::types::DiskType;

/// 128 KiB micro-batching threshold to reduce BTreeMap insertion and lock contention.
const MICRO_BATCH_SIZE: usize = 128 * 1024;

impl ChunkWorkerCtx {
    /// Fetch the next segment, mapping the downgrade-triggering 429 to its own
    /// error so the caller does not have to inspect the transport error.
    pub(super) async fn fetch_segment(
        &self,
        current: u64,
        end: u64,
        override_url: Option<&str>,
    ) -> std::result::Result<Response, FetchSegmentError> {
        let (url, user_agent, extra_headers, validator) = {
            let core = self.managed.lock_core();
            let primary_url = &core.manifest.final_url;
            let is_primary = override_url.is_none_or(|u| u == primary_url);
            (
                override_url
                    .map(String::from)
                    .unwrap_or_else(|| primary_url.clone()),
                core.manifest.user_agent.clone(),
                core.manifest.extra_headers.clone(),
                if is_primary {
                    if_range_header(&core.manifest)
                } else {
                    None
                },
            )
        };

        let (proxy_mode, alt_svc_enabled) = {
            let settings = self.manager.settings_service().get_blocking();
            (
                settings.proxy.mode,
                settings.scheduler.http3_alt_svc_enabled,
            )
        };
        let http3_target = self.manager.alt_svc().should_attempt_http3(
            &url,
            proxy_mode,
            alt_svc_enabled,
            now_ms(),
        );

        let mut response = None;
        if let Some((ref host, port)) = http3_target {
            let client = self.client.clone();
            let req = build_segment_request(
                &client,
                &url,
                &user_agent,
                &extra_headers,
                current,
                end,
                validator.clone(),
            )
            .version(reqwest::Version::HTTP_3);

            match tokio::time::timeout(std::time::Duration::from_secs(5), req.send()).await {
                Ok(Ok(res)) => {
                    self.manager.alt_svc().mark_success(host, port);
                    response = Some(res);
                }
                Ok(Err(err)) => {
                    tracing::warn!(
                        "HTTP/3 request to {url} failed: {err}; tripping circuit breaker and falling back to TCP"
                    );
                    self.manager.alt_svc().mark_broken(host, port, now_ms());
                }
                Err(_) => {
                    tracing::warn!(
                        "HTTP/3 request to {url} timed out; tripping circuit breaker and falling back to TCP"
                    );
                    self.manager.alt_svc().mark_broken(host, port, now_ms());
                }
            }
        }

        let response = match response {
            Some(res) => Ok(res),
            None => {
                request_with_retry(
                    || {
                        let client = self.client.clone();
                        let url = url.clone();
                        let user_agent = user_agent.clone();
                        let extra_headers = extra_headers.clone();
                        let validator = validator.clone();
                        async move {
                            build_segment_request(
                                &client,
                                &url,
                                &user_agent,
                                &extra_headers,
                                current,
                                end,
                                validator,
                            )
                            .send()
                            .await
                        }
                    },
                    self.token.clone(),
                    self.max_retries,
                    self.managed.clone(),
                )
                .await
            }
        };

        match response {
            Ok(response) => {
                self.manager
                    .alt_svc()
                    .record_from_response(&url, response.headers(), now_ms());
                Ok(response)
            }
            Err(error) => {
                if is_too_many_requests_error(&error) {
                    let concurrency = self
                        .managed
                        .lock_core()
                        .manifest
                        .allocated_thread_count
                        .unwrap_or(1);
                    if concurrency > 1 {
                        return Err(FetchSegmentError::DowngradeSingleThread);
                    }
                }
                Err(FetchSegmentError::Fatal(error))
            }
        }
    }

    /// Drain one segment body into the buffer/direct-write path with 128 KiB micro-batching.
    pub(super) async fn consume_segment(
        &self,
        response: Response,
        current: &mut u64,
        chunk_idx: usize,
        original_end: u64,
        batch: &mut BatchLimiter,
        throttle: &mut ProgressThrottle,
    ) -> Result<SegmentBody> {
        let mut stream = response.bytes_stream();
        let mut local_buf = Vec::with_capacity(MICRO_BATCH_SIZE);
        let mut batch_start_offset = *current;
        let mut last_flush = std::time::Instant::now();

        while let Some(bytes) = tokio::select! {
            _ = self.token.cancelled() => {
                let _ = self.flush_local_buf(chunk_idx, batch_start_offset, &mut local_buf, 0).await;
                batch.flush(&self.rate_limiter).await;
                self.release(chunk_idx);
                return Ok(SegmentBody::Stop(cancellation_chunk_outcome(&self.managed)));
            }
            next = stream.next() => next,
        } {
            let bytes = match bytes {
                Ok(bytes) => bytes,
                Err(err) => {
                    let _ = self
                        .flush_local_buf(chunk_idx, batch_start_offset, &mut local_buf, 0)
                        .await;
                    batch.flush(&self.rate_limiter).await;
                    return Ok(SegmentBody::StreamInterrupted(err));
                }
            };
            batch.account(&self.rate_limiter, bytes.len()).await;

            let dynamic_end = self.dynamic_end(chunk_idx, original_end);
            if *current > dynamic_end {
                break;
            }

            if *current + bytes.len() as u64 - 1 > original_end {
                let _ = self
                    .flush_local_buf(chunk_idx, batch_start_offset, &mut local_buf, 0)
                    .await;
                self.release(chunk_idx);
                return Err(DownloadError::InvalidResponse(String::from(
                    "segment body exceeded requested range",
                )));
            }

            let (to_write, reached_dynamic_end) = if *current + bytes.len() as u64 - 1 > dynamic_end
            {
                let allowed = (dynamic_end.saturating_sub(*current) + 1) as usize;
                (bytes.slice(..allowed.min(bytes.len())), true)
            } else {
                (bytes, false)
            };

            local_buf.extend_from_slice(&to_write);
            *current += to_write.len() as u64;

            if !self.owns_claim(chunk_idx) {
                batch.flush(&self.rate_limiter).await;
                return Ok(SegmentBody::Stop(ChunkWorkerOutcome::Finished));
            }

            let mut clamped_on_flush = false;
            if local_buf.len() >= MICRO_BATCH_SIZE
                || (!local_buf.is_empty() && last_flush.elapsed() >= MICRO_BATCH_MAX_INTERVAL)
            {
                let FlushOutcome::Written { flushed, clamped } = self
                    .flush_local_buf(
                        chunk_idx,
                        batch_start_offset,
                        &mut local_buf,
                        MICRO_BATCH_SIZE,
                    )
                    .await?
                else {
                    batch.flush(&self.rate_limiter).await;
                    return Ok(SegmentBody::Stop(ChunkWorkerOutcome::Finished));
                };
                *current = batch_start_offset + flushed;
                batch_start_offset = *current;
                last_flush = std::time::Instant::now();
                clamped_on_flush = clamped;

                // Lossless mid-chunk scale-down: once the micro-batch has been flushed
                // and credited, excess workers release their chunk claim promptly.
                let alloc = current_allocation(&self.managed);
                if alloc == 0 || self.worker_id >= alloc {
                    batch.flush(&self.rate_limiter).await;
                    self.release(chunk_idx);
                    return Ok(SegmentBody::Stop(ChunkWorkerOutcome::Finished));
                }
            }

            if reached_dynamic_end || clamped_on_flush {
                break;
            }

            throttle
                .tick(&self.db, self.manager.as_ref(), &self.managed)
                .await?;
        }

        let FlushOutcome::Written { flushed, .. } = self
            .flush_local_buf(chunk_idx, batch_start_offset, &mut local_buf, 0)
            .await?
        else {
            batch.flush(&self.rate_limiter).await;
            return Ok(SegmentBody::Stop(ChunkWorkerOutcome::Finished));
        };
        if flushed > 0 {
            *current = batch_start_offset + flushed;
            throttle
                .tick(&self.db, self.manager.as_ref(), &self.managed)
                .await?;
        }

        Ok(SegmentBody::Exhausted)
    }

    async fn flush_local_buf(
        &self,
        chunk_idx: usize,
        batch_start_offset: u64,
        buf: &mut Vec<u8>,
        next_cap: usize,
    ) -> Result<FlushOutcome> {
        let raw = std::mem::replace(buf, Vec::with_capacity(next_cap));
        let raw_len = raw.len();
        if raw_len == 0 {
            return Ok(FlushOutcome::Written {
                flushed: 0,
                clamped: false,
            });
        }
        let Some(allowed) = ({
            let core = self.managed.lock_core();
            claim_clamped_batch_len(
                &core.manifest,
                chunk_idx,
                self.worker_id,
                batch_start_offset,
                raw_len,
            )
        }) else {
            return Ok(FlushOutcome::LostClaim);
        };
        if allowed == 0 {
            return Ok(FlushOutcome::Written {
                flushed: 0,
                clamped: true,
            });
        }
        let coalesced = Bytes::from(raw).slice(..allowed);
        self.write_bytes(batch_start_offset, &coalesced).await?;
        let post_allowed = {
            let core = self.managed.lock_core();
            claim_clamped_batch_len(
                &core.manifest,
                chunk_idx,
                self.worker_id,
                batch_start_offset,
                coalesced.len(),
            )
        };
        let Some(delta) = post_allowed else {
            return Ok(FlushOutcome::LostClaim);
        };
        if delta > 0 {
            record_progress_on_managed(&self.managed, Some(chunk_idx), delta as u64);
        }
        Ok(FlushOutcome::Written {
            flushed: delta as u64,
            clamped: delta < raw_len,
        })
    }

    /// Verify the piece hash for a completed chunk if Metalink piece verification is configured.
    pub(super) async fn verify_chunk_piece(&self, chunk: &ChunkManifest) -> Result<bool> {
        let (pieces, file_total) = {
            let pieces = self.managed.pieces.lock().clone();
            let core = self.managed.lock_core();
            (pieces, core.manifest.total_bytes)
        };
        let Some(pieces) = pieces else {
            return Ok(true);
        };
        if pieces.piece_length == 0 || pieces.hashes.is_empty() {
            return Ok(true);
        }

        // Only full pieces (or the last partial piece) aligned to piece_length can be verified
        if !chunk.start.is_multiple_of(pieces.piece_length) {
            return Ok(true);
        }
        let piece_idx = (chunk.start / pieces.piece_length) as usize;
        let Some(expected_hash) = pieces.hashes.get(piece_idx) else {
            return Ok(true);
        };

        let expected_len = if let Some(total) = file_total {
            (total.saturating_sub(chunk.start)).min(pieces.piece_length)
        } else {
            pieces.piece_length
        };

        let chunk_len = chunk.end.saturating_sub(chunk.start) + 1;
        if chunk_len != expected_len {
            // Sub-chunk from work-stealing; verification happens at whole-file finalization
            return Ok(true);
        }

        if let Some(ref buf) = self.write_buffer {
            buf.flush_all().await?;
        }

        let mut data = vec![0u8; expected_len as usize];
        let bytes_read = read_all_at(&self.file, &mut data, chunk.start)?;
        if bytes_read != expected_len as usize {
            tracing::warn!(
                "Piece verification failed: expected {expected_len} bytes, read {bytes_read} at offset {}",
                chunk.start
            );
            return Ok(false);
        }

        let computed = hash_slices(pieces.algorithm, &[&data]);
        if !computed.eq_ignore_ascii_case(expected_hash) {
            tracing::warn!(
                "Piece {piece_idx} verification mismatch: expected {expected_hash}, computed {computed}"
            );
            return Ok(false);
        }

        Ok(true)
    }

    /// Write one stream chunk to the buffer, falling back to a direct write
    /// when a background flush has failed.
    async fn write_bytes(&self, offset: u64, bytes: &Bytes) -> Result<()> {
        if let Some(ref buf) = self.write_buffer {
            if buf.buffer_chunk(offset, bytes.clone()).await.is_err() {
                write_all_at(&self.file, bytes, offset)?;
                record_durable_bytes(&self.managed, &[(offset, bytes.len() as u64)]);
                if self.disk_type == DiskType::Hdd {
                    let mut core = self.managed.lock_core();
                    core.degraded = true;
                }
            }
        } else {
            write_all_at(&self.file, bytes, offset)?;
            record_durable_bytes(&self.managed, &[(offset, bytes.len() as u64)]);
        }
        Ok(())
    }
}
