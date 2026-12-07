---
title: Use dclean from an AI client
description: Turn on the dclean MCP server and register it in Claude Code or another MCP client.
sidebar:
  order: 4
---

`dclean mcp` is an MCP (Model Context Protocol) server on stdin and stdout. An AI client can read scans, explain a path, propose rules, and drive the open dclean UI. It never deletes permanently and never runs a clean command. The [MCP reference](/dclean/reference/mcp/) lists the tools.

## Turn on the server

The server starts only when the config allows it.

1. Run `dclean config init` if you have no `config.toml`.
2. Set this in `config.toml`:

   ```toml
   [mcp]
   enabled = true
   ```

3. Optional: let the client move candidates to the Trash:

   ```toml
   [mcp]
   enabled = true
   allow_trash = true
   ```

## Register the server

In Claude Code:

```sh
claude mcp add dclean -- dclean mcp
```

Another MCP client needs the command `dclean mcp` with no arguments, over stdio.

## Drive the open UI

The `gui_*` tools control the desktop app or `dclean web` while it is open. The link is on by default (`gui_link = true`). The app serves the socket `gui.sock` in the config folder, with mode `0600`.

With the link, the client can switch tabs, set the filters of the Cleanup tab, select candidates, and start a new scan. You then review the selection and clean it yourself.

## Review a proposed rule

The `propose_rule` tool writes `rules.d/proposed-<id>.toml` with `enabled = false`. The rule has no effect until you read it and set `enabled = true`. Read [Add your own rules](/dclean/guides/custom-rules/).
