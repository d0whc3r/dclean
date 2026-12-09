#!/usr/bin/env bash
# Writes the MCP clients page from the table of clients in crates/app/src/mcp_clients.rs.
# Usage: apps/docs/scripts/mcp-clients.sh   (from the repository root, or from anywhere)
set -euo pipefail

root="$(cd "$(dirname "$0")/../../.." && pwd)"
out="$root/apps/docs/src/content/docs/reference/mcp-clients.md"
cd "$root"
# A temporary config folder, so the binary never reads or writes the real config or history.db.
XDG_CONFIG_HOME="$(mktemp -d)"
export XDG_CONFIG_HOME
trap 'rm -rf "$XDG_CONFIG_HOME"' EXIT
cargo build --locked --quiet -p dclean

{
  cat <<'HEAD'
---
title: MCP clients
description: How to add the dclean MCP server to each MCP client, from the table of clients in the code.
sidebar:
  order: 6
---

This page lists the MCP clients that dclean knows, with the link to the official docs of each one. The script `apps/docs/scripts/mcp-clients.sh` writes it from the table in `crates/app/src/mcp_clients.rs`, the same table that the MCP tab and `dclean mcp setup` use, so do not edit it by hand. Run `make docs-mcp` after you change the table.

Replace `/path/to/dclean` with the full path of the binary, for example the output of `command -v dclean`. A desktop client may not have the PATH of your shell. `dclean mcp setup <client>` prints the same text with the real path, and `dclean mcp setup <client> --write` adds the entry to the config file of a client without a CLI command, after it shows the diff and you confirm.
HEAD
  "$root/target/debug/dclean" mcp setup --markdown /path/to/dclean
} >"$out"
echo "wrote $out"
