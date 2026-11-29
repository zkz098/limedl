---
id: desktop/native-ui-architecture
title: Native Desktop UI (Slint)
status: verified
generated_at: 2026-11-29T03:17:06Z
commit: 1ab557e7271398aaa98b95034d7250dfd7b4820a
evidence:
- path: crates/limedl-native/src/ui_boot.rs
  lines:
  - 35
  - 53
  blob: f3cc68945551478ebcfaf96891124ee96123e224
  snippet_sha1: f5469c37d0a55dffa5510c9a45dd5c54ffaefc30
- path: crates/limedl-native/src/main.rs
  lines:
  - 56
  - 65
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 837d3a45c580c9f924647b5445c4c2f416c46247
  note: drift-projected L56-L65@9df6f3ec -> L56-L65 (similarity 1.00)
- path: crates/limedl-native/src/main.rs
  lines:
  - 1
  - 1
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: e12c52c7f6450912b7d8167ca74db4b3ff9963ce
  note: drift-projected L1-L1@9df6f3ec -> L1-L1 (similarity 1.00)
- path: crates/limedl-native/src/main.rs
  lines:
  - 69
  - 167
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 30fa916a4e5edef65669426130eaafef5790c9dc
  note: drift-projected L69-L167@9df6f3ec -> L69-L167 (similarity 1.00)
- path: crates/limedl-native/src/main.rs
  lines:
  - 186
  - 315
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 604fde794b671fe53e72aff0e6b6e0adc8cc464e
  note: drift-projected L186-L303@9df6f3ec -> L186-L315 (similarity 0.99)
- path: crates/limedl-native/src/main.rs
  lines:
  - 106
  - 121
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 6ee0736377f801a501e2c4ab0c9a0e857d5df520
  note: drift-projected L106-L121@9df6f3ec -> L106-L121 (similarity 1.00)
- path: crates/limedl-native/src/ui_boot.rs
  lines:
  - 90
  - 180
  blob: f3cc68945551478ebcfaf96891124ee96123e224
  snippet_sha1: 08132bcc99cd9c83e019aee9b22829f926e2a840
- path: crates/limedl-native/src/ui_boot.rs
  lines:
  - 1
  - 14
  blob: f3cc68945551478ebcfaf96891124ee96123e224
  snippet_sha1: 5b2880af7ec7a6ad17965ac37b1eb03c6eb7abec
- path: crates/limedl-native/src/crash.rs
  lines:
  - 1
  - 11
  blob: 84b3d8ae4f7cc7a065b31816a88657ff3575b4d1
  snippet_sha1: c86be95047f860908cd2861e3c9da6bc1e505710
- path: Cargo.toml
  lines:
  - 120
  - 120
  blob: e2838570f5b364e8448461c429d3c4a547f431ba
  snippet_sha1: 34a3cf0cd3dd73f2eda7df4931859c7fb0cf1c8c
  note: drift-projected L120-L120@fe1e7e89 -> L120-L120 (similarity 1.00)
- path: crates/limedl-native/src/crash.rs
  lines:
  - 25
  - 41
  blob: 84b3d8ae4f7cc7a065b31816a88657ff3575b4d1
  snippet_sha1: ef3ca2739133a853ba65c0982e3a3b9ce6650783
- path: crates/limedl-native/src/crash.rs
  lines:
  - 87
  - 132
  blob: 84b3d8ae4f7cc7a065b31816a88657ff3575b4d1
  snippet_sha1: 4871a524712049817ed17e96c79b38e6b160f032
- path: crates/limedl-native/src/crash.rs
  lines:
  - 43
  - 68
  blob: 84b3d8ae4f7cc7a065b31816a88657ff3575b4d1
  snippet_sha1: b058b734cf700606ce724a2028049ea48bf48203
- path: crates/limedl-native/src/context.rs
  lines:
  - 17
  - 36
  blob: 4c2f8ebac0449def6937d9cdf420684aa3454cef
  snippet_sha1: 9ea3e147899df530994d77ba4aa5e65e9e05fdf9
- path: crates/limedl-native/src/context.rs
  lines:
  - 38
  - 51
  blob: 4c2f8ebac0449def6937d9cdf420684aa3454cef
  snippet_sha1: ed66c8d48c50603662a08f300336586793d22f5e
- path: crates/limedl-native/src/bridge/mod.rs
  lines:
  - 1
  - 17
  blob: 66e6e4b7ece91b0b79d1cb5112cc5780cfa25abd
  snippet_sha1: bc39ad51e0a37300f0b800f0bf7fbe2a5ca2b3c6
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 70
  - 108
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: a1fc52c377758d4c189d27cff73477dc4fca1d70
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 112
  - 121
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: 7525c4a9e7babfc15b3cf3fd4521440430d7b863
- path: crates/limedl-native/src/handlers/settings/disk_overrides.rs
  lines:
  - 83
  - 124
  blob: 04c18d2cd79fe5aec1019bbb684557269083f437
  snippet_sha1: 7041b3e7ef1a65c9e74ac3b10c72638722a5177f
- path: crates/limedl-native/src/bridge/forms/aria2_clients.rs
  lines:
  - 34
  - 51
  blob: 137131196fd368a4b4b68155653fcfa36dab65c9
  snippet_sha1: f87920d3192e1853a7c274ce41fc98fcd9c7768c
- path: crates/limedl-native/src/handlers/mod.rs
  lines:
  - 1
  - 22
  blob: ea3bfc1586ceaf95d74d0c90758df2b75283c4e8
  snippet_sha1: a4bdf7d8682852d684dca9f90ccbf32c8beee05e
