//! The items that "Remove one" offers for a cache, such as the Podman machines, the pyenv
//! versions, or the images of an engine, from the `[[rule.items]]` tables of its rule, and the
//! removal of one of them.

use crate::clean::{Candidate, verify};
use crate::guard::Guard;
use crate::rules::{Rule, placeholders};
use crate::{Error, expand_home, run_with_timeout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// A list command that runs longer is killed: it only reads the state of the tool.
const LIST_TIMEOUT: Duration = Duration::from_secs(15);

/// In `list` and `remove` of a container engine row: the CLI and its endpoint or connection.
const ENGINE: &str = "{engine}";

/// How the output of `list` gives the rows, or that the rows are entries of the rule path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ItemFormat {
    /// One row per line: the trimmed line is the value of the one placeholder.
    #[default]
    Lines,
    /// One row per line, in columns split by `separator` (default: runs of spaces and tabs).
    Table,
    /// A JSON document: the array at `rows` holds one object per row.
    Json,
    /// The entries of the rule path at `depth`; a removal moves the entry to the Trash.
    Subfolders,
}

/// Where a value comes from: a 1-based column of a `table` row, or a JSON pointer in a `json` row.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(untagged)]
pub enum ItemField {
    Column(u32),
    Pointer(String),
}

/// One `[[rule.items]]` table: the items of one kind, and how to list and remove one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct ItemTable {
    /// The kind of item, in the singular, such as `machine`: "Remove one machine…".
    pub name: String,
    #[serde(default)]
    pub format: ItemFormat,
    /// The `sh` command that prints the items, run in the home folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<String>,
    /// The `sh` command that removes one item, with a `<placeholder>` for each field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<String>,
    /// The official `sh` command that removes every item of this kind at once, without
    /// placeholders, such as `{engine} image prune --all --force`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_all: Option<String>,
    /// The source of the value of each placeholder of `remove`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, ItemField>,
    /// The source of a text shown next to the values, such as the name of a simulator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<ItemField>,
    /// `table`: the header lines to skip.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skip: u32,
    /// `table`: the column separator, such as `,`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// `json`: the JSON pointer of the array of rows; the root when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<String>,
    /// `subfolders`: the depth of the entries below the rule path, 1 by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    /// `subfolders`: the entry names that are never offered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// The official page that documents the list and the removal, or the layout of the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One item: the values of the placeholders of `remove` in their order in it (for `subfolders`,
/// the path of the entry below the rule path), and an optional label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ItemRow {
    pub values: Vec<String>,
    pub label: Option<String>,
}

/// How [`item_removal`] removes the chosen item.
#[derive(Debug)]
pub enum ItemRemoval {
    /// The `remove` command of the table, not started yet, and its text for a person.
    Command(Command, String),
    /// A `subfolders` entry, which goes to the Trash.
    Trash(PathBuf),
}

impl ItemTable {
    /// The names of the placeholders of `remove`, in their order in it.
    pub fn placeholder_names(&self) -> Vec<String> {
        let remove = self.remove.as_deref().unwrap_or_default();
        placeholders(remove)
            .map(|span| remove[span.start + 1..span.end - 1].to_owned())
            .collect()
    }

    fn depth(&self) -> u32 {
        self.depth.unwrap_or(1)
    }

