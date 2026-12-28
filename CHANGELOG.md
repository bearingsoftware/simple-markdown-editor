# Changelog

## [0.6.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.5.4...v0.6.0) (2026-12-28)


### Features

* **MDEDIT-229:** give the file pane a header, a divider, hover and an accent ([beed075](https://github.com/bearingsoftware/simple-markdown-editor/commit/beed0750454c38d651086c5ee0f8bc11b7b85377))
* **MDEDIT-230:** name each file-pane row's folder after the file ([c5c37ae](https://github.com/bearingsoftware/simple-markdown-editor/commit/c5c37ae37ec3d90bf4d8d76f4f51a01c9919f927))
* **MDEDIT-231:** round the file pane's active and hovered rows ([a6363f5](https://github.com/bearingsoftware/simple-markdown-editor/commit/a6363f5500835c83be04443431b20b11a0db06ab))
* **MDEDIT-232:** drag the file pane's edge to resize it ([4d8dd68](https://github.com/bearingsoftware/simple-markdown-editor/commit/4d8dd680f04248ad6ef9a2e8e7acbe377384c002))
* **MDEDIT-238:** end a file pane name or folder that does not fit with an ellipsis ([8809f8e](https://github.com/bearingsoftware/simple-markdown-editor/commit/8809f8e5b2766e9b816ac10fb0dc245ccf9010ed))


### Bug Fixes

* **deps:** update rust crate wasm-bindgen to v0.2.131 ([124e960](https://github.com/bearingsoftware/simple-markdown-editor/commit/124e96049e6eabe4db05840a54e55075483664aa))
* **deps:** update rust crate wasm-bindgen to v0.2.131 ([315dc70](https://github.com/bearingsoftware/simple-markdown-editor/commit/315dc70fb3ae4a78affa9ea7014269ad1bbdcaaa))
* **deps:** update rust crate wgpu to v31 ([f59a706](https://github.com/bearingsoftware/simple-markdown-editor/commit/f59a7069ca61e53723ca1bbb11d33573c2b4742c))
* **MDEDIT-228:** arm the idle beat when a setting changes, not only on a keystroke ([b561b69](https://github.com/bearingsoftware/simple-markdown-editor/commit/b561b6927ca92e4b2ac69e90848f38e4d4969c63))
* **MDEDIT-228:** reschedule the loop after a menu command, so an armed idle beat always wakes ([f260f35](https://github.com/bearingsoftware/simple-markdown-editor/commit/f260f352b6e4e81719c16f8a6a0f5838591ecf5e))
* **MDEDIT-229:** wheel over the header scrolls the list; clear stale hover ([2df7b3b](https://github.com/bearingsoftware/simple-markdown-editor/commit/2df7b3b17002bf42867eb1c4532fa0ccbc865fa0))
* **MDEDIT-230:** keep the pane row drawing in draw_pane ([4482a29](https://github.com/bearingsoftware/simple-markdown-editor/commit/4482a29b8ecdb43ce09ead52be6ace7efd96f1cb))
* **MDEDIT-230:** use a fixed gap between a pane row's name and folder ([5de0667](https://github.com/bearingsoftware/simple-markdown-editor/commit/5de0667a6a318c94232e3164cc830e98a537b14c))
* **MDEDIT-232:** keep a resize to what was drawn and let go of the edge cleanly ([4737e4b](https://github.com/bearingsoftware/simple-markdown-editor/commit/4737e4b5d48eb6a503f36968c3b9d150bf213b12))
* **MDEDIT-238:** allow the argument count on the two pane draw helpers, as their neighbours do ([3b59228](https://github.com/bearingsoftware/simple-markdown-editor/commit/3b59228853255c54add0677e6fef56232a6394e6))
* **MDEDIT-238:** end the ellipsis after the furthest glyph kept, check every glyph inside the pane, and give the ellipsis a glyph of its own in the stub ([0d494cb](https://github.com/bearingsoftware/simple-markdown-editor/commit/0d494cb81258b717bdc307f44f7aa4beabc86e63))
* **MDEDIT-238:** take zero room as no room for a folder ([15e6e61](https://github.com/bearingsoftware/simple-markdown-editor/commit/15e6e61eb9296fbe412f85dedcb85edff1d092ac))


### Documentation

* **MDEDIT-231:** rewrap the pane entry in chrome.md ([e871557](https://github.com/bearingsoftware/simple-markdown-editor/commit/e87155744b4bc4aaf67863a7c152c5f9008a0378))

## [0.5.4](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.5.3...v0.5.4) (2026-12-20)


### Bug Fixes

* **MDEDIT-227:** probe for a running editor when every path was refused; skip -Embedding; cap line length ([daedfe9](https://github.com/bearingsoftware/simple-markdown-editor/commit/daedfe9bb26e234c32dbd4fe635fff4100e50239))
* **MDEDIT-227:** satisfy clippy in outcome_of ([c372571](https://github.com/bearingsoftware/simple-markdown-editor/commit/c372571d38e9ff9635b5708d0090ca8d9a20f92c))
* **MDEDIT-227:** tell the user when a command-line path does not exist ([31fafc3](https://github.com/bearingsoftware/simple-markdown-editor/commit/31fafc392cdef32f9bf4e1d41b462db54c579bc0))


### Refactors

* **MDEDIT-227:** move launch resolution out of main ([b4dec89](https://github.com/bearingsoftware/simple-markdown-editor/commit/b4dec89bba445cae1019cf32820dfafb8afc434e))

## [0.5.3](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.5.2...v0.5.3) (2026-12-20)


### Bug Fixes

* **MDEDIT-224:** compare a wrapped line's baselines exactly instead of within a tolerance ([57b26c9](https://github.com/bearingsoftware/simple-markdown-editor/commit/57b26c91737a1e3d787b8a6dd1af305a2107134d))
* **MDEDIT-224:** end a wrapped line after its whole cluster; pick lines by the cell's own pitch ([e3718fb](https://github.com/bearingsoftware/simple-markdown-editor/commit/e3718fb321e3d044446ec6cbc92eac13d034cff1))
* **MDEDIT-224:** measure the caret band from the caret's own cell ([c057c01](https://github.com/bearingsoftware/simple-markdown-editor/commit/c057c01f6100c3a9c6c0523ddcbe2a1c758b8727))
* **MDEDIT-224:** pick a wrapped cell's line by its box, slack the re-laid width, read DirectWrite's empty sources ([b4b9bbc](https://github.com/bearingsoftware/simple-markdown-editor/commit/b4b9bbc812b6ae5a56ba29af6069ae247b232b35))
* **MDEDIT-224:** with word wrap on, a table fits the window by wrapping inside its cells ([1af569a](https://github.com/bearingsoftware/simple-markdown-editor/commit/1af569a53f4ddcf20c3d966bb779b2fdee9a2fe0))
* **MDEDIT-225,MDEDIT-226:** Up, Down and selection see a wrapped table cell's visual lines ([a83c291](https://github.com/bearingsoftware/simple-markdown-editor/commit/a83c2916f956ea3f5be3a5cd6f2cb8220c4a0b2b))
* **MDEDIT-226:** no allocation for a row that did not wrap, and no tint for pipes alone; tests for the review's cases ([0e0d5a6](https://github.com/bearingsoftware/simple-markdown-editor/commit/0e0d5a6479d2d03d6a7d3b16e59416b8efe93f75))

## [0.5.2](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.5.1...v0.5.2) (2026-12-09)


### Bug Fixes

* **MDEDIT-223:** move serde off the yanked 1.0.229 ([08ca287](https://github.com/bearingsoftware/simple-markdown-editor/commit/08ca287ce0e10ef234dbbe0901cd0f555078f3db))

## [0.5.1](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.5.0...v0.5.1) (2026-12-07)


### Bug Fixes

* **deps:** adapt to muda 0.22 and drop the yanked pin-project-lite ([ea3135e](https://github.com/bearingsoftware/simple-markdown-editor/commit/ea3135e01b0dfe89bd96929a38da003b89cab816))
* **deps:** update rust crate muda to 0.22 ([a25f920](https://github.com/bearingsoftware/simple-markdown-editor/commit/a25f9201bcd64670ec04c93d2f51006b4fcbd8ef))
* **deps:** update rust crate parley to 0.14 ([f881fdc](https://github.com/bearingsoftware/simple-markdown-editor/commit/f881fdcf121edee73ff69b19970ca032a3655844))
* **deps:** update rust crate parley to 0.14 ([e975055](https://github.com/bearingsoftware/simple-markdown-editor/commit/e9750557a37378eeace46854f462af69556fea3c))
* **deps:** update rust crate windows-sys to &gt;=0.60, &lt;=0.101 ([2fa2a8c](https://github.com/bearingsoftware/simple-markdown-editor/commit/2fa2a8c873834aaed869cd7bd6eeac3baac5ae45))
* **deps:** update rust crate windows-sys to &gt;=0.60, &lt;=0.101 ([2153a80](https://github.com/bearingsoftware/simple-markdown-editor/commit/2153a809af6537144110dbdd1faa7c985fd6047f))
* **MDEDIT-207:** a scoped edit parses and splices only its region ([cf34ed1](https://github.com/bearingsoftware/simple-markdown-editor/commit/cf34ed13d6b95188a2e998e39af6c8cc28c1b9e8))
* **MDEDIT-209:** kill a runaway mutant's test before it wedges the runner ([0ed3712](https://github.com/bearingsoftware/simple-markdown-editor/commit/0ed3712fbb4dae5b866bb0959804100927bfe643))
* **MDEDIT-209:** kill only a test binary that holds over 3 GB ([9e41435](https://github.com/bearingsoftware/simple-markdown-editor/commit/9e41435679a97c35306a1412912233f1c360a4b8))
* **MDEDIT-209:** raise the watchdog floor to 4 GB, trim the diagnostics ([a26b24e](https://github.com/bearingsoftware/simple-markdown-editor/commit/a26b24e0993070426c726856feb9eadaaeb1ed29))
* **MDEDIT-209:** restore indentation of the nextest comment ([dc9a526](https://github.com/bearingsoftware/simple-markdown-editor/commit/dc9a52664a32e8e1f4f1be72d41ab902867ec66b))
* **MDEDIT-209:** sample resources from inside the Mutate step ([e79e9c0](https://github.com/bearingsoftware/simple-markdown-editor/commit/e79e9c04fadfd9fc6a58c0b0f86bd5febe1fd3d5))
* **MDEDIT-209:** sum the test processes, find them by exe path, rate-limit the log ([a3fa57a](https://github.com/bearingsoftware/simple-markdown-editor/commit/a3fa57af8b34ff5567229045fbb049c9d08a38d3))
* **MDEDIT-212:** strip only the quote depth from row lines, and test escaped backslashes ([a35732b](https://github.com/bearingsoftware/simple-markdown-editor/commit/a35732b3d307fa8d97fb4d3966058ad2483e2dff))
* **MDEDIT-212:** take table row spans from the source, not the aligned rendering ([0adc1cd](https://github.com/bearingsoftware/simple-markdown-editor/commit/0adc1cd1cbdab5f221a9768970faaad9ea3c57f6))
* **MDEDIT-213:** a colon ends a YAML plain scalar only where it would end a key ([494e20b](https://github.com/bearingsoftware/simple-markdown-editor/commit/494e20bc23560325aab79cc7304710e4051fa656))
* **MDEDIT-215:** end a list piece at a bare CR or CRLF as well as LF ([cad9ccd](https://github.com/bearingsoftware/simple-markdown-editor/commit/cad9ccd92897504d55e40664fbcb5525c6127ffa))
* **MDEDIT-216:** list syntax is only a marker on the line its item starts ([7cf7c2d](https://github.com/bearingsoftware/simple-markdown-editor/commit/7cf7c2d8220e00caf430f903fc8ef9b284b0d281))
* **MDEDIT-216:** only count . and ) as list marker syntax after a digit ([30cf053](https://github.com/bearingsoftware/simple-markdown-editor/commit/30cf053d0e64ab1f471454f70e0bdc73e703b791))
* **MDEDIT-217:** drop the duplicated sweep test that broke the plan step ([234c05f](https://github.com/bearingsoftware/simple-markdown-editor/commit/234c05f8b680db50400b7824caefd6801ad9f967))
* **MDEDIT-217:** kill a runaway lexer test at 8 GB available, poll every 0.25 s, and sample finer when memory is low ([485dfc4](https://github.com/bearingsoftware/simple-markdown-editor/commit/485dfc4ebff42f96ca4efbc97c8312573e3d017d))
* **MDEDIT-217:** size each sweep slice's shard count from its mutants ([453bba0](https://github.com/bearingsoftware/simple-markdown-editor/commit/453bba02fddd405cdf3b00e1a0a1f86ead95e516))
* **MDEDIT-217:** slice the mutants sweep by source file so a slice stays put between commits ([713148a](https://github.com/bearingsoftware/simple-markdown-editor/commit/713148a6f41cdc07849fcd058f874954028dc328))
* **MDEDIT-219:** end a block scalar at its key's column, not its line's indent ([3db51b7](https://github.com/bearingsoftware/simple-markdown-editor/commit/3db51b7b492411337323d55ffbadbb5895eb2abb))
* **MDEDIT-220:** end a mutant at its first failing test, running tests included ([db663f6](https://github.com/bearingsoftware/simple-markdown-editor/commit/db663f6d85a1a3acdcc6126606ad43b8d4c2d8b8))
* **MDEDIT-220:** run hang-guarded tests first in mutation runs ([cbffcab](https://github.com/bearingsoftware/simple-markdown-editor/commit/cbffcab6af11a8588d42d81e4ad569870090e271))
* **MDEDIT-221:** end a line at a bare CR in block chunking, line counts and quote units ([039f256](https://github.com/bearingsoftware/simple-markdown-editor/commit/039f256032c0c0ad988a0e1f9192814473455f92))
* **MDEDIT-221:** probe a quote line's last content byte without underflow ([ac41ac1](https://github.com/bearingsoftware/simple-markdown-editor/commit/ac41ac1d26baf59b1634c055ca820b78675a14fa))
* **MDEDIT-222:** update serde_json to 1.0.157 for RUSTSEC-2026-0649 and -0650 ([c393756](https://github.com/bearingsoftware/simple-markdown-editor/commit/c3937566d310f393a20c7919b0c4c3dc09e538b4))


### Refactors

* **MDEDIT-214:** seams for the deadline, latency and keystroke steps the event loop owned ([7f10472](https://github.com/bearingsoftware/simple-markdown-editor/commit/7f10472b868a70f824ecbc750da9eb59e66a5004))


### Documentation

* **FINCH-506:** trim AGENTS.md under 20 KB ([069e9c0](https://github.com/bearingsoftware/simple-markdown-editor/commit/069e9c06fe15a927781b4189a9b9858e05dff597))
* **FINCH-506:** trim AGENTS.md under 20 KB by moving history to docs/decisions ([f5f2d38](https://github.com/bearingsoftware/simple-markdown-editor/commit/f5f2d38b9c71e52f22f5c1c7f87939f496af025d))

## [0.5.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.4.0...v0.5.0) (2026-11-22)


### Features

* **MDEDIT-204:** hand command-line files to a running editor before starting one ([f9e7605](https://github.com/bearingsoftware/simple-markdown-editor/commit/f9e76050b6f153842d92bcef5ceaa0182204faea))
* **MDEDIT-204:** publish the drop target in the running object table and add a sender ([9344232](https://github.com/bearingsoftware/simple-markdown-editor/commit/9344232cb16fcff7111aa4f5ea557d8e95d322a9))
* **MDEDIT-206:** minimal custom editor and a real-VS-Code test of edit, undo and messaging ([9cc1296](https://github.com/bearingsoftware/simple-markdown-editor/commit/9cc1296ac9be7639d3fc56ca2c212be39852cd56))
* **MDEDIT-206:** render the marker partition to DOM and map the caret back to bytes ([d47ec64](https://github.com/bearingsoftware/simple-markdown-editor/commit/d47ec642332993307a963044ed864cf8363e6873))


### Bug Fixes

* **deps:** update rust crate parley to 0.13 ([0305b21](https://github.com/bearingsoftware/simple-markdown-editor/commit/0305b212fa6dd7af739b056a491dbbac6751eb0e))
* **deps:** update rust crate parley to 0.13 ([6b9b33d](https://github.com/bearingsoftware/simple-markdown-editor/commit/6b9b33d9b6c7ad34531fb51c3b959453863936c9))
* **deps:** update rust crate skrifa to 0.50 ([a6cd065](https://github.com/bearingsoftware/simple-markdown-editor/commit/a6cd065f29ce32ba7bee5d90dc1852f6076bb5e6))
* **deps:** update rust crate skrifa to 0.50 ([e43bf89](https://github.com/bearingsoftware/simple-markdown-editor/commit/e43bf89e86cb4325b87b9168e12db5cef3f22f2e))
* **deps:** update rust crate wasm-bindgen to v0.2.130 ([fee94ea](https://github.com/bearingsoftware/simple-markdown-editor/commit/fee94eaefb7a2d8a9ba44424e9b82ee944afbd94))
* **deps:** update rust crate wasm-bindgen to v0.2.130 ([95d8474](https://github.com/bearingsoftware/simple-markdown-editor/commit/95d847467e4c586aa2c7ca986b922d9ed3c93eb7))
* **MDEDIT-204:** one side decides a timed-out hand-off, and an unsure delivery is not retried ([13392c4](https://github.com/bearingsoftware/simple-markdown-editor/commit/13392c4becc6e90beec78496c13aa4fbea970fb6))


### Documentation

* **MDEDIT-204:** record the hand-off mechanism and why it is not a single-instance lock ([2ac416b](https://github.com/bearingsoftware/simple-markdown-editor/commit/2ac416b7dbb67d6572e81816a762ea9203726542))
* **MDEDIT-206:** research note, spike README and saved results ([b864103](https://github.com/bearingsoftware/simple-markdown-editor/commit/b864103740f8f598819fbeaaa3bd4cd4b75ae810))
* **MDEDIT-206:** review fixes: native numbers, reconcile cost, conditional recommendation, EOL detector ([2392cb2](https://github.com/bearingsoftware/simple-markdown-editor/commit/2392cb275259792685498fb27dc92328fbf27fc9))

## [0.4.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.3.0...v0.4.0) (2026-11-11)


### Features

* **MDEDIT-139:** publish each release to winget ([628a9ce](https://github.com/bearingsoftware/simple-markdown-editor/commit/628a9ce29b6024b14780c9322586d399adc6bfbc))


### Bug Fixes

* **deps:** update rust crate rfd to 0.18 ([a40b537](https://github.com/bearingsoftware/simple-markdown-editor/commit/a40b537d5597083e8b5b798ac91cbd659bff8310))
* **deps:** update rust crate rfd to 0.18 ([da959df](https://github.com/bearingsoftware/simple-markdown-editor/commit/da959df036c10f5daa5374d8795b60f5f6a0cec2))
* **MDEDIT-139:** install a pinned, verified Komac instead of an action that fetches it unpinned ([ac8cac5](https://github.com/bearingsoftware/simple-markdown-editor/commit/ac8cac51ba4634bf158ab7e336f0ab8bc864c19b))
* **MDEDIT-139:** let winget match the installed app by its listed name ([21354a6](https://github.com/bearingsoftware/simple-markdown-editor/commit/21354a6d315cc3bad2d2d194a12bd03d764e35d6))
* **MDEDIT-139:** link the C runtime statically so the exe runs without the VC++ redistributable ([6cdfd98](https://github.com/bearingsoftware/simple-markdown-editor/commit/6cdfd9848b62235d77c86b23ecf60017d37dc026))
* **MDEDIT-202:** bound a fence by work rather than time ([2534c88](https://github.com/bearingsoftware/simple-markdown-editor/commit/2534c88e348452aa61532f020ef18663096f4dfb))
* **MDEDIT-202:** bound one fence's highlighting by a line cap and a time budget ([fcae536](https://github.com/bearingsoftware/simple-markdown-editor/commit/fcae5364a4cbcb1001d8fbe2fd7c6bed50b1d650))
* **MDEDIT-202:** charge every line a fixed cost as well as its length ([a0f0bc8](https://github.com/bearingsoftware/simple-markdown-editor/commit/a0f0bc8e4a97f832ce059d8bd53da359e7bccc51))
* **MDEDIT-202:** size the work budget from measured cost ([161a24a](https://github.com/bearingsoftware/simple-markdown-editor/commit/161a24a4ebf944c473024353871748998c62cd3f))


### Documentation

* **MDEDIT-139:** drop a doubled blank line ([61832a0](https://github.com/bearingsoftware/simple-markdown-editor/commit/61832a0688ecb1f396a83bae8f41e4ec552a3d39))
* **MDEDIT-202:** record the 4 MiB work budget and its measurements ([0eb2a4a](https://github.com/bearingsoftware/simple-markdown-editor/commit/0eb2a4a46d0f48199a03bbd8ff5c9e9ccb0f0a94))
* **MDEDIT-202:** record the line cap, the budget and their measurements ([b8e55bb](https://github.com/bearingsoftware/simple-markdown-editor/commit/b8e55bb2d32b5530d18d9d88d3d55737f7fbd2c6))
* **MDEDIT-202:** record the per-line charge and its measurements ([12a221c](https://github.com/bearingsoftware/simple-markdown-editor/commit/12a221c424a3fbe3a391b35b452005fccbad0d57))
* **MDEDIT-202:** record the work budget and the hostile-fence result ([a1e89bb](https://github.com/bearingsoftware/simple-markdown-editor/commit/a1e89bbcd1118042c9e6d2784712fa80fe61ca3a))
* **MDEDIT-202:** record the worst case measured on a quiet machine ([df01b54](https://github.com/bearingsoftware/simple-markdown-editor/commit/df01b541c3f97b7d033a72e241a85e0ff1f0674b))

## [0.3.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.2.0...v0.3.0) (2026-11-06)


### Features

* **MDEDIT-200:** ship third-party licence notices with the zip and installer ([2d5d102](https://github.com/bearingsoftware/simple-markdown-editor/commit/2d5d10205830ff737eedc594d40995b3a75f88ea))
* **MDEDIT-201:** build the syntax set at compile time, highlight TypeScript fences as JavaScript ([3fb45d4](https://github.com/bearingsoftware/simple-markdown-editor/commit/3fb45d4d9b2e79c8622b4e264ad71935749dbcfe))
* **MDEDIT-201:** vendor TOML, Dockerfile, Kotlin and PowerShell syntaxes ([231fc9a](https://github.com/bearingsoftware/simple-markdown-editor/commit/231fc9abe690b6d1014b9e1dd41f0d954b1cf938))


### Bug Fixes

* **MDEDIT-200:** blank line before the syntax notices ([a0fd5cc](https://github.com/bearingsoftware/simple-markdown-editor/commit/a0fd5cc6c6bcbd39bda2736df8dd3469ef7f1661))
* **MDEDIT-201:** allow the build script's panic on a bad vendored file ([95ef586](https://github.com/bearingsoftware/simple-markdown-editor/commit/95ef586eb703e500fb170ca0e46a764dbd52e67f))


### Documentation

* **MDEDIT-201:** record first-touch and hostile-line costs ([23394bc](https://github.com/bearingsoftware/simple-markdown-editor/commit/23394bc3439ddf9601aad97e9505304351a2cf78))
* **MDEDIT-201:** record the four fence languages and the build-time dump ([4338885](https://github.com/bearingsoftware/simple-markdown-editor/commit/4338885722f28f97170628db7e6aec970e54245e))

## [0.2.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.1.0...v0.2.0) (2026-11-05)


### Features

* **MDEDIT-190:** colour fenced code on a worker thread ([f27f01f](https://github.com/bearingsoftware/simple-markdown-editor/commit/f27f01f2e8a250918521392136c8d3cd79fecedf))
* **MDEDIT-190:** highlight fenced code by its info string ([8626cca](https://github.com/bearingsoftware/simple-markdown-editor/commit/8626ccaed435e36519325cde05e223d902ec6372))


### Bug Fixes

* **MDEDIT-190:** name the highlight job type for clippy ([d3d6c27](https://github.com/bearingsoftware/simple-markdown-editor/commit/d3d6c273045ac1a7e4e2ec1ef1071795f856ecc3))
* **MDEDIT-190:** review fixes for the highlight worker ([66ddf20](https://github.com/bearingsoftware/simple-markdown-editor/commit/66ddf20facfb1f9dab2af3bb161fc5567bc923ee))


### Documentation

* **MDEDIT-190:** point the syntect notes at the outcome ([91bc788](https://github.com/bearingsoftware/simple-markdown-editor/commit/91bc7883f89f07629344d1725cdda227c83a24a1))
* **MDEDIT-190:** record the worker, its numbers and the licence audit ([dee8a60](https://github.com/bearingsoftware/simple-markdown-editor/commit/dee8a60b22f003aa78a7f56dfa6f4597a1610e88))

## [0.1.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.1.0...v0.1.0) (2026-11-03)


### Features

* **MDEDIT-137:** a release builds a portable zip and a per-user installer ([d4bfa6a](https://github.com/bearingsoftware/simple-markdown-editor/commit/d4bfa6a6a9c10fceaab51fd92953f875533a36b8))
* **MDEDIT-140:** release-please versions and changelogs ([52bca13](https://github.com/bearingsoftware/simple-markdown-editor/commit/52bca139b1c319df4554267e56535a1829b2ca20))


### Bug Fixes

* **MDEDIT-137:** install Inno Setup 6.7.4 from its release, pinned by hash ([c5752ab](https://github.com/bearingsoftware/simple-markdown-editor/commit/c5752abc0b136a3c309f73e0406921df38a2ced4))
* **MDEDIT-137:** the manifest check fails unless asInvoker is declared ([a650e16](https://github.com/bearingsoftware/simple-markdown-editor/commit/a650e16e1425f79149880123dd2dba61109d65ec))
* **MDEDIT-140:** pin release-please-action to a commit ([688a696](https://github.com/bearingsoftware/simple-markdown-editor/commit/688a696d371038a2c51d6fdc5eadbbeb83c3bb12))