- path: crates/limedl-native/src/handlers/common.rs
  lines:
  - 1
  - 232
  blob: bf1352d369a61121311d453d7ee5f70545de7b7d
  snippet_sha1: 50cc892c93e9a6ef73b1c381e357f276a3422308
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 306
  - 346
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: 527cd027fe46e13e9ac0ac5eaf33dfec5abf534d
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 114
  - 141
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: bc30920b6ea8385e5bf3b5fa10b2c2717043f317
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 329
  - 344
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: 816294f3559c971c86b83df027efe187962daeee
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 75
  - 112
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: a10d5c26339a1455b3568070c2d8a34d800ff5d1
- path: crates/limedl-native/src/toast.rs
  lines:
  - 147
  - 177
  blob: de17cdf7c792bb92ebf8a16a7959ff018ee1825a
  snippet_sha1: 8f638f46f14f723544edee010110d324757f58a2
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 159
  - 237
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: fbe095c36e9a97231fe804b930db955cd2b416ac
- path: crates/limedl-native/src/toast.rs
  lines:
  - 12
  - 145
  blob: de17cdf7c792bb92ebf8a16a7959ff018ee1825a
  snippet_sha1: b01084729000bcbb9688fb76143718ce36a4124b
- path: crates/limedl-native/src/toast.rs
  lines:
  - 34
  - 88
  blob: de17cdf7c792bb92ebf8a16a7959ff018ee1825a
  snippet_sha1: 95f363906bb63c0a6f9a78680890989bcfd1b96d
- path: crates/limedl-native/ui/components/toast_stack.slint
  lines:
  - 31
  - 62
  blob: 5a817da95687c0cb0419e8a4de3de58001d8c4ec
  snippet_sha1: b0cce27a44d83a80b6b6f89b577ae567096d329d
- path: crates/limedl-native/src/bridge/models.rs
  lines:
  - 200
  - 207
  blob: 4f40e375bb583fffddade5be98a586a9eadcda79
  snippet_sha1: 9c02e49a13758f3a858488bcd383212764c67372
- path: crates/limedl-native/ui/components/task_card.slint
  lines:
  - 250
  - 279
  blob: 6baf3cd3501e24bed0da4b82675f6ec03717abc9
  snippet_sha1: 4fd648a5723720bfad39caf7c31b45b715d77d1d
- path: crates/limedl-native/ui/components/task_table.slint
  lines:
  - 505
  - 548
  blob: 084099d325b2202bb4c78aef25afd8f82e025f18
  snippet_sha1: fb08a2ce887e0989a7dd360532a47e4a5f7998c0
- path: crates/limedl-native/ui/components/settings/tab_about.slint
  lines:
  - 174
  - 183
  blob: ac3ba3981090282dd89dcfee6b17852a249e0583
  snippet_sha1: 22bec68aa2eb0d5dee2af6e3afa52a75e0cf38ba
- path: crates/limedl-native/ui/components/labs_dialog.slint
  lines:
  - 269
  - 282
  blob: 3aa9b355248ea097c452b3fbab7f02f8b7b21cbe
- path: crates/limedl-native/ui/components/task_card.slint
  lines:
  - 281
  - 298
  blob: 6baf3cd3501e24bed0da4b82675f6ec03717abc9
  snippet_sha1: 8f68bf9ee6414e0ee0f9acd7560622c625aa1c3b
- path: crates/limedl-native/ui/components/task_table.slint
  lines:
  - 550
  - 566
  blob: 084099d325b2202bb4c78aef25afd8f82e025f18
  snippet_sha1: 8c4db87ac9a81fc267266cc30d6139516ba69339
- path: crates/limedl-native/src/settings_sync.rs
  lines:
  - 1
  - 8
  blob: 8ca897db1aea6202ac0108e09bcee9d5f69d17e1
  snippet_sha1: e5c286617f3e631cd8e42b0a5eceed5ae2dbe11b
- path: crates/limedl-native/src/settings_sync.rs
  lines:
  - 82
  - 139
  blob: 8ca897db1aea6202ac0108e09bcee9d5f69d17e1
  snippet_sha1: 26ee6773aeaa45db61429d13cbd923e98dc8b1fc
- path: crates/limedl-native/src/settings_sync.rs
  lines:
  - 141
  - 188
  blob: 8ca897db1aea6202ac0108e09bcee9d5f69d17e1
  snippet_sha1: 21a44e8457b74af0dcc6c213abcb89734e368120
- path: crates/limedl-native/src/settings_sync.rs
  lines:
  - 149
  - 160
  blob: 8ca897db1aea6202ac0108e09bcee9d5f69d17e1
  snippet_sha1: 7720ac84d8c9f47657368cdc3b666cbb62912a63
- path: crates/limedl-native/src/settings_sync.rs
  lines:
  - 177
  - 182
  blob: 8ca897db1aea6202ac0108e09bcee9d5f69d17e1
  snippet_sha1: 588c364ee7d5ba752302a68e4e6e6e6c70e34be2
- path: crates/limedl-native/src/i18n/mod.rs
  lines:
  - 1
  - 12
  blob: 50cedde5a84271c7941640627d90335f86285738
  snippet_sha1: 3e8b201efa7d05d71a667b0a4d811a380a4b9305
- path: warden.toml
  lines:
  - 42
  - 51
  blob: b89c7f891cd80f161c54343b82d4e86e1ab04b15
  snippet_sha1: 8c1b9d28f4609c1f9d091866c89550ceffa005b6
- path: crates/limedl-native/src/i18n/mod.rs
  lines:
  - 21
  - 40
  blob: 50cedde5a84271c7941640627d90335f86285738
  snippet_sha1: 3abc56171c12e15c47ca663df81f98fda5be096f
- path: crates/limedl-native/src/i18n/tests.rs
  lines:
  - 300
  - 324
  blob: 669834595a419524b44426a1ffaf2ee9f96fdba3
  snippet_sha1: 0d5e2fc3e8956511ed86112f6bedde42d6cf89b6
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 56
  - 86
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: ff3ee54cec3c542494b8b93edb80fbbe50666270
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 168
  - 239
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: 6feebe71b445054f84fc996b5edca8fb0e235039
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 257
  - 313
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: 2fd156b9757baf0afdcbb60b210122be7c99673c
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 31
  - 35
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: 6f61b25b0f8c2e66a1975d70cea70660f4df3a10
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 315
  - 328
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: 1c3e612b51b109c6b9d8dc253fd6d91788b58122
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 37
  - 43
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: 1c7d14a7146439a70bc570d32b947d79066cf421
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 350
  - 396
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: baab6c35361903b922322dc6e0b3a6155646f233
- path: crates/limedl-native/src/main.rs
  lines:
  - 88
  - 100
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: c5998152d7fc0f27f71078ef2a9c6aa1708acb57
  note: drift-projected L88-L100@9df6f3ec -> L88-L100 (similarity 1.00)
