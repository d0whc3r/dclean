# AGENTS.md

`dclean` finds and cleans developer caches and build artifacts on macOS and Linux. It is a Rust-only workspace with a CLI and a desktop GUI.

## Layout

- `crates/core` (`dclean-core`): the scanner, the disk usage tree, and the cleanup rules. It has no UI code.
  - `src/tree.rs`: a parallel scan that builds a flat arena of nodes in pre-order. The subtree of node `i` is `i..=i + descendants`.
  - `src/rules.rs` and `src/rules.toml`: the built-in rules. A project rule matches an artifact directory next to a marker file. A global rule names a cache path.
  - `src/config.rs` and `src/config.example.toml`: the user config. `src/clean.rs`: candidates, trash, delete, and the clean command. `src/ipc.rs`: the JSON-line protocol between the MCP server and the GUI.
- `crates/cli` (`dclean` binary): `clap` subcommands `scan`, `caches`, `rules`, `config`, and `mcp`.
- `crates/mcp` (`dclean-mcp`): the MCP stdio server that `dclean mcp` starts.
- `crates/gui` (`dclean-gui` binary): a GPUI window built with `gpui-kit`. It implements the mockup in `design/mockup/`.

The CLI must not depend on GPUI. Put shared logic in `dclean-core`.

## Commands

Run `make help` for the full list.

```sh
make check                    # fmt check, clippy, tests: the same as CI
make cli ARGS="scan ~/projects"
make gui ARGS=~/projects
```

A GPUI build uses several GB in `target/`. Check the free disk space before a release build.

## Config and MCP

The config is in `$XDG_CONFIG_HOME/dclean`, or `~/.config/dclean` on macOS and Linux. `dclean config init` writes `config.toml` with comments and an empty `rules.d/`. A rule file in `rules.d/*.toml` adds a rule, replaces a built-in rule with the same `id`, or switches it off with `enabled = false`.

The MCP server starts only when `[mcp] enabled = true`. It can read, propose rules (written to `rules.d/` with `enabled = false`), and move a candidate to the trash when `allow_trash = true`. It never deletes permanently. With `gui_link = true`, it drives the open GUI through the socket `gui.sock` in the config folder. To register it in Claude Code, run `claude mcp add dclean -- dclean mcp`.

## Platforms

The app supports macOS and Linux. Windows is out of scope: the scanner uses `std::os::unix`. On Linux the GUI uses the X11 backend of `gpui-kit` (its default feature), which also runs on Wayland desktops through XWayland. The CI workflow lists the Linux system packages that the GUI build needs.

## Rules

- Use only Rust. Use the `gpui-kit` crate for the GUI. Do not add `gpui` or `gpui-component` directly.
- Read the `gpui-kit` skill before you write GUI code, and read the `gpui-kit-design-guides` skill before you change a screen. Check every GPUI API in the crate source under `~/.cargo/registry`. Do not invent an API.
- Use the `ratatui-tui` skill for the terminal UI.
- Keep memory use low. The scan holds millions of nodes, so each byte per node counts.
- The scanner does not follow symlinks and does not cross mount points. It counts a hardlinked file once, by `(dev, ino)`.
- Deletion is the dangerous path. Move to the trash by default. Check `dev` and `ino` again before you delete. Never follow symlinks. Prefer the official clean command of a tool (for example `cargo clean`) when a rule has one.
- In `rules.toml`, the global paths and clean commands are not yet checked against the documentation of each tool. Check a rule before you enable deletion for it.
- Mark a deliberate shortcut with a `ponytail:` comment that names its limit and the upgrade path.

## Skills

The skills are in `.agents/skills`. Each entry in `.claude/skills` is a symlink to one skill there (`../../.agents/skills/<name>`), the same layout that `npx skills add` makes. `skills-lock.json` records their sources. To add a skill, run `npx skills add <owner/repo>@<skill> -a claude-code -a codex`. Run `npx skills update -p` to update them.
