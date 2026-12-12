.DEFAULT_GOAL := help
.PHONY: help install setup-rust dev dev-web web cli build build-web build-docs screenshots docs-cli docs-cli-check docs-mcp docs-mcp-check clean \
	format format-js format-rust format-check format-check-js format-check-rust fix \
	lint lint-js lint-rust lint-rust-windows lint-rust-macos typecheck check ci ci-js ci-rust ci-rust-lint ci-rust-test test test-js test-rust test-install e2e bench deps audit

help: ## Show the targets
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z0-9_-]+:.*## / { printf "  %-18s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

install: ## Install the JavaScript dependencies from the lockfile
	pnpm install --frozen-lockfile

setup-rust: ## Install the pinned Rust toolchain and quality tools
	rustup show active-toolchain
	pnpm run setup:rust

dev: ## Start the desktop app with Tauri
	pnpm run start

dev-web: ## Start only the frontend with Vite
	pnpm run dev

web: build-web ## Build the UI and start `dclean web`, for example: make web ARGS="--port 8080"
	cargo run --release -p dclean -- web $(ARGS)

cli: ## Run the CLI, for example: make cli ARGS="scan ~/projects"
	cargo run --release -p dclean -- $(ARGS)

build: ## Build the desktop app and its bundles
	pnpm run tauri build

build-web: ## Typecheck and build the frontend into apps/desktop/dist
	pnpm run build

build-docs: ## Build the docs site into apps/docs/dist; a broken link fails the build
	pnpm --filter @dclean/docs build

screenshots: build-web ## Write the docs screenshots: build dclean, then run Playwright on a fixture tree
	cargo build --locked --release -p dclean
	pnpm --filter @dclean/docs screenshots
	DCLEAN_DOCS_TUI=$(CURDIR)/apps/docs/src/assets/screenshots/tui.txt cargo test --locked -p dclean-tui docs_capture

docs-cli: ## Write the CLI reference page of the docs site from the clap help
	apps/docs/scripts/cli-reference.sh

docs-cli-check: docs-cli ## Fail when the CLI reference page does not match the CLI
	git diff --exit-code -- apps/docs/src/content/docs/reference/cli.md

docs-mcp: ## Write the MCP clients page of the docs site from the table of clients
	apps/docs/scripts/mcp-clients.sh

docs-mcp-check: docs-mcp ## Fail when the MCP clients page does not match the table of clients
	git diff --exit-code -- apps/docs/src/content/docs/reference/mcp-clients.md

clean: ## Remove the Rust and frontend builds
	cargo clean
	command rm -f -r -- apps/desktop/dist apps/docs/dist

format: format-js format-rust ## Format the frontend files and Rust
format-js: ## Format with oxfmt
	pnpm run format
format-rust: ## Format Rust with rustfmt
	pnpm run format:rust

format-check: format-check-js format-check-rust ## Check formatting without changes
format-check-js: ## Check oxfmt formatting
	pnpm run format:check
format-check-rust: ## Check rustfmt formatting
	pnpm run format:rust:check

fix: ## Apply the lint fixes and format both languages
	pnpm run format:fix

lint: lint-js lint-rust ## Run oxlint and clippy
lint-js: ## Run oxlint with type-aware rules
	pnpm run lint
lint-rust: ## Run locked clippy on all workspace targets
	pnpm run lint:rust
# cargo-xwin downloads the Microsoft CRT and Windows SDK; XWIN_ACCEPT_LICENSE accepts their license.
lint-rust-windows: ## Run locked clippy for Windows x64 with cargo-xwin
	XWIN_ACCEPT_LICENSE=1 pnpm run lint:rust:windows
# The Quality workflow runs on Linux; this check keeps the macOS-only code, such as
# crates/core/src/fsmeta/bulk.rs, under clippy there. On Linux, cargo-zigbuild and the macOS SDK of
# the CI image (MACOS_SDK_DIR) compile the C code of the dependencies for macOS.
LINT_MACOS = clippy --locked --workspace --all-targets --all-features --target aarch64-apple-darwin -- -D warnings
lint-rust-macos: ## Run locked clippy for macOS arm64
ifeq ($(shell uname -s),Darwin)
	cargo $(LINT_MACOS)
else
	SDKROOT="$$(find "$${MACOS_SDK_DIR:-/opt/macos-sdk}" -maxdepth 1 -name 'MacOSX*.sdk' -print -quit)" \
		cargo-zigbuild $(LINT_MACOS)
endif

typecheck: ## Check TypeScript in the root and the workspace packages
	pnpm run typecheck

check: format-check lint typecheck ## Run the daily checks without changes

ci: ci-js ci-rust ## Run all the checks of the Quality workflow
ci-js: format-check-js lint-js typecheck test-js build-web build-docs ## Run the JavaScript checks of the Quality workflow
ci-rust: ci-rust-lint ci-rust-test ## Run the Rust checks of the Quality workflow
ci-rust-lint: format-check-rust deps audit lint-rust lint-rust-windows lint-rust-macos ## Run the Rust lint checks of the Quality workflow
ci-rust-test: test-rust test-install docs-cli-check docs-mcp-check ## Run the Rust tests, the install.sh test, and the docs checks of the Quality workflow

test: test-js test-rust ## Run the frontend and Rust tests
test-js: ## Run the frontend tests
	pnpm run test
test-rust: ## Run the locked Rust workspace tests
	cargo test --locked --workspace --no-fail-fast
test-install: ## Test install.sh offline against a fake release
	sh scripts/test-install.sh
.PHONY: test-mounts
test-mounts: ## Test the mount-point rules with real mounts in a user namespace (Linux only)
	sh scripts/test-mounts.sh
e2e: ## Build the UI and the CLI, then run the Playwright journeys against `dclean web`
	pnpm run e2e
bench: ## Build the release CLI, then scan the default, deep, and flat fixture trees and print wall time, CPU time, and peak memory
	cargo build --locked --release -p dclean
	python3 scripts/bench-scan.py

deps: ## Find unused direct Rust dependencies
	pnpm run lint:rust:deps

audit: ## Check Rust advisories and dependency sources (needs network)
	pnpm run audit:rust
