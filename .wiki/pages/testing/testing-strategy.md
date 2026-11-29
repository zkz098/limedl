---
id: testing/testing-strategy
title: Testing Strategy
status: verified
generated_at: 2026-11-29T03:12:02Z
commit: 1cbdf2c74e26cc6d664c75a8057c43531cc459a8
evidence:
- path: crates/limedl-core/src/lib.rs
  lines:
  - 89
  - 90
  blob: c4e7c542d12b8a8da94a335fc916fb0ecd514c59
  snippet_sha1: cc97318d9fdeef4038b41d01df63862220925acc
- path: crates/limedl-core/src/tests/mod.rs
  lines:
  - 1
  - 25
  blob: 17b5be2e1d6457f83b2bcfda6b6a33bac957a8fd
  snippet_sha1: 2fcf657d80b0a5ade08a2ec2cf14d071316320ae
- path: crates/limedl-core/src/tests/mod.rs
  lines:
  - 13
  - 23
  blob: 17b5be2e1d6457f83b2bcfda6b6a33bac957a8fd
  snippet_sha1: 5e10bfe0e514d20f5f48391b1270a52239c2e09c
- path: crates/limedl-core/tests/logging_reload_repro.rs
  lines:
  - 1
  - 9
  blob: 0004c6115e958c95e5000bfc37dffad54ab0303b
  snippet_sha1: e9f6434790c84a26535a99048db665222629db4c
- path: .github/workflows/ci.yml
  lines:
  - 98
  - 106
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: d5d4d8c113cba74fe007e596a4281fb3654b85e1
  note: drift-projected L98-L106@d8f65e89 -> L98-L106 (similarity 1.00)
- path: crates/limedl-core/src/tests/corruption_oracle_tests.rs
  lines:
  - 1
  - 17
  blob: aff39d8562614bb6cfcf865f71331a8677e9b8e5
  snippet_sha1: e1535835c4170b80789fd9611f24c7631ca92794
- path: crates/limedl-testkit/src/lib.rs
  lines:
  - 72
  - 74
  blob: e396f666148bc7cd74dd46a7805222b99fcd0919
  snippet_sha1: ec731327a105e98cc45cfa6b469b2aa0e1b9cf34
  note: drift-projected L80-L82@365d8669 -> L72-L74 (similarity 1.00)
- path: crates/limedl-engine/src/download/managed.rs
  lines:
  - 155
  - 232
  blob: 9116157ae8aaff8b6bdde70a6214c7a26114a813
  snippet_sha1: b0995264da32c994d202ffc9de722a3a1c243c86
  note: drift-projected L155-L232@4adcb7ff -> L155-L232 (similarity 1.00)
- path: crates/limedl-engine/src/download/managed.rs
  lines:
  - 308
  - 409
  blob: 9116157ae8aaff8b6bdde70a6214c7a26114a813
  snippet_sha1: bfab86d3de2630ba45cfac90269dcbe0d89c43e5
  note: drift-projected L308-L409@4adcb7ff -> L308-L409 (similarity 0.99)
- path: crates/limedl-core/src/tests/persistence_tests.rs
  lines:
  - 504
  - 577
  blob: dde133b919eeb35b5d5f13883d5f98946b32ae75
  snippet_sha1: 8d813018b518995f6984765b2170dc135241f816
  note: drift-projected L504-L577@41326c3e -> L504-L577 (similarity 1.00)
- path: crates/limedl-engine/src/persistence.rs
  lines:
  - 4
  - 31
  blob: 1f1caa6839fb6c77632e8c63f58caf7d43b6d06a
  snippet_sha1: a3cf17ac3f0290103fdcdb034108d8568d5c4ee0
  note: content lost at HEAD; re-pinned at recorded range (draft)
- path: crates/limedl-engine/src/http_executor/finalize.rs
  lines:
  - 236
  - 260
  blob: acc4494d3d2689ddbda4f66c37515366282fa5d3
- path: crates/limedl-engine/src/http_executor/tests.rs
  lines:
  - 240
  - 298
  blob: cbdab4e09f724cdf62156e4335b515d62cfa9d8f
  snippet_sha1: ee1296a99ac2ef0fb62d5ad4c159039a11d44bde
- path: crates/limedl-store/src/database/tests/schema_migrations.rs
  lines:
  - 125
  - 171
  blob: a8f2d48af811b033b3326af72170f09219f7f69b
  snippet_sha1: 90551271fe368977e58dc51ea4ebae5a1948f953
  note: content lost at HEAD; re-pinned at recorded range (draft)
- path: crates/limedl-store/src/database/tests/connection.rs
  lines:
  - 176
  - 218
  blob: 681f254eef09b16061c1dd60ce43540ddfa826be
  snippet_sha1: 2d3c0d157859ba656f1e253fbcd13a3843eaa7bf
  note: drift-projected L176-L231@5810235c -> L176-L218 (similarity 0.61)
- path: crates/limedl-types/src/manifest.rs
  lines:
  - 100
  - 123
  blob: 6b6398443471f60ea175d08c3f3feb508d636146
  snippet_sha1: 589e056bc1439eaa562188a5f32ed14e53ac6471
- path: crates/limedl-types/src/manifest.rs
  lines:
  - 159
  - 173
  blob: 6b6398443471f60ea175d08c3f3feb508d636146
  snippet_sha1: c00ede77b577d2d373256ab1118461c2f5a69b77
- path: crates/limedl-store/src/database/tests/concurrency.rs
  lines:
  - 207
  - 213
  blob: 4557e57305bf2e6bccc0ce306d4fb6ec6eabc78c
  snippet_sha1: 509b588c6b815b7fa0a8b67e4dcc7f44400492b5
- path: crates/limedl-core/src/tests/adversarial_interception_tests.rs
  lines:
  - 1
  - 14
  blob: 0e7c50261945e876dbc0af2902519a35a295daf4
  snippet_sha1: 1b991aed9924877cd7449bc760d58fe81df14fec
