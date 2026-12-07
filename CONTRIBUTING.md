# Contributing to dclean

Thank you for your help. This file tells you how to set up the project, check your change, and open a pull request. The [contributor guide](https://d0whc3r.github.io/dclean/contributing/setup/) on the docs site has the architecture, how to add a rule, and the release process.

## Contents

- [Prerequisites](#prerequisites)
- [Set up](#set-up)
- [Check your change](#check-your-change)
- [Commit messages](#commit-messages)
- [Pull requests](#pull-requests)

## Prerequisites

- Rust. `rust-toolchain.toml` pins the version, and `rustup` installs it on first use.
- Node.js and pnpm. `package.json` pins both in `devEngines`, and pnpm downloads them when they are missing.
- On Linux, the system packages in `.github/ci/tauri-packages.txt`.

dclean supports macOS and Linux. Windows is out of scope.

## Set up

```sh
make install      # install the JavaScript dependencies from the lockfile
make setup-rust   # install the Rust toolchain and the quality tools
make dev          # start the desktop app
```

Run `make help` for every target. `AGENTS.md` describes the layout of the repository.

## Check your change

```sh
make check   # formatting, oxlint, clippy, and TypeScript
make ci      # the same checks as the Quality workflow
```

`make ci` also builds the docs site, and a broken link fails the build. If you change a command or an option of the CLI, run `make docs-cli` to write the CLI reference again.

## Commit messages

Use [conventional commits](https://www.conventionalcommits.org/). release-please makes each release from them:

- `feat:` bumps the minor version.
- `fix:` bumps the patch version.
- `docs:`, `chore:`, `refactor:`, `test:`, and `ci:` make no release of their own.

## Pull requests

- Keep one change in each pull request.
- Make sure that `make ci` passes.
- Fill in the pull request template.
- For a new cleanup rule, link the documentation of the tool that describes the folder or the clean command.
- Treat deletion with care. Move to the Trash by default, and never follow symlinks.

Read the [code of conduct](CODE_OF_CONDUCT.md) before you take part.
