---
id: systems/persistence-and-recovery
title: redb Persistence, Durable Progress and Crash Recovery
status: draft
generated_at: 2026-11-29T03:12:02Z
commit: 1cbdf2c74e26cc6d664c75a8057c43531cc459a8
evidence:
- path: crates/limedl-engine/src/context.rs
  lines:
  - 58
  - 58
  blob: 1d61e7c8e2c3c68a5cfe9e23a51d33112c897e25
  snippet_sha1: a9197af54259462cbb932f909b9c1742a39c2faf
- path: crates/limedl-store/src/lib.rs
  lines:
  - 1
  - 22
  blob: e43b5b4d29aac5eea99425fca15e822054a3eded
  snippet_sha1: b76a60789f7d209691cc3fb1e73ee86badba4625
- path: crates/limedl-engine/src/persistence.rs
  lines:
  - 1
  - 8
  blob: 1f1caa6839fb6c77632e8c63f58caf7d43b6d06a
  snippet_sha1: 833674f71d4efc50e17e80bc3e0351c8f3a55262
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 15
  - 28
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: 6152a15a6f9cffc640c959ed7fd463e0d21da015
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 31
  - 62
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: d647d87130d07591ea3723e39ef623947a75621b
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 1
  - 7
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: fb5f343ba2c5b875bcb2e19414e8427ac380f204
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 53
  - 83
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: a3f32f3464dff1b297598cb0663748283727bb49
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 232
  - 300
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: 47944848a744c8c671f4c5954bf796c84c697549
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 134
  - 158
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: 4e76c8af270d865cf32eedb983550b6c84467b47
- path: crates/limedl-store/src/database/chunk_repo.rs
  lines:
  - 123
  - 179
  blob: 2f0922c5cd78de9d128596ad1e12a74f48860c8f
  snippet_sha1: 0df0d602a802f56920aa8c2bc6af9b62ad828639
- path: crates/limedl-store/src/database/schema.rs
  lines:
  - 1
  - 45
  blob: 5227bd8d52152fcae6d1af0e36ac64aed0fb4048
  snippet_sha1: 2585c4dacba2f1f1f3f86b6bf5c638bb679a6b22
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 159
  - 181
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: 83d79682096a3bce73b2acfedf1f1bec4f805970
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 160
  - 193
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: 13974134537c6cc082ebad952057faa0545969c3
- path: crates/limedl-store/src/database/manifest_repo.rs
  lines:
  - 44
  - 53
  blob: 5c9a772d523caae1d3fc91ed9414095028bb22e3
  snippet_sha1: 0aa645c37058a592787a38cc603d19a85b09a44e
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 222
  - 230
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: d81a671478accad978542ba60808664e640bd281
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 146
  - 157
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: b53f2cc450d5bea679ace0e8c0fa97e954a74b31
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 172
  - 193
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: 7dc7eedc39ccd6b6ec82437a018b7fd0ff729c2a
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 246
  - 260
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: afbf557aec8122d0e0c4ccd7c45248111a01c241
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 262
  - 318
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: 4bae0c05a83ee8b10685badf98fb62102a1f20d5
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 221
  - 227
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: d96fe1c5d8628832f89702bba5f060491fc9d272
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 320
  - 344
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: 5bf6bc607e5d3d1d3abb56602626b5ec917c34e6
- path: crates/limedl-store/src/database/connection.rs
  lines:
  - 94
  - 98
  blob: 5581ffe104b548cae398c24ad481c2dc96dacc1d
  snippet_sha1: 2ae6b30463b242ea706cb88476f6093d03706849
- path: crates/limedl-core/src/bootstrap.rs
  lines:
  - 39
  - 88
  blob: 2f653b9c0738b7cdb6dfa5f48b96e252aba5bc87
  snippet_sha1: 4321e037b76ee6520fbc98a27024a69a1b79c8b1
  note: drift-projected L39-L67@8462b23d -> L39-L88 (similarity 1.00)