- path: crates/limedl-core/src/tests/http_executor_tests/http_errors.rs
  lines:
  - 427
  - 584
  blob: d65460b62d051007ee3088304eb39c8eccf2f3b8
  snippet_sha1: cca676f84565bbc82522260bc217cb642ae3d446
- path: crates/limedl-engine/src/task_lifecycle/tests.rs
  lines:
  - 249
  - 299
  blob: 19a9c02020334dd73baba6bb8c65a5cbc3312a7c
  snippet_sha1: cc4a154932106080a7f8a5208311ec2909b124d1
- path: crates/limedl-core/src/tests/resume_corruption_tests.rs
  lines:
  - 1
  - 21
  blob: 04d6efe82db6db2a4ba07d793f51b3a59486ce31
  snippet_sha1: dc7c7753f34ef160d2d3279efa6e0d374a2888d0
- path: crates/limedl-core/src/tests/resume_corruption_tests.rs
  lines:
  - 169
  - 196
  blob: 04d6efe82db6db2a4ba07d793f51b3a59486ce31
  snippet_sha1: b52a79f81b7a8d134f9789ee8753fb03f8f3cac1
- path: crates/limedl-testkit/src/lib.rs
  lines:
  - 191
  - 201
  blob: e396f666148bc7cd74dd46a7805222b99fcd0919
  snippet_sha1: 024b08e6efbcd89797c41ea485029ba84b00ff5c
  note: drift-projected L199-L209@365d8669 -> L191-L201 (similarity 1.00)
- path: crates/limedl-testkit/src/tests.rs
  lines:
  - 64
  - 109
  blob: 3830fefabcfff089eed8dfaf4493af2298afb1df
  snippet_sha1: c9afc8015d17fc9b0213e96ef08d1ea3fe04e2ad
  note: drift-projected L60-L105@219b3bd3 -> L64-L109 (similarity 1.00)
- path: crates/limedl-core/src/tests/buffer_integrity_tests.rs
  lines:
  - 1
  - 23
  blob: 236b933ff95e1f0a9bbf0bccb229ac90a58d47a0
  snippet_sha1: c7f7d83d3128a143c54a6486a29ae3e31f0157a9
- path: crates/limedl-disk/src/file_ops/mod.rs
  lines:
  - 19
  - 20
  blob: fdc0466005070507b08a4f0c537b148733132a57
  snippet_sha1: 537efe607fe363227417868d153cae50edae0253
- path: crates/limedl-core/src/tests/persistence_tests.rs
  lines:
  - 411
  - 420
  blob: dde133b919eeb35b5d5f13883d5f98946b32ae75
  snippet_sha1: e1e9214000d9f36ea9e2b46c6461dc35b3ae2c14
  note: drift-projected L411-L420@41326c3e -> L411-L420 (similarity 1.00)
- path: crates/limedl-engine/src/metalink/tests.rs
  lines:
  - 7
  - 61
  blob: 66bc40c311e6537226247116c0e8d80e198ae246
  snippet_sha1: 773d7b19421558acae8d37b3eb97a86a8bcbc85d
- path: crates/limedl-engine/src/metalink/tests.rs
  lines:
  - 146
  - 176
  blob: 66bc40c311e6537226247116c0e8d80e198ae246
  snippet_sha1: 521251de449342b46c0d13ebd31046f965e337b5
- path: crates/limedl-core/src/tests/http_executor_tests/compression.rs
  lines:
  - 1
  - 13
  blob: d61bc7661c9c417d6ca58acc00b0ae0874214a0b
  snippet_sha1: be1c4e607127ef18e9b513f9fd3551db707203af
- path: crates/limedl-testkit/src/lib.rs
  lines:
  - 212
  - 231
  blob: e396f666148bc7cd74dd46a7805222b99fcd0919
  snippet_sha1: 1afc9dbbe926a418d1985cde398cc0d91978dcec
  note: drift-projected L220-L239@365d8669 -> L212-L231 (similarity 1.00)
- path: crates/limedl-testkit/src/lib.rs
  lines:
  - 558
  - 561
  blob: e396f666148bc7cd74dd46a7805222b99fcd0919
  note: content lost at HEAD; re-pinned at recorded range (draft)
- path: crates/limedl-core/src/tests/http_executor_tests/compression.rs
  lines:
  - 64
  - 148
  blob: d61bc7661c9c417d6ca58acc00b0ae0874214a0b
  snippet_sha1: 186aa71d8268a1e785789378106a98491cc9884a
- path: crates/limedl-http/src/http/mod.rs
  lines:
  - 237
  - 239
  blob: a079384e1c984f8817f512eac709db0c312119cf
  snippet_sha1: 5f41d08a1b8d6838fabeb35eb34bd9ae635be4be
- path: crates/limedl-core/src/tests/dispatcher_tests.rs
  lines:
  - 1
  - 9
  blob: 859a27a7b448830c34d5c5a7f188f87bb2108017
  snippet_sha1: 35284a701594b46c51edfb0c4c253ba498274201
  note: drift-projected L1-L9@0c84c514 -> L1-L9 (similarity 1.00)
- path: crates/limedl-core/src/tests/dispatcher_tests.rs
  lines:
  - 379
  - 666
  blob: 859a27a7b448830c34d5c5a7f188f87bb2108017
  snippet_sha1: fea8c09abd2220e343c35156bfaf750026d3d912
  note: drift-projected L379-L666@0c84c514 -> L379-L666 (similarity 1.00)
- path: crates/limedl-core/src/testing.rs
  lines:
  - 1
  - 44
  blob: 871390eca91e9b0cd9e4205f72580d0889d26c1d
  snippet_sha1: 10f0b30ad7747ef89ee1e04b448af34a4f3815c2
- path: crates/limedl-core/src/testing.rs
  lines:
  - 160
  - 169
  blob: 871390eca91e9b0cd9e4205f72580d0889d26c1d
- path: crates/limedl-rpc/src/tests.rs
  lines:
  - 909
  - 925
  blob: 76767759d45b5ebc35bacfa1a4b6045c01b37cea
  snippet_sha1: ae9642ca8af2d781ab902475c19bae368ffcef40
