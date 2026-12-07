.DEFAULT_GOAL := help
.PHONY: help check ci deps audit fmt lint test build release cli gui clean

help: ## Show the targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-8s %s\n", $$1, $$2}'

check: lint test ## Format check, clippy, and tests

ci: lint deps audit test ## Run the checks of the Quality workflow (needs cargo-machete and cargo-deny)

deps: ## Find unused direct dependencies
	cargo machete crates

audit: ## Check advisories and dependency sources (needs network)
	cargo deny --locked check advisories sources

fmt: ## Format the code
	cargo fmt --all

lint: ## Check formatting and run clippy
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings

test: ## Run the tests
	cargo test --locked --workspace

build: ## Build all crates (debug)
	cargo build --workspace

release: ## Build optimized binaries in target/release
	cargo build --release --workspace

cli: ## Run the CLI, for example: make cli ARGS="scan ~/projects"
	cargo run --release -p dclean -- $(ARGS)

gui: ## Run the GUI, for example: make gui ARGS=~/projects
	cargo run --release -p dclean-gui -- $(ARGS)

clean: ## Remove build artifacts
	cargo clean