- path: crates/limedl-core/src/bootstrap.rs
  lines:
  - 160
  - 167
  blob: 2f653b9c0738b7cdb6dfa5f48b96e252aba5bc87
  snippet_sha1: 29ff418f971dc6f8ad5de84b88357f1ff52e8a44
  note: content lost at HEAD; re-pinned at recorded range (draft)
- path: crates/limedl-native/src/main.rs
  lines:
  - 211
  - 226
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: f7d35adf39edd7b1022ecdefb0d46fc54ac3b180
  note: drift-projected L199-L214@9df6f3ec -> L211-L226 (similarity 1.00)
- path: crates/limedl-store/src/database/schema.rs
  lines:
  - 15
  - 20
  blob: 5227bd8d52152fcae6d1af0e36ac64aed0fb4048
  snippet_sha1: 2d3e7a9c5fc0202916e362f0a4d490cc36053b1f
- path: crates/limedl-store/src/database/manifest_repo.rs
  lines:
  - 26
  - 38
  blob: 5c9a772d523caae1d3fc91ed9414095028bb22e3
  snippet_sha1: 096b954567b8c72c6242740d8fc674e5552b3a48
- path: crates/limedl-store/src/database/chunk_repo.rs
  lines:
  - 18
  - 23
  blob: 2f0922c5cd78de9d128596ad1e12a74f48860c8f
  snippet_sha1: b6ea0e2dc1aad2d490e9f4dd847d1abb923216c6
- path: crates/limedl-store/src/database/chunk_repo.rs
  lines:
  - 43
  - 108
  blob: 2f0922c5cd78de9d128596ad1e12a74f48860c8f
  snippet_sha1: 0c1ef5d845f0e7babf523084825e0369ba08a62e
- path: crates/limedl-types/src/types/common.rs
  lines:
  - 18
  - 28
  blob: e3e87e8e33dd3e7253e1fc1f9fd8f920ccae74db
  snippet_sha1: 8b2320381d149186f300df5d538bd39895d71a56
  note: drift-projected L18-L28@22d9bc84 -> L18-L28 (similarity 1.00)
- path: crates/limedl-rpc/src/options/parse.rs
  lines:
  - 219
  - 236
  blob: 6537b9d5265cdd3bda9f0e041ef65b17c31b2d3e
  snippet_sha1: 9008279677d232aba828735c2991e99ef49edf4d
- path: crates/limedl-types/src/manifest.rs
  lines:
  - 73
  - 124
  blob: 6b6398443471f60ea175d08c3f3feb508d636146
  snippet_sha1: 0c10c040314faae744ea92d84a5c0471b50d406e
- path: crates/limedl-engine/src/download/managed.rs
  lines:
  - 144
  - 161
  blob: 9116157ae8aaff8b6bdde70a6214c7a26114a813
  snippet_sha1: bc8eae6defeaef7f4fac2a9667b6db689b67e8a3
  note: drift-projected L144-L161@4adcb7ff -> L144-L161 (similarity 1.00)
- path: crates/limedl-engine/src/persistence.rs
  lines:
  - 18
  - 115
  blob: 1f1caa6839fb6c77632e8c63f58caf7d43b6d06a
  snippet_sha1: 06f0a98137e6df825d0bc4d0f743235378bbd9ee
- path: crates/limedl-engine/src/manager.rs
  lines:
  - 1170
  - 1189
  blob: 1302f915971779d9a6d3c36670afe4750a99b356
  snippet_sha1: 5ed6531a93db2738b6fa9fb5ed02d5ee214ed191
  note: drift-projected L1170-L1189@0811d48f -> L1170-L1189 (similarity 1.00)
- path: crates/limedl-store/src/database/chunk_repo.rs
  lines:
  - 25
  - 41
  blob: 2f0922c5cd78de9d128596ad1e12a74f48860c8f
  snippet_sha1: 51d07a673f92b70ec3c9713ee9ee3d26705cbe58
