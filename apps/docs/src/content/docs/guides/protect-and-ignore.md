---
title: Protect and ignore folders
description: Keep folders out of the cleanup list with protected and ignored paths.
sidebar:
  order: 6
---

dclean never proposes a protected or ignored folder. Use these settings for a folder that you want to keep.

| Setting     | Effect                                                               |
| ----------- | -------------------------------------------------------------------- |
| `protected` | dclean never proposes this folder or anything in it.                 |
| `ignored`   | dclean never proposes this one folder. Folders in it can still show. |

## From the UI

In the inspector of the **Cleanup** tab:

- **Ignore this folder** adds the folder to `ignored`.
- **Protect** adds the project folder to `protected`.

The UI writes the change to `config.toml`.

## In config.toml

```toml
protected = ["~/projects/client-app"]
ignored = ["~/projects/tools/node_modules"]
```

`~/` is your home folder. Read the [config reference](/dclean/reference/config/).
