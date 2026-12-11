---
title: Use dclean from an AI client
description: Turn on the dclean MCP server and register it in your MCP client.
sidebar:
  order: 4
---

`dclean mcp` is an MCP (Model Context Protocol) server on stdin and stdout. An AI client can read scans, explain a path, propose rules, and drive the open dclean UI. It never deletes permanently and never runs a clean command. The [MCP reference](/dclean/reference/mcp/) lists the tools.

![The MCP tab, with the setup steps and the calls of AI clients](../../../assets/screenshots/mcp-dark.png)

## Turn on the server

The server starts only when the config allows it. Use the switches of the MCP tab in the desktop app or `dclean web`, or the keys `e`, `t`, and `g` of the MCP tab in `dclean tui`. They write `[mcp]` in `config.toml`. Turning on the moves to the Trash asks for a confirmation.

To edit the file by hand:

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

Each MCP client needs a stdio server named `dclean` that runs the full path of the `dclean` binary with the argument `mcp`. A desktop client may not have the PATH of your shell, so give the full path.

The MCP tab guides you in four steps: turn on the server, pick the client, add dclean, and check the connection. For each client it shows the CLI command or the config file and the snippet, with copy buttons, and whether dclean is already in the config file of the client. For a client without a CLI command, Add to this client shows the diff, and writes the entry after you confirm. It keeps a copy of the file in `<file>.dclean-backup` and does not change the other servers.

In a terminal, `dclean mcp setup` lists the clients and what dclean finds in their config files. `dclean mcp setup <client>` prints the command or the snippet with the full path, and `--write` adds the entry after it shows the diff and you confirm.

The [MCP clients](/dclean/reference/mcp-clients/) page lists each client with its official docs. For example, in Claude Code:

```sh
claude mcp add --transport stdio --scope user dclean -- /path/to/dclean mcp
```

## See what the AI client did

dclean records each tool call in `history.db`: the time, the tool, a summary of the arguments, the result, and the bytes moved to the Trash. The MCP tab shows the calls and the errors by tool and by day, the last call, the bytes moved to the Trash, and the recent calls. It also says whether an app answers on the GUI link now.

## Drive the open UI

The `gui_*` tools control the desktop app or `dclean web` while it is open. The link is on by default (`gui_link = true`). The app serves the socket `gui.sock` in the config folder, with mode `0600`.

With the link, the client can switch tabs, set the filters of the Cleanup tab, select candidates, and start a new scan. You then review the selection and clean it yourself.

## Review a proposed rule

The `propose_rule` tool writes `rules.d/proposed-<id>.toml` with `enabled = false`. The rule has no effect until you read it and set `enabled = true`. Read [Add your own rules](/dclean/guides/custom-rules/).
