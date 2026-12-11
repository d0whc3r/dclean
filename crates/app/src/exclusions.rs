//! The manager of the protected and ignored paths: list them with their state, and add, edit,
//! remove, or swap one entry in one write.

use std::path::{Component, Path, PathBuf};

use dclean_core::{Config, expand_home, portable_home};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{App, AppError, Event, ExcludeKind, ExclusionChange, exclusion_list};

/// One saved path of `protected` or `ignored`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Exclusion {
    pub path: String,
    pub kind: ExcludeKind,
}

/// Where a saved path is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PathState {
    Present,
    Missing,
    /// The path is missing, and its nearest existing folder is a mount folder (`/Volumes`,
    /// `/media`, `/media/<user>`, `/run/media/<user>`, or `/mnt`): its volume is not mounted.
    Unmounted,
}

/// A saved path in `list_exclusions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ExclusionEntry {
    pub path: String,
    pub kind: ExcludeKind,
    /// True for a protected path: it covers the path and everything inside. An ignored path covers itself only.
    pub recursive: bool,
    pub state: PathState,
    /// The other protected path that already covers this one, when there is one.
    pub covered_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ExclusionList {
    /// The protected paths, then the ignored paths, each in the order of config.toml.
    pub entries: Vec<ExclusionEntry>,
    /// The `exclusions_epoch` of this list; `edit_exclusion` needs it unchanged.
    pub epoch: u64,
}

fn listed(kind: ExcludeKind) -> &'static str {
    match kind {
        ExcludeKind::Protect => "protected",
        ExcludeKind::Ignore => "ignored",
    }
}

/// Each saved path with its kind, protected first.
fn saved(config: &Config) -> impl Iterator<Item = (ExcludeKind, &String)> {
    let protected = config.protected.iter().map(|p| (ExcludeKind::Protect, p));
    protected.chain(config.ignored.iter().map(|p| (ExcludeKind::Ignore, p)))
}

/// The folder that `path` names, so two spellings or a symlink of one folder compare equal.
fn alias_key(path: &str) -> PathBuf {
    let full = expand_home(path);
    dunce::canonicalize(&full).unwrap_or(full)
}

/// True for a folder that holds the mount points of volumes.
fn is_mount_folder(dir: &Path) -> bool {
    let parent = dir.parent();
    [
        Path::new("/Volumes"),
        Path::new("/media"),
        Path::new("/mnt"),
    ]
    .contains(&dir)
        || parent == Some(Path::new("/media"))
        || parent == Some(Path::new("/run/media"))
}

fn path_state(path: &Path) -> PathState {
    if path.symlink_metadata().is_ok() {
        return PathState::Present;
    }
    match path.ancestors().skip(1).find(|a| a.exists()) {
        Some(nearest) if is_mount_folder(nearest) => PathState::Unmounted,
        _ => PathState::Missing,
    }
}

/// The form of `path` to save: the real folder when it exists, so a symlink or an alias protects
/// the folder that the scan sees, with `~/` for a folder in home.
pub(crate) fn saved_form(path: &str) -> String {
    match dunce::canonicalize(expand_home(path)) {
        Ok(real) => portable_home(&real).unwrap_or_else(|| real.display().to_string()),
        Err(_) => path.to_owned(),
    }
}

