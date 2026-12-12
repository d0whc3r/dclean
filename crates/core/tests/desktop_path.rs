#![cfg(target_os = "macos")]

use dclean_core::shell;
use std::{env, fs, os::unix::fs::symlink, process::Command};

#[test]
fn desktop_path() {
    // Isolate the process-wide desktop initialization from other tests.
    if env::var_os("DCLEAN_PATH_TEST").is_some() {
        let home = env::home_dir().unwrap();
        let probe = || shell::shell("cargo clean --help", &[]).output().unwrap();
        assert_eq!(probe().status.code(), Some(127));
        shell::init_desktop_path();
        let path = shell::executable_path().unwrap();
        assert!(env::split_paths(&path).all(|dir| dir.is_absolute()));
        assert!(env::split_paths(&path).any(|dir| dir == home.join("tool shims")));
        for _ in 0..2 {
            let output = probe();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, b"clean --help\n");
        }
        let missing = shell::shell("missing-tool", &[]).output().unwrap();
        assert_eq!(missing.status.code(), Some(127));
        assert!(String::from_utf8_lossy(&missing.stderr).contains("missing-tool"));
        return;
    }
    let dir = env::temp_dir().join(format!("dclean-path-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let bin = dir.join("tool shims");
    fs::create_dir(&bin).unwrap();
    symlink("/bin/echo", bin.join("cargo")).unwrap();
    symlink("/usr/bin/false", dir.join("cargo")).unwrap();
    fs::write(
        dir.join(".zshrc"),
        "echo welcome\nexport PATH=\":.:relative:$HOME/tool shims:$PATH\"\n",
    )
    .unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .env_clear()
        .env("DCLEAN_PATH_TEST", "1")
        .env("HOME", &dir)
        .env("SHELL", "/bin/zsh")
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
}