- path: crates/limedl-rpc/src/e2e_tests.rs
  lines:
  - 1
  - 8
  blob: 68213e81202fc594e5cfd0ba1e6755dadeb8592a
  snippet_sha1: 95caa1b035bb46d50f3baaac7b22985c8e9604f3
- path: crates/limedl-rpc/src/e2e_tests.rs
  lines:
  - 22
  - 41
  blob: 68213e81202fc594e5cfd0ba1e6755dadeb8592a
  snippet_sha1: bad4bc91982a69a0dc0c55513110bfc97a621606
- path: crates/limedl-rpc/src/e2e_tests.rs
  lines:
  - 1236
  - 1337
  blob: 68213e81202fc594e5cfd0ba1e6755dadeb8592a
  snippet_sha1: 51439f279178fd510e7223aeb6b183d502e96602
- path: crates/limedl-rpc/src/e2e_tests.rs
  lines:
  - 2434
  - 2483
  blob: 68213e81202fc594e5cfd0ba1e6755dadeb8592a
  snippet_sha1: cfa5bc0cb109311def31daeb3347d227caf0d482
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 1
  - 21
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: d6343f03e152aa105725a5c793edc45f1e7573d2
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 27
  - 124
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: 445b44e36d68301ab0df4d733274a5f0817592bc
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 126
  - 162
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: 4106e8e894482729142d856f82532ed154f9ae99
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 163
  - 255
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: 19bba39e6607a753a02d5d0c2a24d58aa2cf65d5
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 256
  - 396
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: 0ed5d971a22cca9fcaefe2a131161aea0164ebdd
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 397
  - 557
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: a886da0d6a0d6e46e28b911f4eaede00b88b52ff
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 622
  - 692
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: 5ca6af259218e96f20c1141b38edbdfeb8f04735
- path: crates/limedl-rpc/src/tests.rs
  lines:
  - 872
  - 906
  blob: 76767759d45b5ebc35bacfa1a4b6045c01b37cea
  snippet_sha1: a11ee30cc13329630bf838b836c4544b98c0ca3e
- path: crates/limedl-rpc/src/tests.rs
  lines:
  - 960
  - 975
  blob: 76767759d45b5ebc35bacfa1a4b6045c01b37cea
  snippet_sha1: 705f5ca596ef94bd5133641ccd4f731685c6bfb3
- path: .github/workflows/ci.yml
  lines:
  - 246
  - 248
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: 6c9298e41bd8d3496b6f27549d066350d9e6b8e8
  note: drift-projected L246-L248@d8f65e89 -> L246-L248 (similarity 1.00)
- path: docs/aria2-interop-testing.md
  lines:
  - 12
  - 41
  blob: 57ce0f0b76a3264bc7db7d8bd38a045e73c81d49
  snippet_sha1: a94c082f3ad315fd95b93872e8723268a5386e22
- path: crates/limedl-rpc/src/interop_tests.rs
  lines:
  - 576
  - 617
  blob: 1a01fe705420346e5e20f2da82b495da59ea9c42
  snippet_sha1: e54fe2b1ac0596bb789755fda627ea8bccccdcd8
- path: crates/limedl-rpc/src/oracle_tests.rs
  lines:
  - 1
  - 23
  blob: 8f5ea65b8ea7dd966d37dadcc0a1c6f1946b2de5
  snippet_sha1: 740c02ae9f60bde972ccb90a8950b95274409c6c
- path: .github/workflows/aria2-oracle.yml
  lines:
  - 1
  - 28
  blob: 47fb243d66730858bd1e08fa4d7039ffc9badc07
  snippet_sha1: ac0a8a013a84ba2fc27784f0b2bcfa236e21ef1d
  note: drift-projected L1-L28@364518b8 -> L1-L28 (similarity 1.00)
- path: .github/workflows/aria2-oracle.yml
  lines:
  - 35
  - 59
  blob: 47fb243d66730858bd1e08fa4d7039ffc9badc07
  snippet_sha1: 4bb6203c6a121ddd232a1fd794f1469e2fecdd72
  note: drift-projected L35-L59@364518b8 -> L35-L59 (similarity 0.88)
- path: crates/limedl-rpc/src/oracle_tests.rs
  lines:
  - 29
  - 52
  blob: 8f5ea65b8ea7dd966d37dadcc0a1c6f1946b2de5
  snippet_sha1: 96011cf18dd3319d7c41033feb0cf800283a6e24
- path: crates/limedl-rpc/src/oracle_tests.rs
  lines:
  - 57
  - 145
  blob: 8f5ea65b8ea7dd966d37dadcc0a1c6f1946b2de5
  snippet_sha1: ccaf56a2a804dfb5222d6dc1804dbc4752b7f666
- path: crates/limedl-rpc/src/oracle_tests.rs
  lines:
  - 150
  - 240
  blob: 8f5ea65b8ea7dd966d37dadcc0a1c6f1946b2de5
  snippet_sha1: 4282b1fce6f39bf8c008e1a884e7d3904ce169c1
- path: crates/limedl-rpc/src/oracle_tests.rs
  lines:
  - 411
  - 446
  blob: 8f5ea65b8ea7dd966d37dadcc0a1c6f1946b2de5
  snippet_sha1: f0c03efe9b6fa35d4c39011de1f94d21caaa6726
- path: docs/aria2-interop-testing.md
  lines:
  - 172
  - 194
  blob: 57ce0f0b76a3264bc7db7d8bd38a045e73c81d49
  snippet_sha1: 76566c0101c8a41d0ce0f9e57fb49a3dfdf2f7d9
- path: crates/limedl-bt/src/tests/mod.rs
  lines:
  - 62
  - 106
  blob: a1168a458e2bce4744e3d69fc28dbf0aba75f92d
  snippet_sha1: 383195809d401e3ce71e403ba8843a213c0246b1