    /// The problem of the table, for [`Rule::validate`].
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("the name is empty".into());
        }
        if self
            .source
            .as_ref()
            .is_some_and(|u| !u.starts_with("https://"))
        {
            return Err("the source is not an https:// link".into());
        }
        if self.format == ItemFormat::Subfolders {
            let command_keys = self.list.is_some()
                || self.remove.is_some()
                || self.remove_all.is_some()
                || !self.fields.is_empty()
                || self.label.is_some();
            if command_keys {
                return Err(
                    "a subfolders table has no list, remove, remove_all, fields, or label".into(),
                );
            }
            return match self.depth() {
                1..=4 => Ok(()),
                _ => Err("the depth is 1 to 4".into()),
            };
        }
        let (Some(list), Some(_)) = (&self.list, &self.remove) else {
            return Err("a command table needs list and remove".into());
        };
        if list.trim().is_empty() {
            return Err("the list command is empty".into());
        }
        if let Some(all) = &self.remove_all
            && (all.trim().is_empty() || placeholders(all).next().is_some())
        {
            return Err("remove_all is a command with no <placeholder>".into());
        }
        let names = self.placeholder_names();
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        if names.is_empty() || unique.len() != names.len() {
            return Err("remove needs one or more <placeholder>s, each once".into());
        }
        if self.format == ItemFormat::Lines {
            if names.len() != 1 || !self.fields.is_empty() || self.label.is_some() {
                return Err("a lines table has one placeholder and no fields or label".into());
            }
            return Ok(());
        }
        if !unique.iter().eq(self.fields.keys()) {
            return Err("the keys of fields are not the placeholders of remove".into());
        }
        for field in self.fields.values().chain(&self.label) {
            match (self.format, field) {
                (ItemFormat::Table, ItemField::Column(n)) if *n >= 1 => {}
                (ItemFormat::Json, ItemField::Pointer(p)) if p.starts_with('/') => {}
                (ItemFormat::Table, _) => return Err("a table field is a column from 1".into()),
                _ => return Err("a json field is a JSON pointer that starts with /".into()),
            }
        }
        if self
            .rows
            .as_ref()
            .is_some_and(|r| !r.is_empty() && !r.starts_with('/'))
        {
            return Err("rows is a JSON pointer that starts with /".into());
        }
        Ok(())
    }

    /// The rows of the output of `list`.
    pub fn parse(&self, out: &str) -> Result<Vec<ItemRow>, Error> {
        let names = self.placeholder_names();
        let bad = |n: usize, line: &str| {
            Error::Other(format!(
                "row {n} of `{}` has no value for each of {names:?}: {line:?}",
                self.list.as_deref().unwrap_or_default()
            ))
        };
        match self.format {
            ItemFormat::Lines => Ok(lines(out)
                .map(|l| ItemRow {
                    values: vec![l.to_owned()],
                    label: None,
                })
                .collect()),
            ItemFormat::Table => lines(out)
                .skip(self.skip as usize)
                .enumerate()
                .map(|(n, line)| {
                    let cells: Vec<&str> = match &self.separator {
                        Some(sep) => line.split(sep.as_str()).map(str::trim).collect(),
                        None => line.split_whitespace().collect(),
                    };
                    let cell = |f: &ItemField| match f {
                        ItemField::Column(c) => cells
                            .get(*c as usize - 1)
                            .filter(|v| !v.is_empty())
                            .map(|v| (*v).to_owned()),
                        ItemField::Pointer(_) => None,
                    };
                    let values = names.iter().map(|k| cell(&self.fields[k])).collect();
                    let values: Option<Vec<String>> = values;
                    Ok(ItemRow {
                        values: values.ok_or_else(|| bad(n + 1, line))?,
                        label: self.label.as_ref().and_then(cell),
                    })
                })
                .collect(),
            ItemFormat::Json => {
                let doc: serde_json::Value = serde_json::from_str(out).map_err(|e| {
                    Error::Other(format!("the output of the list is not JSON: {e}"))
                })?;
                let rows = doc
                    .pointer(self.rows.as_deref().unwrap_or_default())
                    .and_then(serde_json::Value::as_array)
                    .ok_or_else(|| {
                        Error::Other("the JSON of the list has no array of rows".into())
                    })?;
                rows.iter()
                    .enumerate()
                    .map(|(n, row)| {
                        let get = |f: &ItemField| match f {
                            ItemField::Pointer(p) => row.pointer(p).and_then(json_text),
                            ItemField::Column(_) => None,
                        };
                        let values = names.iter().map(|k| get(&self.fields[k])).collect();
                        let values: Option<Vec<String>> = values;
                        Ok(ItemRow {
                            values: values.ok_or_else(|| bad(n + 1, &row.to_string()))?,
                            label: self.label.as_ref().and_then(get),
                        })
                    })
                    .collect()
            }
            ItemFormat::Subfolders => Err(Error::Other("a subfolders table has no list".into())),
        }
    }
}

