#!/usr/bin/env bash
# Writes the CLI reference page from the clap help of the dclean binary.
# Usage: apps/docs/scripts/cli-reference.sh   (from the repository root, or from anywhere)
set -euo pipefail

root="$(cd "$(dirname "$0")/../../.." && pwd)"
out="$root/apps/docs/src/content/docs/reference/cli.md"
cd "$root"
# A temporary config folder, so the binary never reads or writes the real config or history.db.
XDG_CONFIG_HOME="$(mktemp -d)"
export XDG_CONFIG_HOME
trap 'rm -rf "$XDG_CONFIG_HOME"' EXIT
cargo build --locked --quiet -p dclean
bin="$root/target/debug/dclean"

# Prints the subcommands of a help text: the first word of each line of its "Commands:" block.
subcommands() {
  awk '/^Commands:/ { on = 1; next } on && /^$/ { exit } on && $1 != "help" { print $1 }'
}

section() {
  local level="$1" name="$2"
  shift 2
  local help
  # oxfmt strips trailing spaces, so the page matches the formatted file.
  help="$("$bin" "$@" --help | sed 's/[[:space:]]*$//')"
  printf '\n%s `%s`\n\n```text\n%s\n```\n' "$level" "$name" "$help"
  while read -r sub; do
    section "$level#" "$name $sub" "$@" "$sub"
  done < <(subcommands <<<"$help")
}

{
  cat <<'EOF'
---
title: CLI
description: Every command and option of the dclean CLI, from its built-in help.
sidebar:
  order: 1
---

This page lists the help text of each `dclean` command. The script `apps/docs/scripts/cli-reference.sh` writes it from the clap definitions in `crates/cli`, so do not edit it by hand. Run `make docs-cli` after you change the CLI.
EOF
  section '##' dclean
} >"$out"
echo "wrote $out"
