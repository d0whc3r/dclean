# AGENTS.md

`dclean` finds and cleans developer caches and build artifacts on macOS, Linux, and Windows. It is a monorepo: a Rust workspace for the core, the CLI, and the desktop shell, and a pnpm workspace for the React UI. The same UI runs in the Tauri desktop app and in the browser through `dclean web`.

## Where changes go

| Change | Files |
| --- | --- |
| A built-in cleanup rule | `crates/core/src/rules/<ecosystem>.toml`, with its `[rule.disposition]`, or with `enabled = false` and an `off_reason` until an official page confirms it. `crates/core/src/rules/README.md` lists the fields. A new ecosystem file also goes in `BUILTIN_FILES` in `crates/core/src/rules.rs`. |
| An operation of the UI | A method in `crates/app/src/`, a Tauri command in `apps/desktop/src-tauri/src/lib.rs`, an HTTP route in `crates/server/src/lib.rs`, a method in `packages/api/src/client.ts`, and its contract in `docs/api.md`. `cargo test -p dclean-desktop` then writes `packages/api/src/bindings.ts`. |
| A CLI command | A variant of the `Command` enum and its match arm in `crates/cli/src/main.rs`, or a module in `crates/cli/src/` for a larger command, over `dclean-app`. Then run `make docs-cli`. |
| An MCP tool | A `#[tool]` method in `crates/mcp/src/lib.rs`, and its row in `apps/docs/src/content/docs/reference/mcp.md`. |
| An MCP client | The table of clients in `crates/app/src/mcp_clients.rs`, which `dclean mcp setup`, the MCP tab, and `reference/mcp-clients.md` use. Then run `make docs-mcp`. |
| The schema of `history.db` | A new `M::up` at the end of `MIGRATIONS` in `crates/app/src/history.rs`. |
| A release file | `.github/workflows/release-build.yml` builds the files. The `updater` job in `.github/workflows/release.yml` signs them and writes `latest.json`. |
| A docs page | `apps/docs/src/content/docs/<section>/<page>.md` or `.mdx`. The sidebar in `apps/docs/astro.config.mjs` has one autogenerate entry for each section folder, so a new folder needs an entry there. `make docs-cli` writes `reference/cli.md` and `make docs-mcp` writes `reference/mcp-clients.md`; never edit those two by hand. |
| A view of the UI | `apps/desktop/src/routes/<view>.tsx` and `apps/desktop/src/features/<view>/`, with the shared components of `packages/ui`. Use the `dclean-ui-design` skill. |
| The TUI | `crates/tui/src/`: `model.rs` holds the state, its updates, and the key map, and `ui.rs` draws it. `overview.rs`, `rules.rs`, `apps.rs`, `mcp.rs`, and `worktrees.rs` hold the actions of their tab. A new key also goes in the hint line and the `?` help of `ui.rs`, and in `apps/docs/src/content/docs/reference/tui-keys.md`. |
| A platform difference | `crates/core/src/fsmeta.rs` for the file identity, the device, and the disk size, and `crates/core/src/shell.rs` for the shell of a rule command (`sh` or PowerShell). Check the Windows build with `make lint-rust-windows`, which uses cargo-xwin. |

## Rules