- path: crates/limedl-native/src/single_instance.rs
  lines:
  - 16
  - 22
  blob: 7006769e492545b0a5bfcfdfc9f90a0543a5cd60
  snippet_sha1: ddd1ca3dd5f32fb0bc4cbabf3571c06be31f1116
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 276
  - 334
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: b8812eff589f272e2ec3f90d2a32044f13c1846b
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 1
  - 12
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: 6cb9bfa510a68c643249cb4939a89054681276ad
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 1
  - 6
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: 137ad5eede4a70290edef389021c6ed16ab5fe66
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 20
  - 33
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: 265ce09eac80d460c061b0e9597fa8160b40be37
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 243
  - 257
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: 694428648dbc48fb0c66eb3e44e5e72a497b0b16
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 35
  - 45
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: 97c81989a9a5c8cc67e210f32943a7b9a9753ff2
- path: crates/limedl-native/src/autostart.rs
  lines:
  - 366
  - 385
  blob: a64213c701767c0bbffa788afc2259ced5035e22
  snippet_sha1: c17aa845d03014b6a343adc50f4799679405cdac
- path: crates/limedl-native/src/tray.rs
  lines:
  - 10
  - 75
  blob: abbdfef575e7a02f2c0d2d646ee3e728877be0e5
  snippet_sha1: d966b5ee88b493d54965aa881e4f92ecb5e24fda
- path: crates/limedl-native/src/main.rs
  lines:
  - 195
  - 224
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 6c68983eed06056d550a946ac77957c4e24b170a
  note: drift-projected L195-L212@9df6f3ec -> L195-L224 (similarity 1.00)
- path: crates/limedl-native/src/tray.rs
  lines:
  - 43
  - 61
  blob: abbdfef575e7a02f2c0d2d646ee3e728877be0e5
  snippet_sha1: 867780502b907d0831747a1df1fd344624602fe9
- path: crates/limedl-native/src/event_stream/tray.rs
  lines:
  - 137
  - 146
  blob: 55b1c60aa00df1a7d735588fd7647d2685732db7
  snippet_sha1: 92080fb6952e31ef7ae0796e6b4e357c7a6fabb3
- path: crates/limedl-native/src/power.rs
  lines:
  - 1
  - 28
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 8eb7aa40c015d29526aeb3ca67a6ceb2a34630fc
- path: crates/limedl-native/src/main.rs
  lines:
  - 34
  - 35
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 883792700d29213411319beee2532b43d2fafccf
  note: drift-projected L34-L35@9df6f3ec -> L34-L35 (similarity 1.00)
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 135
  - 137
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: c27dc40c8c2fd7713d594dbdea62f372e2c50b5f
- path: crates/limedl-native/src/event_stream/bus.rs
  lines:
  - 52
  - 57
  blob: bc92ac69dedf4fc1bb684a580c62b02bf636b48c
  snippet_sha1: fb59084783e1b977da8fd44c90a149fb2a9de6ce
- path: crates/limedl-native/src/power.rs
  lines:
  - 99
  - 133
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: cd3f08841d1b82c5a17c2ae65b485a8005247a32
- path: crates/limedl-native/src/power.rs
  lines:
  - 36
  - 58
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 7f9e36fb4044e85e3cbbd7aff57251dd68afeac1
- path: crates/limedl-native/src/power.rs
  lines:
  - 135
  - 158
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 21f58efee46e8d8bce45d825ac7f23b47c20a4a3
- path: crates/limedl-native/src/power.rs
  lines:
  - 184
  - 233
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: d7a06cd967293d4c53c6f1648ce29a65fd4f311a
- path: crates/limedl-native/src/power.rs
  lines:
  - 243
  - 302
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 0a20449a225737356627e4a663bae1314f6f4c06
- path: crates/limedl-native/src/power.rs
  lines:
  - 304
  - 361
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: b5d5813e1f63984c4d7b449f47c763de21b25d82
- path: docs/desktop-build-and-packaging.md
  lines:
  - 95
  - 101
  blob: 0b6dc79c1105fec265f728a543882c645f0f4b6b
  snippet_sha1: cd3dbdb4c310c4bb3e23383b1e77c3425e3ed4b3
- path: crates/limedl-native/src/power.rs
  lines:
  - 374
  - 393
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 79aadcf92e8b84b798ff546b567560f562243d44
- path: crates/limedl-native/src/ui_boot.rs
  lines:
  - 145
  - 147
  blob: f3cc68945551478ebcfaf96891124ee96123e224
  snippet_sha1: 56aa0696f4e4e47f3a9574641ae9b709c45935c2
- path: crates/limedl-native/src/power.rs
  lines:
  - 44
  - 47
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: 9495ba7208bd587adec49875a6cf8792c2b06b16
- path: crates/limedl-native/ui/components/settings/tab_appearance.slint
  lines:
  - 170
  - 183
  blob: ae41e6fade55df9908351ec4e272afd93160814f
  snippet_sha1: 8e8e11819572b0277ad8ccfe2c69de49250024ab
- path: crates/limedl-native/src/power.rs
  lines:
  - 21
  - 23
  blob: de1e2b2aabc5f2ea67444ecf05c04aaca5331b0c
  snippet_sha1: efddefb350c43e9187a3a820dee05837aa01bc02
- path: docs/desktop-build-and-packaging.md
  lines:
  - 91
  - 94
  blob: 0b6dc79c1105fec265f728a543882c645f0f4b6b
  snippet_sha1: 2f2b475a80953665ad5cdffbacb3288b8499edcf
- path: crates/limedl-native/src/platform_win/mod.rs
  lines:
  - 268
  - 288
  blob: b4ca19c260e3ef8b895989ecdeb980c16dd48de2
  snippet_sha1: d82229b1c831d444a85f9ab63c15aa1b02fd07a5