- path: crates/limedl-engine/src/persistence.rs
  lines:
  - 18
  - 71
  blob: 1f1caa6839fb6c77632e8c63f58caf7d43b6d06a
  snippet_sha1: 94a6979512b04c27ad62e08ec8ca7371bd88a1e8
- path: crates/limedl-engine/src/manager.rs
  lines:
  - 1095
  - 1165
  blob: 1302f915971779d9a6d3c36670afe4750a99b356
  snippet_sha1: e7018d03aeea7ef25b3b3e92ff6af5b22b3e7dc5
  note: drift-projected L1095-L1165@0811d48f -> L1095-L1165 (similarity 1.00)
- path: crates/limedl-types/src/manifest.rs
  lines:
  - 116
  - 124
  blob: 6b6398443471f60ea175d08c3f3feb508d636146
  snippet_sha1: b03d32729725dd247b0be21bf9f1c6a0c9f08273
- path: crates/limedl-store/src/database/chunk_repo.rs
  lines:
  - 63
  - 108
  blob: 2f0922c5cd78de9d128596ad1e12a74f48860c8f
  snippet_sha1: 92861605cd3309017b24f880dd52fcad655ecc15
- path: crates/limedl-store/src/database/bt_task_repo.rs
  lines:
  - 1
  - 17
  blob: 01fb70ff7e6fae00d0ac62701fc547ab7e1b5629
  snippet_sha1: 3bd551b208cdbb5ab46b86218ed078a224900846
- path: crates/limedl-store/src/database/bt_task_repo.rs
  lines:
  - 24
  - 52
  blob: 01fb70ff7e6fae00d0ac62701fc547ab7e1b5629
  snippet_sha1: 5cd7f13fef8d684711b51623848d3643ade6a1a0
- path: crates/limedl-store/src/database/bt_task_repo.rs
  lines:
  - 54
  - 82
  blob: 01fb70ff7e6fae00d0ac62701fc547ab7e1b5629
  snippet_sha1: 58155c34505e89cc8fb145eefce33d08fa32f34e
- path: crates/limedl-store/src/alt_svc/mod.rs
  lines:
  - 1
  - 10
  blob: 1130d6145d0241d80d5aa63bec7f74fc2de1be3a
  snippet_sha1: bfd7940174c00c208df94e3945c960aff13b5fda
  note: drift-projected L1-L10@683e217e -> L1-L10 (similarity 0.80)
- path: crates/limedl-store/src/alt_svc/mod.rs
  lines:
  - 221
  - 242
  blob: 1130d6145d0241d80d5aa63bec7f74fc2de1be3a
  snippet_sha1: afa6a4dec3522e70285c49913068e9e3575a5e62
  note: drift-projected L221-L242@683e217e -> L221-L242 (similarity 0.95)
- path: crates/limedl-store/src/alt_svc/sync.rs
  lines:
  - 1
  - 8
  blob: 74864e2aae1a376e7d6fa00bb998e49d832e3ecd
  snippet_sha1: 45dbd60f1f17601bfa90704a96edbabc95be36e1
- path: crates/limedl-store/src/alt_svc/sync.rs
  lines:
  - 63
  - 92
  blob: 74864e2aae1a376e7d6fa00bb998e49d832e3ecd
  snippet_sha1: 3eced77654de0cc85747991b068c27938abd4163
- path: crates/limedl-store/src/alt_svc/repo.rs
  lines:
  - 12
  - 50
  blob: 90949857c95346358cfa9210f9dbc29f7efcc0fa
  snippet_sha1: 10ee2b798b7add078d35d58d8d5c268aab3d5407
- path: crates/limedl-store/src/database/manifest_repo.rs
  lines:
  - 240
  - 262
  blob: 5c9a772d523caae1d3fc91ed9414095028bb22e3
  snippet_sha1: 9e6b0d36b284c528bd0a28b51c766b552e2c0724
