---
title: Add your own rules
description: Add, replace, or switch off cleanup rules with files in rules.d.
sidebar:
  order: 5
---

A rule file in `rules.d` adds a rule, replaces a built-in rule, or switches a rule off. The [rule format](/dclean/reference/rules/) lists every field.

## Add a rule

1. Find the config folder with `dclean config path`.
2. Run `dclean config init` if the folder has no `rules.d`.
3. Write a file such as `rules.d/bazel.toml`:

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

4. Check that dclean reads it:

   ```sh
   dclean rules
   ```

dclean reads every `*.toml` file in `rules.d`, in name order.

## Start a rule from a folder

Start a cache rule from a folder that dclean does not know yet. dclean makes a draft and opens it in the editor, and only Save writes the rule.

- In the UI, open the folder in the Explorer, or select it in Cleanup, and click **New rule from this folder**.
- In the terminal, run `dclean rules new --from ~/.cache/mytool`. Add `--print` to print the draft and write nothing.
- In `dclean tui`, press `n` in the Explorer.

The draft has the folder as its only path, safety `caution`, and a `restore` text to fill in. Closing the editor, or leaving the file empty or unchanged, saves nothing.

## Check a rule before you save it

The preview of the editor and `dclean rules test` show what a rule finds now. They never run a clean command and never delete.

- When the rule finds nothing, the preview says why: for example, a path is missing, is a symlink, or is under `protected` or `ignored`, or `min_age_days` or `min_size` skips each match.
- When a path starts with your home folder, such as `/Users/me/.cache/mytool`, the rule works for you only. Click **Use ~/** to write it as `~/.cache/mytool`. The editor changes the path only when you click.

## Replace a built-in rule

Give your rule the `id` of the built-in rule. The later rule replaces the earlier one. For example, this file adds `.svelte-kit` to the `node` rule:

```toml
[[rule]]
id = "node"
name = "Node.js"
ecosystem = "js"
safety = "safe"
markers = ["package.json"]
dirs = [
  "node_modules",
  ".angular",
  ".next",
  ".nuxt",
  ".turbo",
  ".parcel-cache",
  ".expo",
  ".svelte-kit",
]
restore = "Your package manager installs it again from the lockfile."
```

## Switch a rule off

You can switch a rule off in two ways:

- Add its id to `[rules] disabled` in `config.toml`. The **Rules** tab of the UI does this for you.
- Set `enabled = false` in its rule file. The UI cannot switch this rule on. Edit the file to switch it on.

```toml
[rules]
disabled = ["python-venv"]
```

## Share rules with a team

A rule file is plain TOML. Keep your team's rules in a repository and copy or link the files into `rules.d`.

To export rules to one file, select them in the **Rules** section and click **Export selected**. The desktop app opens a save dialog, and the browser downloads `dclean-rules.toml`. In the terminal, run `dclean rules export bazel node --output team-rules.toml`.

Load the exported file through `[rules] files` in `config.toml`:

```toml
[rules]
files = ["~/team/team-rules.toml"]
```

A rule of `[rules] files` stays off until you switch it on in the **Rules** tab or with `dclean rules enable <id>`. This adds its id to `[rules] approved`. Its id must differ from the id of every built-in rule and every earlier rule.

A rule with a `clean_cmd` loads only from `rules.d`, so the UI warns when you export one. Put that rule in `rules.d` instead.
