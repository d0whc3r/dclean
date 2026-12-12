---
title: Architecture
description: The crates and packages of dclean and how they fit together.
sidebar:
  order: 2
---

The Rust core does the work. Each surface is a thin layer on it. The same React UI runs in the Tauri desktop app and in the browser through `dclean web`.

## Rust crates

| Crate | Path | Role |
| --- | --- | --- |
| `dclean-core` | `crates/core` | The scanner, the disk usage tree, the rules, the config, and cleanup. No UI code. |
| `dclean-app` | `crates/app` | Every operation of the UI, once. `docs/api.md` is its contract. |
| `dclean-server` | `crates/server` | The HTTP transport of `dclean-app` for `dclean web`, with the built UI in the binary. |
| `dclean-apps` | `crates/apps` | The installed apps, their leftovers, the uninstall plan, and its move to the Trash. |
| `dclean-tui` | `crates/tui` | The terminal UI of `dclean tui`. It links `dclean-app` in process. |
| `dclean` | `crates/cli` | The CLI over `dclean-app`: `scan`, `clean`, `caches`, `rules`, `history`, `df`, `config`, `web`, `tui`, `mcp`, `apps`, and more. `dclean --help` lists all. |
| `dclean-mcp` | `crates/mcp` | The MCP stdio server that `dclean mcp` starts. |
| `dclean-desktop` | `apps/desktop/src-tauri` | The Tauri transport of `dclean-app`. |

The CLI must not depend on Tauri or on GUI system libraries.

## JavaScript packages

| Package           | Path           | Role                                                        |
| ----------------- | -------------- | ----------------------------------------------------------- |
| `@dclean/desktop` | `apps/desktop` | The React UI and the Tauri shell.                           |
| `@dclean/api`     | `packages/api` | The UI client. `client.ts` picks Tauri or HTTP at run time. |
| `@dclean/ui`      | `packages/ui`  | The shared UI components and the theme.                     |
| `@dclean/docs`    | `apps/docs`    | This site, built with Astro Starlight.                      |

`packages/api/src/bindings.ts` comes from the Rust types through tauri-specta. Run `cargo test -p dclean-desktop` to write it again. Never edit it by hand.

## Add an operation

1. Add the operation to `dclean-app`.
2. Add a Tauri command and an HTTP route for it.
3. Add a method to `packages/api/src/client.ts`.
4. Describe it in `docs/api.md`. The [App API page](/dclean/reference/api/) shows that file.

## The scan tree

`crates/core/src/tree.rs` builds a flat list of nodes in pre-order, with a parallel scan. The subtree of node `i` is the range `i..=i + descendants`. The scan holds millions of nodes, so each byte per node counts. The names of all nodes are in one string of the tree, and each node keeps the place where its name starts.