- path: crates/limedl-bt/src/fixtures.rs
  lines:
  - 12
  - 23
  blob: 19d4dd5b3eb367f20a983cad9b1ae827edb2270e
  snippet_sha1: 40faaee15ee6f1d7e44130b05e8c34c5a6e8d519
- path: crates/limedl-bt/src/tests/queries.rs
  lines:
  - 1
  - 6
  blob: 84daa785d871b864cdcdb1102b67c60e2a3827aa
  snippet_sha1: f3dea2833bab9f90d9ba49f8630f9db79369bd33
- path: crates/limedl-server/src/cli.rs
  lines:
  - 92
  - 143
  blob: 5d75bde0e01fd2d9f6a215fc363a0f449e3d115a
  snippet_sha1: 1cfff92b16d6b07e6e82e88fcd3127987057580c
  note: drift-projected L92-L143@708212ec -> L92-L143 (similarity 1.00)
- path: crates/limedl-server/src/config.rs
  lines:
  - 126
  - 192
  blob: 4963e41b86fd707e0400b2e15a37395f91e27a28
  snippet_sha1: 8187bedfe1ae86f620eb7d2bd68d446e1280b960
  note: drift-projected L126-L192@416040d4 -> L126-L192 (similarity 1.00)
- path: crates/limedl-server/src/lib.rs
  lines:
  - 194
  - 212
  blob: aa94253b67ca3a09c463bac8973b9d27ec6fd3b5
  snippet_sha1: 7d40d1ac4fe675da6c6e039bd78f0cc1b07f0b63
  note: drift-projected L194-L213@1ad9a055 -> L194-L212 (similarity 0.90)
- path: crates/limedl-server/tests/daemon.rs
  lines:
  - 1
  - 126
  blob: adbce0f5cb9fd81e192a2ca17f7f10af3c332c2c
  snippet_sha1: 8837b2e65ed26a8936cb347dc3a1e61830863b0c
- path: crates/limedl-server/src/lib.rs
  lines:
  - 86
  - 94
  blob: aa94253b67ca3a09c463bac8973b9d27ec6fd3b5
  snippet_sha1: bcb4bc1867020173bbf0902c87df33b86838d6c7
  note: drift-projected L86-L94@1ad9a055 -> L86-L94 (similarity 1.00)
- path: crates/limedl-server/src/lib.rs
  lines:
  - 135
  - 141
  blob: aa94253b67ca3a09c463bac8973b9d27ec6fd3b5
  snippet_sha1: bc4741940acbc2cac09884e511533e4055123cf6
  note: drift-projected L135-L141@1ad9a055 -> L135-L141 (similarity 1.00)
- path: .github/workflows/ci.yml
  lines:
  - 593
  - 600
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: f20ca59e064e4a25bac246efa949b6a91b67e859
  note: drift-projected L596-L603@d8f65e89 -> L593-L600 (similarity 0.88)
- path: crates/limedl-server/src/lib.rs
  lines:
  - 188
  - 192
  blob: aa94253b67ca3a09c463bac8973b9d27ec6fd3b5
  snippet_sha1: b22fbaf3557698ed723347ea15cafaaf4888c61e
  note: drift-projected L188-L192@1ad9a055 -> L188-L192 (similarity 1.00)
- path: .github/workflows/ci.yml
  lines:
  - 393
  - 399
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: b8658939c48cb677bb3e0e60d9f226f999d00e48
  note: drift-projected L396-L402@d8f65e89 -> L393-L399 (similarity 0.86)
- path: .github/workflows/ci.yml
  lines:
  - 433
  - 445
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: a0b7aef69bd0141448a8908b973e8e485a32ac97
  note: drift-projected L436-L448@d8f65e89 -> L433-L445 (similarity 1.00)
- path: .github/workflows/ci.yml
  lines:
  - 472
  - 474
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: 938944dc4171ac354eff9b01764dcfd0a32f731c
  note: drift-projected L475-L477@d8f65e89 -> L472-L474 (similarity 1.00)
- path: .github/workflows/ci.yml
  lines:
  - 502
  - 505
  blob: 3b47a704ba64cec6ebee89495275d0bc4a626f8b
  snippet_sha1: fe213d8357a2c76009c9af6e5520ac30a80e9805
  note: drift-projected L505-L508@d8f65e89 -> L502-L505 (similarity 1.00)
- path: sonar-project.properties
  lines:
  - 54
  - 56
  blob: 2d99bfa8683fa799038c80e0b526d39ad5826d01
  snippet_sha1: a029c63a69da2977822ee0802fcd1336e5bbcd57
- path: sonar-project.properties
  lines:
  - 83
  - 84
  blob: 2d99bfa8683fa799038c80e0b526d39ad5826d01
  snippet_sha1: 8a988f6a51837c0c85ccc03c4a64f36acf82674a
type: testing
---
# Testing Strategy

limedl's engine tests live beside the code (unit tests inside each crate) or in
`crates/limedl-core/src/tests/` (cross-module integration, declared by the
`#[cfg(test)] mod tests` in `lib.rs`), with two dedicated integration binaries
under `crates/limedl-core/tests/`. The UI layer has its own in-process suite,
documented on testing/slint-ui-testing; the headless daemon has an end-to-end
test in its own crate (below).
[[cite:crates/limedl-core/src/lib.rs:L89-L90]]
[[cite:crates/limedl-core/src/tests/mod.rs:L1-L25]]

## Test layout conventions

1. Small `#[cfg(test)] mod tests` blocks stay inline in the production file.
2. A larger block moves to a sibling `tests.rs` — e.g.
   `crates/limedl-types/src/settings/tests.rs`,
   `crates/limedl-engine/src/http_executor/tests.rs`,
   `crates/limedl-engine/src/scheduler/tests.rs` — leaving only
   `#[cfg(test)] mod tests;` in the production file; tests still reach private
   items via `use super::*;`.
3. Cross-module E2E tests that need a mock server or several subsystems go in
   `crates/limedl-core/src/tests/`, declared by `lib.rs`'s `mod tests`.
   [[cite:crates/limedl-core/src/tests/mod.rs:L1-L25]]
