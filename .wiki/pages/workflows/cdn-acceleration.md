---
id: workflows/cdn-acceleration
title: CDN Acceleration
status: verified
generated_at: 2026-11-29T03:12:02Z
commit: 1cbdf2c74e26cc6d664c75a8057c43531cc459a8
evidence:
- path: crates/limedl-engine/src/cdn/mod.rs
  lines:
  - 1
  - 18
  blob: 28e08840f9a7176cac67b656e2ce18bbbcb1fc05
  snippet_sha1: 5a9289f27fea9834e9b50a8f8c3e774b493664f3
- path: crates/limedl-engine/src/cdn/provider.rs
  lines:
  - 23
  - 33
  blob: 6751fe0d87d246b741c8558dae92b5417c1f3337
  snippet_sha1: c7b111b697966b78bdf21784d7f7800e00ac0c04
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 20
  - 106
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: aadf7450298ea37c15d37e80b5d5d86212286a8d
  note: drift-projected L17-L59@9e0e99e1 -> L20-L106 (similarity 0.81)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 150
  - 177
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: f2f5d1252ad65f59aac4a3b7eb71aa49948fe3e8
  note: drift-projected L105-L132@9e0e99e1 -> L150-L177 (similarity 1.00)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 181
  - 195
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: b60351722cf3a9e954a441a7375093212924cf6e
  note: drift-projected L136-L153@9e0e99e1 -> L181-L195 (similarity 0.78)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 195
  - 242
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: 6c5c8bc70f361b3652dd02d9ec0c8d8a2842dcb1
  note: drift-projected L153-L208@9e0e99e1 -> L195-L242 (similarity 0.79)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 239
  - 259
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: 0e99c2cd1904b11ccf4ea2f0914818f3f19d3cfe
  note: drift-projected L205-L229@9e0e99e1 -> L239-L259 (similarity 0.76)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 264
  - 277
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: 3e1e2380cd16aa9633fddb04ab5127378d070579
  note: drift-projected L234-L249@9e0e99e1 -> L264-L277 (similarity 0.81)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 279
  - 338
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: f05b708aa34391600b152768b05309531945541f
  note: drift-projected L251-L310@9e0e99e1 -> L279-L338 (similarity 1.00)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 316
  - 329
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: b15ea4969885e2a6b2447dfe164103a6fd470cae
  note: drift-projected L288-L301@9e0e99e1 -> L316-L329 (similarity 1.00)
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 368
  - 437
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: ab376cd86de950d6aa0f896cf8cdaea50692eccc
  note: drift-projected L342-L413@9e0e99e1 -> L368-L437 (similarity 0.96)
- path: crates/limedl-engine/src/cdn/provider.rs
  lines:
  - 23
  - 215
  blob: 6751fe0d87d246b741c8558dae92b5417c1f3337
  snippet_sha1: 37fe5250f6785f0c9f57278201c5553ebe5d9c26
- path: crates/limedl-engine/src/cdn/accelerator.rs
  lines:
  - 490
  - 521
  blob: 0bcd6376f5c73333755c49790dacd35d61f9b9dc
  snippet_sha1: 3876258d2064c302076befa24b07ed85d60609e3
  note: drift-projected L467-L498@9e0e99e1 -> L490-L521 (similarity 1.00)
- path: crates/limedl-engine/src/cdn/resolver.rs
  lines:
  - 45
  - 67
  blob: 93a13517b1cf7b6dfa754465391ead3238d99f3e
  snippet_sha1: f05285271bd7d3756c971425d191ae0840464916
- path: crates/limedl-engine/src/cdn/resolver.rs
  lines:
  - 24
  - 35
  blob: 93a13517b1cf7b6dfa754465391ead3238d99f3e
  snippet_sha1: 001bd8c025bde3bb3256d9e77dbea9586cfef5a2
- path: crates/limedl-engine/src/cdn/resolver.rs
  lines:
  - 37
  - 165
  blob: 93a13517b1cf7b6dfa754465391ead3238d99f3e
  snippet_sha1: 5979d144edb2442ceb98f54ad17e497eb611a4d3
- path: crates/limedl-engine/src/cdn/service.rs
  lines:
  - 28
  - 140
  blob: 0c2330f01c2feda12a16a9148451394a7157b023
  snippet_sha1: 80c43b3f6d262897af63557609c7b154e28b82c3
  note: drift-projected L28-L136@8acfd9b8 -> L28-L140 (similarity 1.00)
- path: crates/limedl-engine/src/cdn/service.rs
  lines:
  - 150
  - 213
  blob: 0c2330f01c2feda12a16a9148451394a7157b023
  snippet_sha1: 2f59802deccc2552db198a5e2301614b4fcd2ac8
  note: drift-projected L146-L210@8acfd9b8 -> L150-L213 (similarity 0.97)
