//! Cleanup candidates and the actions on them: move to the Trash, delete, run a clean command.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::guard::set_guards_with;
use crate::measure::NEVER;
use crate::mounts::Mounts;
use crate::project::ProjectGroup;
use crate::rules::find_artifacts;
use crate::worktree::{self, PRUNABLE_RULE};
use crate::xcode;
use crate::{
    Config, Error, Guard, Measure, MeasureFn, Method, Rule, Safety, SizeNote, Tree, measure,
    measure_with, set_guards,
};

/// What the steps of a scan after the tree read and report.
pub struct Steps<'a> {
    /// Set to stop: each loop reads it, and a running `git` or measure stops.
    pub cancel: &'a AtomicBool,
    /// Receives `(done, total, current path)` after each item of a step.
    pub progress: &'a (dyn Fn(u64, u64, &Path) + Sync),
    /// Makes the `git` program of the artifact guard and of the worktree finder.
    pub git: &'a (dyn Fn() -> Command + Sync),
    pub measure: &'a MeasureFn,
}

impl Steps<'static> {
    /// Steps that never stop and report nothing.
    pub fn plain() -> Self {
        Self {
            cancel: &NEVER,
            progress: &|_, _, _| {},
            git: &|| Command::new("git"),
            measure: &measure_with,
        }
    }
}

impl Steps<'_> {
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Counts one item of a parallel loop of `total` items and reports it, except the last one:
    /// a slower worker could report an earlier count after it. [`Steps::finish`] reports the end.
    pub(crate) fn count(&self, done: &AtomicU64, total: u64, current: &Path) {
        let done = done.fetch_add(1, Ordering::Relaxed) + 1;
        if done < total {
            (self.progress)(done, total, current);
        }
    }

    /// Reports the items done of `total` after the loop, so it is the last report of the step.
    pub(crate) fn finish(&self, done: AtomicU64, total: u64, current: &Path) {
        if total > 0 {
            (self.progress)(done.into_inner(), total, current);
        }
    }
}

/// A folder or file that a rule says can be cleaned. `dev` and `ino` identify it
/// at scan time, so an action never removes a folder that was replaced since.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Candidate {
    pub path: PathBuf,
    /// Allocated size on disk in bytes, each hard-linked file once.
    pub size: u64,
    /// The sum of the file sizes in bytes.
    pub logical_bytes: u64,
    /// The disk bytes that a removal frees: without files that have a link outside.
    pub reclaimable_bytes: u64,
    pub size_notes: Vec<SizeNote>,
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
    /// The rule cleans only with its command: [`clean`] refuses this candidate.
    #[serde(default)]
    pub command_only: bool,
    /// The rule only reports this match ([`Rule::reports_only`]): it stays out of the cleanable
    /// totals, and [`clean`] and [`run_clean_cmd`] refuse it.
    #[serde(default)]
    pub report_only: bool,
    /// Project artifact: Git-tracked files in it, or a build or install that uses it. Xcode entry:
    /// its version or archive identity, and whether dclean keeps it.
    #[serde(default)]
    pub guard: Option<Guard>,
    /// The project of the candidate, set at the end of the scan; `None` for a preview or a
    /// global cache, which [`Candidate::project_group`] groups without Git.
    #[serde(default)]
    pub group: Option<ProjectGroup>,
}

impl Candidate {
    /// The candidate at `path`, or `None` when it or its `marker` is gone, or when it is smaller
    /// than `min_size` or newer than `min_age_days` of the rule. The age counts from the newest
    /// mtime of the folder and of `marker`.
    // ponytail: the age reads two mtimes, not the newest file of the project as kondo does; walk the project if this proposes active projects.
    pub fn new(path: PathBuf, size: u64, rule: &Rule, marker: Option<&Path>) -> Option<Self> {
        let meta = std::fs::symlink_metadata(&path).ok()?;
        // A tree from an earlier walk, such as a graft, can name a marker that is gone since.
        if marker.is_some_and(|m| std::fs::symlink_metadata(m).is_err()) {
            return None;
        }
        if !rule.keeps(size) {
            return None;
        }
        if rule.min_age_days > 0 {
            let marker_time =
                marker.and_then(|m| std::fs::symlink_metadata(m).ok()?.modified().ok());
            let newest = meta.modified().ok().max(marker_time)?;
            // A modification time in the future counts as new.
            let age = SystemTime::now().duration_since(newest).unwrap_or_default();
            if age < Duration::from_secs(u64::from(rule.min_age_days) * 86_400) {
                return None;
            }
        }
        let (dev, ino) = crate::fsmeta::identity(&path, &meta).ok()?;
        Some(Self {
            path,
            size,
            logical_bytes: size,
            reclaimable_bytes: size,
            size_notes: Vec::new(),
            rule_id: rule.id.clone(),
            safety: rule.safety,
            dev,
            ino,
            marker: None,
            node: None,
            command_only: rule.command_only,
            report_only: rule.reports_only(),
            guard: None,
            group: None,
        })
    }

