use super::*;
use crate::rules::builtin_rules;
use crate::scan;
use std::fs;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args([
            "-c",
            "protocol.file.allow=always",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A new empty temp folder for the test `name`.
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dclean-group-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Git repository at `dir` with one commit.
fn repo(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "one"]);
}

/// A project folder with `package.json` and a `node_modules` artifact.
fn project(dir: &Path) {
    fs::create_dir_all(dir.join("node_modules")).unwrap();
    fs::write(dir.join("package.json"), "{}").unwrap();
}

fn node_of(tree: &Tree, path: &Path) -> u32 {
    let rest = path.strip_prefix(&tree.root).unwrap();
    rest.components().fold(0, |i, part| {
        tree.children(i)
            .find(|&c| *tree.nodes[c as usize].name == *part.as_os_str().to_string_lossy())
            .unwrap_or_else(|| panic!("{} is not in the tree", path.display()))
    })
}

/// The `node_modules` candidate of each project folder in `projects`, with its node in `tree`.
fn candidates(tree: &Tree, projects: &[PathBuf]) -> Vec<Candidate> {
    let mut rule = builtin_rules()
        .into_iter()
        .find(|r| r.id == "node")
        .unwrap();
    rule.min_age_days = 0;
    rule.min_size = 0;
    projects
        .iter()
        .map(|p| {
            let path = p.join("node_modules");
            let mut c = Candidate::new(path.clone(), 0, &rule, None).unwrap();
            c.marker = Some("package.json".into());
            c.node = Some(node_of(tree, &path));
            c
        })
        .collect()
}

/// The groups of the `node_modules` of `projects` in a scan of `root`.
fn groups(root: &Path, projects: &[PathBuf]) -> Vec<ProjectGroup> {
    let tree = scan(root).unwrap();
    let mut found = candidates(&tree, projects);
    set_groups(&tree, &mut found);
    found.into_iter().map(|c| c.group.unwrap()).collect()
}

fn real(p: &Path) -> PathBuf {
    dunce::canonicalize(p).unwrap()
}

#[test]
fn project_identity_linked_worktrees_are_one_project() {
    let dir = temp("worktrees");
    let main = dir.join("main");
    repo(&main);
    git(
        &main,
        &["worktree", "add", "-q", "--detach", "../elsewhere/wt"],
    );
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            ".claude/worktrees/inside",
        ],
    );
    let wt = dir.join("elsewhere/wt");
    let inside = main.join(".claude/worktrees/inside");
    for p in [&main, &wt, &inside] {
        project(p);
    }
    let all = groups(&dir, &[main.clone(), wt.clone(), inside.clone()]);
    // A worktree scanned by itself, and a folder inside it.
    let alone = groups(&wt, std::slice::from_ref(&wt));
    let below = groups(&wt.join("node_modules"), std::slice::from_ref(&wt));
    fs::remove_dir_all(&dir).unwrap();

    for g in all.iter().chain(&alone).chain(&below) {
        assert_eq!(g.source, GroupSource::Git, "{g:?}");
        assert_eq!(g.key, all[0].key, "{g:?}");
        assert_eq!(g.name, "main");
        assert_eq!(g.reason, None);
    }
    assert!(all[0].key.ends_with("main"));
    let checkouts: Vec<_> = all.iter().map(|g| g.checkout.clone().unwrap()).collect();
    assert_eq!(checkouts, [main.clone(), wt.clone(), inside.clone()]);
    assert_eq!(alone[0].checkout.as_deref(), Some(wt.as_path()));
    assert_eq!(below[0].checkout.as_deref(), Some(wt.as_path()));
}