fn lines(out: &str) -> impl Iterator<Item = &str> {
    out.lines().map(str::trim).filter(|l| !l.is_empty())
}

/// A JSON string as it is, and a number or a boolean as its text; nothing for the rest.
fn json_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The table of `rule` named `name`.
pub fn item_table<'r>(rule: &'r Rule, name: &str) -> Result<&'r ItemTable, Error> {
    rule.items
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| Error::Other(format!("rule {} has no items {name:?}", rule.id)))
}

/// The items of `table` for the cache `candidate`: the rows of its list command, or the entries
/// of the rule path.
pub fn list_rows(candidate: &Candidate, table: &ItemTable) -> Result<Vec<ItemRow>, Error> {
    rows_at(&candidate.path, candidate.guard.as_ref(), table)
}

fn rows_at(path: &Path, guard: Option<&Guard>, table: &ItemTable) -> Result<Vec<ItemRow>, Error> {
    if table.format == ItemFormat::Subfolders {
        return subfolders(path, table);
    }
    let list = table.list.as_deref().unwrap_or_default();
    let engine = engine_args(path, guard, list)?;
    let (script, args) = fill(list, &engine, &[], &[]);
    let out = run_with_timeout(shell(&script, &args), LIST_TIMEOUT)
        .map_err(|e| Error::Other(format!("the list command `{list}` failed: {e:?}")))?;
    table.parse(&out)
}

/// How to remove the item with `values` of the table `name` of the rule of `candidate`, after
/// the check of `dev` and `ino`. Refuses an item that the list does not give at this moment.
pub fn item_removal(
    candidate: &Candidate,
    rule: &Rule,
    name: &str,
    values: &[String],
) -> Result<ItemRemoval, Error> {
    verify(candidate)?;
    removal_at(
        &candidate.path,
        candidate.guard.as_ref(),
        item_table(rule, name)?,
        values,
    )
}

/// The `remove_all` command of the items table `name` of the cache `candidate`, after the same
/// checks of the cache as [`item_removal`], and its text with `{engine}` filled.
pub fn item_removal_all(
    candidate: &Candidate,
    rule: &Rule,
    name: &str,
) -> Result<(Command, String), Error> {
    verify(candidate)?;
    let table = item_table(rule, name)?;
    let all = table.remove_all.as_deref().ok_or_else(|| {
        Error::Other(format!(
            "the items table {name:?} has no remove_all command"
        ))
    })?;
    let engine = engine_args(&candidate.path, candidate.guard.as_ref(), all)?;
    let (script, args) = fill(all, &engine, &[], &[]);
    Ok((shell(&script, &args), shown(all, &engine, &[])))
}

fn removal_at(
    path: &Path,
    guard: Option<&Guard>,
    table: &ItemTable,
    values: &[String],
) -> Result<ItemRemoval, Error> {
    if !rows_at(path, guard, table)?
        .iter()
        .any(|r| r.values == values)
    {
        return Err(Error::Other(format!(
            "{values:?} is not an item that the list of {:?} gives now",
            table.name
        )));
    }
    if table.format == ItemFormat::Subfolders {
        return Ok(ItemRemoval::Trash(path.join(&values[0])));
    }
    let remove = table.remove.as_deref().unwrap_or_default();
    let engine = engine_args(path, guard, remove)?;
    let (script, args) = fill(remove, &engine, &table.placeholder_names(), values);
    let text = shown(remove, &engine, values);
    Ok(ItemRemoval::Command(shell(&script, &args), text))
}

/// The CLI and its endpoint or connection when `cmd` holds `{engine}`, checked against the
/// engines that the CLI lists now; empty otherwise.
fn engine_args(path: &Path, guard: Option<&Guard>, cmd: &str) -> Result<Vec<String>, Error> {
    if !cmd.contains(ENGINE) {
        return Ok(Vec::new());
    }
    match guard {
        Some(Guard::ContainerEngine(engine)) => engine.cli_args(),
        _ => Err(Error::Other(format!(
            "{}: {ENGINE} needs a container engine row",
            path.display()
        ))),
    }
}

