---
title: Clean tool caches
description: Find and clean the global caches of npm, Cargo, Go, Xcode, and other tools.
sidebar:
  order: 7
---

Global rules point to the caches of your tools in your home folder, such as `~/.npm/_cacache` or `~/Library/Developer/Xcode/DerivedData`. dclean shows only the caches that exist on this machine.

## See the caches

- In the terminal, run `dclean caches`.
- In the UI, open the **Tool caches** tab.

The [rule format page](/dclean/reference/rules/#built-in-rules) lists every built-in cache rule.

## Clean a cache

Prefer the official clean command of the tool when the rule has one. For example, `go clean -cache` or `npm cache clean --force`. The tool then removes only what it can download or build again. In the UI, the inspector shows the command as **Run** followed by the command.

A cache with the safety level `caution` comes back only after a large download. Some builds fail offline until the download ends. Read [the safety model](/dclean/concepts/safety/).

:::caution
The global paths and the clean commands of the built-in rules are not yet checked against the documentation of each tool. Check a rule before you delete with it.
:::