    /// The group of [`crate::project::set_groups`], else the group without Git.
    pub fn project_group(&self) -> ProjectGroup {
        self.group
            .clone()
            .unwrap_or_else(|| ProjectGroup::fallback(self, None))
    }

    /// The clean command of this candidate: the one of its container engine, the removal of
    /// its entry for a prunable worktree entry, else the one of `rule`.
    pub fn clean_cmd(&self, rule: Option<&Rule>) -> Option<String> {
        match &self.guard {
            Some(Guard::ContainerEngine(engine)) => engine.clean_cmd(),
            _ if self.rule_id == PRUNABLE_RULE => Some(worktree::prune_text(&self.path)),
            _ => rule?.clean_cmd.clone(),
        }
    }

    /// The bytes that a cleanup of this candidate can free: [`cleanable_bytes`].
    pub fn cleanable_bytes(&self) -> u64 {
        cleanable_bytes(self.size, self.report_only)
    }

    pub fn set_measure(&mut self, m: Measure) {
        self.size = m.disk_bytes;
        self.logical_bytes = m.logical_bytes;
        self.reclaimable_bytes = m.reclaimable_bytes;
        self.size_notes = m.notes;
    }
}

/// Project artifacts and worktree entries found in `tree`, largest first, without excluded paths.
pub fn project_candidates(tree: &Tree, rules: &[Rule], config: &Config) -> Vec<Candidate> {
    let steps = Steps::plain();
    let mut found = match_candidates(tree, rules, config, &steps);
    measure_candidates(&mut found, &steps);
    found
}

/// The candidates of [`project_candidates`] with their tree sizes, before the measure. The
/// progress of `steps` counts the repositories that the artifact guard read.
pub fn match_candidates(
    tree: &Tree,
    rules: &[Rule],
    config: &Config,
    steps: &Steps<'_>,
) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = find_artifacts(tree, rules)
        .into_iter()
        .map(|m| (tree.path(m.node), m))
        .filter(|(path, _)| !config.is_excluded(path))
        .filter_map(|(path, m)| {
            let marker = tree.path(m.marker);
            let size = tree.nodes[m.node as usize].size;
            let mut c = Candidate::new(path, size, m.rule, Some(&marker))?;
            c.marker = Some(tree.name(m.marker).to_string());
            c.node = Some(m.node);
            Some(c)
        })
        .collect();
    set_guards_with(&mut found, steps);
    if !steps.cancelled() {
        found.extend(crate::worktree::worktree_candidates(
            tree, rules, config, steps,
        ));
    }
    crate::project::set_groups(tree, &mut found);
    found
}

/// Measures each candidate, then sorts them largest first. The progress of `steps` counts the
/// candidates measured.
pub fn measure_candidates(found: &mut [Candidate], steps: &Steps<'_>) {
    let (done, total) = (AtomicU64::new(0), found.len() as u64);
    // The tree size decides min_size; the measure gives the three sizes of the survivors.
    found.par_iter_mut().for_each(|c| {
        if !steps.cancelled() {
            c.set_measure((steps.measure)(&c.path, steps.cancel));
            steps.count(&done, total, &c.path);
        }
    });
    found.sort_by_key(|c| std::cmp::Reverse(c.size));
    if let Some(largest) = found.first() {
        steps.finish(done, total, &largest.path);
    }
}