- Keep memory use low, because the scan holds millions of nodes and each byte per node counts.
- The scanner does not follow symlinks and does not cross mount points. It counts a hardlinked file once, by `(dev, ino)`. These rules exist so that the scan stays on one filesystem and counts each byte on disk once. A symlink can point outside the scanned folder, or back into it, so following it would count the bytes of another folder or loop.
- Deletion is the dangerous path. Move to the trash by default, so that the user can restore the folder. Check `dev` and `ino` again before you delete, and never follow symlinks, because the folder can change, be replaced, or become a symlink after the scan. Prefer the official clean command of a tool (for example `cargo clean`) when a rule has one, because the tool knows what it can remove: `pnpm store prune` removes only the unused packages.
- `dclean web` listens on 127.0.0.1 only and needs its session token. Keep the Host check. These rules exist so that other machines cannot connect and a web page cannot reach the API through DNS rebinding.
- In `src/rules/`, a rule with a `[rule.disposition]` table is checked against the official documentation of its tool; the paths and clean commands of the other rules are not yet. Check a rule, and record its disposition, before you switch it on or enable deletion for it, so that a cleanup removes only the paths and the scope that the official documentation names. A rule for persistent data, such as a VM disk, only reports: `command_only = true` with no `clean_cmd`, because that data does not come back after a cleanup. Its `[[rule.items]]` tables let the user remove one item, such as one VM, after a confirmation in the UI; the MCP server never does.
- Use the `ratatui-tui` skill for a terminal UI, because the TUI follows The Elm Architecture of `crates/tui/src/model.rs`, which the skill describes.
- Use the `rust-best-practices` skill for Rust, so that the Rust code follows one set of conventions for ownership, errors, and tests.
- Never edit a migration in `MIGRATIONS` that a release applied, because a file that already has its version in `user_version` never runs it again.
- Mark a deliberate shortcut with a `ponytail:` comment that names its limit and the upgrade path, so that a later change can find it, as issue #114 found the node names in `tree.rs`.

## Layout

- `crates/core` (`dclean-core`): the scanner, the disk usage tree, the cleanup rules, the config, and cleanup. It has no UI code.
  - `src/tree.rs`: a parallel scan that builds a flat arena of nodes in pre-order. The subtree of node `i` is `i..=i + descendants`.
  - `src/rules.rs` and `src/rules/<ecosystem>.toml`: the built-in rules, one file for each ecosystem. A project rule matches an artifact directory next to a marker file. A global rule names a cache path.
  - `src/config.rs` and `src/clean.rs`.
- `crates/app` (`dclean-app`): every operation of the UI, once, also used by the CLI and the MCP server. `docs/api.md` is the contract. `src/ipc.rs` is the socket protocol of the MCP `gui_*` tools.
- `crates/apps` (`dclean-apps`): the installed apps (macOS bundles, Linux desktop entries), their leftovers with a confidence level, the dry-run plan of an uninstall, and its move to the Trash.
- `crates/server` (`dclean-server`): the HTTP transport of `dclean-app` for `dclean web`, with the built UI embedded.
- `crates/tui` (`dclean-tui`): the terminal UI of `dclean tui`, with ratatui. It links `dclean-app` in process.
- `crates/cli` (`dclean` binary): `scan`, `clean`, `caches`, `rules`, `history`, `analysis`, `df`, `diff`, `alerts`, `report`, `schedule`, `duplicates`, `worktrees`, `trash`, `config`, `web`, `tui`, `mcp`, `apps`, `update`, `completions`, and `man`, over `dclean-app`.
- `crates/mcp` (`dclean-mcp`): the MCP stdio server that `dclean mcp` starts.
- `apps/desktop` (`@dclean/desktop`): the React UI (`src/`) and the Tauri shell (`src-tauri/`, package `dclean-desktop`), the Tauri transport of `dclean-app`.
- `packages/api` (`@dclean/api`): the UI client. `src/bindings.ts` is generated by tauri-specta (`cargo test -p dclean-desktop`); never edit it. `src/client.ts` picks Tauri or HTTP at run time.
- `packages/ui` (`@dclean/ui`): the shared UI components.
- `apps/docs` (`@dclean/docs`): the docs site and landing page, with Astro Starlight. The Quality workflow fails when its CLI reference is stale.
- `apps/desktop/src-tauri/icons/app-icon.svg` is the master of the logo; `pnpm tauri icon` in `apps/desktop` makes the desktop icons from it.

The CLI must not depend on Tauri or on GUI system libraries.

## Commands

Run `make help` for the full list.