- path: crates/limedl-store/src/database/manifest_repo.rs
  lines:
  - 319
  - 337
  blob: 5c9a772d523caae1d3fc91ed9414095028bb22e3
  snippet_sha1: 9459bcdaf149f0c8610feea1898c76e78ca2205a
- path: crates/limedl-store/src/database/manifest_repo.rs
  lines:
  - 144
  - 160
  blob: 5c9a772d523caae1d3fc91ed9414095028bb22e3
  snippet_sha1: 7c6f35d514ca1c1957d6ad2ab7db3548e6500d92
- path: crates/limedl-rpc/src/query.rs
  lines:
  - 227
  - 250
  blob: e181c3a884e190b83fa807e09d116956f49d611b
  snippet_sha1: 65bc04a00b883fbd9f3f9d64234b861aba9898c8
  note: drift-projected L227-L250@03124090 -> L227-L250 (similarity 1.00)
- path: crates/limedl-rpc/src/download.rs
  lines:
  - 503
  - 567
  blob: 9e7a873f1188f3b5a204c783ac77c6a2d4b3dd54
  snippet_sha1: 08ccaa65a50f6b46857eb896544f5ea1e21a5622
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 109
  - 132
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: 636241caeb3fa4d8479b8f635b12e1701aa445a5
- path: crates/limedl-store/src/database/writer.rs
  lines:
  - 286
  - 300
  blob: 3acb0856c243b624469574b328d7d165d14df58e
  snippet_sha1: db4d9e905dc6ce3034add6ef4e556bd5f5781b69
type: system
---
# redb Persistence, Durable Progress and Crash Recovery

Download tasks, their chunk progress and the BT task index live in three
physically separate `redb` databases under `<state_dir>`: `downloads.redb` is the
source of truth, while `bt_tasks.redb` and `alt_svc.redb` are ephemeral caches
that can be rebuilt. `limedl-store` owns the databases, the schema and the
repositories; the *callers* that name `ManagedDownload` — the 300 ms progress
cycle, the scheduler rebalance and the full persist on state transitions — stay
one layer up in `limedl-engine`, which keeps the dependency direction acyclic.
[[cite:crates/limedl-engine/src/context.rs:L58-L58]]
[[cite:crates/limedl-store/src/lib.rs:L1-L22]]
[[cite:crates/limedl-engine/src/persistence.rs:L1-L8]]
[[cite:crates/limedl-store/src/database/connection.rs:L15-L28]]

## Files, tables and the single-writer actor

`Database::open` creates the parent directory if needed, opens the core store,
initializes its tables, then opens the two cache stores. Progress and manifest
mutations never touch the core database directly: they are sent as commands to a
dedicated `limedl-db-writer` OS thread through an unbounded MPSC channel, so all
writes to `downloads.redb` are serialized onto one thread.
[[cite:crates/limedl-store/src/database/connection.rs:L31-L62]]
[[cite:crates/limedl-store/src/database/writer.rs:L1-L7]]
[[cite:crates/limedl-store/src/database/writer.rs:L53-L83]]

On each wakeup the writer drains every queued command, coalesces progress
snapshots that target the same `download_id` (last counters win, dirty chunks are
merged by index), and commits the whole batch in one transaction. Structural
commands — insert, delete, priority change — first flush the coalesced progress,
then run their own transaction, so a snapshot taken just before a finalize cannot
rewind a terminal row.
[[cite:crates/limedl-store/src/database/writer.rs:L232-L300]]
[[cite:crates/limedl-store/src/database/writer.rs:L134-L158]]
[[cite:crates/limedl-store/src/database/chunk_repo.rs:L123-L179]]