/// The script for `sh -c` and its arguments: `{engine}` becomes the first arguments, and each
/// placeholder the argument of its value, so no value is ever part of the script.
fn fill(
    cmd: &str,
    engine: &[String],
    names: &[String],
    values: &[String],
) -> (String, Vec<String>) {
    let arg = |n: usize| format!("\"${{{n}}}\"");
    let engine_words = (1..=engine.len()).map(arg).collect::<Vec<_>>().join(" ");
    let mut script = cmd.replace(ENGINE, &engine_words);
    for (i, name) in names.iter().enumerate() {
        script = script.replacen(&format!("<{name}>"), &arg(engine.len() + i + 1), 1);
    }
    (script, engine.iter().chain(values).cloned().collect())
}

/// The command as a person reads it: the values and the engine words in place.
fn shown(cmd: &str, engine: &[String], values: &[String]) -> String {
    let mut text = cmd.to_owned();
    let spans: Vec<_> = placeholders(cmd).collect();
    for (span, value) in spans.into_iter().zip(values).rev() {
        text.replace_range(span, value);
    }
    text.replace(ENGINE, &engine.join(" "))
}

/// `sh -c script` in the home folder, with `args` as `$1`, `$2`, ….
fn shell(script: &str, args: &[String]) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(script)
        .arg("dclean")
        .args(args)
        .current_dir(expand_home("~"));
    command
}

