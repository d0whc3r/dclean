//! Project groups through the app: one group for the main checkout and its linked worktrees, the
//! scan comparison by group, and no wider Protect or cleanup.

use std::process::Command;

use super::*;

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

/// A temp folder with the repository `main` and its linked worktree `trees/feature`, each with a
/// `package.json` and a `node_modules`.
fn repo_with_worktree(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("dclean-group-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let main = dir.join("main");
    std::fs::create_dir_all(&main).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "one"]);
    git(
        &main,
        &["worktree", "add", "-q", "--detach", "../trees/feature"],
    );
    let feature = dir.join("trees/feature");
    for p in [&main, &feature] {
        std::fs::create_dir_all(p.join("node_modules/dep")).unwrap();
        std::fs::write(p.join("package.json"), "{}").unwrap();
        std::fs::write(p.join("node_modules/dep/a.js"), "x").unwrap();
    }
    (dir, main, feature)
}

fn app(dir: &Path, protected: Vec<String>) -> App {
    let config = Config {
        protected,
        ..Config::default()
    };
    crate::test_app(config, dir.join("config"), Arc::new(|_| {}))
}

#[test]
fn project_group_joins_worktrees_and_keys_the_scan_comparison() {
    let (dir, main, feature) = repo_with_worktree("join");
    let app = app(&dir, Vec::new());
    let root = dir.display().to_string();
    app.scan(Some(root.clone())).unwrap();
    app.scan(Some(root.clone())).unwrap();
    let listed = app.list_candidates().unwrap();
    let diff = app.scan_diff(Some(&root)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(listed.len(), 2, "{listed:?}");
    let group = &listed[0].group;
    assert_eq!(group.source, GroupSource::Git);
    assert_eq!(group.key, main);
    assert!(listed.iter().all(|c| c.group.key == group.key));
    let mut checkouts: Vec<PathBuf> = listed
        .iter()
        .map(|c| c.group.checkout.clone().unwrap())
        .collect();
    checkouts.sort();
    assert_eq!(checkouts, [main.clone(), feature.clone()]);
    // The project of each candidate, where a clean command runs, stays its own folder.
    for c in &listed {
        assert_eq!(
            c.project.as_deref(),
            c.group.checkout.as_deref().and_then(Path::to_str)
        );
    }
    let keys: Vec<&str> = diff.by_project.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, [main.display().to_string()]);
}

#[test]
fn project_group_never_widens_protect_or_a_cleanup() {
    let (dir, main, feature) = repo_with_worktree("protect");
    let app = app(&dir, vec![main.display().to_string()]);
    app.scan(Some(dir.display().to_string())).unwrap();
    let listed = app.list_candidates().unwrap();
    let target = feature.join("node_modules").display().to_string();
    let results = app.clean(std::slice::from_ref(&target), Method::Delete);
    let kept = main.join("node_modules").exists();
    let cleaned = !feature.join("node_modules").exists();
    let left = app.list_candidates().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    // Protect on the main checkout keeps its candidate out, and not the one of the worktree.
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].path, target);
    assert_eq!(listed[0].group.key, main);
    assert!(results[0].ok, "{results:?}");
    assert!(kept && cleaned, "the cleanup acts on its candidate only");
    assert!(left.is_empty());
}
