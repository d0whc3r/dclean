---
title: Use the web UI
description: Run the dclean UI in your browser with dclean web.
sidebar:
  order: 3
---

`dclean web` serves the dclean UI on your machine and opens it in your browser. The UI is the same as in the [desktop app](/dclean/guides/desktop/). The CLI binary has the UI in it, so you need nothing else.

## Start the web UI

```sh
dclean web
```

The command prints a URL such as `http://127.0.0.1:PORT/?token=T` and opens it. Keep the terminal open while you use the UI. Press `Ctrl+C` to stop it.

## Update the web UI

At start, `dclean web` checks the latest GitHub release. When a newer version exists, it downloads the CLI in the background and replaces its binary. The UI then shows a toast with **Restart**. **Restart** starts the new version on the same port with the same session token, and the page reloads. While a scan or a cleanup job runs, the server refuses the restart with the status 409, and the toast comes back. Wait for the scan or the job to end, and then click **Restart** again. To switch the check off, set [`[update] auto = false`](/dclean/reference/config/#update).

## Options

| Option      | Effect                                                                |
| ----------- | --------------------------------------------------------------------- |
| `--port N`  | Listen on port `N`. The default `0` lets the system pick a free port. |
| `--no-open` | Print the URL, but do not open the browser.                           |

## Security

- The server listens on `127.0.0.1` only. Other machines cannot connect.
- The URL has a random session token. A request without the token gets the status 401.
- The server refuses a `Host` header other than `127.0.0.1:PORT` or `localhost:PORT`. This blocks DNS rebinding.

If you close the tab, open the printed URL again. A URL without the token does not work.
