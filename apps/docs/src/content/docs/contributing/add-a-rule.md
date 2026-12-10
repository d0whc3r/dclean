---
title: Add a built-in rule
description: Add a rule to the built-in rule files and check it.
sidebar:
  order: 3
---

The built-in rules are in `crates/core/src/rules/`, one file for each ecosystem, for example `rust.toml`. A user can add the same rule in `rules.d`. Add a built-in rule only when it helps most users.

## Steps

1. Read the documentation of the tool. Find the folder that the tool writes again on its own, and the official clean command, if one exists.
2. Add a `[[rule]]` table to the file of its ecosystem in `crates/core/src/rules/`. Its `ecosystem` must be the name of that file. For a new ecosystem, add a file and list it in `BUILTIN_FILES` in `crates/core/src/rules.rs`. The [rule format](/dclean/reference/rules/) lists the fields.
3. Choose the safety level with care. Use `caution` when the folder comes back only after a large download, or when the user loses local state.
4. Write a `restore` text. Tell the user how the folder comes back.
5. Run the tests:

   ```sh
   cargo test -p dclean-core
   ```

6. Check the rule on a real project:

   ```sh
   make cli ARGS="scan ~/projects"
   ```

The tables of built-in rules on this site read the files of `crates/core/src/rules/` when the site builds, so they update by themselves.

## Rules for rules

- A project rule needs a marker that proves the project, for example `Cargo.toml` next to `target`.
- Check the rule against the official documentation of its tool, and record the result in a `[rule.disposition]` table, before the rule ships on.
- Do not add a rule that can remove source code or user data.
- In your pull request, link the page of the tool documentation that describes the folder or the clean command.
