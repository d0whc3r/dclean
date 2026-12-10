# Product

<!-- impeccable:product-schema 1 -->

## Platform

Desktop app (a Tauri shell with a React UI) for macOS and Linux, with a CLI, a terminal UI, and a web UI (`dclean web`) from the same core. The desktop app and the web UI run the same React UI.

## Users

Developers who keep many repositories, languages, and tools on one machine, and the teams they work in. They open dclean when the disk is nearly full or as periodic cleanup. They want to get space back without breaking a project and without inspecting each folder by hand. Teams share cleanup rules and reports.

## Product Purpose

dclean shows where the disk space goes (like ncdu, but visual) and finds caches and build artifacts that are safe to delete: `target/`, `node_modules/`, tool caches such as Homebrew, npm, Go, Xcode DerivedData. Success: the user recovers space in minutes and trusts that nothing important was removed.

## Positioning

dclean knows why a directory exists. Each match comes from a rule that names the ecosystem, the marker file that proves it (for example `Cargo.toml` next to `target/`), the safety level, and the official clean command of the tool. A plain disk analyzer only shows sizes.

## Operating Context

- Scans run over a home directory or a projects folder with millions of entries. Results must stay responsive.
- The user switches between the overview, a folder explorer, the cleanup list, and the rules.
- Cleanup actions: move to the trash (default, can be undone), run the official clean command of the tool and show its output, delete permanently (confirmed), and ignore or protect a path or project so that dclean never proposes it again.
- Teams export and import rule sets and cleanup reports.

## Capabilities and Constraints

- Parallel scan; does not follow symlinks or cross mount points; counts hardlinks once.
- Safety levels: safe (regenerated automatically), caution (large re-download or loses local state), dangerous (can lose data).
- Rules: project rules (marker file plus artifact directory) and global cache paths.
- Low memory and CPU use is a requirement.
- Open: the format for team rule sharing and reports.

## Evidence on Hand

Real scan of one developer machine (`~/projects/github`, 2026-12-07): 141.2 GiB total, 2,564,523 entries, 85.5 GiB cleanable in 256 directories. The largest artifact: `reviewer/target` (Rust, 59.8 GiB). Many `node_modules` folders between 1.0 and 2.2 GiB; one CocoaPods `Pods` folder at 1016 MiB. There are no users, testimonials, or benchmarks against other tools yet: do not invent them.

## Product Principles

1. Explain before deleting: every proposal says what it is, why it is safe, and how it comes back.
2. Reversible by default: the trash first, permanent deletion only on explicit confirmation.
3. Prefer the tool's own clean command when it exists.
4. Fast and light: the app never makes the machine slower than the problem it solves.
5. The rules are data that a team can read, share, and extend.