4. A test file that grows large is split into a same-named directory
   (`mod.rs` holds imports and shared fixtures, `<scenario>.rs` holds tests), as
   done for `manager_tests/`, `http_executor_tests/` and `scheduler_tests/` in
   the core suite, and for `crates/limedl-bt/src/tests/`,
   `crates/limedl-disk/src/buffer_pool/tests/` and
   `crates/limedl-store/src/database/tests/` in the split crates.
   [[cite:crates/limedl-core/src/tests/mod.rs:L13-L23]]
5. Tests that take a process-global slot (notably a `tracing_subscriber` global
   init) get their **own integration binary**, because libtest runs sibling
   tests in one process and a second `init()` panics. That is why
   `tests/logging_reload_repro.rs` (clean process) and
   `tests/logging_preinstalled_subscriber.rs` (pre-installed subscriber) are
   separate files.
   [[cite:crates/limedl-core/tests/logging_reload_repro.rs:L1-L9]]

## nextest process isolation

Tests run under `cargo nextest`, which executes each test in its own process.
That parallelizes the suite and removes the cross-test global-state interference
a single libtest process per binary exposes. The coverage legs use
`cargo llvm-cov nextest` for the same reason, with `--no-fail-fast` so one
failing test cannot shorten the coverage union. `cargo nextest run` does **not**
run doctests; the workspace has none today, and adding one requires a
`cargo test --doc` step in CI and the gate.
[[cite:.github/workflows/ci.yml:L98-L106]]

## The corruption oracle

The strongest tests in the repo target the user report "download finishes but the
SHA does not match". `corruption_oracle_tests.rs` exercises the **full** engine
path (HTTP probe → chunked range download → buffered writes → finalize), then
re-reads the assembled file from disk and hashes it **independently** with
SHA-256, comparing against the server's known hash. This is deliberately
stronger than asserting `state == Completed`, which cannot see a corrupt file.
The server content is deterministic (seeded PRNG, seed 42), so a failure in any
iteration is a real engine nondeterminism — a bug report, not a flaky test — and
the corrupt temp file should be preserved for diagnosis.
[[cite:crates/limedl-core/src/tests/corruption_oracle_tests.rs:L1-L17]]
[[cite:crates/limedl-testkit/src/lib.rs:L80-L82]]

## Crash consistency and durable progress

The tests that guard the durable-vs-received split (see
systems/persistence-and-recovery) are deliberately layered, because the failure
they prevent — resuming past data that never reached the file — is invisible
from the outside:

- **Pure range math** (`crates/limedl-engine/src/download/managed.rs`):
  `record_progress_on_managed` moves only the received counters;
  `record_durable_bytes` is the only writer of the durable ones; a coalesced
  write is credited to *every* chunk it overlaps; `durable_bytes()` is clamped
  and never exceeds the received count; and a manifest built like a loaded one
  starts `durable == received`.
  [[cite:crates/limedl-engine/src/download/managed.rs:L155-L232]]
  [[cite:crates/limedl-engine/src/download/managed.rs:L308-L409]]
- **Persist rules** (`crates/limedl-core/src/tests/persistence_tests.rs`):
  `persisted_progress_is_the_durable_progress` runs `DownloadManager::persist`
  with a chunk that is received-complete but only partly flushed and asserts the
  stored row says 40 bytes and `completed = false`;
  `incremental_persist_of_a_completed_but_unflushed_chunk_stays_incomplete`
  drives the same substitution through `persist_manifest_snapshot`, the function
  of the 300 ms incremental cycle, and asserts the row says 25 bytes. Both go
  through a real `Database`.
  [[cite:crates/limedl-core/src/tests/persistence_tests.rs:L504-L577]]
  [[cite:crates/limedl-engine/src/persistence.rs:L4-L31]]
