---
title: Manage the rules
description: Find, switch, test, edit, approve, and import cleanup rules in the Rules tab and with dclean rules.
sidebar:
  order: 10
---

The **Rules** tab and the `dclean rules` commands show every cleanup rule and change it. A rule finds the folders that dclean can clean. To write the TOML of a rule, read [Add your own rules](/dclean/guides/custom-rules/).

![The Rules tab, with the rules found on this machine and their filters](../../../assets/screenshots/rules-dark.png)

## Find a rule

The Rules tab has two lists: **Found on this machine** and **Other rules**. Filter them by text, **Rule kind** (project or tool cache), **Origin**, **Ecosystem**, **Safety**, and **On or off**. Click the info button of a rule to open its details: what it matches, what cleaning does, how the space comes back, its limits, its sources, and what the last scan found.

In the terminal:

```sh
dclean rules
dclean rules --scan ~/projects
dclean rules show cargo
```

`dclean rules` prints each rule with its state, safety, origin, the count and size of what the last scan found, and its paths. Add `--scan PATH` to scan a folder and measure the tool caches first, so the counts are filled.

## The origin of a rule

| Origin | Where the rule comes from |
| --- | --- |
| Built-in | The built-in rule files of dclean. |
| Override | A file in `rules.d` with the id of a built-in rule. |
| Custom | A file in `rules.d` with a new id. |
| Proposed | A file `rules.d/proposed-<id>.toml` that an AI client wrote. It is off until you approve it. |
| Package | A folder of `[rules] packages`. |
| External | A file of `[rules] files`. |

A package rule and an external rule are off until you switch them on. Read [the config reference](/dclean/reference/config/#rule-packages).

## Switch a rule on or off

- In the Rules tab, use the switch of the rule.
- In the terminal, run `dclean rules disable <id>` or `dclean rules enable <id>`.

dclean writes the change to `[rules] disabled` in `config.toml`, or to `[rules] approved` for a package or an external rule. A rule with `enabled = false` in its file stays off until you edit the file. Scan again to see what a rule finds after you switch it on.

## Test, edit, and duplicate a rule

- **New rule** opens the editor with an empty rule. **Save rule** writes `rules.d/<id>.toml`.
- **Edit** in the actions of a custom rule or an override opens it in the editor.
- **Duplicate** copies any rule under a new id. The same id makes an override of a built-in rule.
- **Copy TOML** copies the rule as TOML.

The preview of the editor shows what the rule finds now. It never runs a clean command and never deletes.

In the terminal:

```sh
dclean rules test my-rule.toml --scan ~/projects
dclean rules edit cargo
dclean rules clone cargo my-cargo
dclean rules new --from ~/.cache/mytool
```

`dclean rules edit` and `dclean rules new` open the rule in `$VISUAL` or `$EDITOR`, and save it when it is valid.

## Approve a proposed rule

When an AI client proposes rules, the Rules tab shows how many wait for review. Click **Show proposed rules** to list them. Read each rule, and then click **Approve** in its actions. dclean moves the rule to `rules.d/<id>.toml` and switches it on. **Discard** removes the proposal.

In the terminal, run `dclean rules approve <id>`.

## Delete a rule

The actions of a rule show the removal that applies to its origin:

- **Delete** removes the file of a custom rule.
- **Reset to built-in** removes the file of an override, so the built-in rule applies again.
- **Discard** removes the file of a proposed rule.

Each removal asks for a confirmation. You cannot delete a built-in rule: switch it off instead. In the terminal, run `dclean rules remove <id>`.

## Import and export rules

**Import TOML** reads pasted TOML or `.toml` files. dclean checks each rule first and shows the result. Nothing goes to `rules.d` until you confirm. **Import only the valid rules** saves the valid rules when other rules are invalid.

```sh
dclean rules import team-rules.toml --dry-run
dclean rules import team-rules.toml --only-valid
```

**Export selected** writes the selected rules to one TOML file. In the terminal, run `dclean rules export <id>... --output file.toml`.

## In the terminal UI

The Rules tab of `dclean tui` has the same actions. Press `space` to switch a rule, `o` to filter by origin, `t` to test, `e` to edit, `C` to clone, `A` to approve, and `D` to delete. Read [the keys of the terminal UI](/dclean/reference/tui-keys/#rules).
