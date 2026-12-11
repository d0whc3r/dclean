---
title: Protect and ignore folders
description: Keep folders out of the cleanup list with protected and ignored paths.
sidebar:
  order: 6
---

dclean never proposes a protected or ignored folder. Use these settings for a folder that you want to keep.

![The Protected tab, with each protected and ignored path and its state](../../../assets/screenshots/protected-dark.png)

| Setting     | Effect                                                               |
| ----------- | -------------------------------------------------------------------- |
| `protected` | dclean never proposes this folder or anything in it.                 |
| `ignored`   | dclean never proposes this one folder. Folders in it can still show. |

## From the UI

In the inspector of the **Cleanup** tab:

- **Ignore this folder** adds the folder to `ignored`.
- **Protect** adds the project folder to `protected`.

The UI writes the change to `config.toml`.

The **Protected** tab lists every protected and ignored path with its scope and its state: present, missing, or on a volume that is not mounted. Filter the list by path, kind, or state. Add a path, edit it, remove it, or make a protected path ignored and back. Each change asks first, and its message has an Undo. dclean saves the real folder of a symlink. It refuses a path that names the folder of another saved path, that lies inside a protected folder, or that changed in another window since the list loaded. A removed path makes its items eligible again at the next scan; dclean starts no cleanup.

## In config.toml

```toml
protected = ["~/projects/client-app"]
ignored = ["~/projects/tools/node_modules"]
```

`~/` is your home folder. Read the [config reference](/dclean/reference/config/).