- **Finalize guard** (`http_executor`): `ensure_core_fully_durable` accepts a
  fully durable download and a chunk-less single-stream one, and refuses a
  download with a shortfall with a message naming the missing byte count ("40
  byte(s)") and "refusing to publish". It takes the already-held core guard on
  purpose — calling `lock_core()` there deadlocks, since the `parking_lot`
  mutex is not reentrant.
  [[cite:crates/limedl-engine/src/http_executor/finalize.rs:L236-L260]]
  [[cite:crates/limedl-engine/src/http_executor/tests.rs:L240-L298]]
- **Migrations and quarantine** (`crates/limedl-store/src/database/tests`):
  `partially_applied_migration_is_recovered_on_open` opens a database whose schema
  is ahead of its `user_version`, `add_column_if_missing_is_idempotent` pins the
  no-op, and the connection tests cover the non-database quarantine and the
  lock-contention classifier.
  [[cite:crates/limedl-store/src/database/tests/schema_migrations.rs:L125-L171]]
  [[cite:crates/limedl-store/src/database/tests/connection.rs:L176-L231]]

### Fixture invariant: `end` is inclusive

`ChunkManifest::end` is the **last byte** of the chunk — `plan_chunks` emits
`end = start + chunk_size - 1` and starts the next chunk at `end + 1` — so a
chunk's size is `byte_len() == end - start + 1`, and "complete" means
`durable_bytes() >= byte_len()`. A fixture that writes `end` as an exclusive
bound (`start: 0, end: 500` with `downloaded: 500, completed: true`) is a
501-byte chunk that can never complete; it passes only while `completed` is
stored verbatim, and breaks once the row derives completeness from the durable
count. New fixtures must state `end` as the last byte, never one past it.
[[cite:crates/limedl-types/src/manifest.rs:L100-L123]]
[[cite:crates/limedl-types/src/manifest.rs:L159-L173]]
[[cite:crates/limedl-store/src/database/tests/concurrency.rs:L207-L213]]

### Adversarial servers

`adversarial_interception_tests.rs` uses two hostile hosts that return wrong
bytes for valid ranges: `range-shifted` (content shifted relative to the
advertised `Content-Range`) and `range-bitflip` (first byte of each range
flipped). Both keep the byte counts identical, so every chunk is accepted and the
download reaches finalize — only the checksum comparison can expose the problem.
With an explicit `expected_checksum`, the download must end in `Failed`.
[[cite:crates/limedl-core/src/tests/adversarial_interception_tests.rs:L1-L14]]

### Mid-stream body interruption

`http_executor_tests/http_errors.rs` serves a 64 KiB file whose **first** GET
sends 16 KiB and then aborts the body stream with a `ConnectionReset` error; the
resumed request is answered from the `Range` header. The test
(`stream_interruption_resumes_and_completes`) requires the download to finish
with the exact on-disk bytes instead of failing with "error decoding response
body" — the single-stream loop must treat a broken body as a retryable transport
error and resume from its durable offset. The classification it depends on is
pinned by `task_lifecycle::tests::is_network_error_http_decode_is_true`, which
asserts a reqwest *decode* error counts as a network error (so a multi-URL task
fails over to the next mirror) while an HTTP builder error does not.
[[cite:crates/limedl-core/src/tests/http_executor_tests/http_errors.rs:L427-L584]]
[[cite:crates/limedl-engine/src/task_lifecycle/tests.rs:L249-L299]]

### Resume and buffer integrity

`resume_corruption_tests.rs` pauses at staggered points, resumes, finishes, and
re-reads the file to require SHA-256 equality. Resume is a prime suspect because
the engine resets its incremental hasher on pause and re-derives incomplete-chunk
offsets from the manifest; the tests avoid racing a fast localhost download by
throttling the origin instead of the pausing loop (`pause_at_fraction` uses the
bandwidth endpoint). The multi-threaded case pauses on the first progress
(`pause_on_any_progress`) through `TestServer::file_url_range_bandwidth`, a
range-capable endpoint that throttles each chunk connection so the transfer is
still in flight when the pause lands — without it a 17 MiB localhost download
could finish and enter `Verifying` between the progress poll and the pause call.
[[cite:crates/limedl-core/src/tests/resume_corruption_tests.rs:L1-L21]]
[[cite:crates/limedl-core/src/tests/resume_corruption_tests.rs:L169-L196]]
[[cite:crates/limedl-testkit/src/lib.rs:L199-L209]]

The harness endpoint itself is covered by unit tests in
`crates/limedl-testkit/src/tests.rs`
(`range_bandwidth_endpoint_serves_throttled_ranges`,
`range_bandwidth_endpoint_serves_full_file_without_range`).
[[cite:crates/limedl-testkit/src/tests.rs:L60-L105]]

`buffer_integrity_tests.rs` injects deterministic I/O failures targeted by file
pointer through `crate::file_ops::fault` (gated on
`cfg(any(test, feature = "test-utils"))`), so parallel tests writing to other
files are never disturbed. It proves two things: a background flush failure sets
the buffer's error flag (`has_degraded()`, `flush_all` errors) without corrupting
already-written bytes, and a real download using the write-combining buffer ends
in `Failed` rather than a silent `Completed`.
[[cite:crates/limedl-core/src/tests/buffer_integrity_tests.rs:L1-L23]]
[[cite:crates/limedl-disk/src/file_ops/mod.rs:L19-L20]]

## Mock-server integration corpus

`crates/limedl-core/src/tests/` also holds the scenario suites:

- `manager_tests/` — startup and validation, thread resolution, progress,
  checksum, eviction, lifecycle, queries, scheduling.
- `http_executor_tests/` — single stream, multi stream, chunk workers, mirrors
  and abuse, HTTP errors, rate limiting, response compression.
- `scheduler_tests/` and `scheduler_concurrency_tests.rs` — limits, lifecycle,
  scheduling.
- `persistence_tests.rs` / `persistence_e2e_tests.rs` — restart recovery,
  including `downloading_survives_restart_without_stale_claims`.
  [[cite:crates/limedl-core/src/tests/persistence_tests.rs:L411-L420]]
- `checksum_e2e_tests.rs`, `mirror_e2e_tests.rs`, `cdn_e2e_tests.rs`,
  `integrity_tests.rs`, `protocol_tests.rs`, `bootstrap_tests.rs`,
  `bt_backend_tests.rs`, `settings_roundtrip_tests.rs`.

[[cite:crates/limedl-core/src/tests/mod.rs:L1-L25]]

Metalink parsing moved with its module into the engine crate:
`crates/limedl-engine/src/metalink/tests.rs` covers Metalink 4.0/3.0 and
Metalink/HTTP header parsing (including the `best_checksum` and
`sorted_mirror_urls` helpers), mirror scoring, and pool leasing/concurrency
limits. Disk-type detection likewise lives in `limedl-disk`
(`file_ops/disk_detect_tests.rs`).
[[cite:crates/limedl-engine/src/metalink/tests.rs:L7-L61]]
[[cite:crates/limedl-engine/src/metalink/tests.rs:L146-L176]]

### Response compression tests

`http_executor_tests/compression.rs` covers the gzip/brotli/zstd paths negotiated
by reqwest's decompression features. The test server exposes
`/file/encoded/{enc}` (single-stream) and `/file/encoded-range/{enc}`
(range-capable but returns the whole compressed body as a `200` when asked),
compresses only when the request's `Accept-Encoding` allows it, and counts how
often it did (`TestServer::encoded_responses`).
[[cite:crates/limedl-core/src/tests/http_executor_tests/compression.rs:L1-L13]]
[[cite:crates/limedl-testkit/src/lib.rs:L220-L239]]
[[cite:crates/limedl-testkit/src/lib.rs:L558-L561]]

Each encoding is exercised twice:

- single-stream: the download must complete with the checksum of the **decoded**
  content, the reported length must be the decoded size, and the server must have
  compressed at least once;
- range: a 4-thread download of a 9 MiB file must complete with the decoded
  checksum and the server must have compressed **zero** times — proving
  `identity_encoding` kept every segment request byte-exact.

[[cite:crates/limedl-core/src/tests/http_executor_tests/compression.rs:L64-L148]]
[[cite:crates/limedl-http/src/http/mod.rs:L237-L239]]

### Dispatcher facade tests

`crates/limedl-core/src/tests/dispatcher_tests.rs` is the `Dispatcher` facade
matrix: lifecycle `Updated` emission for cancel/remove/purge/pause/resume,
`status`/`list`/`has_active_downloads` aggregation, degraded branches when a
service is absent, `save_settings` synchronization to the ConcurrencyManager and
BufferPool, CDN clear when disabled, mirror resolution and tracker-list
normalization.
[[cite:crates/limedl-core/src/tests/dispatcher_tests.rs:L1-L9]]
[[cite:crates/limedl-core/src/tests/dispatcher_tests.rs:L379-L666]]

After the crate split the `make_manager` / `inject_download` fixtures moved from
this file into the published `crate::testing` module (gated on
`cfg(any(test, feature = "test-utils"))`) so the Aria2 RPC tests in `limedl-rpc`
reuse them to cover `resolve_gid`, GID-cache eviction and
`changeOption` against a real `DownloadManager` instead of duplicating a
`ManagedDownload` fixture.
[[cite:crates/limedl-core/src/testing.rs:L1-L44]]
[[cite:crates/limedl-core/src/testing.rs:L160-L169]]
[[cite:crates/limedl-rpc/src/tests.rs:L909-L925]]

### Aria2 RPC E2E

`crates/limedl-rpc/src/e2e_tests.rs` boots a real `Aria2RpcServer` over a live
`bootstrap()` `CoreSystems` on a random port and drives it with real HTTP POST
requests: the handler matrix, `system.multicall` response shape, secret gating on
every method, CORS fallback **and wildcard**, magnet-to-BT routing,
`addMetalink` (a base64 Metalink document creates a task per file and reports
status), `changeOption` matrices, `keys` filtering, `getUris`, and the
terminal-task eviction scenarios. Because the CORS test now covers
`allow_any_origin`, it also asserts that a wildcard origin is never paired with
`Access-Control-Allow-Credentials`.
[[cite:crates/limedl-rpc/src/e2e_tests.rs:L1-L8]]
[[cite:crates/limedl-rpc/src/e2e_tests.rs:L22-L41]]
[[cite:crates/limedl-rpc/src/e2e_tests.rs:L1236-L1337]]
[[cite:crates/limedl-rpc/src/e2e_tests.rs:L2434-L2483]]

### Aria2 interoperability fixtures (Tier 1)

`crates/limedl-rpc/src/interop_tests.rs` is the client-contract layer: rather
than the hand-written request shapes in `e2e_tests.rs`, it encodes the shapes
real clients send. It exists because a shape mismatch can pass limedl's own
tests while breaking a real client — `addTorrent` used to read `params[1]` as
the options object, so AriaNg's `[torrent, [], options]` silently dropped
`dir`/`out`/`pause`/`select-file` while the `[torrent, options]` tests stayed
green. [[cite:crates/limedl-rpc/src/interop_tests.rs:L1-L21]]

The suite asserts:

- `system.listMethods` equals the routed handler set exactly (37 entries), and
  every advertised method is reachable (a routed method's error must not be
  method-not-found; since every domain error is code 1, that is recognized by
  its message). [[cite:crates/limedl-rpc/src/interop_tests.rs:L27-L124]]
- AriaNg's multicall shape (no outer token, per-call tokens) yields the
  single-element `[value]` wrapper.
  [[cite:crates/limedl-rpc/src/interop_tests.rs:L126-L162]]
- `addTorrent([torrent, [], options])` and `[torrent, options]` both keep the
  options, and `addUri([urls, options])` keeps `dir`/`out`.
  [[cite:crates/limedl-rpc/src/interop_tests.rs:L163-L255]]
- `tellStatus` carries aria2's always-present keys plus the HTTP piece map and
  the BT metadata object, and stays silent about `errorCode` until terminal.
  [[cite:crates/limedl-rpc/src/interop_tests.rs:L256-L396]]
- `getServers`, `changeUri` (`[deleted, added]`) and `changePosition` (the real
  resulting index) match their aria2 reply shapes.
  [[cite:crates/limedl-rpc/src/interop_tests.rs:L397-L557]]
- `getGlobalOption` and `getOption` answer AriaNg's complete global and task key
  sets (`interop_get_global_option_covers_ariang_keys` /
  `interop_get_option_covers_ariang_task_keys`).
  [[cite:crates/limedl-rpc/src/interop_tests.rs:L622-L692]]
- A top-level JSON-RPC batch returns one response per element; an
  all-notification batch returns nothing and an empty array is Invalid Request
  (`batch_request_returns_one_response_per_element` and friends in
  `crates/limedl-rpc/src/tests.rs`).
  [[cite:crates/limedl-rpc/src/tests.rs:L872-L906]]
- An abbreviated GID resolves only when its prefix is unique
  (`resolve_gid_accepts_a_unique_prefix_and_refuses_an_ambiguous_one`).
  [[cite:crates/limedl-rpc/src/tests.rs:L960-L975]]

It is pure Rust with no external binary, so it runs inside the normal nextest
gate, which lists `-p limedl-rpc` among the packages. The Tier 2
(real `aria2c` oracle) and Tier 3 (AriaNg smoke test) layers, together with the
list of intentional deviations, live in `docs/aria2-interop-testing.md`.
[[cite:.github/workflows/ci.yml:L246-L248]]
[[cite:docs/aria2-interop-testing.md:L12-L41]]
`interop_get_version_is_truthful` additionally locks `aria2.getVersion` to the
real version and the truthful feature list (no XML-RPC/Firefox3 Cookie/SFTP;
Metalink, GZip, Brotli and Zstd present).
[[cite:crates/limedl-rpc/src/interop_tests.rs:L576-L617]]

### Aria2 oracle (Tier 2, opt-in)

`crates/limedl-rpc/src/oracle_tests.rs` is the layer above the fixtures: it
starts a real `aria2c --enable-rpc` beside limedl's server and reports how the
same requests differ, which is the only way to catch "aria2 itself returns
something else".

The suite is **opt-in** via `ARIA2_ORACLE_BIN`. Unset, every test returns early,
so the normal gate never needs a third-party binary; set but unusable, it
panics, so a job cannot pass by accident. A separate nightly/manual workflow
(`.github/workflows/aria2-oracle.yml`) sets it on Linux.
[[cite:crates/limedl-rpc/src/oracle_tests.rs:L1-L23]]
[[cite:.github/workflows/aria2-oracle.yml:L1-L28]]
[[cite:.github/workflows/aria2-oracle.yml:L35-L59]]

Differences are **allowlisted**: `GapReport` fails the run on an aria2 key
limedl is required to answer (AriaNg's option keys, the always-present
`tellStatus` keys), a `listMethods`/`listNotifications` regression, an error
object that is not code 1, or a batch that is not an array; the remaining
aria2-only differences are printed as allowlisted notes (nextest needs
`--success-output=final` to show captured output from passing tests). The job
also fails when the oracle cannot start or a server stops answering. The
`Aria2Oracle` guard handles the operational contract — free port, `--no-conf`,
`--enable-dht=false`, a `TempDir`, a readiness poll and a `Drop` that kills the
child. The readiness poll tolerates the connection-refused state that is expected
until `aria2c` binds its port: it calls a non-panicking `rpc_try` (returning
`None` on transport or parse errors) in a bounded retry loop, and checks
`child.try_wait()` each round so an early child exit fails with the real status
instead of a readiness timeout.
[[cite:crates/limedl-rpc/src/oracle_tests.rs:L29-L52]]
[[cite:crates/limedl-rpc/src/oracle_tests.rs:L57-L145]]
[[cite:crates/limedl-rpc/src/oracle_tests.rs:L150-L240]]
[[cite:crates/limedl-rpc/src/oracle_tests.rs:L411-L446]]
[[cite:docs/aria2-interop-testing.md:L172-L194]]

### BT backend tests

`crates/limedl-bt/src/tests/` builds the librqbit-backed `RqbitBtBackend` via
`make_backend()` with all network features disabled (DHT, UPnP, IPv6, uTP) and
`listen_port = Some(0)`, so tests bind no fixed port and need no network; tests
that genuinely require DHT/tracker are marked `#[ignore]`. Torrent fixtures are
hand-written bencode in `crates/limedl-bt/src/fixtures.rs`
(`multi_file_torrent_bytes`, `single_file_torrent_bytes` with all-zero piece
hashes, since parsing only needs structure). Any test that goes through
`block_in_place` must use `#[tokio::test(flavor = "multi_thread")]`, because
`block_in_place` panics on a current-thread runtime.
[[cite:crates/limedl-bt/src/tests/mod.rs:L62-L106]]
[[cite:crates/limedl-bt/src/fixtures.rs:L12-L23]]
[[cite:crates/limedl-bt/src/tests/queries.rs:L1-L6]]

## Headless server daemon

The `limedl-server` crate adds two layers:

- **Unit tests** for the parts that need no engine: CLI parsing, the
  `LogLevelArg` → `LogLevel` mapping, config precedence/trimming, absolute-path
  validation for `--download-dir`, the explicit data-dir override, and the
  instance lock's exclusivity (a second lock on the same directory fails, and the
  lock is reusable after release).
  [[cite:crates/limedl-server/src/cli.rs:L92-L143]]
  [[cite:crates/limedl-server/src/config.rs:L126-L192]]
  [[cite:crates/limedl-server/src/lib.rs:L194-L212]]