The core store has three tables: `active_downloads` and `terminal_downloads`
hold `Manifest` headers (JSON, `chunks` always empty in the header) and
`chunk_progress` holds one compact binary blob per task. `meta` stores the schema
version. Splitting active from terminal rows keeps the hot table small and makes
terminal counts an $O(1)$ `Table::len()` read.
[[cite:crates/limedl-store/src/database/schema.rs:L1-L45]]
[[cite:crates/limedl-store/src/database/connection.rs:L159-L181]]

### Durability levels

Progress flushes use `Durability::None`: the 300 ms cycle is not worth an fsync
per commit, and a process crash (`SIGKILL`, OOM) still leaves the committed pages
in the OS page cache. Structural writes (`insert_download`, `delete_download`)
request `Durability::Immediate`, and clean shutdown flushes the queued progress
and finishes with an `Immediate` empty barrier, so everything accepted before
exit is on disk.
[[cite:crates/limedl-store/src/database/writer.rs:L160-L193]]
[[cite:crates/limedl-store/src/database/manifest_repo.rs:L44-L53]]
[[cite:crates/limedl-store/src/database/writer.rs:L222-L230]]
[[cite:crates/limedl-store/src/database/connection.rs:L146-L157]]

The durability boundary is still a successful write, not `fsync` per chunk: a
power loss can lose the most recent `Durability::None` progress commit, which
costs a re-download of the affected range but never invents coverage.
[[cite:crates/limedl-store/src/database/writer.rs:L172-L193]]

## Integrity, quarantine and cache reset

Before opening an existing non-empty core database, `open_or_quarantine_core`
retries lock contention (another process still exiting) up to 20 times. A
corruption-looking error (`RepairAborted`, `UpgradeRequired`, `Corrupted`, or an
EOF/invalid-data I/O error) renames the file to
`downloads.redb.corrupt-<unix_ms>`, then creates a fresh store; any other error is
returned. The bytes are preserved for inspection and downloaded files are never
touched.
[[cite:crates/limedl-store/src/database/connection.rs:L246-L260]]
[[cite:crates/limedl-store/src/database/connection.rs:L262-L318]]
[[cite:crates/limedl-store/src/database/connection.rs:L221-L227]]

The ephemeral caches take the cheaper path: a cache that fails to open is deleted
and recreated, because losing it only costs a rebuilt index or an Alt-Svc
rediscovery. `Database::quarantined_path` surfaces the moved core file so the
desktop client can toast the user.
[[cite:crates/limedl-store/src/database/connection.rs:L320-L344]]
[[cite:crates/limedl-store/src/database/connection.rs:L94-L98]]

### Upgrading from the SQLite store

0.6.x wrote `downloads.db` through `rusqlite`; 0.7.0 opened
`downloads.redb` instead and deliberately ships **no importer**. Bootstrap
detects the old file only while the redb store does not exist yet, logs a
warning, and exposes the path; the desktop client shows a one-time toast and the
server leaves it in the log. The old file is left untouched, so a downgrade still
finds it, and downloaded files are unaffected.
[[cite:crates/limedl-core/src/bootstrap.rs:L39-L88]]
[[cite:crates/limedl-core/src/bootstrap.rs:L160-L167]]
[[cite:crates/limedl-native/src/main.rs:L211-L226]]

## Schema versioning

`META["schema_version"]` is compared against `SCHEMA_VERSION` on every open. A
mismatch is a hard error naming the found and expected versions — there is no
migration runner yet, so an older or newer store must not be silently rewritten.
Table handles are opened in the same transaction that writes the version, which
also validates the file's structure.
[[cite:crates/limedl-store/src/database/schema.rs:L15-L20]]
[[cite:crates/limedl-store/src/database/connection.rs:L159-L181]]

## Serialization

There is one wire format per table and no shared column mapping:

- **Manifest headers** are the `Manifest` struct serialized as JSON with
  `chunks` cleared. Enums follow the crate-wide `snake_case` serde convention, so
  a new field or checksum mode needs no store migration; deserialization clears
  `chunks` again so a caller can never mistake a header for a full manifest.
  [[cite:crates/limedl-store/src/database/manifest_repo.rs:L26-L38]]