- path: crates/limedl-native/src/main.rs
  lines:
  - 317
  - 318
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: 7db1c04f34a2b27437c234f3cce0b6d0c20a1be4
  note: drift-projected L305-L306@9df6f3ec -> L317-L318 (similarity 1.00)
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 97
  - 141
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: 3253a72561f394c7e0065b434213e176f3b34922
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 254
  - 366
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: c9d2c838101bd1bcb0dad56566e5f9fc2384a737
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 143
  - 183
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: f963730e1f9151837d3172b38e861727abcb8ce1
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 30
  - 41
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: a408dec3f2e20978a86df48af181d8812ce43a9b
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 185
  - 207
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: cef14732831df801c166e29093de4cd1d38455a7
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 211
  - 235
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: acb7474492bd85a964a6b9161e03750ff0a3e4db
- path: crates/limedl-native/src/platform_win/geometry.rs
  lines:
  - 375
  - 392
  blob: c88474f20ce013bb86e4b58974198021a845d358
  snippet_sha1: db324169253fa4d4b62fe0c7a16a6a752cc456f6
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 420
  - 445
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: 0d7aeb68b993306b4d8ceec1507b690c70fb7eae
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 360
  - 390
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: bf9fbb1d37d7f4923c6f2d5409f3e76efac1718d
- path: crates/limedl-native/src/main.rs
  lines:
  - 310
  - 313
  blob: 7d71ecd5bac87170cf5dff7ce7d02aa3b5042f5f
  snippet_sha1: acdc0ad6724ae761f2ac18384fcecb340327bc2e
  note: drift-projected L298-L301@9df6f3ec -> L310-L313 (similarity 1.00)
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 338
  - 358
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: 80b0a9bd3b3bbb45878d794386af45a8702aaf26
- path: crates/limedl-native/ui/theme.slint
  lines:
  - 1
  - 31
  blob: 27f119026317f3f00772b8ba521ebef79232fdd5
  snippet_sha1: 23c9177a62b908c137db8b16c02e24956199570b
- path: crates/limedl-native/ui/theme.slint
  lines:
  - 9
  - 13
  blob: 27f119026317f3f00772b8ba521ebef79232fdd5
  snippet_sha1: e05732c562c63d6b12fb68bc05923f6ecb33f5cc
- path: crates/limedl-native/ui/theme.slint
  lines:
  - 245
  - 247
  blob: 27f119026317f3f00772b8ba521ebef79232fdd5
  snippet_sha1: 0f92cce024b70484fd689855cda1d0cb2a6dd608
- path: warden.toml
  lines:
  - 15
  - 40
  blob: b89c7f891cd80f161c54343b82d4e86e1ab04b15
  snippet_sha1: 92d7dd1a5ff5f0c3d01dbee1a8dd2902cb9f8f0b
- path: crates/limedl-native/src/ui_sync.rs
  lines:
  - 392
  - 409
  blob: bfb9cc92943f1c2b96eb0f9c1a6cb234fbfd0ffd
  snippet_sha1: 49e740ad9127ee14d97a644293e8dfaad8ae645f
- path: xtask/src/theme.rs
  lines:
  - 218
  - 307
  blob: bfafeaa6d9c4d8c0b1eb76bc84000779e69354b7
  snippet_sha1: f70d2891771e552412db7b6ee943d2a7c4445d91
type: desktop
---
# Native Desktop UI (Slint)

`crates/limedl-native` is the only shipped desktop client and the only UI over
`limedl-core`. It is a single Slint process: `build_ui` receives the engine's
`Dispatcher` and `EventBus` as plain `Arc` handles, so there is no IPC, webview
or serialization boundary between UI and engine.
[[cite:crates/limedl-native/src/ui_boot.rs:L35-L53]]

## The main / ui_boot split

`main()` is a thin wrapper: it awaits `run()` and, on error, hands the error to
`crash::report_startup_failure` (message box + crash log) before exiting
non-zero. [[cite:crates/limedl-native/src/main.rs:L56-L65]]
Without that, a failure during startup made the window never appear with nothing
written anywhere — the process has no console
(`windows_subsystem = "windows"`). [[cite:crates/limedl-native/src/main.rs:L1-L1]]

`run()` owns everything that touches the operating system, and
`ui_boot::build_ui` owns the pure UI assembly:

- `run()` parses the CLI contract `limedl-native [--hidden] [<url|magnet|path|limedl://…>]`,
  resolves the data directory, claims the single-instance slot, installs the
  panic hook, initializes logging with the **defaults**, calls `bootstrap()`,
  then re-applies logging with the **configured** settings, syncs autostart,
  optionally starts the Aria2 RPC server, decides the language and resolves the
  default download directory, then calls `build_ui`.
  [[cite:crates/limedl-native/src/main.rs:L69-L167]]
  After the window exists it installs the tray, restores window geometry,
  registers platform hooks, starts the background listeners, watches
  SIGTERM/SIGINT and finally runs the event loop.
  [[cite:crates/limedl-native/src/main.rs:L186-L315]]
- Logging comes up before the engine on purpose: a bootstrap, settings or
  migration failure is exactly the class of failure that most needs a log, and
  the second `init_logging` call only re-applies level/enabled/path.
  [[cite:crates/limedl-native/src/main.rs:L106-L121]]
- `build_ui(UiBootInputs)` receives everything that needs the OS or an async
  lookup as **already-resolved inputs** (settings, language, default directory,
  base directory, RPC shutdown handle, install kind). It is deliberately **not
  async and free of timers**: it builds the real `MainWindow`, applies
  translation and appearance, arms sleep inhibition from the loaded settings
  (`POWER_GUARD.set_enabled(settings.power.prevent_sleep)`), constructs
  `AppContext` and calls `handlers::register_all`.
  [[cite:crates/limedl-native/src/ui_boot.rs:L90-L180]]
  That is exactly the seam that lets the in-process UI tests drive the same
  window and callbacks headlessly. [[cite:crates/limedl-native/src/ui_boot.rs:L1-L14]]

## Crash reporting

`crash.rs` is the only place that can leave evidence of a panic, because the
release profile builds with `panic = "abort"` (the hook still runs on the way to
`abort()`): [[cite:crates/limedl-native/src/crash.rs:L1-L11]] [[cite:Cargo.toml:L120-L120]]

