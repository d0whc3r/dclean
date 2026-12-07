---
title: Examples
description: Example configs and rule files for common setups.
---

Copy these examples and change them for your machine. The [config reference](/dclean/reference/config/) and the [rule format](/dclean/reference/rules/) list every key.

## Scan two folders

The app scans the first root when you do not name a folder.

```toml
[scan]
roots = ["~/projects", "~/work"]
```

## Keep the virtualenvs

Switch off the `python-venv` rule, so dclean never proposes `.venv` or `venv`:

```toml
[rules]
disabled = ["python-venv"]
```

## Protect a client project

```toml
protected = ["~/work/client-app"]
```

## Add a rule for Bazel

Save this as `rules.d/bazel.toml`:

```toml
[[rule]]
id = "bazel"
name = "Bazel"
ecosystem = "jvm"
safety = "safe"
markers = ["MODULE.bazel", "WORKSPACE"]
dirs = ["bazel-out"]
restore = "The next bazel build writes it again."
```

## Add a cache rule

Save this as `rules.d/sccache.toml`:

```toml
[[rule]]
id = "sccache"
name = "sccache"
ecosystem = "rust"
safety = "safe"
paths = ["~/Library/Caches/Mozilla.sccache", "~/.cache/sccache"]
restore = "sccache fills the cache again on the next builds."
```

## Let an AI client use dclean

```toml
[mcp]
enabled = true
allow_trash = true
```