- **Chunk progress** is a versioned binary blob: `u8` version, `u32` count, then
  41 bytes per chunk (index, start, end, durable bytes, completed flag,
  `claimed_by` as `i64` with `-1` for none). A short or over-long blob is an
  error rather than a partial load.
  [[cite:crates/limedl-store/src/database/chunk_repo.rs:L18-L23]]
  [[cite:crates/limedl-store/src/database/chunk_repo.rs:L43-L108]]

Checksum modes are part of the header JSON: BLAKE3 (the default), SHA-256 and
SHA-512 only. `ChecksumMode::None` means "no verification"; the weak or
non-cryptographic digests were removed because a mismatch triggers a re-download,
so a forgeable digest would defeat the mechanism. Adding an algorithm therefore
touches the enum, the RPC spelling and the UI lists, not the store schema.
[[cite:crates/limedl-types/src/types/common.rs:L18-L28]]
[[cite:crates/limedl-rpc/src/options/parse.rs:L219-L236]]

## What gets persisted is the durable progress

A chunk carries two progress counters and the database stores only one of them:

| Counter | Meaning |
| --- | --- |
| `ChunkManifest::downloaded` / `::completed` | bytes **received** into the write buffer; the scheduler, the claim logic and the UI follow these |
| `ChunkManifest::durable_downloaded` (+ `DownloadCore::durable_bytes`) | bytes that provably reached the file, and what gets persisted |

[[cite:crates/limedl-types/src/manifest.rs:L73-L124]]
[[cite:crates/limedl-engine/src/download/managed.rs:L144-L161]]

`record_durable_bytes` is the only writer of the durable pair and runs when the
write buffer reports a successful flush; `durable_bytes()` clamps to the received
count, so a stale counter can only under-report. Every persistence path
substitutes the durable value before it reaches the store: the 300 ms cycle and
the scheduler batch take `core.durable_bytes.min(manifest.downloaded_bytes)`, the
full persist on a state transition rewrites the cloned manifest the same way, and
`encode_chunks` snapshots each chunk through `durable_snapshot`, which also
clears the dirty flag.
[[cite:crates/limedl-engine/src/persistence.rs:L18-L115]]
[[cite:crates/limedl-engine/src/manager.rs:L1170-L1189]]
[[cite:crates/limedl-store/src/database/chunk_repo.rs:L25-L41]]

The incremental writers only persist chunks whose `dirty` flag is set; they clear
the flag while collecting so that progress arriving in the next 300 ms window is
picked up again. When the id is no longer in `active_downloads` (terminal row or
deleted), `apply_progress_entry` is a no-op, which is what keeps a late snapshot
from resurrecting or rewinding a finished task.
[[cite:crates/limedl-engine/src/persistence.rs:L18-L71]]
[[cite:crates/limedl-store/src/database/chunk_repo.rs:L123-L179]]

## Crash recovery on startup

`DownloadManager::load_downloads_from_db` reads only headers, then reconstructs
in-memory tasks:

1. A task left in `Verifying` with the destination present and the temp file
   gone is promoted to `Completed` (the rename finished, the crash happened
   before the state write).
2. A task left in `Downloading` **stays** `Downloading`, with its connection and
   allocated-thread counts zeroed, so the scheduler re-allocates threads on the
   next rebalance.
3. `Retrying`, `Verifying` and `Queued` become `Paused`.
4. Completed/Failed/Canceled/Paused are unchanged.
5. Chunks are loaded only for non-terminal tasks and **every `claimed_by` is
   cleared**: a fresh manager owns no chunk workers, so a persisted claim belongs
   to a process that no longer exists. Leaving it would make `claim_next_chunk`
   skip the chunk while the chunk map still reports work to do, stalling the
   resumed download.
6. The loaded counters are durable by construction: `decode_chunks` sets
   `durable_downloaded` from the stored value (at rest received == durable) and
   `DownloadCore::new` seeds `durable_bytes` from the manifest.