```sh
make install      # pnpm install --frozen-lockfile
make dev          # the desktop app with Tauri
make web          # build the UI and start `dclean web`
make cli ARGS="scan ~/projects"
make check        # formatting, oxlint, clippy, and TypeScript
make e2e          # the Playwright journeys on `dclean web`; docs/testing.md has the seams
make bench        # scan the default, deep, and flat fixture trees; prints wall time, CPU time, and peak memory
make ci           # the same checks as the Quality workflow
make test-mounts  # the scan, trash, and delete tests on real mounts, Linux only
```

## Config and MCP

The config is in `$XDG_CONFIG_HOME/dclean`, or else `~/.config/dclean` (`%USERPROFILE%\.config\dclean` on Windows). `dclean config init` writes `config.toml` with comments and an empty `rules.d/`. A rule file in `rules.d/*.toml` adds a rule, replaces a built-in rule with the same `id`, or switches it off with `enabled = false`.

The MCP server starts only when `[mcp] enabled = true`. It can read, propose rules (written to `rules.d/` with `enabled = false`), and move a candidate or an item of an uninstall plan to the trash when `allow_trash = true`. It never deletes permanently. `dclean mcp setup [client]` prints how to register it in each MCP client. Its `gui_*` tools drive the open UI through the socket `gui.sock`, which the Tauri app or `dclean web` serves when `gui_link = true` (the default). `docs/api.md` describes the link.

## Platforms

The app supports macOS, Linux, and Windows x86_64. On Windows, a junction or a mount point counts as a symlink and is never followed, and the scan does not count a hardlinked file once. No runner runs Windows, so a person tests it by hand before a release. `.github/ci/tauri-packages.txt` lists the Linux system packages that the Tauri build needs.

## CI and releases

- **Runners**: every job of every workflow runs on the self-hosted runner (labels `self-hosted, linux, x64, dclean, oci`), never on a GitHub-hosted runner. Quality, Release, and Docs run on `ubuntu-26.04` until the runner is registered again in the public repository; a `ponytail:` comment in each workflow marks it. `.github/ci/Containerfile` is the image of that runner. A PR from a fork does not run Quality.
- **Quality** (`.github/workflows/quality.yml`): one job runs `make ci` and the Playwright journeys.
- **Docs** (`.github/workflows/docs.yml`): builds the docs site and deploys it to GitHub Pages at `https://d0whc3r.github.io/dclean`.
- **Release** (`.github/workflows/release.yml`): release-please opens the release PR from the conventional commits of the whole repository (`feat:` bumps the minor version, `fix:` the patch) and, when it is merged, creates the tag `vX.Y.Z` and the GitHub release. Run Release by hand with a `tag` input to build and attach the files of a tag that exists. The same job then adds the matching `Cargo.lock` to the release PR. The same run builds and attaches one file for each platform: the CLI for Linux x64 (static, `x86_64-unknown-linux-musl`), macOS arm64 and x64 (`.tar.gz`), and Windows x64 (`.zip`); the AppImage, the macOS `.app.tar.gz` of each arch, and the Windows NSIS `-setup.exe`. All the builds run on Linux; the Linux CLI uses cargo-zigbuild, the macOS ones use cargo-zigbuild and a macOS SDK, and the Windows ones use cargo-xwin. The `updater` job then signs the macOS `.app.tar.gz` files, the AppImage, and the Windows installer with the secret `TAURI_SIGNING_PRIVATE_KEY` and attaches `latest.json`, which the desktop updater reads. The `aur` job pushes the AUR package `dclean-bin` from `packaging/aur/dclean-bin` with the secret `AUR_SSH_PRIVATE_KEY`. `dclean update` replaces the CLI from the same release. `release-please-config.json` and `.release-please-manifest.json` hold the config.

## Skills

The skills are in `.agents/skills`. Each entry in `.claude/skills` is a symlink to one skill there (`../../.agents/skills/<name>`), the same layout that `npx skills add` makes. `skills-lock.json` records their sources. To add a skill, run `npx skills add <owner/repo>@<skill> -a claude-code -a codex`. Run `npx skills update -p` to update them.
