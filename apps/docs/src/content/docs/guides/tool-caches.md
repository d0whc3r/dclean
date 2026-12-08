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

## Xcode DeviceSupport and Archives

On macOS, dclean lists each version folder of Xcode DeviceSupport and each Xcode archive as its own entry. It keeps the newest DeviceSupport version of each OS and never cleans an archive.

dclean reads these layouts, the same ones that [DevCleaner for Xcode](https://github.com/vashpan/xcode-dev-cleaner) reads:

| Folder | Entry | Example names |
| --- | --- | --- |
| `~/Library/Developer/Xcode/iOS DeviceSupport` | one folder for each OS version | `17.4 (21E213)`, `iPhone15,2 17.4 (21E213)`, `12.3 (16F156) arm64e` |
| `~/Library/Developer/Xcode/watchOS DeviceSupport` | one folder for each OS version | `Watch6,1 10.0 (21R355)` |
| `~/Library/Developer/Xcode/tvOS DeviceSupport` | one folder for each OS version | `AppleTV11,1 17.0 (21J354)` |
| `~/Library/Developer/Xcode/macOS DeviceSupport` | one folder for each OS version | `14.0 (23A344)`, `10.16` |
| `~/Library/Developer/Xcode/Archives` | `<date>/<name>.xcarchive` | `2026-03-01/Shop 01-03-2026, 10.00.xcarchive` |

A DeviceSupport folder name is an optional device model, the OS version, an optional build in parentheses, and an optional architecture. Xcode copies the debug symbols of the OS into it when you connect a device that runs that version. dclean compares the versions as numbers, so `17.10` is newer than `17.9`.

- The newest version of each OS is protected: dclean shows it and refuses to clean it.
- An older version can be moved to the Trash when you select it. A bulk selection skips it.
- A folder name that does not follow the layout is report-only.
- When a cleanup starts, dclean reads the folder again. It refuses a version that became the newest or a folder that was replaced since the review.
- dclean never offers the whole DeviceSupport folder. The same rules apply to a rule of yours whose path is a DeviceSupport folder or `Xcode/Archives`.

An archive holds the built app and its dSYMs. A dSYM holds the debug symbols of one build. It turns the memory addresses of a crash report of that build into function names and line numbers. Without the archive or its dSYMs, you cannot symbolicate the crash reports of a build that you shipped. dclean lists each archive with the name, the version, the build, and the date from its `Info.plist`, or with the name of its date folder. No cleanup in dclean removes an archive: delete one in the Xcode Organizer.

:::caution
The global paths and the clean commands of the built-in rules are not yet checked against the documentation of each tool. Check a rule before you delete with it.
:::