/// Global tool caches that exist on this machine, largest first, without excluded paths. The
/// progress of `steps` counts the caches measured; a cancel stops before the next cache.
pub fn cache_candidates(rules: &[Rule], config: &Config, steps: &Steps<'_>) -> Vec<Candidate> {
    let paths: Vec<(PathBuf, &Rule)> = rules
        .iter()
        .flat_map(|rule| {
            rule.global_paths(config)
                .flat_map(xcode::entries)
                .map(move |path| (path, rule))
        })
        .filter(|(path, _)| !config.is_excluded(path))
        .collect();
    let total = paths.len() as u64;
    let mut found: Vec<Candidate> = paths
        .into_iter()
        .take_while(|_| !steps.cancelled())
        .enumerate()
        .filter_map(|(i, (path, rule))| {
            let m = (steps.measure)(&path, steps.cancel);
            (steps.progress)(i as u64 + 1, total, &path);
            let mut c = Candidate::new(path, m.disk_bytes, rule, None)?;
            c.set_measure(m);
            c.guard = xcode::guard(&c.path);
            Some(c)
        })
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.size));
    found
}

/// `path` with its parent resolved, so a symlink in the last component stays a symlink.
fn real_parent(path: &Path) -> Option<PathBuf> {
    Some(
        dunce::canonicalize(path.parent()?)
            .ok()?
            .join(path.file_name()?),
    )
}

/// The candidate at `path`, without a scan of its parent: a cache path of a global rule, or an
/// artifact folder of a project rule next to a marker of that rule. Refuses a symlink and an
/// excluded path.
pub fn candidate_at(path: &Path, rules: &[Rule], config: &Config) -> Result<Candidate, Error> {
    let refuse = |why: &str| Error::Other(format!("{}: {why}", path.display()));
    let path = real_parent(path).ok_or_else(|| refuse("no such folder"))?;
    let meta = std::fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
    if !meta.is_dir() && !meta.is_file() {
        return Err(refuse(
            "not a folder or a file (a symlink is never cleaned)",
        ));
    }
    if config.is_excluded(&path) {
        return Err(refuse("the config protects or ignores it"));
    }
    // A name that is not valid UTF-8 matches no rule name: a lossy name could match the name of
    // another folder.
    let name = path.file_name().and_then(std::ffi::OsStr::to_str);
    let parent = path.parent().ok_or_else(|| refuse("no parent folder"))?;
    let siblings: Vec<String> = std::fs::read_dir(parent)
        .map_err(|e| Error::io(parent, e))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    let (rule, marker) = rules
        .iter()
        .find_map(|r| {
            if r.global_paths(config)
                .flat_map(xcode::entries)
                .any(|p| real_parent(&p).as_ref() == Some(&path))
            {
                return Some((r, None));
            }
            if !meta.is_dir() || !r.dirs.iter().any(|d| Some(d.as_str()) == name) {
                return None;
            }
            let marker = siblings.iter().find(|s| r.matches_marker(s))?;
            Some((r, Some(marker.clone())))
        })
        .ok_or_else(|| refuse("no enabled rule matches it"))?;
    let m = measure(&path);
    let marker_path = marker.as_ref().map(|m| parent.join(m));
    let mut candidate = Candidate::new(path.clone(), m.disk_bytes, rule, marker_path.as_deref())
        .ok_or_else(|| refuse("gone, or below the min_size or min_age_days of the rule"))?;
    candidate.set_measure(m);
    candidate.marker = marker;
    if candidate.marker.is_some() {
        set_guards(std::slice::from_mut(&mut candidate));
    } else {
        candidate.guard = xcode::guard(&candidate.path);
    }
    Ok(candidate)
}

/// Checks that `candidate` is still the same real folder or file that the scan saw, that the deny
/// list does not hold it, and that no mount point of `mounts` is at its path or below it. Each
/// removal runs this check last, so a path that skipped [`Rule::validate`] is still refused.
pub(crate) fn verify(candidate: &Candidate, mounts: &Mounts) -> Result<(), Error> {
    // A path that is gone or cannot be read is not the folder of the scan; only the removal
    // itself gives `Error::Io`.
    let meta = std::fs::symlink_metadata(&candidate.path)
        .map_err(|_| Error::Changed(candidate.path.clone()))?;
    let kind_ok = meta.is_dir() || meta.is_file();
    let same = crate::fsmeta::identity(&candidate.path, &meta)
        .is_ok_and(|id| id == (candidate.dev, candidate.ino));
    if !kind_ok || !same {
        return Err(Error::Changed(candidate.path.clone()));
    }
    let real =
        dunce::canonicalize(&candidate.path).map_err(|_| Error::Changed(candidate.path.clone()))?;
    let home = crate::expand_home("~");
    if let Some(why) = crate::protect::deny_reason(&candidate.path, Some(&real), &home) {
        return Err(Error::Other(format!(
            "{}: refused: {why}",
            candidate.path.display()
        )));
    }
    mounts.refuse(&candidate.path, &real)
}