/// Refuses `new` when it is not absolute, names the folder of another saved path, lies inside a
/// protected path, or, protected, contains another protected path. Returns the path to save:
/// without a trailing `/`, and the real folder when it exists. `exclude_paths` and
/// `edit_exclusion` both call it.
pub(crate) fn check_exclusion(config: &Config, new: &Exclusion) -> Result<String, AppError> {
    let trimmed = new.path.trim();
    let path = trimmed.trim_end_matches('/');
    let full = expand_home(path);
    if path.is_empty() || !full.is_absolute() {
        return Err(AppError::new(format!(
            "{trimmed}: give an absolute folder path or a ~/ path, not /"
        )));
    }
    if full.components().any(|c| c == Component::ParentDir) {
        return Err(AppError::new(format!("{path}: write the path without ..")));
    }
    let path = &saved_form(path);
    let key = alias_key(path);
    for (kind, other) in saved(config) {
        let other_key = alias_key(other);
        let other_list = listed(kind);
        if other_key == key {
            return Err(AppError::new(if other == path {
                format!("{path} is already {other_list}")
            } else {
                format!("{path} is the same folder as {other}, which is already {other_list}")
            }));
        }
        if kind == ExcludeKind::Protect && key.starts_with(&other_key) {
            return Err(AppError::new(format!(
                "{path} is inside the protected folder {other}, which already covers it"
            )));
        }
        if new.kind == ExcludeKind::Protect
            && kind == ExcludeKind::Protect
            && other_key.starts_with(&key)
        {
            return Err(AppError::new(format!(
                "{path} contains the protected path {other}: edit or remove {other} first"
            )));
        }
    }
    Ok(path.clone())
}

impl App {
    /// The saved protected and ignored paths, each with its scope, its state on disk, and the
    /// protected path that covers it, if any.
    pub fn list_exclusions(&self) -> ExclusionList {
        let (config, epoch) = {
            let st = self.lock();
            (st.config.clone(), st.exclusions_epoch)
        };
        let protected: Vec<_> = config.protected.iter().map(|p| expand_home(p)).collect();
        let entries = saved(&config)
            .enumerate()
            .map(|(i, (kind, path))| {
                let full = expand_home(path);
                let covered_by = protected
                    .iter()
                    .enumerate()
                    .find(|&(j, p)| j != i && full.starts_with(p))
                    .map(|(j, _)| config.protected[j].clone());
                ExclusionEntry {
                    path: path.clone(),
                    kind,
                    recursive: kind == ExcludeKind::Protect,
                    state: path_state(&full),
                    covered_by,
                }
            })
            .collect();
        ExclusionList { entries, epoch }
    }

    /// Adds `to`, removes `from`, or replaces `from` with `to` in one write: an edit keeps the
    /// place of the entry, and a change of kind swaps it to the other list. Refused, with nothing
    /// changed, when the paths changed after the list of `epoch`, or when `to` fails the checks.
    pub fn edit_exclusion(
        &self,
        from: Option<&Exclusion>,
        to: Option<&Exclusion>,
        epoch: u64,
    ) -> Result<ExclusionChange, AppError> {
        let Some(kind) = to.or(from).map(|e| e.kind) else {
            return Err(AppError::new(
                "give the path to change, the new path, or both",
            ));
        };
        let _write = self.lock_config_write();
        let mut config = {
            let st = self.lock();
            if st.exclusions_epoch != epoch {
                return Err(AppError::new(
                    "the protected and ignored paths changed in another window or tool; nothing changed: check the list again",
                ));
            }
            st.config.clone()
        };
        let place = match from {
            Some(old) => {
                let list = exclusion_list(&mut config, old.kind);
                let Some(i) = list.iter().position(|p| *p == old.path) else {
                    return Err(AppError::new(format!(
                        "{} is not {}",
                        old.path,
                        listed(old.kind)
                    )));
                };
                list.remove(i);
                Some((old.kind, i))
            }
            None => None,
        };
        let mut added = Vec::new();
        if let Some(new) = to {
            let path = check_exclusion(&config, new)?;
            let list = exclusion_list(&mut config, new.kind);
            match place {
                Some((old_kind, i)) if old_kind == new.kind => list.insert(i, path.clone()),
                _ => list.push(path.clone()),
            }
            added.push(path);
        }
        let epoch = self.commit_exclusions(config)?;
        Ok(ExclusionChange { kind, added, epoch })
    }