- path: crates/limedl-core/src/bootstrap.rs
  lines:
  - 121
  - 123
  blob: 2f653b9c0738b7cdb6dfa5f48b96e252aba5bc87
  snippet_sha1: 00f859eee3f6c13971e2d3c4e28032d156b5cbed
  note: drift-projected L100-L102@8462b23d -> L121-L123 (similarity 1.00)
- path: crates/limedl-engine/src/manager.rs
  lines:
  - 256
  - 349
  blob: 1302f915971779d9a6d3c36670afe4750a99b356
  snippet_sha1: 4844eff24729f6d9d5b016af7e42894b614303cb
  note: drift-projected L256-L349@0811d48f -> L256-L349 (similarity 1.00)
- path: crates/limedl-native/src/handlers/labs/cdn.rs
  lines:
  - 111
  - 135
  blob: 10ecd62f9cb3b6d3912e2984ad940209a3e96dc5
  snippet_sha1: 20428bff49a52d9d561a9d7d0dfec5a28ec8cd91
- path: crates/limedl-native/src/handlers/labs/cdn.rs
  lines:
  - 321
  - 360
  blob: 10ecd62f9cb3b6d3912e2984ad940209a3e96dc5
  snippet_sha1: 6257f1a33325b879808c89c463d45817699a0802
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 324
  - 339
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: 29e14004ad36e00693c78d4d16788d20c25d18bc
  note: drift-projected L306-L321@9cf1bc3f -> L324-L339 (similarity 1.00)
- path: crates/limedl-core/src/dispatcher.rs
  lines:
  - 323
  - 328
  blob: 1e2291f52bbe90188ffb73f81fada883f900268c
  snippet_sha1: abaff81392991d967f8b4a9666e3160c2ab00d0e
  note: drift-projected L323-L328@2f774d1c -> L323-L328 (similarity 1.00)
type: workflow
---
# CDN Acceleration

CDN acceleration picks the fastest reachable edge IP for a CDN-fronted host and
builds a `reqwest::Client` whose DNS resolves that host to the chosen IP while
keeping the original hostname as the TLS SNI. It is opt-in through
`settings.cdn_acceleration.enabled`. The whole subsystem now lives in the
`limedl-engine` crate (`cdn/accelerator.rs`, `cdn/provider.rs`,
`cdn/resolver.rs`, `cdn/service.rs`), consumed by the `limedl-core` facade
[[cite:crates/limedl-engine/src/cdn/mod.rs:L1-L18]].

Note: the provider layer is no longer Cloudflare-only — there is a `CdnProvider`
abstraction with `Cloudflare`, `Fastly` and `Custom` kinds (older documentation
claiming a hardcoded Cloudflare is stale)
[[cite:crates/limedl-engine/src/cdn/provider.rs:L23-L33]].

## CdnAccelerator

`CdnAccelerator` holds
[[cite:crates/limedl-engine/src/cdn/accelerator.rs:L17-L56]]:

- `state: RwLock<AccelState>` — `Idle`, `Testing`, `Ready`, `Error(String)`;
- `accelerated_client: RwLock<Option<reqwest::Client>>`;
- an `AtomicU8` phase indicator (0 = FetchingRanges, 1 = Screening,
  2 = MeasuringThroughput, sentinel `PHASE_NONE = 0xFF` = no active phase) and two
  `AtomicU64` progress counters, so the speed-test callback can store progress
  without spawning a task or taking an async lock;
- the provider, IP cache, candidate results, default-node result and a
  `CancellationToken`.

### start_test

`start_test(settings)` is idempotent (a no-op while `Testing`), builds the
provider from settings, clears prior results, creates a cancellation token and
spawns the work [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L99-L124]]
[[cite:crates/limedl-engine/src/cdn/accelerator.rs:L128-L145]]:

1. **FetchingRanges** — `provider.fetch_ip_ranges(...)`; cancellation or an empty
   IP list moves the state to `Idle`/`Error`
   [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L145-L200]].
2. **Screening → MeasuringThroughput** — `run_speed_test` over all candidate IPs
   and `measure_default_node` run concurrently via `tokio::join!`, with a
   cancellation `select!` around them; a progress callback stores the
   phase/progress atomics [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L197-L221]].
3. If the default node's DNS resolved to a private IP, the test aborts with a
   `Error` state and a warning that a TUN proxy/VPN may be interfering
   [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L226-L241]]. The best
   candidate is then chosen by throughput (falling back to latency when no
   throughput succeeded); if it is **not faster** than the default route the
   state becomes `Error` and default routing is kept
   [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L243-L302]].
4. On success `apply_ip` is called and the state becomes `Ready`
   [[cite:crates/limedl-engine/src/cdn/accelerator.rs:L280-L293]].

### apply_ip and init_from_settings

`apply_ip(ip, speed_mbps, settings)` builds the accelerated client for the
provider's test-URL hostname (defaulting to `speed.cloudflare.com`), stores the
client, IP and speed, and moves to `Ready`. `init_from_settings` restores the
provider and, when acceleration is enabled, re-applies the persisted
`active_ip`/`active_speed_mbps` so downloads are accelerated immediately without
re-running the test; an unparseable persisted IP is logged and ignored.
`clear()` resets state, client, IP, candidates and phase
[[cite:crates/limedl-engine/src/cdn/accelerator.rs:L334-L405]].