- `install_panic_hook(state_dir)` registers a hook that appends timestamp,
  thread, `file:line`, payload and `Backtrace::force_capture()` to
  `<state_dir>/logs/crash.log`, and echoes the same text to stderr.
  [[cite:crates/limedl-native/src/crash.rs:L25-L41]]
- The log rotates to `crash.log.1` past `CRASH_LOG_MAX_BYTES` (1 MiB), and the
  hook is deliberately allocation-light: a panic hook that itself panics would
  abort without a report. [[cite:crates/limedl-native/src/crash.rs:L87-L132]]
- `report_startup_failure` writes the same kind of report and then shows a
  localized `rfd` message box (the language comes from the OS locale via
  `Language::detect_system()`, since settings may not have loaded).
  [[cite:crates/limedl-native/src/crash.rs:L43-L68]]

## AppContext

`AppContext` is the shared handle bag passed to every handler. It holds the
`MainWindow` and its weak handle, the `Dispatcher`, the `EventBus`, the
`Arc<Mutex<TaskStore>>`, the toast queue, the RPC shutdown sender, scratch state
for the new-task torrent file list, the active inspector id, Labs expansion and
candidates, rewrite rules, sandbox test URL, game/overclock flags, the tray
speed limit flag and the base directory. [[cite:crates/limedl-native/src/context.rs:L17-L36]]

`AppContext::settings()` is explicitly a *read convenience*, not a cache: it
reads through the dispatcher's `get_settings_blocking()`, and writers must use
`Dispatcher::save_settings_with` so a concurrent update is not clobbered.
[[cite:crates/limedl-native/src/context.rs:L38-L51]]

## The bridge layer is pure mapping

`src/bridge/` converts between engine types and Slint models without side
effects, which is why it can be unit-tested without a window. It re-exports
domain-focused modules: `models`, `forms` (`combo`, `enums`, `to_form`,
`from_form`, `speed_limit`, `disk_override`, `aria2_clients`, `fields`),
`task_store`, `format`, `clipboard`, `labs`, `piece_map` and `setup_wizard`.
[[cite:crates/limedl-native/src/bridge/mod.rs:L1-L17]]

List-style editors follow one contract: their **editing state lives in the UI
model** and Rust parses it only at Save (`read_schedule_rows`,
`read_disk_override_rows`, `read_aria2_client_rows`).
[[cite:crates/limedl-native/src/ui_sync.rs:L70-L108]]
[[cite:crates/limedl-native/src/ui_sync.rs:L112-L121]]
Inline edits go through `set_row_data` so the in-progress input does not lose
its cursor; adding or removing rows rebuilds the model.
[[cite:crates/limedl-native/src/handlers/settings/disk_overrides.rs:L83-L124]]
The Aria2 client editor additionally generates and hashes tokens on
Add/Regenerate and only ever persists `token_hash` (an Argon2 PHC string) —
Save never re-hashes. [[cite:crates/limedl-native/src/bridge/forms/aria2_clients.rs:L34-L51]]

## Handler registration and shared plumbing

`handlers::register_all` calls one `register(ctx)` per subsystem: `task`,
`new_task`, `inspector`, `settings`, `setup_wizard`, `labs`, `updater`,
`window`. [[cite:crates/limedl-native/src/handlers/mod.rs:L1-L22]]
Each module's `register` only wires callbacks; flows shared across callbacks
live in named functions in `handlers/common.rs`, whose doc comment states the
purpose: keep the `as_weak()`/`upgrade()` boilerplate out of the subsystem
modules. `common.rs` owns `with_ui` (upgrade a weak window), `read_ui` (read a
value before spawning), `mutate_store` (mutate + refresh under the store lock),
`refresh_from_anywhere`, `reload_tasks` (re-read from the dispatcher),
`take_selection`, `refresh_after_removal`, `drop_locally`, the `TaskAction`
enum and the `spawn_action`/`spawn_batch_action`/`spawn_for_state` helpers.
[[cite:crates/limedl-native/src/handlers/common.rs:L1-L232]]

## The DownloadEvent subscriber

`event_stream::start_event_bus_listener` spawns one task that matches every
`DownloadEvent` variant explicitly (no catch-all): `Updated`, `Progress`,
`CdnProgress`, `CdnComplete`, `Warning` and `Aria2Notification`. The Aria2
variant is intentionally ignored by the desktop, because the RPC server pushes
those straight to its own clients. [[cite:crates/limedl-native/src/event_stream/bus.rs:L306-L346]]

Behavior worth knowing:

- **Removal detection**: `Updated` means "the row changed", including removal.
  `on_updated` asks `dispatcher.status(task_id)`; if the backend no longer
  knows the task, the row is dropped and the inspector closes.
  [[cite:crates/limedl-native/src/event_stream/bus.rs:L114-L141]]
- **Lagged recovery**: on `RecvError::Lagged`, the task calls `Dispatcher::list()`
  and replaces the whole store. Partial replay is impossible, so a snapshot is
  the only correct recovery. `Closed` ends the loop.
  [[cite:crates/limedl-native/src/event_stream/bus.rs:L329-L344]]
- **Notifications**: terminal `Completed`/`Failed` states produce an OS
  notification (when `notifications.enabled`) plus a toast.
  [[cite:crates/limedl-native/src/event_stream/bus.rs:L75-L112]]
- **Warning dedup**: core emits one warning per peer/mirror/disk check, so
  `WarningDedup` collapses the *same* `id:message` within a 5 s window.
  [[cite:crates/limedl-native/src/toast.rs:L147-L177]]
- **In-place model reconcile**: `refresh_ui` filters the store and hands the
  result to `apply_tasks`, which mutates the existing `VecModel<TaskItem>`
  instead of replacing it: a fast path `set_row_data`s changed rows when the
  ids are identical and in the same order, and a general path removes vanished
  rows then aligns the rest. Replacing the model would make Slint destroy and
  recreate every row, resetting hover state and losing the `TouchArea`
  double-click timestamps and an active pointer grab (which would abruptly
  dismiss an open context menu when a progress event arrives).
  [[cite:crates/limedl-native/src/ui_sync.rs:L159-L237]]

