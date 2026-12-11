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
        let mut command = Command::new("sh");
        command.arg("-c").arg(script).arg("dclean").args(args);
        command
    };
    command.current_dir(expand_home("~"));
    command
}
