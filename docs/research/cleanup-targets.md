# Cleanup targets: research

This document lists the caches, build outputs, VM images, worktrees, and other leftovers that dclean does not detect yet, and the techniques that other cleaners use to find them. Four web research agents collected it on 2026-12-07. Use it as the input for new rules in `crates/core/src/rules.toml` and for new detection features.

Read the status column before you write a rule. A `confirmed` row comes from an official page that an agent read. An `unconfirmed` row comes from memory, a search excerpt, or a third-party page, and its URL is the official page to check it against. Check each `unconfirmed` path and command before you enable deletion for its rule, as `AGENTS.md` requires. Nobody ran the commands in this document.

The research found three rules for every new target:

- Clean anything that holds a VM disk image, volumes, or a database through the official command of its tool. Never delete the file by path.
- Never delete user data: AI session history, editor undo history, credentials, and settings.
- Treat volumes, VM instances, and local clones as `dangerous`.

## Contents

- [Priorities](#priorities)
- [Containers and VMs](#containers-and-vms)
- [Toolchains and language caches](#toolchains-and-language-caches)
- [Editors and apps](#editors-and-apps)
- [AI tools](#ai-tools)
- [Worktrees and VCS leftovers](#worktrees-and-vcs-leftovers)
- [Detection techniques](#detection-techniques)
- [Open questions](#open-questions)

## Priorities

The research agents ranked these features by value and cost, lowest cost first:

1. Worktree rule: detect the `.git` gitfile, run `git worktree list --porcelain -z` in the main repo, and clean `prunable` entries with `git worktree prune`. Skip `locked` worktrees. Block on a dirty tree, untracked files, unpushed commits, an operation in progress, or submodule changes.
2. Orphan worktree folders (the target of the gitfile is missing): report them, and never delete them automatically.
3. Known worktree roots as scan hints: `<repo>/.claude/worktrees`, `~/.codex/worktrees`, and `~/conductor/workspaces`, with the same safety checks.
4. `CACHEDIR.TAG` discovery: a tagged folder is a cache even when no rule names it.
5. `min_age_days` and `min_size` for each rule, as kondo, npkill, and cargo-clean-all do.
6. Rules with an official clean command: `docker system prune`, `docker buildx prune`, `git lfs prune`, `git maintenance run --task=gc`, and `cargo clean gc` when it is stable.
7. Later: a gitignore cross-check, project inactivity from the last commit, "keep N versions", and duplicate detection as a separate mode.

## Containers and VMs

Most of these commands need the tool to run: the Docker daemon, the Podman machine, or the Colima VM. A rule for a container tool needs a check that the tool runs, and a clear message when it does not.

| Tool | Path (macOS / Linux) | Clean command | Safety | Source | Status |
| --- | --- | --- | --- | --- | --- |
| Docker build cache | inside the Docker data folder | `docker builder prune` or `docker buildx prune [--all] [--filter until=<dur>]` | safe | https://docs.docker.com/reference/cli/docker/buildx/prune/ | confirmed |
| Docker unused objects | inside the Docker data folder | `docker system prune` (stopped containers, unused networks, dangling images, build cache) | safe | https://docs.docker.com/reference/cli/docker/system/prune/ | confirmed |
| Docker unused images | inside the Docker data folder | `docker system prune -a` | caution: images are pulled again | https://docs.docker.com/reference/cli/docker/system/prune/ | confirmed |
| Docker volumes | inside the Docker data folder | `docker system prune --volumes` or `docker volume prune` | dangerous: volumes hold data | https://docs.docker.com/reference/cli/docker/system/prune/ | confirmed |
| Docker rootless data | `~/.local/share/docker` (Linux) | the Docker prune commands | see the rows above | https://docs.docker.com/engine/security/rootless/ | confirmed |
| Docker Desktop disk image | `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw` or `~/.docker/desktop/vms/0/data/Docker.raw` | never delete; use the prune commands, measure with `docker system df` | dangerous | https://docs.docker.com/desktop/settings-and-maintenance/settings/ | unconfirmed |
| Podman | `~/.local/share/containers` (Linux), the machine VM on macOS | `podman system prune [-a] [--volumes]` | safe, caution with `-a`, dangerous with `--volumes` | https://docs.podman.io/en/latest/markdown/podman-system-prune.1.html | confirmed |
| Podman machine | `~/.local/share/containers/podman/machine` | `podman machine reset` (deletes all machines and their data) | dangerous | https://docs.podman.io/en/latest/markdown/podman-machine-reset.1.html | confirmed |
| Colima | `~/.colima` or `$COLIMA_HOME`, VM data in `~/.colima/_lima/<profile>` | `docker system prune` in the VM, then `colima ssh -- sudo fstrim -a`; `colima delete --data` removes all | safe for prune, dangerous for `delete --data` | https://github.com/abiosoft/colima/blob/main/docs/FAQ.md | confirmed |
| OrbStack | `~/Library/Group Containers/HUAQ24HBR6.dev.orbstack/data` (sparse `data.img`; measure with `du`, not `ls`) | `docker system prune`; never delete the image | dangerous by path | https://docs.orbstack.dev/faq | unconfirmed |
| Lima download cache | `~/Library/Caches/lima` or `$XDG_CACHE_HOME/lima` | `limactl prune` | safe | https://lima-vm.io/docs/reference/limactl_prune/ | confirmed |
| Lima instances | `~/.lima` (`LIMA_HOME`) | `limactl delete <instance>` | dangerous | https://lima-vm.io/docs/ | unconfirmed |
| Rancher Desktop | `~/Library/Application Support/rancher-desktop`, `~/.local/share/rancher-desktop` | `docker system prune` or `nerdctl system prune` in the VM | safe for prune, dangerous for Factory Reset | https://docs.rancherdesktop.io/faq/ | unconfirmed |
| kind clusters | containers of the runtime | `kind delete cluster --name <name>` | caution: cluster state is lost | https://kind.sigs.k8s.io/docs/user/quick-start/ | confirmed |
| minikube | `~/.minikube` (`MINIKUBE_HOME`) | `minikube delete [--all] [--purge]` | caution for one profile, dangerous for `--all` or `--purge` | https://minikube.sigs.k8s.io/docs/commands/delete/ | confirmed |
| k3d clusters | containers and volumes of Docker | `k3d cluster delete <name>` | caution | https://k3d.io/ | unconfirmed |
| Vagrant boxes | `~/.vagrant.d/boxes` (`VAGRANT_HOME`) | `vagrant box prune` (old versions), `vagrant box remove <name>` | caution | https://developer.hashicorp.com/vagrant/docs/cli/box | confirmed |
| Multipass | `/var/snap/multipass/common/data` (Linux), `/var/root/Library/Application Support/multipassd` (macOS) | `multipass delete <name>` and `multipass purge` | dangerous | https://canonical.com/multipass | unconfirmed |
| UTM | `~/Library/Containers/com.utmapp.UTM/Data/Documents/*.utm` | delete the VM in the UTM app | dangerous | https://docs.getutm.app/ | unconfirmed |
| Tart | `~/.tart/cache/OCIs` (images), `~/.tart/vms` (VMs) | `tart prune` for the cache, `tart delete <name>` for a VM | caution for the cache, dangerous for VMs | https://tart.run/ | unconfirmed |
| Nix store | `/nix/store` | `nix-collect-garbage`; `-d` or `--delete-older-than 30d` also removes old generations | safe; caution with `-d`, because rollbacks are lost | https://nix.dev/manual/nix/stable/command-ref/nix-collect-garbage | confirmed |
| Dev containers | Docker containers, images, and volumes | the Docker commands | dangerous for volumes | https://containers.dev/ | unconfirmed |
| Earthly cache | the `earthly-cache` Docker volume | `earthly prune [--all]` | safe | https://docs.earthly.dev/ | unconfirmed |
| Dagger engine cache | a Docker volume of the engine | `dagger core engine local-cache prune` | safe | https://docs.dagger.io/reference/configuration/cache | unconfirmed |

## Toolchains and language caches

`$XDG_CACHE_HOME` is `~/.cache` by default, and `$XDG_DATA_HOME` is `~/.local/share`. Each environment variable in the path column moves the folder, and a rule must read it. A rule that removes a toolchain version is `caution`, because a project pinned to that version breaks.

| Tool | Path (macOS / Linux) | Clean command | Safety | Source | Status |
| --- | --- | --- | --- | --- | --- |
| bun | `~/.bun/install/cache` (`BUN_INSTALL_CACHE_DIR`) | `bun pm cache rm` (the docs page lists no command) | safe | https://bun.sh/docs/install/cache | unconfirmed |
| deno | `~/Library/Caches/deno`, `~/.cache/deno` (`DENO_DIR`) | `deno clean [--dry-run]` | safe | https://docs.deno.com/runtime/reference/cli/clean/ | confirmed |
| Yarn Berry | `~/.yarn/berry/cache`; project `.yarn/cache` next to `.yarnrc.yml` | `yarn cache clean --all` | safe globally; caution in a project with zero-installs | https://yarnpkg.com/cli/cache/clean | unconfirmed |
| Turborepo | `~/Library/Caches/turborepo`, `~/.cache/turborepo`; project `.turbo/cache` next to `turbo.json` | none | safe | https://turborepo.com/docs | unconfirmed |
| Nx | project `.nx/cache` and `.nx/workspace-data` next to `nx.json` | `nx reset` | safe | https://nx.dev/ | unconfirmed |
| Vite | project `node_modules/.vite` next to `vite.config.*` | none | safe | https://vite.dev/guide/dep-pre-bundling | unconfirmed |
| Metro (React Native) | `$TMPDIR/metro-*`, `$TMPDIR/haste-map-*` | `npx react-native start --reset-cache` | safe | https://metrobundler.dev/ | unconfirmed |
| Electron downloads | `~/Library/Caches/electron`, `~/.cache/electron` (`ELECTRON_CACHE`) | none | safe | https://www.electronjs.org/docs/latest/ | unconfirmed |
| electron-builder | `~/Library/Caches/electron-builder`, `~/.cache/electron-builder` | none | safe | https://www.electron.build/ | unconfirmed |
| node-gyp | `~/Library/Caches/node-gyp`, `~/.cache/node-gyp` | none | safe | https://github.com/nodejs/node-gyp | unconfirmed |
| Cypress | `~/Library/Caches/Cypress`, `~/.cache/Cypress` (`CYPRESS_CACHE_FOLDER`) | `cypress cache prune` (old versions), `cypress cache clear` (all) | safe for prune, caution for clear | https://docs.cypress.io/ | unconfirmed |
| Puppeteer browsers | `~/.cache/puppeteer` (`PUPPETEER_CACHE_DIR`) | none | caution: large download | https://pptr.dev/ | unconfirmed |
| Node versions (nvm, fnm, volta) | `~/.nvm/versions/node`, fnm `node-versions`, `~/.volta/tools/image` | `nvm uninstall <ver>`, `fnm uninstall <ver>` | caution | https://github.com/nvm-sh/nvm | unconfirmed |
| rustup toolchains | `~/.rustup/toolchains`, `~/.rustup/downloads`, `~/.rustup/tmp` (`RUSTUP_HOME`) | `rustup toolchain uninstall <name>`; delete `downloads` and `tmp` by path | caution; safe for `downloads` and `tmp` | https://rust-lang.github.io/rustup/ | unconfirmed |
| sccache | `~/Library/Caches/Mozilla.sccache`, `~/.cache/sccache` (`SCCACHE_DIR`) | `sccache --stop-server`, then delete the path | safe | https://github.com/mozilla/sccache/blob/main/README.md | unconfirmed |
| ccache | `~/.ccache` if it exists, else `~/Library/Caches/ccache` or `~/.cache/ccache` (`CCACHE_DIR`) | `ccache --clear` or `ccache --evict-older-than 30d` | safe | https://ccache.dev/manual/latest.html | confirmed |
| Bazel output base | `/private/var/tmp/_bazel_$USER`, `~/.cache/bazel/_bazel_$USER` (the docs give only an example path) | `bazel clean --expunge` in the workspace | safe | https://bazel.build/docs/user-manual#clean | confirmed |
| Bazelisk | `~/Library/Caches/bazelisk`, `~/.cache/bazelisk` | none | caution | https://github.com/bazelbuild/bazelisk | unconfirmed |
| Buck2 | project `buck-out` next to `.buckconfig` | `buck2 clean` | safe | https://buck2.build/ | unconfirmed |
| Pants | `~/Library/Caches/pants`, `~/.cache/pants`; project `.pants.d` next to `pants.toml` | none | safe | https://www.pantsbuild.org/ | unconfirmed |
| conda, mamba, micromamba | `~/miniconda3/pkgs`, `~/miniforge3/pkgs`, `~/.conda/pkgs`, `$MAMBA_ROOT_PREFIX/pkgs` | `conda clean --all --yes` (preview with `--dry-run`) | safe for tarballs and index cache, caution for `--packages` | https://docs.conda.io/projects/conda/en/stable/commands/clean.html | confirmed |
| Poetry | `~/Library/Caches/pypoetry`, `~/.cache/pypoetry` (`POETRY_CACHE_DIR`) | `poetry cache clear PyPI --all`; keep `virtualenvs` | safe for `cache`, caution for `virtualenvs` | https://python-poetry.org/docs/cli/#cache-clear | confirmed |
| pipx | `~/.local/pipx` or `~/Library/Application Support/pipx`, `~/.local/share/pipx` (`PIPX_HOME`) | delete `pipx/.cache` by path | caution | https://pipx.pypa.io/ | unconfirmed |
| pyenv | `~/.pyenv/versions`, `~/.pyenv/cache` (`PYENV_ROOT`) | `pyenv uninstall -f <version>` | caution; safe for `cache` | https://github.com/pyenv/pyenv | unconfirmed |
| Hatch | `~/Library/Caches/hatch`, `~/.cache/hatch` | `hatch env prune` | caution | https://hatch.pypa.io/ | unconfirmed |
| PDM | `~/Library/Caches/pdm`, `~/.cache/pdm` | `pdm cache clear` | safe | https://pdm-project.org/ | unconfirmed |
| pre-commit | `$PRE_COMMIT_HOME`, else `~/.cache/pre-commit` | `pre-commit gc` (unused repos), `pre-commit clean` (all) | safe | https://pre-commit.com/ | confirmed |
| PyTorch hub | `~/.cache/torch` (`TORCH_HOME`) | none | caution: large models | https://pytorch.org/docs/stable/hub.html | unconfirmed |
| Hugging Face extras | `~/.cache/huggingface/datasets`, `~/.cache/torch/sentence_transformers` (`HF_HOME`, `HF_HUB_CACHE`) | `hf cache` commands | caution | https://huggingface.co/docs/huggingface_hub/guides/manage-cache | unconfirmed |
| Ollama models | `~/.ollama/models`, `/usr/share/ollama/.ollama/models` (`OLLAMA_MODELS`) | `ollama rm <model>`; never delete blobs by path, models share them | caution: multi-GB download | https://ollama.com/ | unconfirmed |
| LM Studio models | `~/.lmstudio/models` | delete in the app | caution | https://lmstudio.ai/docs | unconfirmed |
| rbenv and rvm | `~/.rbenv/versions`, `~/.rvm/rubies`, `~/.rvm/archives` | `rbenv uninstall <ver>`, `rvm cleanup all` | caution | https://github.com/rbenv/rbenv | unconfirmed |
| gem and Bundler | `~/.gem`, `~/.bundle/cache`; project `vendor/bundle` next to `Gemfile` | `gem cleanup`, `bundle clean --force` | caution | https://guides.rubygems.org/command-reference/ | unconfirmed |
| mise | `~/.local/share/mise/installs`, `~/.cache/mise` | `mise prune --tools` (preview with `--dry-run`) | caution | https://mise.jdx.dev/cli/prune.html | confirmed |
| asdf | `~/.asdf/installs`, `~/.asdf/downloads` (`ASDF_DATA_DIR`) | `asdf uninstall <tool> <version>` | caution | https://asdf-vm.com/ | unconfirmed |
| Go toolchains | `~/go/pkg/mod/golang.org/toolchain@*` (in the module cache) | `go clean -modcache` (no command for toolchains only) | caution | https://go.dev/doc/toolchain | confirmed |
| Gradle wrapper and daemons | `~/.gradle/wrapper/dists`, `~/.gradle/daemon` (`GRADLE_USER_HOME`) | `gradle --stop`, then delete old `dists` by path | safe for daemon logs, caution for `dists` | https://docs.gradle.org/current/userguide/directory_layout.html | unconfirmed |
| Kotlin/Native | `~/.konan` (`KONAN_DATA_DIR`) | none | caution | https://kotlinlang.org/docs/native-overview.html | unconfirmed |
| Coursier | `~/Library/Caches/Coursier`, `~/.cache/coursier` (`COURSIER_CACHE`) | none | safe | https://get-coursier.io/ | unconfirmed |
| Clojure | `~/.clojure/.cpcache`; project `.cpcache` next to `deps.edn` | none | safe | https://clojure.org/reference/deps_edn | unconfirmed |
| Android SDK | `~/Library/Android/sdk`, `~/Android/Sdk` (`ANDROID_HOME`) | `sdkmanager --uninstall "<package>"` | caution | https://developer.android.com/tools/sdkmanager | unconfirmed |
| Android virtual devices | `~/.android/avd` | `avdmanager delete avd -n <name>` | dangerous: device data is lost | https://developer.android.com/tools/avdmanager | unconfirmed |
| FVM | `~/fvm/versions` (`FVM_CACHE_PATH`) | `fvm remove <version>` | caution | https://fvm.app/ | unconfirmed |
| Carthage | `~/Library/Caches/org.carthage.CarthageKit`; project `Carthage/Build` next to `Cartfile` | none | safe | https://github.com/Carthage/Carthage | unconfirmed |
| opam | `~/.opam` (`OPAMROOT`) | `opam clean --download-cache --logs --repo-cache`; `opam switch remove <name>` | safe for caches, caution for a switch | https://opam.ocaml.org/doc/Usage.html | unconfirmed |
| ghcup | `~/.ghcup/cache` | `ghcup gc --cache` | safe | https://www.haskell.org/ghcup/guide/ | confirmed |
| Julia | `~/.julia/compiled`, `~/.julia/packages`, `~/.julia/artifacts` (`JULIA_DEPOT_PATH`) | `julia -e 'using Pkg; Pkg.gc()'` | safe or caution | https://pkgdocs.julialang.org/v1/managing-packages/ | unconfirmed |
| R and renv | `~/Library/Caches/org.R-project.R`, `~/.cache/R`, renv cache (`RENV_PATHS_CACHE`) | `renv::clean()` in R | caution | https://rstudio.github.io/renv/ | unconfirmed |

## Editors and apps

The editor and AI tool folders mix caches with user data. A rule for one of them must name the cache subfolders, never the parent folder.

| Tool | Path (macOS / Linux) | Clean command | Safety | Source | Status |
| --- | --- | --- | --- | --- | --- |
| Homebrew | output of `brew --cache` | `brew cleanup -s [--prune=<days>]` (preview with `-n`) | safe | https://docs.brew.sh/Manpage | confirmed |
| Homebrew orphan formulae | Homebrew prefix | `brew autoremove` (preview with `-n`) | caution | https://docs.brew.sh/Manpage | confirmed |
| Terraform plugin cache | `plugin_cache_dir` or `TF_PLUGIN_CACHE_DIR` (no default) | none; Terraform never prunes it | safe | https://developer.hashicorp.com/terraform/cli/config/config-file | confirmed |
| AWS SSO cache | `~/.aws/sso/cache` | `aws sso logout`; keep `~/.aws/config` | caution: forces a login | https://docs.aws.amazon.com/cli/latest/userguide/cli-configure-sso.html | confirmed |
| systemd journal | `/var/log/journal` (root) | `journalctl --vacuum-size=<size>` or `--vacuum-time=<span>` | safe | https://man7.org/linux/man-pages/man1/journalctl.1.html | confirmed |
| Claude Code | `~/.claude` (`CLAUDE_CONFIG_DIR`) | none; never delete settings, plugins, or `projects/` transcripts | dangerous: user data | https://code.claude.com/docs/en/settings | confirmed |
| VS Code and forks (Cursor, Windsurf, VSCodium) | `~/Library/Application Support/<app>/`, `~/.config/<app>/`: `CachedData`, `CachedExtensionVSIXs`, `Cache`, `Code Cache`, `GPUCache`, `logs` | none; never delete `User/` | safe | https://code.visualstudio.com/docs/setup/uninstall | unconfirmed |
| VS Code workspace storage | `User/workspaceStorage/<hash>` | none; only when the folder in `workspace.json` no longer exists | caution | https://code.visualstudio.com/docs/setup/uninstall | unconfirmed |
| VS Code old extensions | `~/.vscode/extensions`, `~/.cursor/extensions` | none; only versions that are not the newest and not in `extensions.json` | safe | https://code.visualstudio.com/docs/editor/extension-marketplace | unconfirmed |
| Zed | `~/Library/Caches/Zed`, `~/.cache/zed`, language servers in `~/.local/share/zed/languages` | none; keep `~/.config/zed` and conversations | safe | https://zed.dev/docs | unconfirmed |
| Neovim plugins | `~/.local/share/nvim/lazy`, `~/.local/share/nvim/mason`, `~/.cache/nvim` | none | caution; never delete `shada`, `undo`, or swap files | https://neovim.io/doc/user/starting.html | unconfirmed |
| Emacs | `~/.emacs.d/eln-cache`, `straight/build`, `elpa` | none; never delete `straight/repos` (local clones) | safe for `eln-cache`, caution for the rest | https://www.gnu.org/software/emacs/manual/ | unconfirmed |
| Android Studio | `~/Library/Caches/Google/AndroidStudio<ver>`, `~/.cache/Google/AndroidStudio<ver>` | none; only versions older than the newest | safe | https://developer.android.com/studio/intro/studio-config | unconfirmed |
| CoreSimulator devices | `~/Library/Developer/CoreSimulator/Devices` | `xcrun simctl delete unavailable` (also `--set previews`) | safe | https://developer.apple.com/forums/thread/837906 | unconfirmed |
| Simulator runtimes | `/Library/Developer/CoreSimulator/Volumes`, `~/Library/Developer/CoreSimulator/Caches` | `xcrun simctl runtime delete <id>` | caution: large download | https://developer.apple.com/forums/thread/837906 | unconfirmed |
| Xcode extra caches | `~/Library/Developer/Xcode/DocumentationCache`, `UserData/Previews`, `watchOS DeviceSupport`, `tvOS DeviceSupport`, `~/Library/Caches/com.apple.dt.Xcode` | none | safe | https://developer.apple.com/documentation/xcode | unconfirmed |
| gcloud logs | `~/.config/gcloud/logs` (`CLOUDSDK_CONFIG`) | none; never delete credentials | safe | https://cloud.google.com/sdk/docs/configurations | unconfirmed |
| Azure CLI logs | `~/.azure/logs`, `~/.azure/commands`, `~/.azure/telemetry` | none; keep `msal_token_cache.*` | safe | https://learn.microsoft.com/cli/azure/ | unconfirmed |
| kubectl cache | `~/.kube/cache` | none; never delete `~/.kube/config` | safe | https://kubernetes.io/docs/reference/kubectl/ | unconfirmed |
| Helm cache | `~/Library/Caches/helm`, `~/.cache/helm` | none; `helm repo update` refills it | safe | https://helm.sh/docs/ | unconfirmed |
| Pulumi plugins | `~/.pulumi/plugins` | `pulumi plugin rm --all`; never delete credentials or local state | caution | https://www.pulumi.com/docs/ | unconfirmed |
| Packer cache | `~/.packer.d/plugins`, project `packer_cache` (`PACKER_CACHE_DIR`) | none | safe | https://developer.hashicorp.com/packer/docs | unconfirmed |
| Aider tags cache | project `.aider.tags.cache.v*`; never the chat history | none | safe | https://aider.chat/docs/ | unconfirmed |
| Continue index | `~/.continue/index`, `~/.continue/logs`; keep `sessions` and config | none | safe | https://docs.continue.dev/ | unconfirmed |
| macOS crash reports | `~/Library/Logs/DiagnosticReports`, `/Library/Logs/DiagnosticReports` (root) | none | safe | https://developer.apple.com/documentation/xcode/acquiring-crash-reports-and-diagnostic-logs | unconfirmed |
| Linux core dumps | `/var/lib/systemd/coredump` (root) | `systemd-tmpfiles --clean` | safe | https://www.freedesktop.org/software/systemd/man/latest/systemd-coredump.html | unconfirmed |
| apt cache | `/var/cache/apt/archives` (root) | `sudo apt-get clean` or `sudo apt-get autoclean` | safe | https://manpages.debian.org/apt-get | unconfirmed |
| dnf cache | `/var/cache/dnf` (root) | `sudo dnf clean all` | safe | https://dnf.readthedocs.io/en/latest/command_ref.html | unconfirmed |
| pacman cache | `/var/cache/pacman/pkg` (root) | `paccache -r` (keeps three versions) or `sudo pacman -Sc` | safe | https://wiki.archlinux.org/title/Pacman | unconfirmed |
| Flatpak runtimes | system and `--user` installations | `flatpak uninstall --unused` | safe | https://docs.flatpak.org/en/latest/flatpak-command-reference.html | unconfirmed |
| Snap old revisions | `/var/lib/snapd/snaps` (root) | `sudo snap remove <name> --revision=<n>` | safe | https://snapcraft.io/docs | unconfirmed |

## AI tools

AI coding agents, AI desktop apps, and local model runners keep caches, logs, old versions, VM images, and undo snapshots next to sessions, memory, and credentials. Four web research agents collected this section on 2026-12-08, and the sizes come from one developer Mac on the same day. The rules in `rules.toml` name only the cache subfolders of these rows. The rules from `confirmed` rows ship on. The other rules ship with `enabled = false`.

| Tool | Path (macOS / Linux) | Holds | Clean command or retention | Safety | Source | Status |
| --- | --- | --- | --- | --- | --- | --- |
| Claude Code | `~/.claude/{debug,shell-snapshots,todos,statsig,logs,image-cache,cache}` (`CLAUDE_CONFIG_DIR`) | debug logs, shell snapshots, legacy folders, caches | `cleanupPeriodDays` (default 30) sweeps transcripts, `file-history`, `plans`, `paste-cache`, and orphan worktrees; `claude purge <path>` clears one project | safe | https://code.claude.com/docs/en/claude-directory | confirmed |
| Claude Code | `~/.cache/claude` | staged downloads | none | safe | https://code.claude.com/docs/en/troubleshoot-install | unconfirmed |
| Claude Code | `~/.local/share/claude/versions/*` | native installer binaries, about 390 MB each, four on the test Mac | none; keep the version that `~/.local/bin/claude` points to | caution | https://github.com/anthropics/claude-code/issues/25753 | unconfirmed |
| Claude Code | `*.heapsnapshot` from `/heapdump` | the full conversation and credentials | none; the sweep does not touch them | safe to delete | https://code.claude.com/docs/en/claude-directory | confirmed |
| Claude Desktop | `~/Library/Application Support/Claude/{Cache,Code Cache,GPUCache}`, `~/Library/Logs/Claude`, `~/Library/Caches/com.anthropic.claudefordesktop.ShipIt` | Electron caches, logs, update staging | none; quit the app first | safe | https://github.com/anthropics/claude-code/issues/47039 | unconfirmed |
| Claude Desktop | `~/Library/Application Support/Claude/vm_bundles` | the agent VM (`rootfs.img`, `sessiondata.img`), 10 to 21 GB, 9.4 GB on the test Mac | none; it grows without a limit and comes back on the next start | caution: about 10 GB download, loses Cowork session data | https://github.com/anthropics/claude-code/issues/65577 | unconfirmed |
| Codex | `~/.codex/logs_*.sqlite` (`CODEX_HOME`) | diagnostic logs, 3 to 27 GB in reports, no conversations | none; quit Codex first | safe | https://github.com/openai/codex/issues/28224 | unconfirmed |
| Codex | `~/.codex/.tmp/git-*`, `~/.cache/codex-primary-runtime` | leaked temporary folders, the app runtime (1.7 GB) | none | safe | https://github.com/openai/codex/issues/34061 | unconfirmed |
| Codex | `~/.codex/sessions` | transcripts, up to 755 GiB in one report | `history.max_bytes` trims `history.jsonl` only | dangerous: user data, report only | https://github.com/openai/codex/issues/34061 | unconfirmed |
| Cursor | `User/globalStorage/state.vscdb` | chats and agent state, 12 to 231 GB in reports | the Cursor commands GC Agent KV Blobs and Delete Old Chats; deleting the file loses all chats | dangerous | https://forum.cursor.com/t/deleting-global-state-vscdb-causes-infinite-loading-chat-in-projects-history-not-recoverable-without-corrupted-backup/153220 | unconfirmed |
| Cursor | `User/globalStorage/state.vscdb.backup` | a copy of the state database | none; quit Cursor first | caution | https://forum.cursor.com/t/cursor-storage-has-grown-to-125gb-on-my-mac-how-can-i-safely-reduce-it-without-losing-history-context/172127 | unconfirmed |
| Cursor CLI | `~/.local/share/cursor-agent/versions/*` | old CLI versions, 3.1 GB for 11 versions in one report | none; keep the newest | caution | https://forum.cursor.com/t/workaround-for-100-cpu-bug-in-cursor-cli/142971 | unconfirmed |
| Windsurf | `~/.codeium/bin/*` | language server binaries | none; keep the newest | caution | https://docs.windsurf.com/troubleshooting/windsurf-common-issues | unconfirmed |
| Copilot CLI | `~/.copilot/{logs,plugin-data}` (`COPILOT_HOME`) | logs, plugin data | none | safe | https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference | confirmed |
| Gemini CLI | `~/.gemini/tmp/<project_hash>/checkpoints` | file snapshots for `/restore` | none; the session cleanup (30 days) does not cover them | caution | https://geminicli.com/docs/cli/checkpointing.md | confirmed |
| Antigravity | `~/.gemini/antigravity-cli/worktrees` | agent worktrees, 13 GB on the test Mac | none found | caution: may hold uncommitted work | none | unconfirmed |
| Amp | `~/.cache/amp` | cache and `cli.log` | none | safe | https://ampcode.com/docs/cli/settings | unconfirmed |
| OpenCode | `~/.cache/opencode`, `~/.local/share/opencode/log` | packages, logs | none | safe | https://docs.opencode.ai/docs/troubleshooting | unconfirmed |
| OpenCode | `~/.local/share/opencode/snapshot` | undo snapshots (shadow git), 180.9 GB in one report | `"snapshot": false` in the config | caution: loses undo | https://github.com/anomalyco/opencode/issues/22110 | unconfirmed |
| Cline, Roo Code, Kilo Code | `<editor>/User/globalStorage/<extension>/checkpoints` | checkpoint shadow repositories, 40 GB and more | Kilo has an auto-cleanup setting | caution: loses restore | https://docs.cline.bot/features/checkpoints | unconfirmed |
| Continue | `~/.continue/{index,logs,dev_data}` | code index, logs, usage data | none | safe | https://docs.continue.dev/customize/development-data | unconfirmed |
| Aider | `<repo>/.aider.tags.cache.v*` | repo map cache | none | safe | https://aider.chat/docs/repomap.html | unconfirmed |
| Amazon Q and Kiro CLI | `$TMPDIR/qlog`, `/tmp/qlog` | logs | none | safe | https://docs.aws.amazon.com/amazonq/latest/qdeveloper-ug/troubleshooting-q-logs.html | confirmed |
| Ollama | `~/.ollama/models` (`OLLAMA_MODELS`) | models, shared blobs | `ollama rm <model>`; there is no `ollama prune`; the server prunes unused blobs on start unless `OLLAMA_NOPRUNE` is set | caution | https://docs.ollama.com/faq | confirmed |
| Hugging Face | `~/.cache/huggingface/hub`, `~/.cache/huggingface/xet` (`HF_HOME`, `HF_HUB_CACHE`) | models, datasets, upload cache | `hf cache ls`, `hf cache rm`, `hf cache prune`; the `xet` folder can be deleted | caution | https://huggingface.co/docs/huggingface_hub/guides/manage-cache | confirmed |
| LM Studio | `~/.lmstudio/models` | models | delete in the app; `lms` has no remove command | caution | https://lmstudio.ai/docs/cli | confirmed |
| Docker Model Runner | not documented | models | `docker model rm <model>` | caution | https://docs.docker.com/reference/cli/docker/model/rm/ | confirmed |
| uv (uvx MCP servers) | `~/.cache/uv` (`UV_CACHE_DIR`) | packages, tool environments | `uv cache prune`, `uv cache clean` | safe | https://docs.astral.sh/uv/concepts/cache/ | confirmed |
| npx (MCP servers) | `~/.npm/_npx` | packages that npx installs | none | safe | https://docs.npmjs.com/cli/commands/npx | unconfirmed |

Never delete these AI tool paths, and never name them in a rule:

- Claude Code: `~/.claude.json`, `~/.claude/settings.json`, `.credentials.json`, `plugins/`, `agent-memory/`, `jobs/`, `daemon/`, `projects/` (transcripts, `cleanupPeriodDays` sweeps them), and `projects/*/memory/`.
- Codex: `~/.codex/auth.json`, `config.toml`, `sessions/`, `state_*.sqlite`, and `thread_history_*.sqlite`.
- Cursor and VS Code forks: `state.vscdb`, `workspaceStorage`, `User/settings.json`, `~/.cursor/chats`, and the `.cursor/` folder of a repo.
- Gemini CLI: `~/.gemini/settings.json`, `oauth_creds.json`, `GEMINI.md`, and `tmp/*/chats`.
- Windsurf: `~/.codeium/windsurf/cascade`, `memories`, and `mcp_config.json`.
- Copilot CLI: `session-state/`, `config.json`, `mcp-secrets/`, and the user config folders.
- Kiro and Amazon Q: `~/.kiro`, `~/.aws/amazonq`, and the `data.sqlite3` of `kiro-cli`.
- OpenCode: `~/.local/share/opencode/storage` and `auth.json`. Goose: `sessions.db`. Zed: `threads.db` and `conversations/`.
- MCP: `~/.mcp-auth` holds OAuth tokens.
- Repo config: `AGENTS.md`, `.github/copilot-instructions.md`, `.windsurfrules`, `.kiro/`, `.roo/`, `.continue/`, `crush.json`, and `.aider.chat.history.md`.

The research found no data for Jan, GPT4All, Msty, AnythingLLM, ComfyUI, Junie, Trae, Factory, Warp, or Plandex. The `~/.codex/codex-router` folder on the test Mac (a 1.7 GB `router.log`) does not come from Codex, and its tool is not known. The worktrees of Antigravity, Cursor, and Codex belong to the worktree feature, not to a cache rule.

## Worktrees and VCS leftovers

A linked worktree has a `.git` file, not a `.git` folder. The first line of the file is `gitdir: <main>/.git/worktrees/<id>`. A submodule also has a gitfile, so a gitfile is a worktree only when its target contains `/worktrees/`. `git worktree list` in the main repo is the authoritative list of worktrees.

Before dclean proposes a worktree, it must check that the worktree has none of these states. Each check is cheap enough for one candidate, but too slow for every folder of a scan:

- A dirty tree or untracked files: `git -C <wt> status --porcelain=v1 -z --untracked-files=normal`.
- Unpushed commits: `git -C <wt> rev-list --count @{u}..HEAD`, or `git rev-list --count HEAD --not --remotes` without an upstream.
- An operation in progress: `rebase-merge`, `rebase-apply`, `MERGE_HEAD`, `CHERRY_PICK_HEAD`, or `BISECT_LOG` in the admin folder.
- A lock: a `locked` file in the admin folder.
- Submodule changes: `git status --porcelain --ignore-submodules=none`.
- Ignored files that do not come back, such as `.env` or a local database: list them with `git status --ignored --porcelain` and warn.

| Item | Detection | Clean command | Safety | Source | Status |
| --- | --- | --- | --- | --- | --- |
| Prunable worktree entry | `git worktree list --porcelain -z` prints `prunable` | `git worktree prune` (preview with `-n -v`) | safe | https://git-scm.com/docs/git-worktree | confirmed |
| Locked worktree | `locked` in the porcelain output, or a `locked` file in the admin folder | none; always skip | dangerous | https://git-scm.com/docs/gitrepository-layout | confirmed |
| Orphan worktree folder | the `gitdir:` target of the `.git` file does not exist | none; report only, or suggest `git worktree repair` when the repo moved | dangerous | https://code.claude.com/docs/en/worktrees | confirmed |
| Worktree on a merged branch | `git merge-base --is-ancestor <tip> <default>` exits 0; squash merges are not found | `git worktree remove <path>` after every safety check | caution | https://git-scm.com/docs/git-worktree | unconfirmed |
| Last use of a worktree | the mtime of `.git/worktrees/<id>/gitdir` changes when the worktree is used | none | safe to read | https://git-scm.com/docs/gitrepository-layout | confirmed |
| Claude Code worktrees | `<repo>/.claude/worktrees/<name>`, branch `worktree-<name>` | `git worktree remove`; Claude Code cleans its own worktrees after `cleanupPeriodDays` | caution | https://code.claude.com/docs/en/worktrees | confirmed |
| Codex worktrees | `$CODEX_HOME/worktrees`, default `~/.codex/worktrees` | `git worktree remove`; skip pinned and in-progress threads | caution | https://developers.openai.com/codex/app/worktrees | unconfirmed |
| Conductor workspaces | `~/conductor/workspaces/<repo>/<workspace>` | `git worktree remove` | caution | https://conductor.build/docs/concepts/git-worktrees | unconfirmed |
| Large `.git` folder | `git count-objects -vH` | `git maintenance run --task=gc`; do not mix with `git gc` | caution | https://git-scm.com/docs/git-maintenance | confirmed |
| Git LFS objects | `.git/lfs/objects` | `git lfs prune` (preview with `--dry-run -v`); skip a repo with a shared `lfs.storage` | caution | https://github.com/git-lfs/git-lfs/blob/main/docs/man/git-lfs-prune.adoc | confirmed |
| Jujutsu workspaces | a `.jj` folder; compare `jj workspace list` with the folders on disk | `jj workspace forget` (keeps files) or `jj workspace remove` | caution | https://docs.jj-vcs.dev/latest/cli-reference/ | unconfirmed |
| Mercurial shares | `.hg/sharedpath` with a missing target | none; report only | dangerous | https://www.mercurial-scm.org/doc/hg.1.html | unconfirmed |

## Detection techniques

These techniques come from other cleaners. The fit column says how each one fits the rule-based scanner of dclean.

| Technique | Used by | Fit for dclean | Source | Status |
| --- | --- | --- | --- | --- |
| `CACHEDIR.TAG`: a regular file whose first 43 bytes are `Signature: 8a477f597d28d172789f06886806bc55` marks its folder as a cache | Cargo (`target/`), uv, ncdu | Good: one stat and a 43-byte read per folder. Show a tagged folder without a rule as "tagged cache, no rule", because a tag is only a hint. Never follow a symlinked tag. | https://bford.info/cachedir/ | confirmed |
| Minimum age from the mtime of the project | kondo `--older`, npkill `--older-than` | Good: add `min_age_days` to a rule. The scan already walks the project. | https://raw.githubusercontent.com/tbillington/kondo/master/README.md | confirmed |
| Minimum size | cargo-sweep `--maxsize`, cargo-clean-all `--keep-size` | Good: add `min_size` to a rule. The scan already has the size. | https://raw.githubusercontent.com/holmgr/cargo-sweep/master/README.md | confirmed |
| Tool-side last-use tracking | Cargo `cargo clean gc` (`--max-download-age`, `--max-download-size`) | Good as an official clean command when it is stable. | https://blog.rust-lang.org/2023/12/11/cargo-cache-cleaning/ | confirmed |
| Hide sensitive results by default | npkill `--include-sensitive` | Good: hide items above a safety level unless the person shows them. | https://raw.githubusercontent.com/voidcosmos/npkill/main/README.md | confirmed |
| Keep N versions | cargo-cache `--keep-duplicate-crates` | Fair: a new rule field that needs name and version parsing. | https://docs.rs/crate/cargo-cache/latest | unconfirmed |
| Project inactivity from the last commit | no tool found | Fair: the mtime of `.git/logs/HEAD` or `FETCH_HEAD` is free; `git log -1` costs a process. | https://git-scm.com/docs/gitrepository-layout | unconfirmed |
| Gitignore cross-check | no tool found | Fair: "ignored and next to a marker" is a stronger signal, but an ignored file is not always regenerable. | https://git-scm.com/docs/git-check-ignore | unconfirmed |
| Last access time | no tool found | Poor: `relatime` and `noatime` mounts make atime unreliable. | https://man7.org/linux/man-pages/man8/mount.8.html | unconfirmed |
| Duplicate files by size, then hash | czkawka | Poor for the scan: a separate mode with a hash pass over the content. | https://github.com/qarmin/czkawka | unconfirmed |

## Open questions

- Which Git version added `prunable` and `locked` to the porcelain output of `git worktree list`. dclean must handle an older Git without these lines.
- Which Cargo version writes `target/CACHEDIR.TAG`, and whether pip writes the tag.
- Whether `cargo clean gc` is stable now.
- The default disk image path of Docker Desktop on macOS: two third-party paths exist, and no official page names one.
- The current OrbStack data path: the Group Containers path or `~/.orbstack/data`.
- All `unconfirmed` rows, in particular the VS Code and Cursor data folders, `xcrun simctl runtime delete`, the Linux package manager commands, and the AI tool folders.
- The cleaners that the research did not read: CleanMyMac, mac-cleanup-py, BleachBit, OnyX, dua-cli, and DevCleaner for Xcode.