    /// Saves the `protected` and `ignored` of `config`, drops the candidates and caches they
    /// exclude, and keeps the lists before the change for `undo_exclusions`. Hold
    /// `lock_config_write`. A failed save changes nothing. Returns the new `exclusions_epoch`.
    ///
    /// Refused when another process (another app window, `dclean web`, or the CLI) changed the
    /// lists in config.toml: the app then takes the lists of the file, so a reload shows them.
    pub(crate) fn commit_exclusions(&self, config: Config) -> Result<u64, AppError> {
        if self.0.dir.join("config.toml").exists() {
            let disk = Config::load_from(&self.0.dir)?;
            let mut st = self.lock();
            if (&disk.protected, &disk.ignored) != (&st.config.protected, &st.config.ignored) {
                st.config.protected = disk.protected;
                st.config.ignored = disk.ignored;
                st.exclusions_epoch += 1;
                st.exclusions_before = None;
                return Err(AppError::new(
                    "another dclean window or command changed the protected and ignored paths in config.toml; nothing changed: reload the list and try again",
                ));
            }
        }
        config.save_to(&self.0.dir)?;
        let (state, epoch) = {
            let mut st = self.lock();
            st.found.retain(|c| !config.is_excluded(&c.path));
            st.caches.retain(|c| !config.is_excluded(&c.path));
            st.exclusions_before = Some((
                std::mem::take(&mut st.config.protected),
                std::mem::take(&mut st.config.ignored),
            ));
            st.config = config;
            st.cache_epoch += 1;
            st.exclusions_epoch += 1;
            st.update_summary();
            (st.app_state(), st.exclusions_epoch)
        };
        (self.0.emit)(Event::StateUpdated(state));
        Ok(epoch)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use ExcludeKind::{Ignore, Protect};

    /// An app in a fresh config folder under `dir` with `protected` and `ignored`.
    fn setup(name: &str, protected: &[&str], ignored: &[&str]) -> (PathBuf, App) {
        let dir = std::env::temp_dir().join(format!("dclean-pm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = Config {
            protected: protected.iter().map(|p| (*p).into()).collect(),
            ignored: ignored.iter().map(|p| (*p).into()).collect(),
            ..Config::default()
        };
        (dir.clone(), App::new(config, dir, Arc::new(|_| {})))
    }

    fn entry(path: &str, kind: ExcludeKind) -> Exclusion {
        Exclusion {
            path: path.into(),
            kind,
        }
    }

    /// `protected` and `ignored` in memory and in config.toml, which must agree.
    fn lists(app: &App, dir: &Path) -> (Vec<String>, Vec<String>) {
        let saved = Config::load_from(dir).unwrap();
        let live = app.get_config().config;
        assert_eq!(
            (&saved.protected, &saved.ignored),
            (&live.protected, &live.ignored)
        );
        (live.protected, live.ignored)
    }

    fn epoch(app: &App) -> u64 {
        app.list_exclusions().epoch
    }

    #[test]
    fn protected_manager_edit_is_one_replacement_in_place() {
        let (dir, app) = setup("edit", &["/a", "/b", "/c"], &[]);
        let change = app
            .edit_exclusion(
                Some(&entry("/b", Protect)),
                Some(&entry("/x/", Protect)),
                epoch(&app),
            )
            .unwrap();
        let after = lists(&app, &dir);
        app.undo_exclusions(&change).unwrap();
        let undone = lists(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(change.added, ["/x"]);
        assert_eq!(after.0, ["/a", "/x", "/c"]);
        assert_eq!(undone.0, ["/a", "/b", "/c"]);
    }

    #[test]
    fn protected_manager_failed_save_keeps_the_original() {
        let (dir, app) = setup("fail", &["/a"], &[]);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::write(&dir, "").unwrap();
        let failed = app.edit_exclusion(
            Some(&entry("/a", Protect)),
            Some(&entry("/b", Protect)),
            epoch(&app),
        );
        let live = app.get_config().config.protected;
        let still = epoch(&app);
        std::fs::remove_file(&dir).unwrap();

        assert!(failed.is_err());
        assert_eq!(live, ["/a"]);
        assert_eq!(still, 0);
    }

    #[test]
    fn protected_manager_refuses_aliases_duplicates_and_overlaps() {
        let home = expand_home("~").display().to_string();
        let (dir, app) = setup("check", &["/p", "~/dclean-no-such-folder"], &["/q"]);
        let e = epoch(&app);
        let refuse = |to: Exclusion| app.edit_exclusion(None, Some(&to), e).unwrap_err().message;
        let duplicate = refuse(entry("/p/", Protect));
        let other_list = refuse(entry("/q", Protect));
        let alias = refuse(entry(&format!("{home}/dclean-no-such-folder"), Ignore));
        let child = refuse(entry("/p/sub", Ignore));
        let parent = refuse(entry("/", Protect));
        let dotdot = refuse(entry("/q/..", Protect));
        let relative = refuse(entry("rel/path", Protect));
        // An edit is checked against the other entries only, so it can keep its own path.
        let same = app.edit_exclusion(Some(&entry("/p", Protect)), Some(&entry("/p", Protect)), e);
        let after = lists(&app, &dir);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(duplicate.contains("already protected"), "{duplicate}");
        assert!(other_list.contains("already ignored"), "{other_list}");
        assert!(
            alias.contains("same folder as ~/dclean-no-such-folder"),
            "{alias}"
        );
        assert!(child.contains("inside the protected folder /p"), "{child}");
        assert!(parent.contains("absolute folder path"), "{parent}");
        assert!(dotdot.contains("without .."), "{dotdot}");
        assert!(relative.contains("absolute folder path"), "{relative}");
        assert!(same.is_ok(), "{same:?}");
        assert_eq!(
            after,
            (
                vec!["/p".into(), "~/dclean-no-such-folder".into()],
                vec!["/q".into()]
            )
        );
    }

    #[test]
    fn protected_manager_refuses_a_protected_parent_of_a_protected_path() {
        let (dir, app) = setup("parent", &["/w/keep"], &["/v/node_modules"]);
        let over_protected = app.edit_exclusion(None, Some(&entry("/w", Protect)), 0);
        // An ignored parent covers itself only, so it can hold a protected child.
        let ignored_parent = app.edit_exclusion(None, Some(&entry("/w", Ignore)), 0);
        // A protected parent can hold an ignored child, which the list marks as covered.
        let over_ignored = app.edit_exclusion(None, Some(&entry("/v", Protect)), epoch(&app));
        let covered = app.list_exclusions().entries[2].covered_by.clone();
        let _ = std::fs::remove_dir_all(&dir);

        let message = over_protected.unwrap_err().message;
        assert!(
            message.contains("contains the protected path /w/keep"),
            "{message}"
        );
        assert!(ignored_parent.is_ok(), "{ignored_parent:?}");
        assert!(over_ignored.is_ok(), "{over_ignored:?}");
        assert_eq!(covered.as_deref(), Some("/v"));
    }

    #[test]
    fn protected_manager_refuses_a_stale_change() {
        let (dir, app) = setup("stale", &["/a"], &[]);
        let seen = epoch(&app);
        app.edit_exclusion(None, Some(&entry("/b", Protect)), seen)
            .unwrap();
        let stale = app
            .edit_exclusion(Some(&entry("/a", Protect)), None, seen)
            .unwrap_err()
            .message;
        let after = lists(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(stale.contains("changed in another window"), "{stale}");
        assert_eq!(after.0, ["/a", "/b"]);
    }

    #[test]
    fn protected_manager_swaps_protected_and_ignored_and_removes() {
        let (dir, app) = setup("swap", &["/a", "/b"], &["/c"]);
        app.edit_exclusion(
            Some(&entry("/a", Protect)),
            Some(&entry("/a", Ignore)),
            epoch(&app),
        )
        .unwrap();
        let swapped = lists(&app, &dir);
        let change = app
            .edit_exclusion(
                Some(&entry("/c", Ignore)),
                Some(&entry("/c", Protect)),
                epoch(&app),
            )
            .unwrap();
        let back = lists(&app, &dir);
        app.undo_exclusions(&change).unwrap();
        let undone = lists(&app, &dir);
        app.edit_exclusion(Some(&entry("/b", Protect)), None, epoch(&app))
            .unwrap();
        let removed = lists(&app, &dir);
        let missing = app.edit_exclusion(Some(&entry("/b", Protect)), None, epoch(&app));
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(swapped, (vec!["/b".into()], vec!["/c".into(), "/a".into()]));
        assert_eq!(back, (vec!["/b".into(), "/c".into()], vec!["/a".into()]));
        assert_eq!(undone, swapped);
        assert_eq!(removed, (vec![], vec!["/c".into(), "/a".into()]));
        assert!(missing.unwrap_err().message.contains("/b is not protected"));
    }

    #[test]
    fn protected_manager_state_reports_kind_scope_and_place() {
        let tmp = dunce::canonicalize(std::env::temp_dir()).unwrap();
        let present = tmp.join(format!("dclean-pm-present-{}", std::process::id()));
        std::fs::create_dir_all(present.join("app")).unwrap();
        let present_path = present.display().to_string();
        let gone = tmp.join(format!("dclean-pm-gone-{}", std::process::id()));
        let mount_folder = ["/Volumes", "/mnt", "/media"]
            .into_iter()
            .find(|d| Path::new(d).is_dir())
            .expect("a mount folder");
        let unmounted = format!(
            "{mount_folder}/dclean-pm-not-mounted-{}/x",
            std::process::id()
        );
        let child = format!("{present_path}/app");
        let (dir, app) = setup(
            "state",
            &[&present_path, &unmounted],
            &[&child, &gone.display().to_string()],
        );
        let list = app.list_exclusions();
        std::fs::remove_dir_all(&present).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        let got: Vec<_> = list
            .entries
            .iter()
            .map(|e| (e.kind, e.recursive, e.state, e.covered_by.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                (Protect, true, PathState::Present, None),
                (Protect, true, PathState::Unmounted, None),
                (
                    Ignore,
                    false,
                    PathState::Present,
                    Some(present_path.as_str())
                ),
                (Ignore, false, PathState::Missing, None),
            ]
        );
    }

    #[test]
    fn protected_manager_state_marks_a_child_entry_covered_by_its_ancestor() {
        let (dir, app) = setup("covered", &["/w", "/w/keep"], &["/w"]);
        let list = app.list_exclusions();
        let _ = std::fs::remove_dir_all(&dir);

        let covered: Vec<_> = list
            .entries
            .iter()
            .map(|e| e.covered_by.as_deref())
            .collect();
        assert_eq!(covered, [None, Some("/w"), Some("/w")]);
        assert_eq!(list.entries[0].path, "/w");
    }

    #[test]
    fn protected_manager_state_missing_path_on_a_mounted_volume_is_missing() {
        // `/` is mounted, so a missing path outside the mount folders is just missing.
        assert_eq!(
            path_state(Path::new("/dclean-pm-nothing-here")),
            PathState::Missing
        );
    }

    #[test]
    fn protected_manager_state_unmounted_only_under_a_mount_folder() {
        for dir in ["/Volumes", "/media", "/media/ana", "/run/media/ana", "/mnt"] {
            assert!(is_mount_folder(Path::new(dir)), "{dir}");
        }
        for dir in [
            "/",
            "/home",
            "/Volumes/Data",
            "/mnt/disk",
            "/run/media",
            "/run",
        ] {
            assert!(!is_mount_folder(Path::new(dir)), "{dir}");
        }
        // The nearest existing folder of a missing path in the temp folder is not a mount folder.
        let gone = std::env::temp_dir().join("dclean-pm-gone/a/b");
        assert_eq!(path_state(&gone), PathState::Missing);
    }

    /// A fresh temp folder with `real/` and the symlink `link` to it, both canonical.
    #[cfg(unix)]
    fn symlinked(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let tmp = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-pm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let real = tmp.join("real");
        std::fs::create_dir_all(real.join("target")).unwrap();
        let link = tmp.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        (tmp, real, link)
    }

    #[cfg(unix)]
    #[test]
    fn protected_manager_saves_the_real_folder_of_a_symlink() {
        let (tmp, real, link) = symlinked("symlink");
        let (dir, app) = setup("symlink-app", &[], &[]);
        let change = app
            .edit_exclusion(None, Some(&entry(&link.display().to_string(), Protect)), 0)
            .unwrap();
        let config = app.get_config().config;
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::remove_dir_all(&tmp).unwrap();

        assert_eq!(change.added, [real.display().to_string()]);
        assert!(config.is_excluded(&real.join("target")));
    }

    #[cfg(unix)]
    #[test]
    fn protected_manager_refuses_an_alias_through_a_symlink() {
        let (tmp, real, link) = symlinked("alias-link");
        let link = link.display().to_string();
        // A hand-written config.toml can hold the symlink itself.
        let (dir, app) = setup("alias-link-app", &[&link], &[]);
        let refused =
            app.edit_exclusion(None, Some(&entry(&real.display().to_string(), Ignore)), 0);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::remove_dir_all(&tmp).unwrap();

        let message = refused.unwrap_err().message;
        assert!(
            message.contains(&format!("same folder as {link}")),
            "{message}"
        );
    }

    #[test]
    fn protected_manager_refuses_an_undo_before_any_change() {
        let (dir, app) = setup("undo-first", &["/a"], &["/b"]);
        let change = ExclusionChange {
            kind: Protect,
            added: vec![],
            epoch: 0,
        };
        let refused = app.undo_exclusions(&change);
        let after = app.get_config().config;
        let _ = std::fs::remove_dir_all(&dir);

        assert!(refused.unwrap_err().message.contains("nothing to undo"));
        assert_eq!(
            (after.protected, after.ignored),
            (vec!["/a".into()], vec!["/b".into()])
        );
    }

    #[test]
    fn protected_manager_refuses_a_change_written_by_another_process() {
        let (dir, app) = setup("other-process", &["/a"], &[]);
        app.get_config().config.save_to(&dir).unwrap();
        let seen = epoch(&app);
        let other = Config {
            protected: vec!["/a".into(), "/cli".into()],
            ..Config::default()
        };
        other.save_to(&dir).unwrap();
        let refused = app.edit_exclusion(None, Some(&entry("/b", Protect)), seen);
        let disk = Config::load_from(&dir).unwrap().protected;
        let reloaded = app.list_exclusions();
        let retried = app.edit_exclusion(None, Some(&entry("/b", Protect)), reloaded.epoch);
        let after = lists(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(refused.unwrap_err().message.contains("reload the list"));
        assert_eq!(disk, ["/a", "/cli"]);
        let paths: Vec<_> = reloaded.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["/a", "/cli"]);
        assert!(retried.is_ok(), "{retried:?}");
        assert_eq!(after.0, ["/a", "/cli", "/b"]);
    }

    #[test]
    fn protected_manager_exclude_paths_runs_the_shared_check() {
        let (dir, app) = setup("exclude-check", &["/p"], &[]);
        let inside = app.exclude_path("/p/sub", Protect);
        let already = app.exclude_path("/p", Protect).unwrap();
        let after = lists(&app, &dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            inside
                .unwrap_err()
                .message
                .contains("inside the protected folder /p")
        );
        assert!(already.added.is_empty());
        assert_eq!(after.0, ["/p"]);
    }
}
