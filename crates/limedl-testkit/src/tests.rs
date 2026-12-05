use std::time::Duration;

use axum::http::{StatusCode, header};

use super::*;

type TestResult = std::result::Result<(), Box<dyn std::error::Error + Send + Sync>>;

#[tokio::test]
async fn downloads_full_file() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let body = reqwest::get(server.file_url()).await?.bytes().await?;
    assert_eq!(body.len() as u64, server.file_size);
    Ok(())
}

#[tokio::test]
async fn checksums_match_computed_content() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let body = reqwest::get(server.file_url()).await?.bytes().await?;

    let slices = &[&body[..]];
    assert_eq!(
        hash_slices(ChecksumMode::Blake3, slices),
        server.blake3_hash,
        "Blake3 checksum mismatch",
    );
    assert_eq!(
        hash_slices(ChecksumMode::Sha256, slices),
        server.sha256_hash,
        "SHA-256 checksum mismatch",
    );
    assert_eq!(
        hash_slices(ChecksumMode::Sha512, slices),
        server.sha512_hash,
        "SHA-512 checksum mismatch",
    );
    Ok(())
}

#[tokio::test]
async fn range_request_returns_correct_bytes() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let range_url = format!("{}/file/range", server.addr);

    let client = reqwest::Client::new();
    let response = client
        .get(&range_url)
        .header(header::RANGE, "bytes=1000-1999")
        .send()
        .await?;

    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    let body = response.bytes().await?;
    assert_eq!(body.len(), 1000);

    // Must match the deterministic random content at that offset
    let expected = generate_content(64 * 1024);
    assert_eq!(&body[..], &expected[1000..2000]);
    Ok(())
}

#[tokio::test]
async fn range_bandwidth_endpoint_serves_throttled_ranges() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    // 2 MiB/s → 64 KB chunks take ~32 ms, so a 1000-byte range still waits one tick.
    let url = server.file_url_range_bandwidth(2 * 1024 * 1024);

    let client = reqwest::Client::new();
    let start = std::time::Instant::now();
    let response = client
        .get(&url)
        .header(header::RANGE, "bytes=1000-1999")
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert!(response.headers().contains_key(header::ACCEPT_RANGES));
    let body = response.bytes().await?;
    assert!(
        start.elapsed() >= Duration::from_millis(20),
        "range-bandwidth endpoint did not throttle"
    );
    assert_eq!(body.len(), 1000);

    let expected = generate_content(64 * 1024);
    assert_eq!(&body[..], &expected[1000..2000]);
    Ok(())
}

#[tokio::test]
async fn range_bandwidth_endpoint_serves_full_file_without_range() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    // bps = 0 disables the per-chunk delay; this exercises the no-Range path.
    let body = reqwest::get(server.file_url_range_bandwidth(0))
        .await?
        .bytes()
        .await?;
    assert_eq!(body.len() as u64, server.file_size);

    let expected = generate_content(64 * 1024);
    assert_eq!(&body[..], &expected);
    Ok(())
}

#[tokio::test]
async fn delayed_endpoint_content_matches() -> TestResult {
    let server = TestServer::new(16 * 1024).await;
    let delayed_url = format!("{}/file/delayed/250", server.addr);

    let start = std::time::Instant::now();
    let body = reqwest::get(&delayed_url).await?.bytes().await?;
    let elapsed = start.elapsed();

    assert_eq!(body.len() as u64, server.file_size);
    assert!(
        elapsed >= Duration::from_millis(250),
        "expected at least 250ms delay but got {elapsed:?}",
    );

    // Content must still be identical
    let expected = generate_content(16 * 1024);
    assert_eq!(&body[..], &expected);
    Ok(())
}

#[tokio::test]
async fn truncated_endpoint_serves_partial_content() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let truncated_url = format!("{}/file/truncated/512", server.addr);

    let body = reqwest::get(&truncated_url).await?.bytes().await?;
    assert_eq!(body.len(), 512);

    // Content must be the first 512 bytes of the deterministic file
    let expected = generate_content(64 * 1024);
    assert_eq!(&body[..], &expected[..512]);
    Ok(())
}

#[tokio::test]
async fn range_shifted_endpoint_serves_shifted_content() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let url = server.file_url_range_shifted(1);

    let client = reqwest::Client::new();
    // Advertised range 1000-1999, but content is data[1001..=2000].
    let response = client
        .get(&url)
        .header(header::RANGE, "bytes=1000-1999")
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    let body = response.bytes().await?;
    assert_eq!(body.len(), 1000);

    let expected = generate_content(64 * 1024);
    assert_eq!(
        &body[..],
        &expected[1001..2001],
        "range-shifted server returned wrong bytes"
    );
    Ok(())
}

#[tokio::test]
async fn range_bitflip_endpoint_corrupts_content() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let url = server.file_url_range_bitflip();

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header(header::RANGE, "bytes=0-31")
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    let body = response.bytes().await?;
    assert_eq!(body.len(), 32);

    let expected = generate_content(64 * 1024);
    assert_ne!(
        &body[..],
        &expected[..32],
        "bitflip server must corrupt the range"
    );
    // Only the first byte differs; the rest is intact.
    assert_eq!(&body[1..], &expected[1..32]);
    Ok(())
}

#[tokio::test]
async fn stream_reset_endpoint_aborts_mid_stream() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let url = server.file_url_stream_reset(512);

    let client = reqwest::Client::builder().no_proxy().build()?;
    let response = client.get(&url).send().await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.content_length(), Some(64 * 1024));
    assert!(
        response.bytes().await.is_err(),
        "stream-reset endpoint must abort the response body before Content-Length is reached"
    );
    Ok(())
}

#[tokio::test]
async fn shared_bandwidth_endpoint_caps_concurrent_connections() -> TestResult {
    let server = TestServer::new(512 * 1024).await;
    // 1 MiB/s total across two concurrent 256 KiB ranges → at least ~450 ms total.
    let url = server.file_url_range_shared_bandwidth(1024 * 1024);
    let client = reqwest::Client::builder().no_proxy().build()?;

    let start = std::time::Instant::now();
    let (r1, r2) = tokio::join!(
        client
            .get(&url)
            .header(header::RANGE, "bytes=0-262143")
            .send(),
        client
            .get(&url)
            .header(header::RANGE, "bytes=262144-524287")
            .send(),
    );
    let (b1, b2) = tokio::join!(r1?.bytes(), r2?.bytes());
    let (b1, b2) = (b1?, b2?);
    let elapsed = start.elapsed();

    assert_eq!(b1.len() + b2.len(), 512 * 1024);
    assert!(
        elapsed >= Duration::from_millis(400),
        "shared bandwidth must pace concurrent connections together (elapsed: {elapsed:?})"
    );
    Ok(())
}

#[tokio::test]
async fn jitter_endpoint_applies_startup_delay_and_range() -> TestResult {
    let server = TestServer::new(64 * 1024).await;
    let url = server.file_url_range_jitter(0, 40, 20);
    let client = reqwest::Client::builder().no_proxy().build()?;

    let start = std::time::Instant::now();
    let resp = client
        .get(&url)
        .header(header::RANGE, "bytes=0-999")
        .send()
        .await?;
    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    let body = resp.bytes().await?;
    assert_eq!(body.len(), 1000);
    assert!(
        start.elapsed() >= Duration::from_millis(35),
        "jitter endpoint must respect base startup delay"
    );
    Ok(())
}