/// The bytes that a cleanup of a candidate of `size` can free: 0 for a match that its rule only
/// reports ([`Rule::reports_only`]).
pub fn cleanable_bytes(size: u64, report_only: bool) -> u64 {
    if report_only { 0 } else { size }
}

/// Moves `path` to the Trash, one move at a time: on macOS two Finder moves at the
/// same time can fail with error -47 ("in use").
pub fn move_to_trash(path: &Path) -> Result<(), trash::Error> {
    static TRASH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one_at_a_time = TRASH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    trash::delete(path)
}

/// Removes the candidate folder or file. Never follows symlinks. Refuses a candidate of a
/// command-only rule.
pub fn clean(candidate: &Candidate, method: Method, mounts: &Mounts) -> Result<(), Error> {
    if candidate.report_only {
        return Err(Error::Other(format!(
            "{}: the rule {} only reports this folder",
            candidate.path.display(),
            candidate.rule_id
        )));
    }
    if candidate.command_only {
        return Err(Error::Other(format!(
            "{}: the rule {} cleans only with its command",
            candidate.path.display(),
            candidate.rule_id
        )));
    }
    verify(candidate, mounts)?;
    match method {
        Method::Trash => move_to_trash(&candidate.path).map_err(|e| Error::Other(e.to_string())),
        Method::Delete => crate::trash::remove(&candidate.path, (candidate.dev, candidate.ino)),
    }
}

/// Runs the rule's own clean command. A project rule runs it in the project folder
/// (the parent of the artifact), a global rule in the home folder.
pub fn run_clean_cmd(
    candidate: &Candidate,
    rule: &Rule,
    mounts: &Mounts,
) -> Result<std::process::Output, Error> {
    let (mut command, _) = clean_cmd_command(candidate, rule, mounts)?;
    command
        .output()
        .map_err(|e| Error::io(command.get_current_dir().unwrap_or(Path::new(".")), e))
}

