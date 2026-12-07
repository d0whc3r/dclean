//! Cleanup candidates and the actions on them: move to the Trash, delete, run a clean command.

use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::rules::find_artifacts;
use crate::{Config, Error, Method, Rule, Safety, Tree, scan};

/// A folder that a rule says can be cleaned. `dev` and `ino` identify the folder
/// at scan time, so an action never removes a folder that was replaced since.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Candidate {
    pub path: PathBuf,
    /// Allocated size on disk in bytes.
    pub size: u64,
    pub rule_id: String,
    pub safety: Safety,
    pub dev: u64,
    pub ino: u64,
    /// Project candidate: the marker entry next to the artifact, for example "package.json".
    #[serde(default)]
    pub marker: Option<String>,
    /// Project candidate: the node of the artifact in the scanned tree.
    #[serde(default)]
    pub node: Option<u32>,
}

impl Candidate {
    fn new(path: PathBuf, size: u64, rule: &Rule) -> Option<Self> {
        let meta = std::fs::symlink_metadata(&path).ok()?;
        Some(Self {
            path,
            size,
            rule_id: rule.id.clone(),
            safety: rule.safety,
            dev: meta.dev(),
            ino: meta.ino(),
            marker: None,
            node: None,
        })
    }
}

/// Project artifacts found in `tree`, largest first, without excluded paths.
pub fn project_candidates(tree: &Tree, rules: &[Rule], config: &Config) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = find_artifacts(tree, rules)
        .into_iter()
        .map(|m| (tree.path(m.node), m))
        .filter(|(path, _)| !config.is_excluded(path))
        .filter_map(|(path, m)| {
            let mut c = Candidate::new(path, tree.nodes[m.node as usize].size, m.rule)?;
            c.marker = Some(tree.nodes[m.marker as usize].name.to_string());
            c.node = Some(m.node);
            Some(c)
        })
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.size));
    found
}

/// Global tool caches that exist on this machine, largest first, without excluded paths.
pub fn cache_candidates(rules: &[Rule], config: &Config) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = rules
        .iter()
        .flat_map(|rule| rule.global_paths().map(move |path| (path, rule)))
        .filter(|(path, _)| !config.is_excluded(path))
        .filter_map(|(path, rule)| {
            let size = scan(&path).map(|t| t.nodes[0].size).unwrap_or(0);
            Candidate::new(path, size, rule)
        })
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.size));
    found
}

/// Checks that `candidate` is still the same real folder that the scan saw.
fn verify(candidate: &Candidate) -> Result<(), Error> {
    let meta =
        std::fs::symlink_metadata(&candidate.path).map_err(|e| Error::io(&candidate.path, e))?;
    if !meta.is_dir() || meta.dev() != candidate.dev || meta.ino() != candidate.ino {
        return Err(Error::Changed(candidate.path.clone()));
    }
    Ok(())
}

/// Removes the candidate folder. Never follows symlinks.
pub fn clean(candidate: &Candidate, method: Method) -> Result<(), Error> {
    verify(candidate)?;
    match method {
        Method::Trash => trash::delete(&candidate.path).map_err(|e| Error::Other(e.to_string())),
        Method::Delete => {
            std::fs::remove_dir_all(&candidate.path).map_err(|e| Error::io(&candidate.path, e))
        }
    }
}

/// Runs the rule's own clean command. A project rule runs it in the project folder
/// (the parent of the artifact), a global rule in the home folder.
pub fn run_clean_cmd(candidate: &Candidate, rule: &Rule) -> Result<std::process::Output, Error> {
    let cmd = rule
        .clean_cmd
        .as_deref()
        .ok_or_else(|| Error::Other(format!("rule {} has no clean command", rule.id)))?;
    verify(candidate)?;
    let cwd = match candidate.path.parent() {
        Some(project) if rule.is_project_rule() => project.to_path_buf(),
        _ => crate::expand_home("~"),
    };
    Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(&cwd)
        .output()
        .map_err(|e| Error::io(&cwd, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn delete_checks_identity_and_ignores_exclusions() {
        let dir = std::env::temp_dir().join(format!("dclean-clean-{}", std::process::id()));
        fs::create_dir_all(dir.join("app/node_modules/dep")).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        fs::create_dir_all(dir.join("kept/node_modules")).unwrap();
        fs::write(dir.join("kept/package.json"), "{}").unwrap();

        let tree = scan(&dir).unwrap();
        let rules = crate::rules::builtin_rules();
        let config = Config {
            protected: vec![dir.join("kept").display().to_string()],
            ..Config::default()
        };
        let found = project_candidates(&tree, &rules, &config);
        assert_eq!(found.len(), 1, "the protected project is not proposed");
        assert_eq!(found[0].marker.as_deref(), Some("package.json"));

        // A folder replaced after the scan is refused.
        let mut stale = found[0].clone();
        stale.ino += 1;
        assert!(matches!(
            clean(&stale, Method::Delete),
            Err(Error::Changed(_))
        ));

        clean(&found[0], Method::Delete).unwrap();
        assert!(!dir.join("app/node_modules").exists());
        assert!(dir.join("app/package.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
