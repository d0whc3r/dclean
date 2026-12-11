<p align="center"><img src="apps/desktop/src-tauri/icons/app-icon.svg" width="96" height="96" alt="dclean logo"></p>

# dclean

dclean finds and cleans developer caches and build artifacts on macOS, Linux, and Windows.

It shows where the disk space goes, and it proposes only the folders that a rule proves are safe to clean, such as `target/` next to `Cargo.toml`. It moves folders to the Trash by default. Use it as a CLI, a desktop app, a web UI, or an MCP server for AI clients.

![The Overview tab of dclean: the space you can get back, the disk, and the largest items](apps/docs/src/assets/screenshots/overview-dark.png)

## Install

Install the CLI with one command:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh
```

The script downloads the CLI of the latest release for your platform (on Linux, the static `x86_64-unknown-linux-musl` build), checks its SHA-256 sum, and puts `dclean` in `~/.local/bin`. On Arch Linux, install the AUR package `dclean-bin` with an AUR helper, for example `yay -S dclean-bin`. On Windows, download the `.zip` of the CLI. The desktop app (`.app.tar.gz` for macOS, AppImage for Linux, `-setup.exe` for Windows) is on the [releases page](https://github.com/d0whc3r/dclean/releases).

## Quick start

```sh
dclean scan ~/projects   # show the biggest folders and the cleanable artifacts
dclean caches            # show the size of the global tool caches
dclean web               # open the UI in your browser to clean
```

## Links

- [Documentation](https://d0whc3r.github.io/dclean/)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- License: MIT
