---
title: Set up the project
description: Install the tools, build dclean, and run the checks.
sidebar:
  order: 1
---

dclean is a monorepo: a Rust workspace and a pnpm workspace. This page sets up both on macOS or Linux.

## Prerequisites

- Rust. `rust-toolchain.toml` pins the version, and `rustup` installs it on first use.
- Node.js and pnpm. `package.json` pins both in `devEngines`, and pnpm downloads them when they are missing.
- On Linux, the system packages of Tauri in `.github/ci/tauri-packages.txt`.

## Set up

```sh
make install      # install the JavaScript dependencies from the lockfile
make setup-rust   # install the Rust toolchain and the quality tools
```

## Run dclean

```sh
make dev                           # the desktop app with Tauri
make web                           # build the UI and start dclean web
make cli ARGS="scan ~/projects"    # the CLI
pnpm -C apps/docs dev              # this documentation site
```

## Run the checks

```sh
make check   # formatting, oxlint, clippy, and TypeScript
make ci      # the same checks as the Quality workflow
```

`make ci` also builds the UI and this site. The site build fails on a broken link. Run `make help` for the full list of targets.

## Measure the scan

`make bench` builds the release `dclean`, makes a fixture tree of fixed size in a temporary folder, and scans it with `dclean scan --json`. Each scan gets an empty home folder and a config that switches off every rule that is not a project rule, so the result does not depend on the caches of your machine. It runs one warm-up scan, then five measured rounds. It prints the size of the fixture tree, and the wall time, CPU time, and peak memory of each round. The last line gives the median wall time, the median CPU time, and the peak memory of one measured scan. It removes the fixture tree at the end. The benchmark runs on macOS and Linux.

```sh
make bench
```

A change to the scanner must show its gain. Run `make bench` before and after the change, and put both summary lines in the pull request. `make ci` does not run the benchmark, because it is slow.

## Update the CLI reference

The [CLI reference](/dclean/reference/cli/) comes from the clap help of `dclean`. After you change a command or an option, run:

```sh
make docs-cli
```

The Quality workflow runs `make docs-cli-check`. It fails when the page does not match the CLI.