## Provider abstraction

`CdnProvider` supplies the provider kind/name, a default throughput-test URL,
fallback IPv4/IPv6 CIDRs, a `fetch_ip_ranges` implementation and a `matches_ip`
membership test; `CloudflareProvider`, `FastlyProvider` and
`CustomCdnProvider` implement it. `CdnProviderKind` is `cloudflare`, `fastly` or
`custom` [[cite:crates/limedl-engine/src/cdn/provider.rs:L23-L215]].
`create_provider_from_settings` maps `settings.cdn_acceleration.provider` and,
for `custom`, parses `custom_cidrs` (comma/newline/semicolon/space separated,
IPv6 by the presence of `:`) and `custom_test_url`
[[cite:crates/limedl-engine/src/cdn/accelerator.rs:L459-L490]].

## The DNS-rewritten client

`build_accelerated_client(domain, ip, settings)` builds a client through
`configure_client_builder` (so proxy/UA/timeouts still apply) and adds
`resolve_to_addrs(domain, &[SocketAddr::new(ip, 0)])`. The override sends
`domain` as the TLS SNI hostname while connecting to `ip` — port 0 means "use
the URL scheme default" — which is what makes it work for TLS-fronted CDNs
[[cite:crates/limedl-engine/src/cdn/resolver.rs:L45-L67]]. `is_private_ip` is
used to detect TUN/VPN interception
[[cite:crates/limedl-engine/src/cdn/resolver.rs:L24-L35]], and
`is_cloudflare_domain(url, cache)` resolves the hostname (3 s timeout, results
cached under a 300 s DNS cache TTL; failures are not cached), checks membership
using the live cache or the static fallback, and treats private addresses as
non-CDN [[cite:crates/limedl-engine/src/cdn/resolver.rs:L37-L165]].

## CdnService and event monitoring

`CdnService` wraps the accelerator and is the facade the frontends use
(`start_test`, `cancel_test`, `apply_ip`, `clear`, `init_from_settings`, `status`,
`phase`, `phase_progress`, `candidates`, `default_node`, `get_client`,
`ip_cache`); `from_accelerator` lets the same accelerator be shared with
`DownloadManager` [[cite:crates/limedl-engine/src/cdn/service.rs:L28-L140]].

`monitor_test(event_bus)` is the shared polling loop used by the desktop and NAS
handlers: it sleeps 500 ms and, while `Testing`, publishes `CdnProgress` with the
phase string (`fetchingRanges`/`screening`/`measuringThroughput`) and progress;
on `Ready`/`Error` it publishes `CdnComplete` and returns a `CdnTestOutcome`
(state, active IP, speed, candidates, default node) for the caller to persist
[[cite:crates/limedl-engine/src/cdn/service.rs:L150-L213]].

## How DownloadManager consumes it

`bootstrap` creates the `CdnService`, injects its accelerator into the manager
via `set_cdn_accelerator`, and calls `init_from_settings`
[[cite:crates/limedl-core/src/bootstrap.rs:L97-L99]]. At download time
`resolve_client` [[cite:crates/limedl-engine/src/manager.rs:L253-L348]]:

1. returns the standard client when CDN acceleration is disabled;
2. reads the accelerator's IP cache (or `None`) and calls `is_cloudflare_domain`;
   a non-matching domain gets the standard client;
3. resolves the active IP from the in-memory accelerator, falling back to the
   persisted `active_ip` setting;
4. returns a cached accelerated client for `(host, ip)` or builds one, clearing
   the whole cache when it exceeds `MAX_CDN_CLIENT_CACHE_SIZE` (50);
5. falls back to the standard client if building the accelerated one fails or no
   IP is available.

## Desktop wiring

The desktop's Labs CDN handler drives this: `start_cdn_test` starts a test and
spawns `monitor_test`, `apply_ip` and `finish_test` persist the chosen
`active_ip`/`active_speed_mbps` through `save_settings_with`, and `clear_cdn_test`
resets and saves
[[cite:crates/limedl-native/src/handlers/labs/cdn.rs:L111-L135]],
[[cite:crates/limedl-native/src/handlers/labs/cdn.rs:L321-L360]]. The Labs form
is updated from `CdnProgress`/`CdnComplete` through the UI event-bus subscriber
[[cite:crates/limedl-native/src/event_stream/bus.rs:L306-L321]]. Disabling CDN
acceleration in settings triggers `CdnService::clear()` in the Dispatcher save
fan-out [[cite:crates/limedl-core/src/dispatcher.rs:L313-L318]].

Related pages: [[wiki:systems/networking-and-rate-control]],
[[wiki:desktop/native-ui-architecture]],
[[wiki:workflows/http-download-lifecycle]].