#[test]
fn project_identity_bare_repository_with_linked_worktrees() {
    let dir = temp("bare");
    repo(&dir.join("src"));
    git(&dir, &["clone", "-q", "--bare", "src", "app.git"]);
    let bare = dir.join("app.git");
    git(&bare, &["worktree", "add", "-q", "--detach", "../one"]);
    git(&bare, &["worktree", "add", "-q", "--detach", "../two"]);
    let (one, two) = (dir.join("one"), dir.join("two"));
    project(&one);
    project(&two);
    let found = groups(&dir, &[one.clone(), two.clone()]);
    let key = real(&bare);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].key, key);
    assert_eq!(found[1].key, key);
    assert_eq!(found[0].name, "app");
    assert_eq!(found[1].checkout.as_deref(), Some(two.as_path()));
}

#[test]
fn project_identity_monorepo_rolls_up_and_clones_stay_apart() {
    let dir = temp("mono");
    let mono = dir.join("a/app");
    repo(&mono);
    let (web, api) = (mono.join("packages/web"), mono.join("packages/api"));
    project(&web);
    project(&api);
    // Two clones of one remote, with the same folder name.
    let other = dir.join("b/app");
    git(&dir, &["clone", "-q", "a/app", "b/app"]);
    project(&other);
    let found = groups(&dir, &[web, api, other]);
    // A scan of a folder inside the checkout.
    let inside = groups(&mono.join("packages"), &[mono.join("packages/web")]);
    let (mono_key, other_key) = (real(&mono), real(&dir.join("b/app")));
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].key, mono_key);
    assert_eq!(found[1].key, mono_key);
    assert_eq!(found[0].checkout.as_deref(), Some(mono.as_path()));
    assert_eq!(found[2].key, other_key);
    assert_eq!(
        found[2].name, found[0].name,
        "same folder name, other project"
    );
    assert_eq!(inside[0].key, mono_key);
}

#[test]
fn project_identity_submodule_and_nested_repository_have_their_own() {
    let dir = temp("sub");
    repo(&dir.join("lib"));
    let main = dir.join("main");
    repo(&main);
    git(&main, &["submodule", "add", "-q", "../lib", "lib"]);
    let nested = main.join("vendor/nested");
    repo(&nested);
    let sub = main.join("lib");
    for p in [&main, &sub, &nested] {
        project(p);
    }
    let found = groups(&dir, &[main.clone(), sub.clone(), nested.clone()]);
    let modules = real(&main.join(".git/modules/lib"));
    let (main_key, nested_key) = (real(&main), real(&nested));
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found[0].key, main_key);
    assert_eq!(found[1].key, modules, "a submodule has its own Git folder");
    assert_eq!(found[1].name, "lib");
    assert_eq!(found[1].checkout.as_deref(), Some(sub.as_path()));
    assert_eq!(found[2].key, nested_key);
    assert!(found.iter().all(|g| g.source == GroupSource::Git));
}

#[test]
fn project_identity_fallback_without_git_uses_the_marker_else_the_folder() {
    let dir = temp("nogit");
    let web = dir.join("web");
    project(&web);
    let tree = scan(&dir).unwrap();
    let mut found = candidates(&tree, std::slice::from_ref(&web));
    let mut loose = found[0].clone();
    loose.marker = None;
    found.push(loose);
    let read = set_groups(&tree, &mut found);
    let again = {
        let mut f = found.clone();
        set_groups(&tree, &mut f);
        f
    };
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(read, 0, "no checkout to read");
    let marker = found[0].group.clone().unwrap();
    assert_eq!(marker.source, GroupSource::Marker);
    assert_eq!(marker.key, web);
    assert_eq!(marker.reason.as_deref(), Some(NO_GIT));
    let folder = found[1].group.clone().unwrap();
    assert_eq!(folder.source, GroupSource::Folder);
    assert_eq!(folder.key, web);
    assert_eq!(found, again, "the same groups each time");
}

