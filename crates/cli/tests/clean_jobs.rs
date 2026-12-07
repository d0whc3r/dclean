//! `dclean clean --jobs` on projects under a temporary HOME, with a rule of the test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A HOME with `projects` projects, each with a `mark` file and an `art` folder, and the rule
/// `slow` that cleans `art` with `cmd`. Returns the `art` folders.
fn setup(dir: &Path, projects: usize, cmd: &str) -> Vec<PathBuf> {
    let _ = fs::remove_dir_all(dir);
    let rules = dir.join("config/dclean/rules.d");
    fs::create_dir_all(&rules).unwrap();
    fs::write(
        rules.join("slow.toml"),
        format!(
            "[[rule]]\nid = \"slow\"\nname = \"Slow\"\nsafety = \"safe\"\nmarkers = [\"mark\"]\n\
             dirs = [\"art\"]\nclean_cmd = \"{cmd}\"\n"
        ),
    )
    .unwrap();
    (0..projects)
        .map(|i| {
            let project = dir.join(format!("home/p{i}"));
            fs::create_dir_all(project.join("art")).unwrap();
            fs::write(project.join("mark"), "").unwrap();
            fs::write(project.join("art/f"), vec![1u8; 8192]).unwrap();
            project.join("art")
        })
        .collect()
}

/// `dclean clean <args>` with the HOME and the config of `dir`.
fn clean(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dclean"));
    cmd.env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .arg("clean")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dclean-cli-jobs-{name}-{}", std::process::id()))
}

#[test]
fn clean_jobs_cleans_every_path_through_the_registry() {
    let dir = temp("delete");
    let arts = setup(&dir, 3, "true");
    let paths: Vec<String> = arts.iter().map(|a| a.display().to_string()).collect();
    let mut args = vec!["--jobs", "2", "--method", "delete", "--yes"];
    args.extend(paths.iter().map(String::as_str));

    let out = clean(&dir, &args).output().unwrap();
    let gone = arts.iter().all(|a| !a.exists());
    fs::remove_dir_all(&dir).unwrap();

    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert_eq!(stdout.matches("freed ").count(), 3, "{stdout}");
    assert!(gone);
}

#[test]
fn clean_jobs_refuses_more_than_four() {
    let dir = temp("five");
    let arts = setup(&dir, 1, "true");

    let out = clean(&dir, &["--jobs", "5", &arts[0].display().to_string()])
        .output()
        .unwrap();
    let kept = arts[0].exists();
    fs::remove_dir_all(&dir).unwrap();

    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("1..=4"), "{}", text(&out.stderr));
    assert!(kept);
}

#[test]
fn clean_jobs_ctrl_c_cancels_the_queued_jobs() {
    let dir = temp("ctrl-c");
    let arts = setup(&dir, 3, "touch started; sleep 2; rm -rf art");
    let paths: Vec<String> = arts.iter().map(|a| a.display().to_string()).collect();
    let mut args = vec!["--jobs", "1", "--command"];
    args.extend(paths.iter().map(String::as_str));
    let started = |art: &PathBuf| art.with_file_name("started").exists();

    let child = clean(&dir, &args).spawn().unwrap();
    let start = Instant::now();
    while !started(&arts[0]) {
        assert!(start.elapsed() < Duration::from_secs(10), "no job started");
        std::thread::sleep(Duration::from_millis(20));
    }
    Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let ran: Vec<bool> = arts.iter().map(started).collect();
    let first_cleaned = !arts[0].exists();
    fs::remove_dir_all(&dir).unwrap();

    let stderr = text(&out.stderr);
    assert!(!out.status.success(), "the cancelled jobs fail the run");
    assert_eq!(ran, [true, false, false], "{stderr}");
    assert!(first_cleaned, "the running job ends by itself");
    assert_eq!(stderr.matches(": cancelled").count(), 2, "{stderr}");
}
