---
title: Use dclean from launchers and scripts
description: Call dclean from Raycast, Alfred, or a shell function, and read its JSON documents and exit codes.
sidebar:
  order: 8
---

A launcher or a script calls the `dclean` CLI with `--json` and reads one JSON document from stdout. The examples on this page only read: they scan, report, and look up the candidates of a folder. To clean, open the [desktop app](/dclean/guides/desktop/), the [web UI](/dclean/guides/web-ui/), or run `dclean clean` in a terminal, where you review each folder first.

## The contract

Each `--json` run prints exactly one JSON object with `schema_version` at the top level. The JSON documents section of the [App API](/dclean/reference/api/) page describes each document and the version rules.

The exit code tells the script which document it got:

- `0`: the command worked. Stdout has its document.
- `1`: the command failed. Stdout has `{ "schema_version": 1, "error": { "message": "..." } }`, and stderr is empty. A cleanup that fails for some folders, or that you stop with Ctrl-C, prints only its report, with `failed` above 0, and also exits with `1`.
- `2`: the arguments are wrong. Stdout is empty, and stderr has the usage text.

A scan that you stop with Ctrl-C prints no document.

Each example passes the folder as one quoted argument, `"$1"`, and never builds a command line from text. Give the absolute path of a folder.

## Raycast

A [script command](https://github.com/raycast/script-commands) shows the cleanable folders of a scan. Save it as `dclean-scan.sh` in your script commands folder and make it executable.

```bash
#!/bin/bash
# @raycast.schemaVersion 1
# @raycast.title Scan for cleanable folders
# @raycast.mode fullOutput
# @raycast.argument1 { "type": "text", "placeholder": "Folder" }

out=$(dclean scan "$1" --json)
case $? in
  0)
    jq -r '"\(.state.summary.cleanable_bytes / 1048576 | floor) MiB cleanable in \(.state.root)",
      (.candidates[] | "\(.size / 1048576 | floor) MiB  \(.rule_id)  \(.path)")' <<<"$out"
    ;;
  1)
    jq -r '.error.message' <<<"$out"
    exit 1
    ;;
  *)
    echo "Wrong arguments"
    exit 2
    ;;
esac
```

## Alfred

A [script filter](https://www.alfredapp.com/help/workflows/inputs/script-filter/) lists the candidates of a folder from a plan of the cleanup. `--dry-run` prints the plan and changes nothing. In the workflow, set the language to `/bin/bash`, pass the input as `argv`, and turn off "Alfred filters results". Connect the result to a "Reveal in Finder" action, so that you can look at the folder.

```bash
out=$(dclean clean "$1" --dry-run --json)
case $? in
  0)
    jq '{items: [.items[] | {
      title: .path,
      subtitle: "\(.size / 1048576 | floor) MiB, \(.rule_id), \(.safety)",
      arg: .path,
      type: "file"
    }]}' <<<"$out"
    ;;
  1)
    jq '{items: [{title: "Lookup failed", subtitle: .error.message, valid: false}]}' <<<"$out"
    ;;
  *)
    echo '{"items": [{"title": "Wrong arguments", "valid": false}]}'
    ;;
esac
```

## Shell

These bash and zsh functions use [`jq`](https://jqlang.org/). Add them to `~/.bashrc` or `~/.zshrc`. `dreport` shows the free space of the volume, the change since the scan before the last one, and the size of the tool caches.

```bash
dreport() {
  local usage change caches
  usage=$(dclean df "$1" --json) || { jq -r '.error.message // empty' <<<"$usage" >&2; return 1; }
  change=$(dclean diff "$1" --json) || { jq -r '.error.message // empty' <<<"$change" >&2; return 1; }
  caches=$(dclean caches --json) || { jq -r '.error.message // empty' <<<"$caches" >&2; return 1; }
  jq -r '"\(.mount): \(.free_bytes / 1073741824 | floor) GiB free (\(.used_percent)% used)"' <<<"$usage"
  jq -r 'if .reason then .reason else "cleanable change: \(.cleanable.change / 1048576 | floor) MiB" end' <<<"$change"
  jq -r '"caches: \(.reclaimable_bytes / 1048576 | floor) MiB"' <<<"$caches"
}

dcandidates() {
  local plan
  plan=$(dclean clean "$1" --dry-run --json) || { jq -r '.error.message // empty' <<<"$plan" >&2; return 1; }
  jq -r '.items[] | "\(.size)\t\(.rule_id)\t\(.path)"' <<<"$plan"
}
```

Run `dreport ~/projects` or `dcandidates ~/projects`. The `// empty` part keeps the output empty on exit code `2`, when stdout has no document.