Toasts themselves are a shared `Vec<ToastEntry>` behind a mutex. `push_toast`
appends an entry with `leaving: false`, syncs the Slint model and spawns an
auto-dismiss task for the given duration; both that task and the close-button
`dismiss_toast` route through `retire_toast`, which sets `leaving` and syncs
again, then drops the entry only after `TOAST_EXIT_MS` (240 ms). The extra
state is what lets the card play its exit animation: the row stays in the model
—and in the stack layout — until the animation has had time to run, so retiring
one toast does not reflow the others mid-slide. [[cite:crates/limedl-native/src/toast.rs:L12-L145]]

`sync_toasts` reconciles the live model in place (`apply_toasts`) instead of
replacing it: a fresh `VecModel` would make the repeater destroy and recreate
every row, replaying the enter animation of untouched toasts whenever a sibling
was dismissed. Rows whose id survives are updated via `set_row_data`; only new
ids are inserted. [[cite:crates/limedl-native/src/toast.rs:L34-L88]]
The Slint card (`toast_stack.slint`) starts off-screen and flips an `entered`
flag from a one-shot `Timer`, so the property animation has an initial value to
animate from, then slides back out when `toast.leaving` flips. Rust's
`TOAST_EXIT_MS` is deliberately a little longer than the `.slint` 200 ms
animation so a slow first frame is not cut off.
[[cite:crates/limedl-native/ui/components/toast_stack.slint:L31-L62]]

## Download progress rendering

`summary_to_task_item` derives `TaskItem::is_indeterminate`: a `Queued` task
with zero downloaded bytes, or a `Downloading` task with zero downloaded bytes
and an unknown or zero total, is indeterminate; every other state — including a
`Downloading` task whose total is known — is determinate.
[[cite:crates/limedl-native/src/bridge/models.rs:L200-L207]]

The two row components render the flag differently:

- **Determinate** bars (`task_card.slint`, `task_table.slint`) animate their
  width over 250 ms, and both add a soft white highlight at the leading edge
  while the task is actively downloading between 2% and 99%.
  [[cite:crates/limedl-native/ui/components/task_card.slint:L250-L279]]
  [[cite:crates/limedl-native/ui/components/task_table.slint:L505-L548]]
  The update-download bar in `tab_about.slint` and the CDN-speedtest bar in
  `labs_dialog.slint` reuse the same width animation.
  [[cite:crates/limedl-native/ui/components/settings/tab_about.slint:L174-L183]]
  [[cite:crates/limedl-native/ui/components/labs_dialog.slint:L269-L282]]
- **Indeterminate** bars replace the fill with a highlight beam (35% of the
  track, floored at 60 px in the card and 40 px in the table) that sweeps on a
  1500 ms cycle (`mod(animation-tick(), 1500ms) / 1500ms`) and paints it with a
  `@linear-gradient` between the accent and white, so a task that has not
  reported any bytes still shows that it is alive.
  [[cite:crates/limedl-native/ui/components/task_card.slint:L281-L298]]
  [[cite:crates/limedl-native/ui/components/task_table.slint:L550-L566]]

## Settings save side effects live in one module

`settings_sync::SettingsSync` is shared by the settings dialog and the setup
wizard — the module exists because both had already grown three separate copies
of the Aria2 hot-reload block. It provides `commit` (tray limit flag),
`sync_autostart` (only when the flag changed), `sync_aria2_rpc` (stop the old
server, restart when enabled) and `push_ui`. [[cite:crates/limedl-native/src/settings_sync.rs:L1-L8]]
[[cite:crates/limedl-native/src/settings_sync.rs:L82-L139]]

`push_ui` marshals to the UI thread and applies language, tray menu,
appearance, default directory, task list, optional inspector refresh and dialog
closing. [[cite:crates/limedl-native/src/settings_sync.rs:L141-L188]]
`push_ui` also re-applies `power.prevent_sleep` to `POWER_GUARD` — deliberately
inside the `invoke_from_event_loop` closure rather than on the calling thread,
because the Windows keep-awake flag is thread-local and must be held by the same
thread that reports the download count. [[cite:crates/limedl-native/src/settings_sync.rs:L149-L160]]
It then resets `reset_confirm` on close — the About tab's two-stage
factory-reset gate is disarmed on every close path so Escape or Cancel cannot
leave the app one click from wiping the data directory.
[[cite:crates/limedl-native/src/settings_sync.rs:L177-L182]]

## Internationalization

Two tracks, and both must be kept in sync:

- `.slint` user-visible strings use `@tr(...)`; the gettext catalogs live in
  `lang/{en,zh_CN,zh_TW}/LC_MESSAGES/limedl-native.po`, and the Rust side reads
  the same catalogs (`catalog.rs` is generated by `cargo warden i18n generate`
  and verified by `cargo warden i18n check` via `warden.toml`).
  [[cite:crates/limedl-native/src/i18n/mod.rs:L1-L12]]
  [[cite:warden.toml:L42-L51]]
- Rust-side dynamic text must go through `format_*` helpers (never hardcoded
  CJK, or English builds leak Chinese), split by domain: `cdn`, `dialogs`,
  `disk`, `language`, `rewrite`, `schedule`, `task`, `toast`, `tray`,
  `validation`. [[cite:crates/limedl-native/src/i18n/mod.rs:L21-L40]]

A test (`test_all_slint_tr_strings_in_po_catalogs`) fails when a new `@tr`
string is missing from any of the three catalogs.
[[cite:crates/limedl-native/src/i18n/tests.rs:L300-L324]]

## Platform integration

### Single instance

`InstanceClaim::claim(base_dir)` resolves to one of two strategies, and the
primary handle must stay alive for the whole process — dropping it releases the
claim. The handle is held, not read: `ClaimState::Primary` carries a
`PrimaryHandle` that on Windows wraps a raw mutex `HANDLE`, and the field is
deliberately exempted from `dead_code` because keeping the value alive (never
calling `CloseHandle`) is the entire point. [[cite:crates/limedl-native/src/single_instance.rs:L56-L86]]