/// The command of [`run_clean_cmd`], not started yet, after the checks of [`verify`], and
/// its text for a person. A container engine is no file: its own check runs instead.
pub fn clean_cmd_command(
    candidate: &Candidate,
    rule: &Rule,
    mounts: &Mounts,
) -> Result<(Command, String), Error> {
    let cmd = candidate
        .clean_cmd(Some(rule))
        .ok_or_else(|| Error::Other(format!("rule {} has no clean command", rule.id)))?;
    if let Some(Guard::ContainerEngine(engine)) = &candidate.guard {
        return Ok((engine.prune_command()?, cmd));
    }
    verify(candidate, mounts)?;
    if rule.id == PRUNABLE_RULE {
        return worktree::prune_one(candidate);
    }
    let cwd = match candidate.path.parent() {
        Some(project) if rule.is_project_rule() => project.to_path_buf(),
        _ => crate::expand_home("~"),
    };
    let mut command = crate::shell::shell(&cmd, &[]);
    command.current_dir(cwd);
    Ok((command, cmd))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn candidate_at_needs_a_rule_a_marker_and_a_real_folder() {
        let dir = std::env::temp_dir().join(format!("dclean-at-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("app/node_modules/dep")).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        fs::write(dir.join("app/node_modules/dep/a.js"), vec![1u8; 8192]).unwrap();
        fs::create_dir_all(dir.join("bare/node_modules")).unwrap();
        fs::create_dir_all(dir.join("link")).unwrap();
        fs::write(dir.join("link/package.json"), "{}").unwrap();
        std::os::unix::fs::symlink(dir.join("app/node_modules"), dir.join("link/node_modules"))
            .unwrap();
        let rules = crate::rules::builtin_rules();
        // The config holds real paths; the temp folder is a symlink on macOS.
        let protect = Config {
            protected: vec![
                dunce::canonicalize(dir.join("app"))
                    .unwrap()
                    .display()
                    .to_string(),
            ],
            ..Config::default()
        };

        let found = candidate_at(&dir.join("app/node_modules"), &rules, &Config::default());
        let no_marker = candidate_at(&dir.join("bare/node_modules"), &rules, &Config::default());
        let symlink = candidate_at(&dir.join("link/node_modules"), &rules, &Config::default());
        let excluded = candidate_at(&dir.join("app/node_modules"), &rules, &protect);
        fs::remove_dir_all(&dir).unwrap();

        let found = found.unwrap();
        assert_eq!(found.rule_id, "node");
        assert_eq!(found.marker.as_deref(), Some("package.json"));
        assert!(found.size >= 8192);
        assert!(
            no_marker
                .unwrap_err()
                .to_string()
                .contains("no enabled rule")
        );
        assert!(symlink.unwrap_err().to_string().contains("symlink"));
        assert!(excluded.unwrap_err().to_string().contains("protects"));
    }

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
            clean(&stale, Method::Delete, &crate::Mounts::none()),
            Err(Error::Changed(_))
        ));

        clean(&found[0], Method::Delete, &crate::Mounts::none()).unwrap();
        assert!(!dir.join("app/node_modules").exists());
        assert!(dir.join("app/package.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    fn rule(id: &str) -> Rule {
        crate::rules::builtin_rules()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
    }

    #[test]
    fn candidate_is_dropped_when_its_marker_is_gone() {
        let dir = std::env::temp_dir().join(format!("dclean-marker-gone-{}", std::process::id()));
        fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        let mut node = rule("node");
        node.min_size = 0;
        let (path, marker) = (dir.join("app/node_modules"), dir.join("app/package.json"));
        let kept = Candidate::new(path.clone(), 0, &node, Some(&marker)).is_some();
        fs::remove_file(&marker).unwrap();

        let dropped = Candidate::new(path, 0, &node, Some(&marker)).is_none();
        fs::remove_dir_all(&dir).unwrap();

        assert!(kept && dropped);
    }

    #[test]
    fn min_age_and_size_filter_candidates() {
        let dir = std::env::temp_dir().join(format!("dclean-minage-{}", std::process::id()));
        fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        fs::write(dir.join("app/node_modules/f"), vec![1u8; 64 * 1024]).unwrap();
        fs::write(dir.join("app/package.json"), "{}").unwrap();
        let tree = scan(&dir).unwrap();
        let config = Config::default();
        let count =
            |rule: &Rule| project_candidates(&tree, std::slice::from_ref(rule), &config).len();

        let mut node = rule("node");
        assert_eq!(count(&node), 1);
        node.min_size = 1 << 30;
        assert_eq!(count(&node), 0, "smaller than min_size");
        node.min_size = 1024;
        node.min_age_days = 30;
        assert_eq!(count(&node), 0, "modified today");

        // Both the folder and the marker must be older than min_age_days.
        let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
        let set_old = |p: &str| {
            fs::File::open(dir.join(p))
                .unwrap()
                .set_modified(old)
                .unwrap()
        };
        set_old("app/node_modules");
        assert_eq!(count(&node), 0, "the marker is new");
        set_old("app/package.json");
        assert_eq!(count(&node), 1);

        // A rule file with the fields parses.
        let parsed: crate::RuleFile = toml::from_str(
            "[[rule]]\nid = \"x\"\nname = \"X\"\nsafety = \"safe\"\npaths = [\"~/x\"]\nmin_age_days = 7\nmin_size = 1048576\n",
        )
        .unwrap();
        assert_eq!(
            (parsed.rule[0].min_age_days, parsed.rule[0].min_size),
            (7, 1_048_576)
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn official_command_rules_clean_only_with_their_command() {
        for (id, cmd) in [
            ("docker-system-prune", "docker system prune --force"),
            ("git-lfs-prune", "git lfs prune"),
            (
                "git-maintenance",
                "git -c core.hooksPath=/dev/null -c core.fsmonitor=false maintenance run --task=gc",
            ),
        ] {
            let r = rule(id);
            assert!(r.enabled && r.command_only, "{id}");
            assert_eq!(r.clean_cmd.as_deref(), Some(cmd));
        }

        let dir = std::env::temp_dir().join(format!("dclean-cmdonly-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut r = rule("git-maintenance");
        r.min_size = 0;
        let c = Candidate::new(dir.clone(), 0, &r, None).unwrap();
        for method in [Method::Trash, Method::Delete] {
            assert!(clean(&c, method, &crate::Mounts::none()).is_err());
        }
        assert!(dir.exists(), "the folder stays");
        fs::remove_dir_all(&dir).unwrap();
    }

    const VIRTUALIZATION_RULE_IDS: [&str; 9] = [
        "virtualbox-vms",
        "vmware-fusion-vms",
        "parallels-vms",
        "libvirt-images",
        "incus-data",
        "lxd-data",
        "finch-vm",
        "rancher-desktop",
        "microsandbox",
    ];

    #[test]
    fn builtin_virtualization_rules() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-vm-paths-{}", std::process::id()));
        for id in VIRTUALIZATION_RULE_IDS {
            let mut rule = rule(id);
            rule.validate().unwrap();
            assert!(!rule.is_project_rule(), "{id}");
            for pattern in &mut rule.paths {
                let relative = pattern.trim_start_matches("~/").trim_start_matches('/');
                *pattern = dir.join(relative).display().to_string();
                let candidate_path = PathBuf::from(pattern.replace('*', "example"));
                fs::create_dir_all(&candidate_path).unwrap();
                fs::write(candidate_path.join("disk.img"), [1_u8; 8192]).unwrap();
            }

            let candidates = cache_candidates(
                std::slice::from_ref(&rule),
                &Config::default(),
                &Steps::plain(),
            );
            assert_eq!(candidates.len(), rule.paths.len(), "{id}");
            assert!(
                candidates.iter().all(|c| c.rule_id == id && c.size > 0),
                "{id}"
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rules_report_only_virtualization_data_and_cli_versions_are_never_cleaned() {
        let dir = std::env::temp_dir().join(format!("dclean-vm-report-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // The old versions of a CLI: its launcher symlink or a running session can use one.
        let versions = ["claude-code-versions", "cursor-agent-versions"];
        for id in VIRTUALIZATION_RULE_IDS.into_iter().chain(versions) {
            let rule = rule(id);
            if !versions.contains(&id) {
                assert_eq!(rule.safety, Safety::Dangerous, "{id}");
            }
            assert!(rule.reports_only(), "{id}");
            let candidate = Candidate::new(dir.clone(), 4096, &rule, None).unwrap();
            assert!(candidate.report_only, "{id}");
            assert_eq!(candidate.cleanable_bytes(), 0, "{id}");
            for method in [Method::Trash, Method::Delete] {
                let error = clean(&candidate, method, &crate::Mounts::none()).unwrap_err();
                assert!(error.to_string().contains("only reports"), "{error}");
            }
            assert!(dir.is_dir(), "{id}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_cache_file_is_a_candidate_but_never_a_symlink_or_a_replaced_file() {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("logs.sqlite"), vec![1u8; 8192]).unwrap();
        fs::write(dir.join("target.log"), vec![1u8; 8192]).unwrap();
        std::os::unix::fs::symlink(dir.join("target.log"), dir.join("link.log")).unwrap();
        let mut rule = rule("npm-cache");
        rule.paths = vec![
            dir.join("*.sqlite").display().to_string(),
            dir.join("link.log").display().to_string(),
        ];
        let rules = [rule];

        let found = cache_candidates(&rules, &Config::default(), &Steps::plain());
        let symlink = candidate_at(&dir.join("link.log"), &rules, &Config::default());
        let at = candidate_at(&dir.join("logs.sqlite"), &rules, &Config::default()).unwrap();
        // The new file exists before the old one goes, so ext4 cannot give it the old inode.
        fs::write(dir.join("new.tmp"), "new").unwrap();
        fs::rename(dir.join("new.tmp"), dir.join("logs.sqlite")).unwrap();
        let replaced = clean(&at, Method::Delete, &crate::Mounts::none());
        let kept = dir.join("logs.sqlite").exists();
        let fresh = candidate_at(&dir.join("logs.sqlite"), &rules, &Config::default()).unwrap();
        let deleted = clean(&fresh, Method::Delete, &crate::Mounts::none());
        let gone = !dir.join("logs.sqlite").exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found.len(), 1, "only the regular file: {found:?}");
        assert!(found[0].path.ends_with("logs.sqlite") && found[0].size >= 8192);
        assert!(symlink.is_err(), "a symlinked file is never a candidate");
        assert!(matches!(replaced, Err(Error::Changed(_))) && kept);
        assert!(deleted.is_ok() && gone);
    }

    #[cfg(unix)]
    #[test]
    fn verify_refuses_a_symlink_even_with_its_own_dev_and_ino() {
        use std::os::unix::fs::MetadataExt;
        let dir = std::env::temp_dir().join(format!("dclean-verify-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("real")).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let meta = fs::symlink_metadata(dir.join("link")).unwrap();
        let mut c = Candidate::new(dir.join("link"), 0, &rule("npm-cache"), None).unwrap();
        (c.dev, c.ino) = (meta.dev(), meta.ino());

        let result = clean(&c, Method::Delete, &crate::Mounts::none());
        let kept = dir.join("real").exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(matches!(result, Err(Error::Changed(_))));
        assert!(kept);
    }

    /// `path` as a candidate with its own `dev` and `ino`, without a check of the deny list.
    fn candidate_of(path: &Path) -> Candidate {
        let meta = fs::symlink_metadata(path).unwrap();
        let mut c = Candidate::new(path.to_path_buf(), 0, &rule("npm-cache"), None).unwrap();
        (c.dev, c.ino) = crate::fsmeta::identity(path, &meta).unwrap();
        c
    }

    // The test calls `verify` and never a removal: a broken check must not remove a system
    // folder. `refuses_replacement_character` shows that each method runs `verify`.
    #[test]
    fn verify_refuses_protected_path() {
        let home = crate::expand_home("~");
        #[cfg(not(windows))]
        let system = ["/", "/dev", "/usr", "/usr/bin", "/usr/lib"].map(PathBuf::from);
        #[cfg(windows)]
        let system = [r"C:\", r"C:\Windows", r"C:\Windows\System32"].map(PathBuf::from);
        let paths = system
            .into_iter()
            .chain([home.clone(), home.parent().unwrap().to_path_buf()]);
        for path in paths {
            let err = verify(&candidate_of(&path), &Mounts::none()).unwrap_err();
            let text = err.to_string();
            assert!(text.contains(&path.display().to_string()), "{text}");
            assert!(text.contains("refused"), "{text}");
        }
    }

    #[test]
    fn refuses_replacement_character() {
        let dir = mount_dir("fffd");
        let lossy = dir.join("x\u{FFFD}");
        fs::create_dir_all(lossy.join("inner")).unwrap();
        let c = candidate_of(&lossy);

        let errors = refusals(&c, &Mounts::none());
        let kept = lossy.join("inner").exists();
        fs::remove_dir_all(&dir).unwrap();

        for e in errors {
            assert!(e.to_string().contains("U+FFFD"), "{e}");
        }
        assert!(kept);
    }

    /// A clean removes the candidate by its `OsStr`, and the sibling whose name is the lossy text
    /// of that name stays. APFS and NTFS refuse a name that is not valid UTF-8, so this test runs
    /// on Linux only; `refuses_replacement_character` covers a candidate built from the lossy text.
    #[cfg(target_os = "linux")]
    #[test]
    fn cleans_non_utf8_name() {
        use std::os::unix::ffi::OsStrExt;
        let dir = mount_dir("utf8");
        let lossy = dir.join("x\u{FFFD}");
        fs::create_dir_all(lossy.join("inner")).unwrap();
        let raw = dir.join(std::ffi::OsStr::from_bytes(b"x\xff"));
        fs::create_dir_all(raw.join("inner")).unwrap();

        let result = clean(&candidate_of(&raw), Method::Delete, &Mounts::none());
        let raw_left = raw.exists();
        let kept = lossy.join("inner").exists();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(raw.to_string_lossy(), lossy.to_string_lossy());
        result.unwrap();
        assert!(!raw_left, "the folder with the raw name is gone");
        assert!(kept, "the sibling with the lossy name stays");
    }

    /// The refusal of each method for `c` under `mounts`: trash, delete, clean command, and
    /// item removal.
    fn refusals(c: &Candidate, mounts: &Mounts) -> Vec<Error> {
        let mut r = rule("npm-cache");
        r.clean_cmd = Some("true".into());
        [
            clean(c, Method::Trash, mounts).err(),
            clean(c, Method::Delete, mounts).err(),
            clean_cmd_command(c, &r, mounts).err(),
            crate::item_removal(c, &r, "images", &[], mounts).err(),
        ]
        .into_iter()
        .map(|e| e.expect("refused"))
        .collect()
    }

    fn mount_dir(name: &str) -> PathBuf {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-mount-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("cache/inner")).unwrap();
        dir
    }

    #[test]
    fn mount_point_candidate_is_refused() {
        let dir = mount_dir("at");
        let cache = dir.join("cache");
        let c = Candidate::new(cache.clone(), 0, &rule("npm-cache"), None).unwrap();
        let mounts = Mounts(vec![PathBuf::from("/"), cache.clone()]);

        let errors = refusals(&c, &mounts);
        let kept = cache.join("inner").exists();
        fs::remove_dir_all(&dir).unwrap();

        for e in errors {
            assert!(
                matches!(&e, Error::Mounted { mount, .. } if *mount == cache),
                "{e}"
            );
            assert!(e.to_string().contains(&cache.display().to_string()), "{e}");
        }
        assert!(kept);
    }

    #[test]
    fn candidate_holding_a_mount_is_refused() {
        let dir = mount_dir("below");
        let cache = dir.join("cache");
        let inner = cache.join("inner");
        let c = Candidate::new(cache.clone(), 0, &rule("npm-cache"), None).unwrap();
        let holding = Mounts(vec![PathBuf::from("/"), inner.clone()]);
        let elsewhere = Mounts(vec![
            PathBuf::from("/"),
            dir.join("cache2"),
            dir.join("other"),
        ]);

        let errors = refusals(&c, &holding);
        let kept = inner.exists();
        let cleaned = clean(&c, Method::Delete, &elsewhere);
        let gone = !cache.exists();
        fs::remove_dir_all(&dir).unwrap();

        for e in errors {
            assert!(
                matches!(&e, Error::Mounted { mount, .. } if *mount == inner),
                "{e}"
            );
            assert!(e.to_string().contains(&inner.display().to_string()), "{e}");
        }
        assert!(kept);
        assert!(cleaned.is_ok() && gone, "{cleaned:?}");
    }

    #[cfg(unix)]
    #[test]
    fn candidate_through_a_symlinked_parent_mount_is_refused() {
        let dir = mount_dir("link");
        fs::create_dir_all(dir.join("real/cache/inner")).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let inner = dir.join("real/cache/inner");
        let c = Candidate::new(dir.join("link/cache"), 0, &rule("npm-cache"), None).unwrap();
        let mounts = Mounts(vec![PathBuf::from("/"), inner.clone()]);

        let result = clean(&c, Method::Delete, &mounts);
        let kept = inner.exists();
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            matches!(&result, Err(Error::Mounted { mount, .. }) if *mount == inner),
            "{result:?}"
        );
        assert!(kept);
    }

    #[test]
    fn cleanable_bytes_is_the_size_unless_the_rule_only_reports() {
        let dir = std::env::temp_dir().join(format!("dclean-cleanable-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut c = Candidate::new(dir.clone(), 4096, &rule("npm-cache"), None).unwrap();
        assert_eq!(c.cleanable_bytes(), 4096);
        c.report_only = true;
        assert_eq!(c.cleanable_bytes(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clean_cmd_comes_from_the_rule_or_the_worktree_prune() {
        let dir = std::env::temp_dir().join(format!("dclean-cmd-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut r = rule("npm-cache");
        r.clean_cmd = Some("npm cache clean --force".into());
        let mut c = Candidate::new(dir.clone(), 4096, &r, None).unwrap();
        assert_eq!(
            c.clean_cmd(Some(&r)).as_deref(),
            Some("npm cache clean --force")
        );
        assert_eq!(c.clean_cmd(None), None);
        c.rule_id = PRUNABLE_RULE.into();
        assert_eq!(c.clean_cmd(None), Some(worktree::prune_text(&dir)));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clean_command_runs_in_the_project_folder_or_home_and_prunes_only_worktree_entries() {
        let dir = std::env::temp_dir().join(format!("dclean-cwd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        let mut project = rule("node");
        project.clean_cmd = Some("true".into());
        project.min_size = 0;
        let c = Candidate::new(dir.join("app/node_modules"), 0, &project, None).unwrap();
        let (command, text) = clean_cmd_command(&c, &project, &crate::Mounts::none()).unwrap();
        assert_eq!(command.get_current_dir(), Some(dir.join("app").as_path()));
        assert_eq!(text, "true");

        let mut global = rule("npm-cache");
        global.clean_cmd = Some("true".into());
        let c = Candidate::new(dir.clone(), 0, &global, None).unwrap();
        let (command, _) = clean_cmd_command(&c, &global, &crate::Mounts::none()).unwrap();
        assert_eq!(
            command.get_current_dir(),
            Some(crate::expand_home("~").as_path())
        );

        // The rule of a prunable entry goes through the worktree check, not through `sh`.
        let mut prunable = rule(PRUNABLE_RULE);
        prunable.min_size = 0;
        let c = Candidate::new(dir.clone(), 0, &prunable, None).unwrap();
        let err = clean_cmd_command(&c, &prunable, &crate::Mounts::none()).unwrap_err();
        assert!(err.to_string().contains("not a worktree entry"), "{err}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