/// The entries of `root` at the depth of `table`, as paths below `root`: never a symlink, never
/// an excluded name, and only below real folders.
fn subfolders(root: &Path, table: &ItemTable) -> Result<Vec<ItemRow>, Error> {
    let mut level = vec![PathBuf::new()];
    for step in 1..=table.depth() {
        let mut next = Vec::new();
        for rel in level {
            let dir = root.join(&rel);
            let entries = std::fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))?;
            for entry in entries.flatten() {
                let name = entry.file_name();
                let excluded = table.exclude.iter().any(|x| name.to_str() == Some(x));
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if excluded || kind.is_symlink() || (step < table.depth() && !kind.is_dir()) {
                    continue;
                }
                next.push(rel.join(name));
            }
        }
        level = next;
    }
    level.sort();
    Ok(level
        .into_iter()
        .filter(|rel| rel.components().all(|c| matches!(c, Component::Normal(_))))
        .filter_map(|rel| rel.to_str().map(str::to_owned))
        .map(|rel| ItemRow {
            values: vec![rel],
            label: None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleFile;

    fn table(toml: &str) -> ItemTable {
        let text = format!(
            "[[rule]]\nid = \"t\"\nname = \"T\"\nsafety = \"dangerous\"\npaths = [\"~/t\"]\n\
             command_only = true\n[[rule.items]]\n{toml}"
        );
        let mut rule = toml::from_str::<RuleFile>(&text).unwrap().rule.remove(0);
        rule.validate().unwrap();
        rule.items.remove(0)
    }

    fn row(values: &[&str], label: Option<&str>) -> ItemRow {
        ItemRow {
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            label: label.map(str::to_owned),
        }
    }

    #[test]
    fn items_format_lines_table_and_json_give_the_same_rows() {
        let lines = table("name = \"v\"\nlist = \"x\"\nremove = \"rm <v>\"\n");
        assert_eq!(
            lines.parse("a\n\n b \n").unwrap(),
            [row(&["a"], None), row(&["b"], None)]
        );

        let tab = table(
            "name = \"box\"\nformat = \"table\"\nskip = 1\nlist = \"x\"\n\
             remove = \"vagrant box remove --provider <p> --box-version <v> <n>\"\n\
             fields = { n = 1, p = 2, v = 3 }\nlabel = 4\n",
        );
        let out =
            "NAME PROVIDER VERSION ARCH\nubuntu virtualbox 1.0 amd64\ndebian libvirt 2.1 arm64\n";
        assert_eq!(
            tab.parse(out).unwrap(),
            [
                row(&["virtualbox", "1.0", "ubuntu"], Some("amd64")),
                row(&["libvirt", "2.1", "debian"], Some("arm64")),
            ]
        );

        let csv = table(
            "name = \"vm\"\nformat = \"table\"\nseparator = \",\"\nskip = 1\nlist = \"x\"\n\
             remove = \"multipass delete --force <i>\"\nfields = { i = 1 }\n",
        );
        assert_eq!(
            csv.parse("Name,State\nbig vm,Running\n").unwrap(),
            [row(&["big vm"], None)]
        );

        let json = table(
            "name = \"box\"\nformat = \"json\"\nrows = \"/list\"\nlist = \"x\"\n\
             remove = \"vagrant box remove --provider <p> --box-version <v> <n>\"\n\
             fields = { n = \"/name\", p = \"/provider\", v = \"/version\" }\nlabel = \"/arch\"\n",
        );
        let out =
            r#"{"list":[{"name":"ubuntu","provider":"virtualbox","version":1.0,"arch":"amd64"}]}"#;
        assert_eq!(
            json.parse(out).unwrap(),
            [row(&["virtualbox", "1.0", "ubuntu"], Some("amd64"))]
        );
    }

    #[test]
    fn items_format_names_a_row_without_a_field() {
        let tab = table(
            "name = \"s\"\nformat = \"table\"\nlist = \"snap list --all\"\n\
             remove = \"snap remove <snap> --revision=<rev>\"\nfields = { snap = 1, rev = 3 }\n",
        );
        let err = tab.parse("core 16 100\nlonely\n").unwrap_err().to_string();
        assert!(
            err.contains("row 2 of `snap list --all`") && err.contains("lonely"),
            "{err}"
        );
        let json = table(
            "name = \"m\"\nformat = \"json\"\nlist = \"x\"\nremove = \"rm <n>\"\nfields = { n = \"/Name\" }\n",
        );
        let err = json
            .parse(r#"[{"Name":"a"},{"Other":1}]"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("row 2"), "{err}");
        assert!(json.parse("not json").is_err());
    }

    #[test]
    fn rules_items_validate_refuses_each_bad_table() {
        let bad = [
            (
                "name = \"\"\nlist = \"x\"\nremove = \"rm <v>\"\n",
                "name is empty",
            ),
            (
                "name = \"a\"\nremove = \"rm <v>\"\n",
                "needs list and remove",
            ),
            ("name = \"a\"\nlist = \"x\"\n", "needs list and remove"),
            (
                "name = \"a\"\nlist = \"x\"\nremove = \"rm all\"\n",
                "<placeholder>",
            ),
            (
                "name = \"a\"\nlist = \"x\"\nremove = \"cp <v> <v>\"\n",
                "each once",
            ),
            (
                "name = \"a\"\nlist = \"x\"\nremove = \"cp <a> <b>\"\n",
                "lines table has one",
            ),
            (
                "name = \"a\"\nformat = \"table\"\nlist = \"x\"\nremove = \"rm <v>\"\nfields = { w = 1 }\n",
                "keys of fields",
            ),
            (
                "name = \"a\"\nformat = \"table\"\nlist = \"x\"\nremove = \"rm <v>\"\nfields = { v = 0 }\n",
                "column from 1",
            ),
            (
                "name = \"a\"\nformat = \"json\"\nlist = \"x\"\nremove = \"rm <v>\"\nfields = { v = \"Name\" }\n",
                "JSON pointer",
            ),
            (
                "name = \"a\"\nformat = \"subfolders\"\nlist = \"x\"\n",
                "subfolders table has no",
            ),
            (
                "name = \"a\"\nformat = \"subfolders\"\ndepth = 0\n",
                "depth",
            ),
            (
                "name = \"a\"\nformat = \"subfolders\"\nsource = \"http://x\"\n",
                "not an https",
            ),
        ];
        for (toml, why) in bad {
            let text = format!(
                "[[rule]]\nid = \"t\"\nname = \"T\"\nsafety = \"safe\"\npaths = [\"~/t\"]\n\
                 [[rule.items]]\n{toml}"
            );
            let rule = toml::from_str::<RuleFile>(&text).unwrap().rule.remove(0);
            let err = rule.validate().unwrap_err().to_string();
            assert!(err.contains(why), "{toml}: {err}");
        }
    }

    #[test]
    fn remove_item_passes_each_value_as_an_argument() {
        let dir = std::env::temp_dir().join(format!("dclean-item-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pwned = dir.join("pwned");
        let evil = format!("x; touch {}", pwned.display());
        let t = table(
            "name = \"a\"\nformat = \"table\"\nlist = \"x\"\nremove = \"printf '%s|%s' <b> <a>\"\nfields = { a = 1, b = 2 }\n",
        );
        let (script, args) = fill(
            t.remove.as_deref().unwrap(),
            &[],
            &t.placeholder_names(),
            &[evil.clone(), "$(id)".into()],
        );
        let out = shell(&script, &args).output().unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            format!("{evil}|$(id)")
        );
        assert!(!pwned.exists(), "a value ran as shell code");
        assert_eq!(
            shown("rm <a> -f <b>", &[], &["x".into(), "y".into()]),
            "rm x -f y"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remove_item_refuses_a_row_not_in_the_list() {
        let t = table("name = \"a\"\nlist = \"printf 'a\\\\nb\\\\n'\"\nremove = \"echo <v>\"\n");
        let path = Path::new("/");
        assert_eq!(
            rows_at(path, None, &t).unwrap(),
            [row(&["a"], None), row(&["b"], None)]
        );
        let err = removal_at(path, None, &t, &["c".into()])
            .unwrap_err()
            .to_string();
        assert!(err.contains("not an item"), "{err}");
        assert!(matches!(
            removal_at(path, None, &t, &["b".into()]),
            Ok(ItemRemoval::Command(..))
        ));
        let fails = table("name = \"a\"\nlist = \"exit 3\"\nremove = \"echo <v>\"\n");
        let err = rows_at(path, None, &fails).unwrap_err().to_string();
        assert!(err.contains("the list command `exit 3` failed"), "{err}");
    }

    #[test]
    fn engine_items_expand_the_endpoint_as_arguments() {
        let engine = [
            "/bin/echo".to_owned(),
            "-H".to_owned(),
            "unix:///a b.sock".to_owned(),
        ];
        let (script, args) = fill(
            "{engine} image rm <image>",
            &engine,
            &["image".into()],
            &["x:1".into()],
        );
        assert_eq!(script, "\"${1}\" \"${2}\" \"${3}\" image rm \"${4}\"");
        let out = shell(&script, &args).output().unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            "-H unix:///a b.sock image rm x:1\n"
        );
        assert_eq!(
            shown("{engine} image rm <image>", &engine, &["x:1".into()]),
            "/bin/echo -H unix:///a b.sock image rm x:1"
        );
    }

    #[test]
    fn items_remove_all_validate_refuses_a_subfolders_table_and_a_placeholder() {
        let parse = |all: &str, rest: &str| {
            toml::from_str::<ItemTable>(&format!(
                "name = \"image\"\n{rest}remove_all = \"{all}\"\n"
            ))
            .unwrap()
            .validate()
        };
        let command = "list = \"ls\"\nremove = \"rm <image>\"\n";
        assert_eq!(parse("prune --all", command), Ok(()));
        assert!(
            parse("rm <image>", command)
                .unwrap_err()
                .contains("remove_all")
        );
        assert!(
            parse("rm -rf", "format = \"subfolders\"\n")
                .unwrap_err()
                .contains("remove_all")
        );
    }

    #[test]
    fn remove_item_subfolder_refuses_a_path_outside_the_rule() {
        let dir = std::env::temp_dir().join(format!("dclean-subdirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("root/pub/model")).unwrap();
        std::fs::create_dir_all(dir.join("root/gnupg/x")).unwrap();
        std::fs::create_dir_all(dir.join("outside/secret")).unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("root/link")).unwrap();
        let t =
            table("name = \"model\"\nformat = \"subfolders\"\ndepth = 2\nexclude = [\"gnupg\"]\n");
        let rows = subfolders(&dir.join("root"), &t).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(rows, [row(&["pub/model"], None)]);
    }
}