[[cite:crates/limedl-engine/src/manager.rs:L1095-L1165]]
[[cite:crates/limedl-types/src/manifest.rs:L116-L124]]
[[cite:crates/limedl-store/src/database/chunk_repo.rs:L63-L108]]

## The bt_tasks cache

`bt_tasks.redb` lets the UI show BT tasks while the librqbit engine is unloaded
(lightweight BT mode). It is a **cache**, not the source of truth: the engine's
on-disk `.resume` files are, and the engine refreshes the index from
`RqbitBtBackend::list()` whenever it runs. `replace_bt_tasks` removes the current
keys and re-inserts the engine's whole list in a single transaction, so a crash
cannot leave a half-updated index; rows are JSON, so new summary fields need no
migration. `list_bt_tasks` skips a row whose JSON fails to parse instead of
failing the whole list.
[[cite:crates/limedl-store/src/database/bt_task_repo.rs:L1-L17]]
[[cite:crates/limedl-store/src/database/bt_task_repo.rs:L24-L52]]
[[cite:crates/limedl-store/src/database/bt_task_repo.rs:L54-L82]]

## The Alt-Svc cache

`alt_svc.redb` is the durable half of a two-level HTTP/3 discovery cache: an L1
`DashMap` in `AltSvcManager` serves lookups, and every mutation is enqueued to a
dedicated `limedl-altsvc-writer` thread **while the L1 shard write lock is held**.
That ordering guarantee is what keeps L2's final state equal to L1's across
store/broken/clear races; the store's loom test pins it. `preload_from_db` refills
L1 at startup, skipping expired records, and `clean_expired_alt_svc` drops stale
rows.
[[cite:crates/limedl-store/src/alt_svc/mod.rs:L1-L10]]
[[cite:crates/limedl-store/src/alt_svc/mod.rs:L221-L242]]
[[cite:crates/limedl-store/src/alt_svc/sync.rs:L1-L8]]
[[cite:crates/limedl-store/src/alt_svc/sync.rs:L63-L92]]
[[cite:crates/limedl-store/src/alt_svc/repo.rs:L12-L50]]

## Terminal-row visibility

`max_in_memory_downloads` evicts tasks from memory only. The
`terminal_downloads` table remains the authority for results, which the Aria2
RPC layer queries through `get_download_header` (only accepting a terminal
state), `list_download_headers` and `count_terminal_downloads`, until
`aria2.purgeDownloadResult` / `aria2.removeDownloadResult` delete the row.
Deleting a download removes its header and its chunk blob in one transaction.
[[cite:crates/limedl-store/src/database/manifest_repo.rs:L240-L262]]
[[cite:crates/limedl-store/src/database/manifest_repo.rs:L319-L337]]
[[cite:crates/limedl-store/src/database/manifest_repo.rs:L144-L160]]
[[cite:crates/limedl-rpc/src/query.rs:L227-L250]]
[[cite:crates/limedl-rpc/src/download.rs:L503-L567]]

## Maintenance

Clean shutdown is an explicit writer command: it flushes the coalesced progress,
commits an `Immediate` barrier and joins the writer thread; `Drop` performs the
same shutdown if the caller forgot. There is no WAL checkpoint or vacuum step —
redb manages its own file — and a corrupt core store is quarantined rather than
truncated, so the failure modes are "empty history plus a preserved file" or "the
old bytes are still there", never a partially rewritten task row.
[[cite:crates/limedl-store/src/database/connection.rs:L146-L157]]
[[cite:crates/limedl-store/src/database/writer.rs:L109-L132]]
[[cite:crates/limedl-store/src/database/writer.rs:L286-L300]]

Related pages: [[wiki:workflows/http-download-lifecycle]],
[[wiki:workflows/bit-torrent-backend]],
[[wiki:integrations/aria2-rpc-server]].
