# Changelog

## [0.1.5](https://github.com/sylver/mnemic/compare/v0.1.4...v0.1.5) (2026-12-15)


### Features

* **check:** A type can opt in to checking embeds in its data files ([#81](https://github.com/sylver/mnemic/issues/81)) ([8c5c865](https://github.com/sylver/mnemic/commit/8c5c865d97722144e5afe9d55f08b05059f2fccc))
* **shadow:** Capture key video frames, timestamped, as a video item's images ([#88](https://github.com/sylver/mnemic/issues/88)) ([2dcc752](https://github.com/sylver/mnemic/commit/2dcc752e967ba74379663fc526e430e2c87f7b26))
* **shadow:** Filter, index and consult treat an item's images as part of the item ([#84](https://github.com/sylver/mnemic/issues/84)) ([cc44d2c](https://github.com/sylver/mnemic/commit/cc44d2c36b76c8b1d974d8831b0c2473cf93e6a0))
* **shadow:** Refresh optimizes, stores and describes images, and finishes open ones ([#85](https://github.com/sylver/mnemic/issues/85)) ([cf1bbdd](https://github.com/sylver/mnemic/commit/cf1bbdd45e25aebe81a90f40a4611855fd9d640c))
* **shadow:** The archive keeps each post's images, optimized, beside a description ([#83](https://github.com/sylver/mnemic/issues/83)) ([5c9b9f9](https://github.com/sylver/mnemic/commit/5c9b9f9601c732f0ed97e95ae1a03d5360a86bd2))


### Bug Fixes

* **shadow:** Archive summary includes image descriptions ([#86](https://github.com/sylver/mnemic/issues/86)) ([d201c1f](https://github.com/sylver/mnemic/commit/d201c1f437810c8b4b257e3633d86e00427daa93))
* **test:** Nested write lock test asserts behavior, not wall time ([#87](https://github.com/sylver/mnemic/issues/87)) ([285ba2b](https://github.com/sylver/mnemic/commit/285ba2bf15786a3f7169cab639c03d7fab0fd6f3))

## [0.1.4](https://github.com/sylver/mnemic/compare/v0.1.3...v0.1.4) (2026-12-09)


### Features

* **shadow:** Consult gives a definitive answer, reasoning stays in session ([#79](https://github.com/sylver/mnemic/issues/79)) ([e72dcc9](https://github.com/sylver/mnemic/commit/e72dcc9b214f8a3a2707efb2ba1d835e5e0a85ee))

## [0.1.3](https://github.com/sylver/mnemic/compare/v0.1.2...v0.1.3) (2026-12-09)


### Features

* **contrib:** Add shadow refresh [name] command and runner rules ([#58](https://github.com/sylver/mnemic/issues/58)) ([f004746](https://github.com/sylver/mnemic/commit/f004746850a2081751c8d9742b9d462a6993c564))
* **contrib:** Add the optional shadow type ([#53](https://github.com/sylver/mnemic/issues/53)) ([661bdb1](https://github.com/sylver/mnemic/commit/661bdb167b7c9b454c6b30f460fafaa8d521ca66))
* **contrib:** Read member-only shadow sources while signed in ([#55](https://github.com/sylver/mnemic/issues/55)) ([7e21ccb](https://github.com/sylver/mnemic/commit/7e21ccbe0d29318ffadeb08d64e0f8abed47c24d))
* **skill:** Print a type skill from the vault snapshot ([#67](https://github.com/sylver/mnemic/issues/67)) ([11b9bd6](https://github.com/sylver/mnemic/commit/11b9bd67282d6bb04608d494436d9d8d4403fb05))
* **types:** Add official types with mnemic type add ([#66](https://github.com/sylver/mnemic/issues/66)) ([4745588](https://github.com/sylver/mnemic/commit/4745588a81c6454d81ca30d24af24140fd5ea572))
* **types:** Add the entry pack key ([#50](https://github.com/sylver/mnemic/issues/50)) ([7b4fa21](https://github.com/sylver/mnemic/commit/7b4fa210bdd50ff8f2c344e20586c6844b1f5213))
* **types:** Cut idea, topic and journal from the default types ([#52](https://github.com/sylver/mnemic/issues/52)) ([13661a5](https://github.com/sylver/mnemic/commit/13661a5cab57813d2a95282928a88dd1765d00be))
* **types:** Embed official packages and list their status ([#60](https://github.com/sylver/mnemic/issues/60)) ([3357b7e](https://github.com/sylver/mnemic/commit/3357b7ec51ec47adfc7d744169c468c7f310cf6c))
* **types:** Install a git package with type add ([#69](https://github.com/sylver/mnemic/issues/69)) ([6ec45e6](https://github.com/sylver/mnemic/commit/6ec45e683e45e5fce2b6c66f94ff583c91f75e79))
* **types:** One file per custom type ([#49](https://github.com/sylver/mnemic/issues/49)) ([5e8633b](https://github.com/sylver/mnemic/commit/5e8633b616ffcbc26f89674197b0a8b47496c1aa))
* **types:** Show upstream drift and refresh one installed type ([#78](https://github.com/sylver/mnemic/issues/78)) ([82844f3](https://github.com/sylver/mnemic/commit/82844f3477e1ef341d4a4940ab33b35e7b6ac912))


### Bug Fixes

* **check:** Return OUTSIDE_VAULT for a path outside the vault ([#74](https://github.com/sylver/mnemic/issues/74)) ([9a0aee3](https://github.com/sylver/mnemic/commit/9a0aee3a624ffc62f70888c91410c4a9f04adf5c))
* **contrib:** File shadow items only under domains they belong to ([#56](https://github.com/sylver/mnemic/issues/56)) ([b51f4f9](https://github.com/sylver/mnemic/commit/b51f4f9079ef0ddf40ef84c3b2f9404516a59e24))
* **contrib:** Gate shadow reads on complete text ([#54](https://github.com/sylver/mnemic/issues/54)) ([aa7b167](https://github.com/sylver/mnemic/commit/aa7b16786531abbdc2d0807d7bfd80e6fffd0fc8))
* **deps:** Move serde off yanked 1.0.229 ([#72](https://github.com/sylver/mnemic/issues/72)) ([516f586](https://github.com/sylver/mnemic/commit/516f586f63a52f3506e0a345a302e504b7b7c1e6))
* **init:** Refuse symlinked type folders and two wrong exit paths ([#77](https://github.com/sylver/mnemic/issues/77)) ([da0d215](https://github.com/sylver/mnemic/commit/da0d21582d3039bf2fb3eadbb6e171defb654e35))
* **lock:** Refuse symlinked .mnemic and write.lock ([#65](https://github.com/sylver/mnemic/issues/65)) ([9bb925c](https://github.com/sylver/mnemic/commit/9bb925ca54f01260fc74b1cbafe7ad9fba355d82))
* **mv:** Fail closed when the type pack does not load ([#73](https://github.com/sylver/mnemic/issues/73)) ([c4b27e9](https://github.com/sylver/mnemic/commit/c4b27e9079467d881185598655f5517cd6a858ac))
* **new:** Quote id and type in frontmatter so they round-trip ([#68](https://github.com/sylver/mnemic/issues/68)) ([1d54ce6](https://github.com/sylver/mnemic/commit/1d54ce6f41d04f5b0ec547b35d3bec8077abf61d))
* **search:** Fold tag case the same way set --add does ([#75](https://github.com/sylver/mnemic/issues/75)) ([bedc13f](https://github.com/sylver/mnemic/commit/bedc13fbe71c80ca0f96eb85e5b348bd9cce0fee))
* **set:** Insert updated when a note has none ([#76](https://github.com/sylver/mnemic/issues/76)) ([aa47b14](https://github.com/sylver/mnemic/commit/aa47b14a3563ad8e441f03fd8e3efe3146b5f053))
* **set:** Keep quoted flow-list items intact on --add ([#71](https://github.com/sylver/mnemic/issues/71)) ([2642a19](https://github.com/sylver/mnemic/commit/2642a19ba3533ecebd0aaacd6a6e1ac584b425e6))


### Refactoring

* **contrib:** Rename shadow profile Tests section to Checks ([#57](https://github.com/sylver/mnemic/issues/57)) ([16af2c6](https://github.com/sylver/mnemic/commit/16af2c690e90e07470fd6e6bb15dfbe9206d0965))
* **plugin:** Remove the shipped shadow skill ([#46](https://github.com/sylver/mnemic/issues/46)) ([a3a90b3](https://github.com/sylver/mnemic/commit/a3a90b35e680505acbdb05858108a9017e1e65e8))


### Documentation

* Pr titles are conventional commits ([#51](https://github.com/sylver/mnemic/issues/51)) ([b8424a1](https://github.com/sylver/mnemic/commit/b8424a1cd876cca8bf3edf4d621c343d2a08d57a))
* **skill:** Point core skill to --help and fill clap help ([#61](https://github.com/sylver/mnemic/issues/61)) ([03f891c](https://github.com/sylver/mnemic/commit/03f891cdfa24d09bdba88a8cf143f18dd1ea615f))


### Tests

* **contrib:** Remove skill prose assertions from shadow tests ([#59](https://github.com/sylver/mnemic/issues/59)) ([63cf1f5](https://github.com/sylver/mnemic/commit/63cf1f5f37bc9d80800de92f64eb83f03882af20))


### Chores

* **agents:** Run review lanes on grok-4.7 medium ([#64](https://github.com/sylver/mnemic/issues/64)) ([9baa4c3](https://github.com/sylver/mnemic/commit/9baa4c3175acac2927105cf660d403d7acf37aa8))
* **agents:** Set per-role pstack models ([#63](https://github.com/sylver/mnemic/issues/63)) ([62e178b](https://github.com/sylver/mnemic/commit/62e178b6ff6e88a822aab73094e2c3daa909fb7b))
* **deps:** Bump yanked pin-project-lite ([#47](https://github.com/sylver/mnemic/issues/47)) ([2022c41](https://github.com/sylver/mnemic/commit/2022c418a718a4574139355bb35a840d67bf3353))


### Continuous Integration

* **readme:** Generate command list from clap and fail on drift ([#62](https://github.com/sylver/mnemic/issues/62)) ([d924f9b](https://github.com/sylver/mnemic/commit/d924f9b9d2d60b1b270f5c5e0093f5ef8e213e59))
* Verify the cargo-deny tarball against a pinned sha256 ([#70](https://github.com/sylver/mnemic/issues/70)) ([1f731aa](https://github.com/sylver/mnemic/commit/1f731aa88c9a54e60685bf4ed44a3d3b4b0a9c50))

## [0.1.2](https://github.com/sylver/mnemic/compare/v0.1.1...v0.1.2) (2026-11-29)


### Features

* **init:** Replace vault AGENTS.md with static README.md ([#29](https://github.com/sylver/mnemic/issues/29)) ([1a2ec68](https://github.com/sylver/mnemic/commit/1a2ec686bbdec2b4719d8323f6c689b46e3e1837))
* **plugin:** Add plugin manifests, marketplaces, and version sync ([#38](https://github.com/sylver/mnemic/issues/38)) ([d7912e2](https://github.com/sylver/mnemic/commit/d7912e2ffb979e20b697f678ecd098d916e861dd))
* **set:** Write declared frontmatter fields ([#40](https://github.com/sylver/mnemic/issues/40)) ([45e0b2b](https://github.com/sylver/mnemic/commit/45e0b2be10202d5d897464154365c729ab21457e))
* **shadow:** Add council mode with opt-in council record ([#43](https://github.com/sylver/mnemic/issues/43)) ([ec4913b](https://github.com/sylver/mnemic/commit/ec4913bf51e3723ffe8b76d005192fd71642a914))
* **shadow:** Make ingestion source-agnostic and add add-channel mode ([#44](https://github.com/sylver/mnemic/issues/44)) ([e95d59d](https://github.com/sylver/mnemic/commit/e95d59da97fac8a75767e04ba83ccc51c2492af7))
* **skill:** Add mnemic skill subcommand ([#35](https://github.com/sylver/mnemic/issues/35)) ([8ecc80e](https://github.com/sylver/mnemic/commit/8ecc80e5e7138e78f65a2ba1db375be01545df6e))
* **skill:** Add shadow skill for install, create, refresh, consult, and persona ([#42](https://github.com/sylver/mnemic/issues/42)) ([51e5af1](https://github.com/sylver/mnemic/commit/51e5af11da7c4a13a4dbec708e443b37705ccb16))
* **skill:** Ship mnemic agent skill with generated references and drift tests ([#32](https://github.com/sylver/mnemic/issues/32)) ([d5a58df](https://github.com/sylver/mnemic/commit/d5a58dfb8b4a0892db0badc10255d7bf075e942e))
* **vault:** Bind a default vault from mnemic use ([#41](https://github.com/sylver/mnemic/issues/41)) ([101e852](https://github.com/sylver/mnemic/commit/101e852abeb85fb39ac15079b7f9b51bcc1fc8f6))


### Bug Fixes

* **new:** Clean journal template and add source locator flags ([#36](https://github.com/sylver/mnemic/issues/36)) ([8d42dab](https://github.com/sylver/mnemic/commit/8d42dabeff8952174e47431a226ec7243a02cde7))
* **vault:** Discover the vault from a subdirectory ([#37](https://github.com/sylver/mnemic/issues/37)) ([a8496da](https://github.com/sylver/mnemic/commit/a8496da8c2a3f1b201797581581fe44a3a4b2f84))


### Documentation

* **readme:** Rewrite README for OSS users ([#34](https://github.com/sylver/mnemic/issues/34)) ([8215d07](https://github.com/sylver/mnemic/commit/8215d07b8f8efa987adea5a2a4d702539f3e86e5))
* **types:** Document custom types and add shadow and channel references ([#39](https://github.com/sylver/mnemic/issues/39)) ([cbe5c36](https://github.com/sylver/mnemic/commit/cbe5c363ce6faf476f5a0057fd92d3e8e9f4fdb0))
* **write:** Remove nonexistent --lock-timeout flag mention ([#30](https://github.com/sylver/mnemic/issues/30)) ([4107394](https://github.com/sylver/mnemic/commit/4107394f585d8a9feaea9d0bd740e4a3a482351b))


### Tests

* **cli:** Assert CARGO_PKG_VERSION instead of hardcoded 0.1.0 ([#31](https://github.com/sylver/mnemic/issues/31)) ([f6f1b3c](https://github.com/sylver/mnemic/commit/f6f1b3cd52a9065c6e322ae42b7bc712fc4ba207))
* **skill:** Make types.json snapshot version-agnostic ([#45](https://github.com/sylver/mnemic/issues/45)) ([1c1fc53](https://github.com/sylver/mnemic/commit/1c1fc53423ce72950168021017f815892ac42403))

## [0.1.1](https://github.com/sylver/mnemic/compare/v0.1.0...v0.1.1) (2026-11-26)


### Bug Fixes

* **ci:** Fix release publish GH_REPO and add tag republish dispatch ([#27](https://github.com/sylver/mnemic/issues/27)) ([a0f6bcb](https://github.com/sylver/mnemic/commit/a0f6bcbeb3a98622b7a9faf959082f1a8dae1129))

## 0.1.0 (2026-11-26)


### Features

* **check:** Add --fix for missing id and type ([#14](https://github.com/sylver/mnemic/issues/14)) ([227adf9](https://github.com/sylver/mnemic/commit/227adf96d8f951de1ed71e076f64a18cc6672712))
* **core:** Add check contract, note parser and vault gate ([#4](https://github.com/sylver/mnemic/issues/4)) ([9a2ab73](https://github.com/sylver/mnemic/commit/9a2ab73b27fca96fcd8558f96315eb87749ce208))
* **core:** Add crash-safe vault write lock ([#3](https://github.com/sylver/mnemic/issues/3)) ([3b7df56](https://github.com/sylver/mnemic/commit/3b7df5659dca679bae7af91f687f43c592c581e4))
* **core:** Add type pack, type checks and frontmatter editor ([#5](https://github.com/sylver/mnemic/issues/5)) ([4a898fb](https://github.com/sylver/mnemic/commit/4a898fb008a29f49b465872d9efdb5e3b7105203))
* **core:** Check vault-wide identity, links and hashes ([#8](https://github.com/sylver/mnemic/issues/8)) ([cf346b1](https://github.com/sylver/mnemic/commit/cf346b14b03d433ce06adb2e74e2185ab98c7330))
* **init:** Scaffold a vault without overwriting notes ([#7](https://github.com/sylver/mnemic/issues/7)) ([06532ba](https://github.com/sylver/mnemic/commit/06532ba36244d0ad4d269a68062755185736ccf4))
* **log:** Add mnemic log and confine the vault walk ([#10](https://github.com/sylver/mnemic/issues/10)) ([698534e](https://github.com/sylver/mnemic/commit/698534ec910ad739151baf394ad8f70cecfd4e6e))
* **mv:** Move and rename notes with alias and link rewrites ([#15](https://github.com/sylver/mnemic/issues/15)) ([4104c1c](https://github.com/sylver/mnemic/commit/4104c1c8af47301a126732c786b23e9fe3cd89ef))
* **new:** Create a note from the type template ([#13](https://github.com/sylver/mnemic/issues/13)) ([72736ac](https://github.com/sylver/mnemic/commit/72736acfbf8325a75742ae057aece430121f1164))
* **pack:** Templates and vault type overlays ([#6](https://github.com/sylver/mnemic/issues/6)) ([7e7ac75](https://github.com/sylver/mnemic/commit/7e7ac751c59c9e35b799dd1873e76633985f2244))
* **read:** Add mnemic get and mnemic links ([#9](https://github.com/sylver/mnemic/issues/9)) ([20e6689](https://github.com/sylver/mnemic/commit/20e6689446cbb404faaa6b6776d05ea301186f9f))
* Scaffold cargo workspace, ci and test harness ([#1](https://github.com/sylver/mnemic/issues/1)) ([0e9f93b](https://github.com/sylver/mnemic/commit/0e9f93bcf495293c73fc5eb3f10bd1bede6cf07b))
* **search:** Add keyword search over the vault scan ([#11](https://github.com/sylver/mnemic/issues/11)) ([db33867](https://github.com/sylver/mnemic/commit/db33867f72bf8a5ab76da56022a199f6b702f4c7))


### Documentation

* **contract:** Add init and mv envelopes and require one per command ([#18](https://github.com/sylver/mnemic/issues/18)) ([aef8b8f](https://github.com/sylver/mnemic/commit/aef8b8fcb59e776259a9c26b70ff3a6d49bb8970))
* Rewrite README for the v1 CLI with tests that keep it honest ([#17](https://github.com/sylver/mnemic/issues/17)) ([a3d141e](https://github.com/sylver/mnemic/commit/a3d141e62fdd5db8fbbb873329c22690cc7bb271))


### Tests

* **confined_io:** Exempt sanctioned helpers only in their defining file ([#16](https://github.com/sylver/mnemic/issues/16)) ([c5c7638](https://github.com/sylver/mnemic/commit/c5c763856741b23aaca80c4520d3583b1af88436))
* **core:** Enforce confined vault IO ([#12](https://github.com/sylver/mnemic/issues/12)) ([0aa0514](https://github.com/sylver/mnemic/commit/0aa051482f16ca4c1f7dcd3b7547da1924d0b953))


### Chores

* **release:** Customize release-please changelog and PR format ([#25](https://github.com/sylver/mnemic/issues/25)) ([976a238](https://github.com/sylver/mnemic/commit/976a238f81820102360a4b6f29902f52ade7aa91))
* **release:** Hide default release-please PR footer ([#26](https://github.com/sylver/mnemic/issues/26)) ([f48de46](https://github.com/sylver/mnemic/commit/f48de46a3ca362476e94bcfac7ae182bbea6ecc9))


### Continuous Integration

* Automate version bump, changelog, tag, and artifact publish via release-please ([#21](https://github.com/sylver/mnemic/issues/21)) ([be8a8e0](https://github.com/sylver/mnemic/commit/be8a8e049b0eff33ee2cd18330fb2a29f9341e88))
* Enforce conventional commits and harden release checks ([#20](https://github.com/sylver/mnemic/issues/20)) ([b387d6a](https://github.com/sylver/mnemic/commit/b387d6a52cc5589c48ef7ebccfeeda91b0e112b4))
* Pin GitHub Actions to full commit SHAs ([#22](https://github.com/sylver/mnemic/issues/22)) ([d63e796](https://github.com/sylver/mnemic/commit/d63e796317eeb386c70e0ea6ccbde40a1610dccc))
* **release:** Build macOS arm64 and Linux musl binaries on version tags ([#19](https://github.com/sylver/mnemic/issues/19)) ([726ea4a](https://github.com/sylver/mnemic/commit/726ea4a49aa8a89fdecbfb1a8d22fe0cd8d3f65e))
* Scope release workflow to releases only ([#24](https://github.com/sylver/mnemic/issues/24)) ([8074001](https://github.com/sylver/mnemic/commit/8074001c3190a40c9bb97781b303925b834c70a4))
