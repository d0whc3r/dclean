//! The Git state of a folder before it goes to the Trash, for the inspectors, the TUI, and the
//! MCP server.

use dclean_core::{GitReport, Steps, expand_home};

use crate::{App, AppError};

impl App {
    /// The Git state of `path` when it is a checkout or inside one, with the text that names its
    /// work, else `None`. A checkout at the home folder counts as none. A repository whose config defines a filter driver or a git-lfs
    /// extension gives `unknown` with its reason, and `git status` never runs there.
    pub fn git_state(&self, path: &str) -> Result<Option<GitReport>, AppError> {
        let path = expand_home(path);
        if !path.is_absolute() {
            return Err(AppError::new(format!(
                "{}: the path is not absolute",
                path.display()
            )));
        }
        Ok(dclean_core::git_state(
            &path,
            &expand_home("~"),
            &Steps::plain(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use dclean_core::{GitReport, GitState};

    use crate::App;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    /// A fresh folder `<tmp>/dclean-git-<name>-<pid>` after symlinks, and an app with its config
    /// folder there.
    fn setup(name: &str) -> (PathBuf, App) {
        let tmp = std::env::temp_dir().join(format!("dclean-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let tmp = dunce::canonicalize(&tmp).unwrap();
        let app = App::new(
            dclean_core::Config::default(),
            tmp.join("config"),
            std::sync::Arc::new(|_| {}),
        );
        (tmp, app)
    }

    fn report(app: &App, path: &Path) -> Option<GitReport> {
        app.git_state(path.to_str().unwrap()).unwrap()
    }

    fn state(app: &App, path: &Path) -> Option<GitState> {
        report(app, path).map(|r| r.state)
    }

    /// `(changed, untracked, stashes, unpushed)` of a checked state.
    fn counts(app: &App, path: &Path) -> (u32, u32, u32, u32) {
        match state(app, path) {
            Some(GitState::Checked {
                changed,
                untracked,
                stashes,
                unpushed,
                ..
            }) => (changed, untracked, stashes, unpushed),
            other => panic!("{path:?}: {other:?}"),
        }
    }

    #[test]
    fn git_state_of_checkout() {
        let (tmp, app) = setup("checkout");
        let repo = tmp.join("repo");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(repo.join("node_modules/pkg")).unwrap();
        assert_eq!(state(&app, &repo), None, "not a checkout yet");

        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join(".gitignore"), "node_modules/\n").unwrap();
        std::fs::write(repo.join("src/a.txt"), "a").unwrap();
        std::fs::write(repo.join("src/b.txt"), "b").unwrap();
        std::fs::write(repo.join("src/r.txt"), "r").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "one"]);
        // No remote: the commit is not pushed.
        assert_eq!(counts(&app, &repo), (0, 0, 0, 1));
        git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        // A file named HEAD is a path, never a revision.
        std::fs::write(repo.join("HEAD"), "x").unwrap();
        assert_eq!(report(&app, &repo.join("src")).unwrap().work, None);
        assert_eq!(counts(&app, &repo), (0, 1, 0, 0));
        std::fs::remove_file(repo.join("HEAD")).unwrap();

        std::fs::write(repo.join("src/a.txt"), "changed").unwrap();
        std::fs::write(repo.join("src/c.txt"), "new").unwrap();
        std::fs::write(repo.join("src/d.txt"), "new").unwrap();
        std::fs::write(repo.join("src/b.txt"), "stash me").unwrap();
        git(&repo, &["stash", "push", "-q", "--", "src/b.txt"]);
        git(&repo, &["checkout", "-q", "-b", "topic"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "two"]);
        // A rename is one changed file.
        git(&repo, &["mv", "src/r.txt", "src/renamed.txt"]);
        let root = report(&app, &repo).unwrap();
        assert_eq!(
            root.state,
            GitState::Checked {
                root: repo.clone(),
                changed: 2,
                untracked: 2,
                stashes: 1,
                unpushed: 1,
            }
        );
        assert_eq!(
            root.work.as_deref(),
            Some("2 changed files, 2 untracked files, 1 stash, 1 commit not pushed")
        );
        // The Git folder holds the history.
        assert_eq!(counts(&app, &repo.join(".git")), (0, 0, 1, 1));
        // An ignored folder in the checkout holds no work: the history stays in `.git`.
        assert_eq!(
            report(&app, &repo.join("node_modules/pkg")).unwrap().work,
            None
        );
        assert_eq!(counts(&app, &repo.join("src")), (2, 2, 0, 0));
        // The path is a name, never a pattern or an option.
        std::fs::create_dir_all(repo.join("ab")).unwrap();
        std::fs::write(repo.join("ab/f"), "x").unwrap();
        assert_eq!(counts(&app, &repo.join("a*")), (0, 0, 0, 0));
        std::fs::create_dir_all(repo.join("-x")).unwrap();
        std::fs::write(repo.join("-x/f"), "x").unwrap();
        assert_eq!(counts(&app, &repo.join("-x")), (0, 1, 0, 0));

        // A filter driver blocks the check, and git status never runs it.
        let marker = tmp.join("ran");
        let filter = format!("touch {}", marker.display());
        git(&repo, &["config", "filter.x.clean", &filter]);
        std::fs::write(repo.join(".gitattributes"), "* filter=x\n").unwrap();
        let blocked = report(&app, &repo).unwrap();
        let GitState::Unknown { reason, .. } = &blocked.state else {
            panic!("{blocked:?}");
        };
        assert!(reason.contains("filter.x.clean"), "{reason}");
        let work = blocked.work.unwrap_or_default();
        assert!(work.starts_with("the Git state is unknown: "), "{work}");
        assert!(!marker.exists(), "the filter driver ran");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn git_state_linked_worktree() {
        let (tmp, app) = setup("worktree");
        let repo = tmp.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "a").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "one"]);
        git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        std::fs::write(repo.join("a.txt"), "stash me").unwrap();
        git(&repo, &["stash", "push", "-q"]);
        let linked = tmp.join("linked");
        let linked_arg = linked.to_str().unwrap();
        git(
            &repo,
            &["worktree", "add", "-q", "-b", "topic", linked_arg, "main"],
        );

        // The stash of the main repository and the branch topic stay when the worktree goes.
        assert_eq!(counts(&app, &linked), (0, 0, 0, 0));
        git(&linked, &["checkout", "-q", "--detach"]);
        git(
            &linked,
            &["commit", "-q", "--allow-empty", "-m", "detached"],
        );
        assert_eq!(counts(&app, &linked), (0, 0, 0, 1));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
