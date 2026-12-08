---
title: MCP clients
description: How to add the dclean MCP server to each MCP client, from the table of clients in the code.
sidebar:
  order: 6
---

This page lists the MCP clients that dclean knows, with the link to the official docs of each one. The script `apps/docs/scripts/mcp-clients.sh` writes it from the table in `crates/app/src/mcp_clients.rs`, the same table that the MCP tab and `dclean mcp setup` use, so do not edit it by hand. Run `make docs-mcp` after you change the table.

Replace `/path/to/dclean` with the full path of the binary, for example the output of `command -v dclean`. A desktop client may not have the PATH of your shell. `dclean mcp setup <client>` prints the same text with the real path, and `dclean mcp setup <client> --write` adds the entry to the config file of a client without a CLI command, after it shows the diff and you confirm.

## Claude Code

Official docs: <https://code.claude.com/docs/en/mcp>

Run:

```sh
claude mcp add --transport stdio --scope user dclean -- /path/to/dclean mcp
```

The command writes this to `~/.claude.json` (JSON, user scope):

```json
{
  "mcpServers": {
    "dclean": { "type": "stdio", "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## Claude Desktop

Official docs: <https://modelcontextprotocol.io/docs/develop/connect-local-servers>

Add this to `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS and `~/.config/Claude/claude_desktop_config.json` on Linux (JSON, user scope):

```json
{
  "mcpServers": {
    "dclean": { "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## Codex CLI

Official docs: <https://developers.openai.com/codex/mcp>

Run:

```sh
codex mcp add dclean -- /path/to/dclean mcp
```

The command writes this to `~/.codex/config.toml` (TOML, user scope):

```toml
[mcp_servers.dclean]
command = "/path/to/dclean"
args = ["mcp"]
```

## Gemini CLI

Official docs: <https://geminicli.com/docs/tools/mcp-server/>

Run:

```sh
gemini mcp add -s user dclean /path/to/dclean mcp
```

The command writes this to `~/.gemini/settings.json` (JSON, user scope):

```json
{
  "mcpServers": {
    "dclean": { "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## Cursor

Official docs: <https://docs.grok.com/build/agents-window/mcp>

Add this to `~/.cursor/mcp.json` (JSON, user scope):

```json
{
  "mcpServers": {
    "dclean": { "type": "stdio", "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## VS Code (GitHub Copilot)

Official docs: <https://code.visualstudio.com/docs/copilot/customization/mcp-servers>

Run:

```sh
code --add-mcp '{"name":"dclean","type":"stdio","command":"/path/to/dclean","args":["mcp"]}'
```

## Windsurf

Official docs: <https://docs.windsurf.com/plugins/cascade/mcp>

The docs of this client do not give one config file for macOS and Linux. Follow its docs to add a stdio server named `dclean` that runs `/path/to/dclean` with the argument `mcp`.

## Zed

Official docs: <https://zed.dev/docs/ai/mcp>

Add this to `~/.config/zed/settings.json` (JSON, user scope):

```json
{
  "context_servers": {
    "dclean": { "command": "/path/to/dclean", "args": ["mcp"], "env": {} }
  }
}
```

## Cline

Official docs: <https://docs.cline.bot/mcp/configuring-mcp-servers>

Run:

```sh
cline mcp add dclean --yes -- /path/to/dclean mcp
```

The command writes this to `~/.cline/data/settings/cline_mcp_settings.json` (JSON, user scope):

```json
{
  "mcpServers": {
    "dclean": { "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## Continue

Official docs: <https://docs.continue.dev/customize/deep-dives/mcp>

Add this to `.continue/mcpServers/dclean.json` (JSON, project scope):

```json
{
  "mcpServers": {
    "dclean": { "command": "/path/to/dclean", "args": ["mcp"] }
  }
}
```

## Goose

Official docs: <https://goose-docs.ai/docs/getting-started/using-extensions>

Add this to `~/.config/goose/config.yaml` (YAML, user scope):

```yaml
extensions:
  dclean:
    name: dclean
    cmd: '/path/to/dclean'
    args: [mcp]
    enabled: true
    type: stdio
    timeout: 300
```

## opencode

Official docs: <https://opencode.ai/docs/mcp-servers>

Run:

```sh
opencode mcp add --global dclean -- /path/to/dclean mcp
```

The command writes this to `~/.config/opencode/opencode.json` (JSON, user scope):

```json
{
  "mcp": {
    "servers": {
      "dclean": { "type": "local", "command": ["/path/to/dclean", "mcp"] }
    }
  }
}
```
