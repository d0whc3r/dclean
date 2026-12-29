# Changelog

## [0.7.0](https://github.com/d0whc3r/dclean/compare/v0.6.2...v0.7.0) (2026-12-29)


### Features

* show version in header and title, pick default scan root, improve update feedback, and open Cleanup items in Explorer ([925728d](https://github.com/d0whc3r/dclean/commit/925728df3aee6c5627bf175211220b4ecc65d1bb))

## [0.6.2](https://github.com/d0whc3r/dclean/compare/v0.6.1...v0.6.2) (2026-12-28)


### Bug Fixes

* **desktop:** keep a cleaned row in its place, disabled ([75636cc](https://github.com/d0whc3r/dclean/commit/75636cc8af824c301db3a806e1554daafdf06d3b))

## [0.6.1](https://github.com/d0whc3r/dclean/compare/v0.6.0...v0.6.1) (2026-12-12)


### Bug Fixes

* **desktop:** fit the Cleanup list and inspector to the window height ([a42963e](https://github.com/d0whc3r/dclean/commit/a42963e38c7026de3b0da44776159a3ff1b8958c))

## [0.6.0](https://github.com/d0whc3r/dclean/compare/v0.5.1...v0.6.0) (2026-12-12)


### Features

* **desktop:** check for updates from the native menu and explain read-only macOS launches ([b498136](https://github.com/d0whc3r/dclean/commit/b498136b4932747e7c103bc0db800ded09c67a1d))
* **tui:** install updates with U and restart when ready ([d479eb5](https://github.com/d0whc3r/dclean/commit/d479eb55b1b355b9c0e129dc9c00267be49175b8))

## [0.5.1](https://github.com/d0whc3r/dclean/compare/v0.5.0...v0.5.1) (2026-12-12)


### Bug Fixes

* resolve desktop commands using the macOS login shell PATH ([767d9a0](https://github.com/d0whc3r/dclean/commit/767d9a0b4aa12fb664f02ead6c90910bf85671fb))

## [0.5.0](https://github.com/d0whc3r/dclean/compare/v0.4.0...v0.5.0) (2026-12-12)


### Features

* **desktop:** open a folder with dclean from the Linux file manager ([d6a3bc2](https://github.com/d0whc3r/dclean/commit/d6a3bc2b98a4f43d2b595ff1efad4ad338ad6294)), closes [#126](https://github.com/d0whc3r/dclean/issues/126)
* **explorer:** hatch the cleanable share and add file-count and age modes ([37b3158](https://github.com/d0whc3r/dclean/commit/37b31585e0a83143e2b9cb21724ea4874283242d)), closes [#121](https://github.com/d0whc3r/dclean/issues/121)
* list the mounted volumes in the folder browser and the TUI ([598b3e5](https://github.com/d0whc3r/dclean/commit/598b3e51208c243a862669601d1aa8dc22ff9c9a))
* **release:** publish the dclean-bin AUR package ([6df6c0d](https://github.com/d0whc3r/dclean/commit/6df6c0dfca65eb019ad8bc806792b90cef2bf777)), closes [#127](https://github.com/d0whc3r/dclean/issues/127)
* report stale agent experiments and scratch folders ([69ccac6](https://github.com/d0whc3r/dclean/commit/69ccac632c46e6ba7e1c6017f70ce5fe4f8b3ed5)), closes [#122](https://github.com/d0whc3r/dclean/issues/122)
* **scanner:** keep the mtime of each entry in the tree ([875e9f0](https://github.com/d0whc3r/dclean/commit/875e9f03cd09e8483416ac8ae5cfba4354ee2c6b)), closes [#135](https://github.com/d0whc3r/dclean/issues/135)
* show the free space after the selection for each volume ([57bb8c0](https://github.com/d0whc3r/dclean/commit/57bb8c09e9f84a1e6586674d683db017ba6b0539)), closes [#117](https://github.com/d0whc3r/dclean/issues/117)
* show the last scan of a root at once, then rescan behind it ([d1d3207](https://github.com/d0whc3r/dclean/commit/d1d3207083f42a49273bc050b08fa9ce0f5ade23)), closes [#115](https://github.com/d0whc3r/dclean/issues/115)
* widen a scan to the parent folder and reuse the last subtree ([52c3e8f](https://github.com/d0whc3r/dclean/commit/52c3e8fffdba09107414a3dbca2012ef6f08e38b)), closes [#123](https://github.com/d0whc3r/dclean/issues/123)


### Bug Fixes

* **release:** let the Windows desktop build pass the missing CRT PDB warnings ([3642bd9](https://github.com/d0whc3r/dclean/commit/3642bd97853dfdbadf922d2f59798dd2a940754c))
* **scanner:** count each hardlinked file once at its first path ([1c4f255](https://github.com/d0whc3r/dclean/commit/1c4f255ac0cdc3e297192bce5e829ae0947b1648)), closes [#110](https://github.com/d0whc3r/dclean/issues/110)
* **scanner:** do not cross a bind mount from the same filesystem ([514856a](https://github.com/d0whc3r/dclean/commit/514856ada3f899cb6832a85e36072b81fb495f8c)), closes [#132](https://github.com/d0whc3r/dclean/issues/132)
* **scanner:** the size walk and the duplicate listing skip a bind mount ([2b152a2](https://github.com/d0whc3r/dclean/commit/2b152a295aa23a7658bec1f03157bb1b43c756bc)), closes [#138](https://github.com/d0whc3r/dclean/issues/138)
* the Explorer move to Trash refuses a mount point ([56cc23f](https://github.com/d0whc3r/dclean/commit/56cc23f928d9b8d373cc20b5d0b6df6c7e74a33b)), closes [#136](https://github.com/d0whc3r/dclean/issues/136)
* the Explorer move to Trash uses the deny list of a cleanup ([c443d6b](https://github.com/d0whc3r/dclean/commit/c443d6bcd38f1da10c1cf6bd8a748bf07780ca54)), closes [#133](https://github.com/d0whc3r/dclean/issues/133)


### Performance Improvements

* **scanner:** build the arena with one copy of each node ([bc8e728](https://github.com/d0whc3r/dclean/commit/bc8e7285ad9a3dfffd424c13bb0b04eb4d7f17f8)), closes [#109](https://github.com/d0whc3r/dclean/issues/109)
* **scanner:** keep node names in one shared buffer ([65d0e1a](https://github.com/d0whc3r/dclean/commit/65d0e1aeeaacd7e466adf4e5fd2de9087c4fcaa0)), closes [#114](https://github.com/d0whc3r/dclean/issues/114)
* **scanner:** list each folder with getattrlistbulk on macOS ([856f482](https://github.com/d0whc3r/dclean/commit/856f48285b64334c838a5cb7cf8435cb73ab1d89)), closes [#113](https://github.com/d0whc3r/dclean/issues/113)
* **scanner:** open deep folders one at a time on macOS ([e95738d](https://github.com/d0whc3r/dclean/commit/e95738d58144412a064bc5104f6af021b6096912)), closes [#134](https://github.com/d0whc3r/dclean/issues/134)
* **scanner:** read each entry with statx relative to the folder on Linux ([6fe3aae](https://github.com/d0whc3r/dclean/commit/6fe3aaee20223aa5ff87978160bcfec6f31b85dd)), closes [#111](https://github.com/d0whc3r/dclean/issues/111)
* **scanner:** the size walk and the duplicate listing open deep folders one at a time ([6cee507](https://github.com/d0whc3r/dclean/commit/6cee507596ad34e0decee51219f0fd1d2585ae80)), closes [#139](https://github.com/d0whc3r/dclean/issues/139)

## [0.4.0](https://github.com/d0whc3r/dclean/compare/v0.3.0...v0.4.0) (2026-12-11)


### ⚠ BREAKING CHANGES

* a Linux CLI of v0.3.0 or earlier asks for the x86_64-unknown-linux-gnu file, which the release no longer has, so dclean update fails there. Run install.sh once again to move to the static build.

### Features

* **bench:** add make bench for scan time and peak memory ([ddc19e3](https://github.com/d0whc3r/dclean/commit/ddc19e3701f424ee04a8eccc9217a5c1521e5c04)), closes [#116](https://github.com/d0whc3r/dclean/issues/116)
* copy the selection as a prompt for an agent or as a list of paths ([b985fd0](https://github.com/d0whc3r/dclean/commit/b985fd084547ab08ac7fbf11964ef25fa3455384)), closes [#118](https://github.com/d0whc3r/dclean/issues/118)
* **explorer:** draw nested treemap levels with keyboard focus and folder history ([dec7881](https://github.com/d0whc3r/dclean/commit/dec7881dfde70c9c9fb5537278751e04d2bc4a19)), closes [#120](https://github.com/d0whc3r/dclean/issues/120)
* **install:** add --uninstall and warn when another dclean comes first on PATH ([8c40662](https://github.com/d0whc3r/dclean/commit/8c406620920870cf3b6495c8d7e8756fe020aab7)), closes [#125](https://github.com/d0whc3r/dclean/issues/125)
* refuse a candidate that is a mount point or holds one ([d9ad6d8](https://github.com/d0whc3r/dclean/commit/d9ad6d80a17a2a864f4c8033a8773be0b41c3f96)), closes [#106](https://github.com/d0whc3r/dclean/issues/106)
* refuse protected paths in rule checks and before each cleanup ([c0dd985](https://github.com/d0whc3r/dclean/commit/c0dd985484dfbf4d4a5dc93ca21e88ce2e967380)), closes [#107](https://github.com/d0whc3r/dclean/issues/107)
* **rules:** report Syncthing versions, microsandbox layers, and macOS logs ([665d5f5](https://github.com/d0whc3r/dclean/commit/665d5f5af2dae69b6c4ca375ddb28cae1a3eba93)), closes [#128](https://github.com/d0whc3r/dclean/issues/128)
* ship a static musl build of the Linux CLI ([5f6acb8](https://github.com/d0whc3r/dclean/commit/5f6acb877d035c55533b7292571950a8f766d6ee)), closes [#124](https://github.com/d0whc3r/dclean/issues/124)
* show the Git state of a checkout before it goes to the Trash ([50bc6f2](https://github.com/d0whc3r/dclean/commit/50bc6f24417c55a4018ac105917df962db5bc463)), closes [#119](https://github.com/d0whc3r/dclean/issues/119)
* support Windows x64 and ship one release file for each platform ([f23d5fe](https://github.com/d0whc3r/dclean/commit/f23d5fe146f5e1fe551f3f894a767c0c4c4305e9))


### Bug Fixes

* **deps:** update dependency astro to v7.5.1 ([#95](https://github.com/d0whc3r/dclean/issues/95)) ([d985b74](https://github.com/d0whc3r/dclean/commit/d985b748a18c71f8188558a5f9ce4ff6ee3f4d99))
* **deps:** update rust crate windows-sys to 0.101 ([#131](https://github.com/d0whc3r/dclean/issues/131)) ([bcafb44](https://github.com/d0whc3r/dclean/commit/bcafb446fb56bb6d4f94b78cb16889b93af90573))
* keep permanent delete on one filesystem without a second path lookup ([dff60cd](https://github.com/d0whc3r/dclean/commit/dff60cd43da77d266886a05114cf40b950acdbee)), closes [#105](https://github.com/d0whc3r/dclean/issues/105)
* run no program from a scanned repository in git commands ([f522c3c](https://github.com/d0whc3r/dclean/commit/f522c3ca159f8718bfb9e3e8baaf0d4ffcf12a14)), closes [#104](https://github.com/d0whc3r/dclean/issues/104)

## [0.3.0](https://github.com/d0whc3r/dclean/compare/v0.2.0...v0.3.0) (2026-12-11)


### Features

* **docs:** redesign the docs site, add guides for each tab, and link the docs from every client ([679280f](https://github.com/d0whc3r/dclean/commit/679280f0a7cb1a13373b4b1312829c12c491297b))
* update dclean in the background and offer a restart in each client ([679280f](https://github.com/d0whc3r/dclean/commit/679280f0a7cb1a13373b4b1312829c12c491297b))


### Bug Fixes

* **deps:** keep rusqlite at 0.43, the version rusqlite_migration 2.9 needs ([fb2c852](https://github.com/d0whc3r/dclean/commit/fb2c852ba71ff3e2c5cb3b1398a348a7ec58aba0))
* **deps:** override css-what to 8.1.0 for its three advisories ([ccda772](https://github.com/d0whc3r/dclean/commit/ccda7723a5f3f589d34e7b1ab78b515319e4d2c5))
* **deps:** update rust crate rusqlite to 0.44 ([#96](https://github.com/d0whc3r/dclean/issues/96)) ([33e2c3f](https://github.com/d0whc3r/dclean/commit/33e2c3fa2a0ed60b2408e4d38ca66c06c941686d))

## [0.2.0](https://github.com/d0whc3r/dclean/compare/v0.1.0...v0.2.0) (2026-12-10)


### ⚠ BREAKING CHANGES

* `rules --json`, `history --json`, `apps list --json`, and `rules add --json` print an object with the list under `rules`, `history`, `apps`, or `ids`. `clean --dry-run --json` prints the plan itself (`schema_version`, `total_bytes`, `items`). The MCP tools list_caches, list_rules, list_apps, and uninstall return the list under a key.

### Features

* act on findings from the Explorer ([bed8365](https://github.com/d0whc3r/dclean/commit/bed8365f335a4e1f43c7dd7e31ea8544154bc6da)), closes [#71](https://github.com/d0whc3r/dclean/issues/71)
* add a light theme that follows the system, with a System, Light, and Dark switch ([a318640](https://github.com/d0whc3r/dclean/commit/a318640fa1148c199cf9df8e78e03b8c7e363f16)), closes [#83](https://github.com/d0whc3r/dclean/issues/83)
* **app:** apps and uninstall jobs in the app, the transports, and the MCP server ([2fc4e9c](https://github.com/d0whc3r/dclean/commit/2fc4e9c1da2439f6dfd6f38928d305ea8ec2d228)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **app:** disk meter through statvfs with live refresh ([06944fa](https://github.com/d0whc3r/dclean/commit/06944fa1969046814382003bade1131592897ed2)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **app:** job registry with queue, overlap guard, cancel, and job events ([d9e7108](https://github.com/d0whc3r/dclean/commit/d9e71080624fc455d7e94a174dbcda8adc3e4c47)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **app:** persistent history in SQLite with filters and scan snapshots ([bf9b6fd](https://github.com/d0whc3r/dclean/commit/bf9b6fd682ac8a4b755fef13858b0d03cae0903c)), closes [#11](https://github.com/d0whc3r/dclean/issues/11) [#9](https://github.com/d0whc3r/dclean/issues/9)
* **apps:** app sizes, ownership scopes, system protection, and richer Apps views ([2b28eb3](https://github.com/d0whc3r/dclean/commit/2b28eb3c2cd72ecc4ea66336840a574f54bdaa0a)), closes [#24](https://github.com/d0whc3r/dclean/issues/24)
* **apps:** detect apps and leftovers, plan and run an uninstall ([75e5c75](https://github.com/d0whc3r/dclean/commit/75e5c75c68c6f4ceebbb7f3135dd32f29bd2f85b)), closes [#11](https://github.com/d0whc3r/dclean/issues/11) [#9](https://github.com/d0whc3r/dclean/issues/9)
* **cli:** clean --jobs through the job registry ([7830e95](https://github.com/d0whc3r/dclean/commit/7830e95ff587eaa7c9b6ccf377212b8aef0a3ee6)), closes [#9](https://github.com/d0whc3r/dclean/issues/9)
* **cli:** hidden completions and man subcommands ([d04a7a6](https://github.com/d0whc3r/dclean/commit/d04a7a6543e92d8fb7a5df37baacb332e5af4b32))
* **cli:** parity with the UI and --json output ([879f87d](https://github.com/d0whc3r/dclean/commit/879f87d70b51dad0959d26848886151e805bb173)), closes [#9](https://github.com/d0whc3r/dclean/issues/9)
* compare a scan with the previous scan by ecosystem and project ([25d4722](https://github.com/d0whc3r/dclean/commit/25d47224c59c5bbcf4b779465aed511fffc05af7)), closes [#38](https://github.com/d0whc3r/dclean/issues/38) [#39](https://github.com/d0whc3r/dclean/issues/39)
* consistent table filters with a stable size ([5618286](https://github.com/d0whc3r/dclean/commit/5618286220d582d543d0a9f77df8c9a2f5a22755)), closes [#67](https://github.com/d0whc3r/dclean/issues/67)
* detect groups of duplicate content ([da42e28](https://github.com/d0whc3r/dclean/commit/da42e285e50a69da93a1fc6ba6273f4f0a820103)), closes [#43](https://github.com/d0whc3r/dclean/issues/43)
* document clean commands and record their command and safety in history ([0cceddd](https://github.com/d0whc3r/dclean/commit/0cceddd8e5cd648ab7b2a662118f8eff5b26ac52))
* drill-down links, Analysis charts with tooltips, dclean analysis, and TUI overview ([57341fd](https://github.com/d0whc3r/dclean/commit/57341fde491d81322ceb4574e857d5f6c34a07c7)), closes [#20](https://github.com/d0whc3r/dclean/issues/20)
* explain snapshot and cloud-storage effects on disk totals ([e67861d](https://github.com/d0whc3r/dclean/commit/e67861db02496a42b2d6b77a13b264cd85d082b5)), closes [#44](https://github.com/d0whc3r/dclean/issues/44)
* export a scan and reopen it read-only ([67fb34a](https://github.com/d0whc3r/dclean/commit/67fb34a3d06150a274465d37bd2439f5e301bad7)), closes [#57](https://github.com/d0whc3r/dclean/issues/57)
* find finished Git worktrees and clean them when their work is integrated ([02646b1](https://github.com/d0whc3r/dclean/commit/02646b129b3237e79cfa454bce5c198db8802460)), closes [#79](https://github.com/d0whc3r/dclean/issues/79)
* find the package manager that owns each app on macOS and Linux ([820056a](https://github.com/d0whc3r/dclean/commit/820056ac13695e9a3c8b01a21fb4ca7a6c143651)), closes [#48](https://github.com/d0whc3r/dclean/issues/48)
* group project artifacts by Git repository and linked worktree ([24d8bee](https://github.com/d0whc3r/dclean/commit/24d8bee2d5da125a8523a5bdd9222c3db85b31e7)), closes [#69](https://github.com/d0whc3r/dclean/issues/69)
* guard Git-tracked and busy project artifacts before cleanup ([8b87357](https://github.com/d0whc3r/dclean/commit/8b87357cc2fa88428dd8f4546cce8c31af95fe95)), closes [#52](https://github.com/d0whc3r/dclean/issues/52)
* guide the MCP setup for many clients ([2de3288](https://github.com/d0whc3r/dclean/commit/2de328841100d93a657b51bb42d807b2811c9df3)), closes [#75](https://github.com/d0whc3r/dclean/issues/75)
* guided rule creation, zero-match notes, and rule export ([427a8d5](https://github.com/d0whc3r/dclean/commit/427a8d560585df169fa851421677314ab60617cd)), closes [#50](https://github.com/d0whc3r/dclean/issues/50)
* import rule TOML files from disk and validate them first ([1e80bb9](https://github.com/d0whc3r/dclean/commit/1e80bb9cab433a1b4c895b034860223b9d92f63d)), closes [#66](https://github.com/d0whc3r/dclean/issues/66)
* initial dclean workspace with core, CLI, MCP server and GPUI app ([d38f445](https://github.com/d0whc3r/dclean/commit/d38f4455d80f3f9e1f3fe5f2a2ea345e60b6028c))
* install the CLI with curl ([7138a91](https://github.com/d0whc3r/dclean/commit/7138a9121cbff813281cc0d4f7964b264769cb24))
* keep reference folders out of duplicate cleanup ([8dbacc4](https://github.com/d0whc3r/dclean/commit/8dbacc4b853bd9f73e790990b73e5e1c62252452)), closes [#56](https://github.com/d0whc3r/dclean/issues/56)
* live reclaimable totals, disk meter, and cleanup grouping ([efd792d](https://github.com/d0whc3r/dclean/commit/efd792d037a3e01d7bf61b2896534f59a0541dc2))
* load shared rule packages from folders ([a2e059a](https://github.com/d0whc3r/dclean/commit/a2e059a7382a1507374120c3391815bd634204fa)), closes [#45](https://github.com/d0whc3r/dclean/issues/45)
* make every section responsive, with tables that adapt to the width ([2c6737e](https://github.com/d0whc3r/dclean/commit/2c6737e388d831ddc67bb1eef51e0317c34e4185)), closes [#77](https://github.com/d0whc3r/dclean/issues/77)
* manage history.db schema changes with migrations and a .bak copy ([eb3d0db](https://github.com/d0whc3r/dclean/commit/eb3d0db688e136c80731ba3316e549b00a433a6c)), closes [#87](https://github.com/d0whc3r/dclean/issues/87)
* manage protected and ignored paths in their own view ([befe60b](https://github.com/d0whc3r/dclean/commit/befe60b1dacb841f6c94cc9e65f0d2c961e9869b)), closes [#60](https://github.com/d0whc3r/dclean/issues/60)
* manage rules: origin, create, edit, test, delete, approve, import, export ([272e729](https://github.com/d0whc3r/dclean/commit/272e7293fe5c054801282e3981de93a281e724c8)), closes [#26](https://github.com/d0whc3r/dclean/issues/26)
* measure the Trash, count it as reclaimable, and empty it ([f1834b1](https://github.com/d0whc3r/dclean/commit/f1834b18255682f4082b2157ef67761141efd221)), closes [#23](https://github.com/d0whc3r/dclean/issues/23)
* offer saved scan roots in the scope picker ([a9fab2e](https://github.com/d0whc3r/dclean/commit/a9fab2ebde2dc4d19ee7fb57c427959ed0de4909)), closes [#55](https://github.com/d0whc3r/dclean/issues/55)
* pause a duplicate search and resume it later ([c34d86e](https://github.com/d0whc3r/dclean/commit/c34d86ed14cf73c2221a9f90b77d2f1109762e1d)), closes [#62](https://github.com/d0whc3r/dclean/issues/62)
* pick the scan folder from the working directory or a likely project folder ([e8d0872](https://github.com/d0whc3r/dclean/commit/e8d08721094f345863d4a2ece19459e1a303762d))
* read the installed apps in the background with progress ([4c1a23b](https://github.com/d0whc3r/dclean/commit/4c1a23b61d0b6f8e601c2e77c6234c8b8eb9363c)), closes [#64](https://github.com/d0whc3r/dclean/issues/64)
* read-only storage growth alerts ([ff4adc1](https://github.com/d0whc3r/dclean/commit/ff4adc170779da428b9b7cf04bfe226cf6fff922)), closes [#40](https://github.com/d0whc3r/dclean/issues/40)
* recursive and richer glob patterns in rule paths ([244a669](https://github.com/d0whc3r/dclean/commit/244a669d7a9bb11086c3b629485659ed89101afd)), closes [#51](https://github.com/d0whc3r/dclean/issues/51)
* redesign the Analysis section around findings ([a90885a](https://github.com/d0whc3r/dclean/commit/a90885a459bc27169439f29b2c10fc6865225738)), closes [#74](https://github.com/d0whc3r/dclean/issues/74)
* remove one item of a tool cache, and list and trash any folder in the Explorer ([c276472](https://github.com/d0whc3r/dclean/commit/c27647207483c079b355e791a332dd18690cd838))
* report leftovers of apps removed outside dclean on macOS ([11a1071](https://github.com/d0whc3r/dclean/commit/11a1071443cd497198aac0d62d3c601de4eb0eb4)), closes [#58](https://github.com/d0whc3r/dclean/issues/58)
* report unreadable paths and mark an incomplete scan ([3de1ff6](https://github.com/d0whc3r/dclean/commit/3de1ff68c395ab268d5781fa4d075f5c8745c2fc)), closes [#42](https://github.com/d0whc3r/dclean/issues/42)
* report virtualization data and accept XDG roots in rule paths ([f85ab6e](https://github.com/d0whc3r/dclean/commit/f85ab6ed79b5404510cea29ee88639ba4afef960))
* review Xcode DeviceSupport by version and keep the newest ([e89bdb6](https://github.com/d0whc3r/dclean/commit/e89bdb6541089132290f125b570a30a2ca161311)), closes [#54](https://github.com/d0whc3r/dclean/issues/54)
* **rules:** AI tool leftovers, path globs, keep_newest, and file paths in global rules ([e472182](https://github.com/d0whc3r/dclean/commit/e472182dcd2ec1df5c692e7b14d15c295e371f9d))
* **rules:** CACHEDIR.TAG, min age and size, git worktrees, command-only and research rules ([749344b](https://github.com/d0whc3r/dclean/commit/749344bf3a0bb866d6dc1cc170ab7296d4ca3158)), closes [#8](https://github.com/d0whc3r/dclean/issues/8)
* scheduled read-only storage reports ([d2a7591](https://github.com/d0whc3r/dclean/commit/d2a759192790c2c5741d379fb95c4f4584fdfe1d)), closes [#46](https://github.com/d0whc3r/dclean/issues/46)
* self-update for the CLI and the desktop app from GitHub releases ([b842fbe](https://github.com/d0whc3r/dclean/commit/b842fbe18056750b097908eb536446bc72ed1319))
* show a scan result in its folder ([165172c](https://github.com/d0whc3r/dclean/commit/165172c9d8b67201c8190714f589c7c25cd153e9)), closes [#41](https://github.com/d0whc3r/dclean/issues/41)
* show an incomplete app size on the app itself, in a quiet form ([e4e61d7](https://github.com/d0whc3r/dclean/commit/e4e61d70ad326601079d0247a5adcd0761057914)), closes [#73](https://github.com/d0whc3r/dclean/issues/73)
* show Docker-reported storage and reclaimable estimates ([06f2515](https://github.com/d0whc3r/dclean/commit/06f25150d31f602a5cd2085921f8a5cb746a8d27)), closes [#53](https://github.com/d0whc3r/dclean/issues/53)
* show duplicate search progress and group the results ([a843c2e](https://github.com/d0whc3r/dclean/commit/a843c2eb24c32ff271e5118de332a567cadc6ba0)), closes [#63](https://github.com/d0whc3r/dclean/issues/63)
* show every local container engine in the Tool caches list ([5a006eb](https://github.com/d0whc3r/dclean/commit/5a006ebae5e5853080fdf1522264e246e19a1dac)), closes [#70](https://github.com/d0whc3r/dclean/issues/70)
* show logical size, disk usage, and reclaimable space ([bb34902](https://github.com/d0whc3r/dclean/commit/bb349024e8a3320ed088cf107a45ebc9b950b5e6)), closes [#32](https://github.com/d0whc3r/dclean/issues/32)
* show MCP status, usage, and settings in the UI and the TUI ([3764ee8](https://github.com/d0whc3r/dclean/commit/3764ee814ab847a231e2bafefc75fa354823c201)), closes [#68](https://github.com/d0whc3r/dclean/issues/68)
* show rule details: what a rule matches, its sources, and what the last scan found ([4b28bbf](https://github.com/d0whc3r/dclean/commit/4b28bbf7659a788e4fd246603a8cb618c12f13b0)), closes [#76](https://github.com/d0whc3r/dclean/issues/76)
* show scan phases, speed, and elapsed time ([ca07fb4](https://github.com/d0whc3r/dclean/commit/ca07fb467b278b6d115451c151901e842a33a989)), closes [#65](https://github.com/d0whc3r/dclean/issues/65)
* split the built-in rules by ecosystem and load external rule files ([1189ded](https://github.com/d0whc3r/dclean/commit/1189deda6196414c780d6f59d2245d5eeaf5687a)), closes [#49](https://github.com/d0whc3r/dclean/issues/49)
* stable JSON errors and exit codes for launcher integrations ([f83fb7d](https://github.com/d0whc3r/dclean/commit/f83fb7d97cb0cde08b8374e34186ce3ec3038997)), closes [#47](https://github.com/d0whc3r/dclean/issues/47)
* stream scan results while the scan continues ([fdf017e](https://github.com/d0whc3r/dclean/commit/fdf017e056bdac39fe601fa0826ab5939ea6e8f3)), closes [#36](https://github.com/d0whc3r/dclean/issues/36)
* tables fill the window height instead of scrolling the page ([1c0d936](https://github.com/d0whc3r/dclean/commit/1c0d936a66a29d8c891cc4063af90fa0383e4757))
* Tauri desktop app and web UI on shadcn with Base UI ([73031f9](https://github.com/d0whc3r/dclean/commit/73031f9b6f1bd266471df1892a857bb7ed995d25))
* **tui:** dclean tui, a terminal UI with ratatui ([9a8828e](https://github.com/d0whc3r/dclean/commit/9a8828ef34da1eee56d080bfa5247bd3545c6fc4))
* **ui:** add the dclean logo, the desktop icons, and the favicons ([c2bb7c0](https://github.com/d0whc3r/dclean/commit/c2bb7c0508c2c12ef37c6d9667df67621c5043e1))
* **ui:** Analysis section with history and snapshot charts ([11a8e7e](https://github.com/d0whc3r/dclean/commit/11a8e7e1e3ca760fee2bbaafa8372fbb9a83be72)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **ui:** Apps section with uninstall plans as jobs, and an Explorer link to Apps ([cc5cefb](https://github.com/d0whc3r/dclean/commit/cc5cefb1f805772e96e42b8888d4ee48bcdb84ad)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **ui:** cleanups as jobs with row state, a jobs panel, and Explorer actions ([16219cd](https://github.com/d0whc3r/dclean/commit/16219cd3356ee3ac893506c01e8145bbc2ff603f)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **ui:** DataTable on TanStack Table and Virtual for every table ([4c0553b](https://github.com/d0whc3r/dclean/commit/4c0553b121a376cb03011d262078fa4e4084bd31)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **ui:** pick the scan folder with the native dialog or a folder browser ([2073f91](https://github.com/d0whc3r/dclean/commit/2073f91201ad3710557aee1b181176de1ceeaa0a)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **ui:** redesign the tables, Cleanup, and the empty states ([3387215](https://github.com/d0whc3r/dclean/commit/3387215da5cdb44cffd7b3a83a98bcfa5e60af89))
* **ui:** show found and other rules as tabs in one card ([ddf4645](https://github.com/d0whc3r/dclean/commit/ddf4645fb271b5a31adc87f0218e03c0d484e201))
* **ui:** sticky tabs, rules found on this machine, and a non-blocking rule switch ([f63c6f0](https://github.com/d0whc3r/dclean/commit/f63c6f027d9f43ae41c02648aa77c02734f95bcd))
* **ui:** tables on the stock TanStack Table features ([1df6204](https://github.com/d0whc3r/dclean/commit/1df620457642e6417a6bfe38227ca064fa064b72)), closes [#17](https://github.com/d0whc3r/dclean/issues/17)
* undo Protect and Ignore from the confirmation ([0b9f973](https://github.com/d0whc3r/dclean/commit/0b9f973da1aafe2a65bfacb49d313d398aa3a309)), closes [#59](https://github.com/d0whc3r/dclean/issues/59)
* update every size after a cleanup job ([469a2e0](https://github.com/d0whc3r/dclean/commit/469a2e0f9ad84e28ed979f3587e9fdce8d053241)), closes [#72](https://github.com/d0whc3r/dclean/issues/72)
* validate the built-in rules and turn on the verified ones ([9868068](https://github.com/d0whc3r/dclean/commit/986806813aca5159a207340c048b738766f1ea50)), closes [#61](https://github.com/d0whc3r/dclean/issues/61)
* versioned JSON documents and one cleanup plan for the CLI and MCP ([5004b25](https://github.com/d0whc3r/dclean/commit/5004b25eb1d424429b840f60c8738bc9d530d2d4)), closes [#34](https://github.com/d0whc3r/dclean/issues/34) [#37](https://github.com/d0whc3r/dclean/issues/37)


### Bug Fixes

* **core:** candidate_at applies min_size and min_age_days, and the docs follow the new CLI and MCP tools ([7e32f60](https://github.com/d0whc3r/dclean/commit/7e32f60946e600c9783a8bb06b6af0cc56e24089))
* **core:** one Trash move at a time ([d9df2ff](https://github.com/d0whc3r/dclean/commit/d9df2fff2cac7576b95ba830cf336d10354ed9fc)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)
* **deps:** update @tanstack/react-virtual, starlight-links-validator, @types/node, rmcp, and release-please-action ([7b941cb](https://github.com/d0whc3r/dclean/commit/7b941cbd6150c9f5c8327370482511d789945e87))
* **deps:** update rust crate getrandom to 0.4 ([ad4dd3b](https://github.com/d0whc3r/dclean/commit/ad4dd3b8788e21ab89221a87ee2af8a9cd4abbd1))
* **deps:** update rust crate sha2 to 0.11 ([bf9c1e9](https://github.com/d0whc3r/dclean/commit/bf9c1e96f7e93b1cebc53120ee9dbefebca626b0)), closes [#31](https://github.com/d0whc3r/dclean/issues/31)
* **deps:** update specta, specta-typescript, tauri-specta, and release-please-action ([880547c](https://github.com/d0whc3r/dclean/commit/880547c5fcef68c83d68ab5bd9d77d8c48b55318))
* **deps:** update the yanked serde 1.0.229 to 1.0.230 ([32224a4](https://github.com/d0whc3r/dclean/commit/32224a4a78c088e4c372bf9d2bf774b8c23692e7))
* **docs:** strip trailing spaces from the CLI help, so docs-cli-check matches the formatted page ([6cfc6c7](https://github.com/d0whc3r/dclean/commit/6cfc6c78089d42701e172551b4215aea185f8f06))
* drop an emptied folder from the candidates on ext4 ([191d251](https://github.com/d0whc3r/dclean/commit/191d251d7171459e2345aab8f35ae81beea62232))
* filter control characters in CLI and TUI output ([d1c9833](https://github.com/d0whc3r/dclean/commit/d1c98333bc39cbe76d1bc88a8603552c3f135da7)), closes [#82](https://github.com/d0whc3r/dclean/issues/82)
* keep docs_url when the rule editor saves a rule ([32563fb](https://github.com/d0whc3r/dclean/commit/32563fb41beefe5de2b82cb185301c67e9a96307)), closes [#81](https://github.com/d0whc3r/dclean/issues/81)
* keep the section tab active while its page changes the URL search ([602e4c6](https://github.com/d0whc3r/dclean/commit/602e4c6033e8085f7cff0b1e8e6fda423347d89f))
* make Stop and Rescan end a scan at once ([3aaa778](https://github.com/d0whc3r/dclean/commit/3aaa77899092b584d490c47d96d772967ce41030)), closes [#78](https://github.com/d0whc3r/dclean/issues/78)
* **server:** send a state snapshot on connect and after lag ([4b14650](https://github.com/d0whc3r/dclean/commit/4b146500cd61b2fe46bec499e2e9a0da3a592676)), closes [#6](https://github.com/d0whc3r/dclean/issues/6)
* stop every command of a scan and keep a scan off the shared pool ([a4d5335](https://github.com/d0whc3r/dclean/commit/a4d5335aea15298926f9df21d0fddc16ed44b485)), closes [#80](https://github.com/d0whc3r/dclean/issues/80)
* **test:** accept the folder blocks of ext4 in the freed bytes of a clean ([32091e7](https://github.com/d0whc3r/dclean/commit/32091e7c17debc118356dd0eb594817fc49859b7))
* **test:** ignore host caches and stale scan events in the Linux tests ([7d2f9c8](https://github.com/d0whc3r/dclean/commit/7d2f9c8f5d9e0f46356e442361ea83aa6ebb14af))
* **test:** make the Rust tests independent of ext4 inode reuse and the runner HOME ([128d4c6](https://github.com/d0whc3r/dclean/commit/128d4c6f60c7a98b30a661f70d804f55bbc70e9a))
* **ui:** fit the Apps table in its card, with the kind under the name and one-line paths ([e91d82f](https://github.com/d0whc3r/dclean/commit/e91d82fec4a6ca8f376b4a5f2dca8a6392bedc46))
* **ui:** keep Clear filters in place and a long app name inside its cell ([56a291b](https://github.com/d0whc3r/dclean/commit/56a291b33cb78def345458ebe8427aec892d686b))
* **ui:** keep the sticky header and the selection bar below popovers and dialogs ([4acaec8](https://github.com/d0whc3r/dclean/commit/4acaec81544c675fca6d0f9b9bec81dc3c1383ab))
* **ui:** label uninstall jobs in the row state ([2fb989b](https://github.com/d0whc3r/dclean/commit/2fb989bb506057119eac67be31462d9c3b63c9a5)), closes [#11](https://github.com/d0whc3r/dclean/issues/11)


### Performance Improvements

* **app:** keep IO out of the state lock and cache caches per scan ([62aecd0](https://github.com/d0whc3r/dclean/commit/62aecd0697097513d5455098e3fa6c9c2d3ce2dd)), closes [#5](https://github.com/d0whc3r/dclean/issues/5)
* **ui:** split the main chunk below 500 KB ([1e5d7c6](https://github.com/d0whc3r/dclean/commit/1e5d7c6373b648d9fd288c56a51b37ff4e6cced4)), closes [#10](https://github.com/d0whc3r/dclean/issues/10)

## Changelog