- **Windows**: a session-local named mutex (`Local\limedl-native-single-instance`).
  Ownership is read from `GetLastError() == ERROR_ALREADY_EXISTS` after
  `CreateMutexW`; secondary launches focus the existing window with
  `FindWindowW` + `ShowWindow(SW_RESTORE)` and forward the payload via
  `WM_COPYDATA`. [[cite:crates/limedl-native/src/single_instance.rs:L168-L239]]
- **macOS / Linux**: an exclusive advisory lock on `<data-dir>/instance.lock`
  (`File::try_lock`, released by the kernel on process death, so a crash cannot
  leave a stale owner) plus a Unix domain socket that the primary publishes and
  secondary launches connect to.
  [[cite:crates/limedl-native/src/single_instance.rs:L257-L313]]
  The socket path falls back to a short hashed name under the temp directory
  when the data directory is deeper than the `sun_path` budget (100 bytes).
  [[cite:crates/limedl-native/src/single_instance.rs:L31-L35]]
  [[cite:crates/limedl-native/src/single_instance.rs:L315-L328]]

`notify_primary` **returns whether the request reached a primary**, and on Unix
a short retry window (2 s, 50 ms interval) absorbs the "double-clicked while the
first launch is still starting" race. [[cite:crates/limedl-native/src/single_instance.rs:L37-L43]]
[[cite:crates/limedl-native/src/single_instance.rs:L350-L396]]
A `false` return makes `run()` report the failure through the startup-error path
instead of exiting quietly. [[cite:crates/limedl-native/src/main.rs:L88-L100]]
This replaced a fixed loopback TCP port: any unrelated program that happened to
own that port looked like a running limedl, the launch was classified
secondary, the notification connect failed silently, and the user got neither a
window nor an error. [[cite:crates/limedl-native/src/single_instance.rs:L16-L22]]

### Autostart

`autostart.rs` is a thin dispatcher over per-OS modules: only the `#[cfg]`
selected backend (`windows_impl`, `linux_impl`, `macos_impl`, or a no-op
fallback that reports "already registered") is compiled, and the shared helpers
(`current_exe_string`, `registration_is_current`) are used by all of them.
[[cite:crates/limedl-native/src/autostart.rs:L276-L334]]
Every OS registration appends `--hidden`, so login starts go to the tray.
[[cite:crates/limedl-native/src/autostart.rs:L1-L12]]
Windows portable/NSIS uses the HKCU `Run` key; MSIX uses the
`windows.startupTask` manifest extension because registry `Run` is virtualized
in MSIX; Linux writes an XDG `.desktop`; macOS writes a LaunchAgent.
[[cite:crates/limedl-native/src/autostart.rs:L1-L6]]
The `expected_command` helper — which quotes a spaced executable path and
appends `--hidden` — is shared by Windows and Linux only
(`#[cfg(any(windows, target_os = "linux"))]`); macOS builds its plist
`ProgramArguments` array from `current_exe_string` directly.
[[cite:crates/limedl-native/src/autostart.rs:L20-L33]] [[cite:crates/limedl-native/src/autostart.rs:L243-L257]]
On Unix, `registered_for_current_exe` and `sync_from_settings` re-register when
the executable moved (portable extraction to a new folder, debug vs release) or
lost the hidden flag. [[cite:crates/limedl-native/src/autostart.rs:L35-L45]]
[[cite:crates/limedl-native/src/autostart.rs:L366-L385]]

### Tray

The tray menu (show, pause all, resume all, speed-limit check, game mode, open
download dir, quit) is built with `muda`, and
`update_tray_menu_and_tooltip` rebuilds it on the UI thread.
[[cite:crates/limedl-native/src/tray.rs:L10-L75]]
On Linux the tray is a StatusNotifierItem served over the session D-Bus.
**Building the icon is best-effort**: a missing StatusNotifier host (GNOME
without the AppIndicator extension, a bare window manager) makes `build()`
fail, and `run()` logs `tray_init_failure_message` and keeps going instead of
aborting the launch before the window is shown — the window is the primary UI,
the tray is an extra. [[cite:crates/limedl-native/src/main.rs:L195-L224]]
[[cite:crates/limedl-native/src/tray.rs:L43-L61]]
The quit item releases the power lock before asking the event loop to stop.
[[cite:crates/limedl-native/src/event_stream/tray.rs:L137-L146]]

### Sleep inhibition

`power.rs` owns the one process-wide `PowerGuard` (`POWER_GUARD`, a `LazyLock`
in `main.rs`), and it is a two-input state machine rather than a boolean: the
desired state is `enabled && running downloads > 0`, where `enabled` is
`AppSettings::power.prevent_sleep` and the count is the same number the UI
counters show. [[cite:crates/limedl-native/src/power.rs:L1-L28]]
[[cite:crates/limedl-native/src/main.rs:L34-L35]]

- `update(active_downloads)` is called from `refresh_ui` and from the store
  mutation path in `event_stream/bus.rs`, so the lock follows the visible task
  state. [[cite:crates/limedl-native/src/ui_sync.rs:L135-L137]]
  [[cite:crates/limedl-native/src/event_stream/bus.rs:L52-L57]]
- `set_enabled(bool)` applies the setting; `release()` drops the lock
  unconditionally (quit, factory reset) and may be followed by a re-acquire if
  downloads are still running. [[cite:crates/limedl-native/src/power.rs:L99-L133]]
- `GuardState::desired` is what keeps this cheap: only a *change* of desire
  touches the OS API. Recomputing per UI refresh would re-issue the platform
  call several times a second, and a rejected logind call would retry — and log
  a warning — on every frame. A failed acquire therefore stays latched off
  until the next rising edge, and the lock liveness is decided under one mutex,
  so racing callers cannot take two locks or release one another's.
  [[cite:crates/limedl-native/src/power.rs:L36-L58]] [[cite:crates/limedl-native/src/power.rs:L135-L158]]

The held lock is one RAII guard per platform, acquired on construction and
released on `Drop`. Every path is best effort — a failure is logged once and the
download continues:

- **Windows**: `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED |
  ES_AWAYMODE_REQUIRED)`, which keeps the system (and so the network stack)
  running while the display may go dark. The flag is per **thread**, so the
  guard records the thread that took it and logs an error if it is ever dropped
  by another; the toggle is applied on the UI thread for that reason.
  [[cite:crates/limedl-native/src/power.rs:L184-L233]]
- **macOS**: an IOKit `PreventUserIdleSystemSleep` assertion
  (`IOPMAssertionCreateWithName`/`IOPMAssertionRelease`), named
  `limedl: active downloads` so `pmset -g assertions` shows the holder. The
  idle-*system* assertion rather than `PreventUserIdleDisplaySleep` is what
  keeps the transfer alive without pinning the screen.
  [[cite:crates/limedl-native/src/power.rs:L243-L302]]
- **Linux**: `org.freedesktop.login1.Manager.Inhibit("idle:sleep", "limedl",
  "Downloading", "block")` on the system bus. logind releases the inhibit when
  the returned pipe fd is closed, so the fd *is* the lock and the guard only has
  to hold it; the D-Bus connection that created it is dropped immediately. No
  systemd-logind, or a polkit denial because the session is not active (WSL, a
  headless SSH login), makes the call fail — logged once per download session,
  and the download proceeds. [[cite:crates/limedl-native/src/power.rs:L304-L361]]
  [[cite:docs/desktop-build-and-packaging.md:L95-L101]]
- **Other targets** keep the no-op guard, so the setting and the state machine
  behave identically while the machine's own power policy is left alone.
  [[cite:crates/limedl-native/src/power.rs:L374-L393]]

The setting itself (`power.preventSleep`, default on) is armed at boot by
`build_ui` and re-applied by `SettingsSync::push_ui` after a save; the switch is
`prevent_sleep_toggle` in `tab_appearance.slint`, in the row block right below
autostart. [[cite:crates/limedl-native/src/ui_boot.rs:L145-L147]]
[[cite:crates/limedl-native/src/power.rs:L44-L47]]
[[cite:crates/limedl-native/ui/components/settings/tab_appearance.slint:L170-L183]]
What none of this does: override the lid, `shutdown -h`, or a privileged
suspend request — and none of it keeps the display on.
[[cite:crates/limedl-native/src/power.rs:L21-L23]] [[cite:docs/desktop-build-and-packaging.md:L91-L94]]

### Window geometry

Geometry is saved on exit (Windows additionally on `WM_EXITSIZEMOVE`/`WM_SIZE`
via the window subclass).
[[cite:crates/limedl-native/src/platform_win/mod.rs:L268-L288]] [[cite:crates/limedl-native/src/main.rs:L317-L318]]
Restoration differs by platform:

- **Windows** reads `GetWindowPlacement` so a maximized window still saves its
  restorable size, and uses `MonitorFromRect` to reject rectangles that are no
  longer on any monitor (centering instead). A maximized show command is never
  issued on a hidden window. [[cite:crates/limedl-native/src/platform_win/geometry.rs:L97-L141]]
  [[cite:crates/limedl-native/src/platform_win/geometry.rs:L254-L366]] [[cite:crates/limedl-native/src/platform_win/geometry.rs:L143-L183]]
- **macOS/Linux** use Slint's `Window::position/size/is_maximized` and a
  `MAX_PLAUSIBLE_COORD` (±20000 px) heuristic instead of real monitor geometry.
  [[cite:crates/limedl-native/src/platform_win/geometry.rs:L30-L41]]
  [[cite:crates/limedl-native/src/platform_win/geometry.rs:L185-L207]]
  [[cite:crates/limedl-native/src/platform_win/geometry.rs:L211-L235]]

Because the OS window only exists after the event loop starts,
`ensure_restored_window_placement` reports whether placement was applied, and
`schedule_window_placement_restore` retries every 250 ms until it does.
[[cite:crates/limedl-native/src/platform_win/geometry.rs:L375-L392]]
[[cite:crates/limedl-native/src/ui_sync.rs:L420-L445]]
[[cite:crates/limedl-native/src/ui_sync.rs:L360-L390]]
On a `--hidden` tray start the restore is not scheduled at boot; placement is
applied by `restore_and_show_window` the first time the window is shown.
[[cite:crates/limedl-native/src/main.rs:L310-L313]]
[[cite:crates/limedl-native/src/ui_sync.rs:L338-L358]]

## Theming

`ui/theme.slint` is generated by `cargo xtask theme generate` from the mapping
tables in `xtask/src/theme.rs` (see [[wiki:operations/build-release-and-ci]])
and exposes a `Theme` global plus two enums: `ColorModePref { System, Light,
Dark }` and `ThemeAccent { Lime, Amber, Sky, Violet, Monochrome }`. `mode` comes
from `appearance.color_mode`, `accent` from `appearance.theme_color`, and the
`dark` flag resolves the explicit choice or the OS scheme
(`Palette.color-scheme`) in system mode.
[[cite:crates/limedl-native/ui/theme.slint:L1-L31]]
Components must use `Theme.c<hex>` tokens instead of hardcoded hex (checked by
`cargo warden slint-theme` against the allowlist in `warden.toml`); the
brand-accent tokens (`c84cc16`, `ca3e635`, …) select their value from `accent`,
while status colors (success/warning/danger/info) stay fixed.
[[cite:crates/limedl-native/ui/theme.slint:L9-L13]]
[[cite:crates/limedl-native/ui/theme.slint:L245-L247]]
[[cite:warden.toml:L15-L40]]
`apply_appearance` maps the `ColorMode`/`ThemeColor` settings onto the two enum
properties, then syncs the OS window theme from the resulting `dark` flag.
[[cite:crates/limedl-native/src/ui_sync.rs:L392-L409]]
[[cite:xtask/src/theme.rs:L218-L307]]

Related pages: [[wiki:architecture/overview]],
[[wiki:desktop/task-input-and-aria2c-parsing]],
[[wiki:systems/settings-and-configuration]],
[[wiki:desktop/self-update-and-distribution]],
[[wiki:testing/slint-ui-testing]].
