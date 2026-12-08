//! The actions of the Rules tab: the origin filter, approve, test, edit, clone, and delete, and a
//! new rule from a folder of the Explorer.

use std::path::PathBuf;

use dclean_app::{RuleTest, RuleView};
use dclean_core::{RuleOrigin, format_size};

use crate::model::{Confirm, Effect, Model, Pending};

/// The origins that the `o` key steps through after "all".
const ORIGINS: [RuleOrigin; 6] = [
    RuleOrigin::Builtin,
    RuleOrigin::Override,
    RuleOrigin::Custom,
    RuleOrigin::Proposed,
    RuleOrigin::Package,
    RuleOrigin::External,
];

/// The word of an origin in the TUI.
pub fn origin_word(origin: RuleOrigin) -> &'static str {
    match origin {
        RuleOrigin::Builtin => "builtin",
        RuleOrigin::Override => "override",
        RuleOrigin::Custom => "custom",
        RuleOrigin::Proposed => "proposed",
        RuleOrigin::Package => "package",
        RuleOrigin::External => "external",
    }
}

/// The status line of a rule test.
pub fn describe_test(id: &str, test: &RuleTest) -> String {
    if !test.scanned {
        return format!("{id}: scan first, a project rule matches the scanned tree");
    }
    let mut line = format!(
        "{id} finds {} folders, {}",
        test.count,
        format_size(test.bytes)
    );
    for note in &test.notes {
        line.push_str("; ");
        line.push_str(note);
    }
    line
}

impl Model {
    fn current_rule(&self) -> Option<&RuleView> {
        self.current().and_then(|i| self.rules.as_deref()?.get(i))
    }

    /// Steps the origin filter: all, builtin, override, custom, proposed, and all again.
    pub(crate) fn next_rule_origin(&mut self) {
        let at = self
            .rule_origin
            .and_then(|o| ORIGINS.iter().position(|&x| x == o));
        self.rule_origin = match at {
            None => Some(ORIGINS[0]),
            Some(i) => ORIGINS.get(i + 1).copied(),
        };
        self.set_sel(0);
    }

    /// The effect of `make` on the selected rule.
    pub(crate) fn rule_effect(&self, make: impl FnOnce(String) -> Effect) -> Vec<Effect> {
        self.current_rule()
            .map(|r| vec![make(r.id.clone())])
            .unwrap_or_default()
    }

    pub(crate) fn approve_rule(&mut self) -> Vec<Effect> {
        match self.current_rule() {
            Some(r) if r.origin == RuleOrigin::Proposed => vec![Effect::ApproveRule(r.id.clone())],
            Some(_) => {
                self.message = Some("only a proposed rule needs approval".into());
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// Edits the selected user rule, or clones any rule, in the editor of the user.
    pub(crate) fn edit_rule(&mut self, clone: bool) -> Vec<Effect> {
        match self.current_rule() {
            Some(r) if !clone && r.origin == RuleOrigin::Proposed => {
                self.message = Some("approve (A) or discard (D) the proposal first".into());
                Vec::new()
            }
            Some(r) => vec![Effect::EditRule {
                id: r.id.clone(),
                clone,
            }],
            None => Vec::new(),
        }
    }

    /// Drafts a new rule for the selected folder of the Explorer, in the editor of the user.
    pub(crate) fn new_rule(&mut self) -> Vec<Effect> {
        let Some(entry) = self.current().map(|i| &self.entries[i]) else {
            return Vec::new();
        };
        if !entry.is_dir {
            self.message = Some("a rule starts from a folder".into());
            return Vec::new();
        }
        let mut path: PathBuf = self.crumbs.iter().map(|c| c.name.as_str()).collect();
        path.push(&entry.name);
        vec![Effect::NewRule(path.display().to_string())]
    }

    /// Asks before the file of the selected user rule goes, or says why it cannot.
    pub(crate) fn ask_delete_rule(&mut self) {
        let Some(r) = self.current_rule() else { return };
        if r.origin == RuleOrigin::Builtin {
            self.message = Some(format!("{} is built in: switch it off with space", r.id));
            return;
        }
        self.confirm = Some(Confirm {
            pending: Pending::DeleteRule {
                id: r.id.clone(),
                origin: r.origin,
            },
            bytes: 0,
            typed: String::new(),
            size: None,
        });
    }
}