- **One end-to-end test** (`tests/daemon.rs`) that starts a real daemon against a
  temp data directory on a reserved port and proves the wiring the RPC crate's
  tests cannot: `bootstrap` → force-enabled RPC → token enforcement
  (a request without `token:` is `Unauthorized`) → `aria2.shutdown` →
  `registry.shutdown_all()` → the daemon task exits cleanly within a timeout. The
  shutdown future is injected (`std::future::pending()`), so the only way the
  process may stop is the JSON-RPC call the test sends. Readiness is polled with a
  fallible `rpc_try` that treats a refused connection as "not ready yet", because
  the engine bootstraps and binds its port asynchronously; only the request after
  readiness may panic.
  [[cite:crates/limedl-server/tests/daemon.rs:L1-L126]]
  [[cite:crates/limedl-server/src/lib.rs:L86-L94]]
  [[cite:crates/limedl-server/src/lib.rs:L135-L141]]

It runs in the Linux `check-rust` job only. The Windows/macOS legs compile the
crate (including the `cfg(not(unix))` Ctrl+C path) through the workspace clippy
step but do not execute the port-binding test, because the daemon targets musl
Linux and a bootstrapped engine on those runners would add flake for no signal.
[[cite:.github/workflows/ci.yml:L596-L603]]
[[cite:crates/limedl-server/src/lib.rs:L188-L192]]

## Coverage

`check-rust` runs `cargo llvm-cov nextest` for the engine packages with
`--fail-under-lines 85` (pinned `cargo-llvm-cov@0.9.0`), then a second lcov for
`limedl-native`. cargo-llvm-cov ignores `tests/` directories and
`tests.rs`/`*_tests.rs` files by default, so the metric counts **product code
only**. A `cargo test --doc` step would be needed if a doctest is ever added.
[[cite:.github/workflows/ci.yml:L396-L402]]
[[cite:.github/workflows/ci.yml:L436-L448]]
[[cite:.github/workflows/ci.yml:L475-L477]]
[[cite:.github/workflows/ci.yml:L505-L508]]
`limedl-server` has no lcov report and is listed in Sonar's
`sonar.coverage.exclusions`, so its lines are not counted as 0% — its value is in
the end-to-end test, not per-line coverage.
[[cite:sonar-project.properties:L54-L56]]
[[cite:sonar-project.properties:L83-L84]]

Related pages: testing/slint-ui-testing, integrations/headless-server-daemon,
integrations/aria2-rpc-server, workflows/metalink-and-mirror-selection,
operations/build-release-and-ci, workflows/http-download-lifecycle.