#[cfg(unix)]
#[test]
fn project_identity_fallback_invalid_or_unreadable_metadata_gives_the_reason() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("invalid");
    let (garbage, nohead, closed) = (dir.join("garbage"), dir.join("nohead"), dir.join("closed"));
    for p in [&garbage, &nohead, &closed] {
        project(p);
    }
    fs::write(garbage.join(".git"), "hello\n").unwrap();
    fs::create_dir(nohead.join(".git")).unwrap();
    fs::write(closed.join(".git"), "gitdir: /nowhere\n").unwrap();
    fs::set_permissions(closed.join(".git"), fs::Permissions::from_mode(0o000)).unwrap();
    let found = groups(&dir, &[garbage.clone(), nohead.clone(), closed.clone()]);
    fs::set_permissions(closed.join(".git"), fs::Permissions::from_mode(0o644)).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    for (g, folder, why) in [
        (&found[0], &garbage, "no gitdir line"),
        (&found[1], &nohead, "no HEAD file"),
        (&found[2], &closed, "ermission denied"),
    ] {
        assert_eq!(g.source, GroupSource::Marker, "{g:?}");
        assert_eq!(&g.key, folder);
        assert_eq!(g.checkout, None);
        let reason = g.reason.as_deref().unwrap();
        assert!(reason.contains(why), "{reason}");
    }
}

#[test]
fn project_identity_fallback_reads_each_checkout_once_and_keeps_the_scan() {
    let dir = temp("once");
    let (a, b) = (dir.join("a"), dir.join("b"));
    repo(&a);
    repo(&b);
    let projects: Vec<PathBuf> = ["a/x", "a/y", "a/z", "b/x", "b/y"]
        .iter()
        .map(|p| dir.join(p))
        .collect();
    for p in &projects {
        project(p);
    }
    let tree = scan(&dir).unwrap();
    let nodes = tree.nodes.len();
    let mut found = candidates(&tree, &projects);
    let paths: Vec<PathBuf> = found.iter().map(|c| c.path.clone()).collect();
    let read = set_groups(&tree, &mut found);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(read, 2, "one read of the metadata per checkout");
    assert_eq!(tree.nodes.len(), nodes);
    assert_eq!(
        found.iter().map(|c| c.path.clone()).collect::<Vec<_>>(),
        paths,
        "every candidate stays, in its place"
    );
    assert!(
        found
            .iter()
            .all(|c| c.group.as_ref().unwrap().source == GroupSource::Git)
    );
}

#[cfg(unix)]
#[test]
fn project_identity_fallback_hostile_commondir_returns_with_a_reason() {
    let dir = temp("hostile");
    let (fifo, zero) = (dir.join("fifo"), dir.join("zero"));
    for p in [&fifo, &zero] {
        repo(p);
        project(p);
    }
    let out = Command::new("mkfifo")
        .arg(fifo.join(".git/commondir"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    std::os::unix::fs::symlink("/dev/zero", zero.join(".git/commondir")).unwrap();
    let found = groups(&dir, &[fifo.clone(), zero.clone()]);
    fs::remove_dir_all(&dir).unwrap();

    for (g, folder) in [(&found[0], &fifo), (&found[1], &zero)] {
        assert_eq!(g.source, GroupSource::Marker, "{g:?}");
        assert_eq!(&g.key, folder);
        let reason = g.reason.as_deref().unwrap();
        assert!(reason.contains("not a regular file"), "{reason}");
    }
}

#[test]
fn project_identity_fallback_hostile_gitfile_without_back_pointer() {
    let dir = temp("backptr");
    let (victim, fake) = (dir.join("victim"), dir.join("fake"));
    repo(&victim);
    git(&victim, &["worktree", "add", "-q", "--detach", "../wt"]);
    project(&fake);
    // A crafted `.git` file that borrows the worktree entry of another repository.
    let entry = victim.join(".git/worktrees/wt");
    fs::write(fake.join(".git"), format!("gitdir: {}\n", entry.display())).unwrap();
    let found = groups(&dir, std::slice::from_ref(&fake));
    fs::remove_dir_all(&dir).unwrap();

    let g = &found[0];
    assert_eq!(g.source, GroupSource::Marker, "{g:?}");
    assert_eq!(g.key, fake);
    let reason = g.reason.as_deref().unwrap();
    assert!(reason.contains("not this checkout"), "{reason}");
}
