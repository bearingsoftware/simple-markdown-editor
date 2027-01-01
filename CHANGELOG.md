# Changelog

## [0.7.1](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.7.0...v0.7.1) (2027-01-01)


### Bug Fixes

* **MDEDIT-254:** check an indented table in a footnote, and compare without hashing ([3131d67](https://github.com/bearingsoftware/simple-markdown-editor/commit/3131d674ff9f6175358e23fb5fede0ea1b998628))
* **MDEDIT-254:** choose the Delete Table edit by what it leaves behind ([750cc06](https://github.com/bearingsoftware/simple-markdown-editor/commit/750cc06c8957037101e5ff944e82c687aaca80e9))
* **MDEDIT-254:** drop Delete Table's paragraph comparison and test the other checks ([79eb18f](https://github.com/bearingsoftware/simple-markdown-editor/commit/79eb18f5a3c26858615a65aae3890afa1ef43685))
* **MDEDIT-254:** keep container prefixes when a table in a quote or list is edited ([61ebe8a](https://github.com/bearingsoftware/simple-markdown-editor/commit/61ebe8a04ffacc866e798f377ae6ee857e02c6ec))
* **MDEDIT-254:** keep Delete Table's checks linear in the size of the document ([42203d7](https://github.com/bearingsoftware/simple-markdown-editor/commit/42203d7cf52bd4df413e32f2e1938522a17aa2a6))
* **MDEDIT-254:** keep what follows a table in its list item when the table is deleted ([bb61f20](https://github.com/bearingsoftware/simple-markdown-editor/commit/bb61f2024c1c3123f941eeb133fb932104c761e7))
* **MDEDIT-254:** read an indented list marker as bare when deleting a table ([38b2373](https://github.com/bearingsoftware/simple-markdown-editor/commit/38b2373d8c0d2d1ba6ca68baf0b804dce9b5220e))
* **MDEDIT-261:** a body row past the header's cells is not a column ([bdd720a](https://github.com/bearingsoftware/simple-markdown-editor/commit/bdd720acf5e918f5d96bdd038dd3b897f8a2caf6))
* **MDEDIT-261:** refuse a header the split reads shorter than the parser ([a3ece1c](https://github.com/bearingsoftware/simple-markdown-editor/commit/a3ece1c54041c0fe934399bf348839ad7d8e4632))
* **MDEDIT-262:** check a bracket line only where it could be a reference definition ([6e5c110](https://github.com/bearingsoftware/simple-markdown-editor/commit/6e5c110a02832d53735b6ec5f513c1d41b85f668))
* **MDEDIT-262:** drop a comparison the leaf check already makes ([925c5c1](https://github.com/bearingsoftware/simple-markdown-editor/commit/925c5c1d6a4ac200463b4193fb2bcff5bdbd1134))
* **MDEDIT-262:** join indented code only where it did join, and close three unchecked shapes ([23e069c](https://github.com/bearingsoftware/simple-markdown-editor/commit/23e069c0b0aa55f3c2adb68ed70f356d704b82b7))
* **MDEDIT-262:** keep indented text where it was when a table above it is deleted ([7f15171](https://github.com/bearingsoftware/simple-markdown-editor/commit/7f15171bc840fabaea0656a6367b91f26c951707))
* **MDEDIT-262:** move the generated test's table check into its own function ([0ef293d](https://github.com/bearingsoftware/simple-markdown-editor/commit/0ef293da23b840ef9e02e21b188b90033fc1dd18))
* **MDEDIT-263:** count the caret table's padded cells at its end ([70b9693](https://github.com/bearingsoftware/simple-markdown-editor/commit/70b9693e30ee9ef1f1937d3bf9c1cf6102f2be7f))
* **MDEDIT-263:** pass the span method by path to satisfy clippy ([b40300c](https://github.com/bearingsoftware/simple-markdown-editor/commit/b40300c598e215d115e2276f4b207822075a48ed))
* **MDEDIT-263:** take the table that starts on a shared byte as the caret's table ([e80b812](https://github.com/bearingsoftware/simple-markdown-editor/commit/e80b812b002c4a2cfe74d7b42df00892b6722399))
* **MDEDIT-264:** offer back unsaved text for network and WSL files ([9425c3b](https://github.com/bearingsoftware/simple-markdown-editor/commit/9425c3bf17b61b80558b98142a7f3731810dddbe))
* **MDEDIT-264:** strip invisible characters from a recovered name ([a90a1f0](https://github.com/bearingsoftware/simple-markdown-editor/commit/a90a1f0024e0d361038deac4bdb06c8047f9b9f0))
* **MDEDIT-265:** keep text typed over a file that could not be read ([12e3eea](https://github.com/bearingsoftware/simple-markdown-editor/commit/12e3eea85ab9917cd1f285ab02a38e4cf5311a4a))
* **MDEDIT-265:** keep text typed while no tab is open ([b42b2ff](https://github.com/bearingsoftware/simple-markdown-editor/commit/b42b2ffcc043c9e8aaf6cfec888eff7cffef6118))


### Documentation

* add a privacy policy ([158aee6](https://github.com/bearingsoftware/simple-markdown-editor/commit/158aee68ea575efad8bfbb23bfc30c3b161906dc))
* correct the privacy policy after review ([f23a310](https://github.com/bearingsoftware/simple-markdown-editor/commit/f23a3100170bd0bf0be0bdaa220a00c2fd10b43e))
* link to the published privacy policy ([d02d483](https://github.com/bearingsoftware/simple-markdown-editor/commit/d02d4832c2a1e76f0fea415d153198bbac1089aa))
* make four privacy statements exact ([e019094](https://github.com/bearingsoftware/simple-markdown-editor/commit/e019094d99b71bd185464ac7ce5f3a8eaa389785))
* **MDEDIT-254:** correct the most candidates a Delete Table tries ([7e7b2c3](https://github.com/bearingsoftware/simple-markdown-editor/commit/7e7b2c3389b8b675e3c5d73f7320b1d376ff70d4))
* **MDEDIT-254:** record what checking a Delete Table costs ([134f40a](https://github.com/bearingsoftware/simple-markdown-editor/commit/134f40a26a46f934c9e9200af39f56926bd4bde4))
* **MDEDIT-254:** wrap a long line ([11ab336](https://github.com/bearingsoftware/simple-markdown-editor/commit/11ab33660dbacb3706eb5a6ca9a3580befd3f89c))
* **MDEDIT-262:** record what checking a top-level Delete Table costs ([f97b156](https://github.com/bearingsoftware/simple-markdown-editor/commit/f97b156c1179ed1dd0cce15083c37e8a1529c8ac))
* **MDEDIT-262:** record when a top-level Delete Table is checked ([6c75dd6](https://github.com/bearingsoftware/simple-markdown-editor/commit/6c75dd60e5cebf9ad49c7d21e0ee883f6f7d6928))
* **MDEDIT-262:** say which deletes are checked and what a jammed table costs ([01863b6](https://github.com/bearingsoftware/simple-markdown-editor/commit/01863b691e2b724254cc76e63870d98bd2332689))
* rewrap a paragraph of the privacy policy ([d35b1a4](https://github.com/bearingsoftware/simple-markdown-editor/commit/d35b1a481b3c93b7ccd03e88b2d6279e241f0a67))
* rewrap the privacy policy ([75d4469](https://github.com/bearingsoftware/simple-markdown-editor/commit/75d44694cc2aa37c75ee5fc152f9515334ea2571))

## [0.7.0](https://github.com/bearingsoftware/simple-markdown-editor/compare/v0.6.0...v0.7.0) (2027-01-01)


### Features

* **MDEDIT-241:** embed the version details in mdedit.exe ([4485d8a](https://github.com/bearingsoftware/simple-markdown-editor/commit/4485d8ad0e086496d65edc7740949fbf5b6737ff))


### Bug Fixes

* **deps:** bump rustix to 1.1.6 and tokio to 1.53.3 ([d5db308](https://github.com/bearingsoftware/simple-markdown-editor/commit/d5db308a4e2649cf6e62798b0ce8f1ed59cb680a))
* **deps:** pin minimatch to 11.0.10, the first release that fixes GHSA-3924-r96c-gp9w ([5a47cfb](https://github.com/bearingsoftware/simple-markdown-editor/commit/5a47cfb3547c7213d721bffa0399a23715f41691))
* **deps:** pin minimatch to 11.0.25, the first release that fixes GHSA-p9q2-3w37-w9wr ([845780d](https://github.com/bearingsoftware/simple-markdown-editor/commit/845780dd244b7b5f3fe1a386399759e096320ac6))
* **deps:** pin the minimatch override and hold two new transitive versions ([b41d89a](https://github.com/bearingsoftware/simple-markdown-editor/commit/b41d89ae588662d2583d7aef403fa0237a04a845))
* **deps:** rebuild the lockfiles from origin/main with only the bumps ([b9368b9](https://github.com/bearingsoftware/simple-markdown-editor/commit/b9368b94893754c71736310810ff268ba5173d16))
* **MDEDIT-233:** default the floor check to the real files, and say what build-status.sh does on a breach ([014dc03](https://github.com/bearingsoftware/simple-markdown-editor/commit/014dc03bb12a5afa7fa14c7c16bbd1e23da2b8d5))
* **MDEDIT-233:** fail the floor check on a figure that is not a number ([2590c77](https://github.com/bearingsoftware/simple-markdown-editor/commit/2590c77b0fa01d77f05f9425c8b515c2e92ed4fb))
* **MDEDIT-233:** read the unit floors and restore the IME line ([cca22d4](https://github.com/bearingsoftware/simple-markdown-editor/commit/cca22d45c3be51de2227e30e136657e4757ffc98))
* **MDEDIT-241:** publish one run at a time per tag, and check out the tag by its full name ([16ef561](https://github.com/bearingsoftware/simple-markdown-editor/commit/16ef561a7e50f9965364b55c7f09b487ff3f69d3))
* **MDEDIT-244:** typing after End no longer splits a CRLF line ending ([c3f7334](https://github.com/bearingsoftware/simple-markdown-editor/commit/c3f7334d4a35d9648b43605994876c2ff843c1f1))
* **MDEDIT-245:** insert a tab sent as Unicode input into the document ([44b119a](https://github.com/bearingsoftware/simple-markdown-editor/commit/44b119a514781a7434ad3ef6724c700b2641253e))
* **MDEDIT-245:** keep the line breaks and tabs in text sent as Unicode input ([188959d](https://github.com/bearingsoftware/simple-markdown-editor/commit/188959d814e3dfbc249bb751bdf2a573f8043d5d))
* **MDEDIT-245:** text from text expanders and password managers is now typed ([8ed0ddf](https://github.com/bearingsoftware/simple-markdown-editor/commit/8ed0ddf02ea7715721a221ad4b9f50b8ddee1908))
* **MDEDIT-247:** keep the recovery copy up to date with work done by mouse ([9a7a511](https://github.com/bearingsoftware/simple-markdown-editor/commit/9a7a5114759ac0cdcdfee4f6df61bea937c848c5))
* **MDEDIT-248:** drop a redundant lookup for a new table row's ending ([c61afec](https://github.com/bearingsoftware/simple-markdown-editor/commit/c61afec1030125b196f4b160a17a21ab29bfd385))
* **MDEDIT-248:** formatting and table edits keep a Windows file's line breaks ([6bf3a77](https://github.com/bearingsoftware/simple-markdown-editor/commit/6bf3a771322e86c84dd981f09c6c700cf14461d6))
* **MDEDIT-249:** CRLF and LF files are no longer copied to look for old Mac line endings ([5f2c0c1](https://github.com/bearingsoftware/simple-markdown-editor/commit/5f2c0c1f31f5b8971066a32aa3e327ef2c315817))
* **MDEDIT-249:** old Mac files get line numbers, code blocks and tables like any other ([b27bcd3](https://github.com/bearingsoftware/simple-markdown-editor/commit/b27bcd34c09cab2952bb49ad30a145fc8da553e6))
* **MDEDIT-249:** satisfy clippy in fit_endings ([ae31d84](https://github.com/bearingsoftware/simple-markdown-editor/commit/ae31d84be6d0ab3884b630a584a6a9eb0c9a32c7))
* **MDEDIT-249:** table commands no longer crash on a file with old Mac line endings ([017d0af](https://github.com/bearingsoftware/simple-markdown-editor/commit/017d0af8e6296e7f12283f852735990221552d6d))
* **MDEDIT-249:** writing several line endings over text no longer loses one ([2e3dafe](https://github.com/bearingsoftware/simple-markdown-editor/commit/2e3dafebeca043e2cad3d4e2a18b09c47efc5fa4))
* **MDEDIT-252:** clear recovery copies once restored work is saved or closed ([97dacb3](https://github.com/bearingsoftware/simple-markdown-editor/commit/97dacb39273cb3b9bb0b6858dfa2aeea804ecd15))
* **MDEDIT-252:** declining a changed file keeps older copies you have not seen ([97dbd7e](https://github.com/bearingsoftware/simple-markdown-editor/commit/97dbd7ec3d0b32e6ac5974dadf6d5aeae45db4b2))
* **MDEDIT-252:** drop renumbering of records that are empty at start-up ([cc7dfcc](https://github.com/bearingsoftware/simple-markdown-editor/commit/cc7dfcc678201db23b2cac42a0fbd4154d9724c9))
* **MDEDIT-252:** record what declining keeps and what an unreadable manifest costs ([f6346f4](https://github.com/bearingsoftware/simple-markdown-editor/commit/f6346f4b86cb1f1528f92b96ec4b0b036b4dee0c))
* **MDEDIT-252:** show the file's own tab after restoring several copies of it ([b70d44c](https://github.com/bearingsoftware/simple-markdown-editor/commit/b70d44c7c95b629fc9b23ae0a3041682aa2a4daa))
* **MDEDIT-255:** formatting beside an accented or CJK character no longer crashes ([b8f2325](https://github.com/bearingsoftware/simple-markdown-editor/commit/b8f23255e338b2ee6d56fdc7f31418bcfb20c97f))
* **MDEDIT-259:** Ctrl+S clears the unsaved mark at once ([f815f2d](https://github.com/bearingsoftware/simple-markdown-editor/commit/f815f2da9373b07948b3e18b8ea67a3e816cd981))
* **MDEDIT-259:** redraw after any overflow list row and after Save As ([74d1329](https://github.com/bearingsoftware/simple-markdown-editor/commit/74d1329461e109153b05e63a494e22ca07a7499a))


### Documentation

* **MDEDIT-233:** add CONTRIBUTING and correct the README state ([532de7a](https://github.com/bearingsoftware/simple-markdown-editor/commit/532de7a66c99e4cd3848f10ea172ba7e280ab607))
* **MDEDIT-233:** correct the invariant clause, the set-up and the concurrency note ([b2f9ed3](https://github.com/bearingsoftware/simple-markdown-editor/commit/b2f9ed373d1a61c24b7e08cd521b7c7368072b39))
* **MDEDIT-233:** document the scans and the coverage floor check ([50c32fa](https://github.com/bearingsoftware/simple-markdown-editor/commit/50c32fa5301ce4aeb194287db44e290a310d45ed))
* **MDEDIT-237:** say what drawn and the saved title do not prove ([1ab3155](https://github.com/bearingsoftware/simple-markdown-editor/commit/1ab3155d45ac2ebaf264e2a5ac29b881169af963))
* **MDEDIT-241:** add the code signing policy and the draft release flow ([f775fa2](https://github.com/bearingsoftware/simple-markdown-editor/commit/f775fa2f214f4f2f8bccc79123ada3d1292829ae))
* **MDEDIT-241:** split the release recovery by cause ([ef6dbd7](https://github.com/bearingsoftware/simple-markdown-editor/commit/ef6dbd7b87e00d193eca16521995a21b2fb53990))
* **MDEDIT-243:** cover the VS Code extension and the release steps ([2e13d63](https://github.com/bearingsoftware/simple-markdown-editor/commit/2e13d6334372fadec21fa91bee5fe81d06b0c212))
* **MDEDIT-243:** say which release failures leave nothing published ([7f7a15e](https://github.com/bearingsoftware/simple-markdown-editor/commit/7f7a15e242d793ead7eb8ac6a6ed9bd033850aac))
* **MDEDIT-245:** say exactly what the window trial covers ([038dc3e](https://github.com/bearingsoftware/simple-markdown-editor/commit/038dc3ed05eb46b556f1ea2c008556dcb6bda75b))
* **MDEDIT-249:** record the parse cost of looking for lone CRs ([e73e1e9](https://github.com/bearingsoftware/simple-markdown-editor/commit/e73e1e9f3cd8fc53dab22a4f9b14fda3d60df5b2))
* **MDEDIT-252:** wrap two overlong lines ([f53dcd6](https://github.com/bearingsoftware/simple-markdown-editor/commit/f53dcd6f76c4900da297d9d1557e701cf130570e))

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
