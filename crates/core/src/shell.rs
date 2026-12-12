//! The shell that runs the commands of the rules: `sh` on Unix, PowerShell on Windows.

use std::process::Command;

use crate::expand_home;

/// The text that names the argument `n`, counted from 1, inside a script of [`shell`]. The
/// shell expands it as one word, so a value never becomes part of the script.
pub fn arg(n: usize) -> String {
    if cfg!(windows) {
        format!("$env:{ARG_ENV}{n}")
    } else {
        format!("\"${{{n}}}\"")
    }
}

/// The prefix of the environment variables that carry the arguments of a script on Windows:
/// `powershell -Command` joins any argument after the script into the script text.
const ARG_ENV: &str = "DCLEAN_ARG";

/// The command that runs `script` in the home folder, with `args` as the arguments that [`arg`]
/// names.
pub fn shell(script: &str, args: &[String]) -> Command {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        for (i, value) in args.iter().enumerate() {
            command.env(format!("{ARG_ENV}{}", i + 1), value);
        }
        command
    } else {
        let mut command = Command::new(if cfg!(target_os = "macos") {
            "/bin/sh"
        } else {
            "sh"
        });
        command.arg("-c").arg(script).arg("dclean").args(args);
        command
    };
    apply_desktop_path(&mut command);
    command.current_dir(expand_home("~"));
    command
}

/// The search path for tools used by both rule scripts and direct CLI lookups.
pub fn executable_path() -> Option<std::ffi::OsString> {
    DESKTOP_PATH
        .get()
        .cloned()
        .or_else(|| std::env::var_os("PATH"))
}

pub(crate) fn apply_desktop_path(command: &mut Command) {
    if let Some(path) = DESKTOP_PATH.get() {
        command.env("PATH", path);
    }
}

static DESKTOP_PATH: std::sync::OnceLock<std::ffi::OsString> = std::sync::OnceLock::new();

/// Finder launches the app without the terminal's PATH. Import only PATH, once, before
/// running any rules, without modifying the environment of the running process.
#[cfg(target_os = "macos")]
pub fn init_desktop_path() {
    use std::env;

    DESKTOP_PATH.get_or_init(|| {
        let login = login_path().unwrap_or_else(|reason| {
            eprintln!("dclean: cannot read the shell PATH ({reason}), using inherited paths");
            String::new()
        });
        let mut dirs = Vec::new();
        for dir in env::split_paths(&login)
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default()))
        {
            // A relative entry would run a binary from the project being cleaned.
            if dir.is_absolute() && !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        if dirs.is_empty() {
            eprintln!("dclean: no absolute PATH entries, using macOS system directories");
            return "/usr/bin:/bin:/usr/sbin:/sbin".into();
        }
        env::join_paths(dirs).expect("split PATH entries contain no separator")
    });
}

#[cfg(target_os = "macos")]
fn login_path() -> Result<String, String> {
    use std::{env, path::PathBuf, time::Duration};

    // macOS uses zsh by default when the launcher supplies no SHELL.
    let shell = env::var_os("SHELL")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/bin/zsh".into());
    if !shell.is_absolute() {
        return Err("SHELL must be absolute".into());
    }
    let mut command = Command::new(shell);
    // Interactive startup loads version managers in .zshrc. Delimit PATH so that
    // greetings and logout messages cannot become executable search directories.
    command
        .current_dir(expand_home("~"))
        .args(["-lic", r#"/usr/bin/printf '\0%s\0' "$PATH""#]);
    let output = crate::run_with_timeout(command, Duration::from_secs(3))
        .map_err(|error| format!("{error:?}"))?;
    let (_, rest) = output.split_once('\0').ok_or("missing PATH")?;
    let (path, _) = rest.split_once('\0').ok_or("incomplete PATH")?;
    Ok(path.to_owned())
}
