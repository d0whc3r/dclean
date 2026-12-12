//! The local container engines as cache rows: each Docker context, and each Podman machine or the
//! native Podman, with the storage that the engine reports through `system df`. Read-only.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::measure::{NEVER, run_until};
use crate::{Candidate, Config, Error, Guard, Rule, RunError, expand_home};

/// The limit of each CLI call.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The words of the prune after the CLI and the engine arguments in [`ContainerEngine::clean_args`].
const PRUNE_WORDS: [&str; 3] = ["system", "prune", "--force"];

/// What dclean could read from an engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum EngineState {
    Ok,
    /// `system df` failed: the engine is stopped or refuses access.
    Unavailable,
    /// `system df` ran past the time limit.
    Timeout,
    /// `system df` printed something that is not its JSON.
    Unsupported,
    /// The endpoint is not on this machine: dclean never reads it.
    Remote,
}

impl EngineState {
    /// A short name of a state that is not `Ok`, for the CLI and the TUI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unavailable => "stopped",
            Self::Timeout => "no answer",
            Self::Unsupported => "unreadable",
            Self::Remote => "remote",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum StorageKind {
    Images,
    Containers,
    /// Possible user data: never in the reclaimable bytes of the engine.
    Volumes,
    BuildCache,
}

/// One row of `system df`, as the engine reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct StorageCategory {
    pub kind: StorageKind,
    pub count: u64,
    pub active: u64,
    pub size_bytes: u64,
    /// The engine estimate. For images it leaves out layers shared with images in use.
    pub reclaimable_bytes: u64,
}

/// A container engine that a Docker context or a Podman connection reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ContainerEngine {
    /// `docker` or `podman`.
    pub cli: String,
    /// The Docker context or the Podman connection; null for the engine of a CLI without one.
    pub name: Option<String>,
    /// For example `unix:///var/run/docker.sock`.
    pub endpoint: Option<String>,
    pub state: EngineState,
    /// Empty unless `state` is `ok`.
    pub categories: Vec<StorageCategory>,
    /// The prune of this engine only, as the program and its arguments: the full path of the CLI,
    /// the endpoint (`-H`) or connection (`--connection`) of the list, and `system prune --force`.
    /// Null unless `state` is `ok` and the rule has a clean command.
    pub clean_args: Option<Vec<String>>,
}

impl ContainerEngine {
    /// [`Self::clean_args`] as one line of `sh`, for a person.
    pub fn clean_cmd(&self) -> Option<String> {
        let args = self.clean_args.as_ref()?;
        Some(
            args.iter()
                .map(|a| sh_word(a))
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    /// The prune, not started yet. The context or connection is listed again first, and the prune
    /// is refused when its endpoint or its machine flag changed since the cache list. A Docker
    /// prune also names the endpoint of the list with `-H`.
    pub fn prune_command(&self) -> Result<Command, Error> {
        let args = self.checked_clean_args()?;
        let mut command = Command::new(&args[0]);
        crate::shell::apply_desktop_path(&mut command);
        command.args(&args[1..]).current_dir(expand_home("~"));
        Ok(command)
    }

    /// The CLI and the endpoint (`-H`) or connection (`--connection`) of this engine, as in the
    /// prune: `{engine}` of an items table. Refused as the prune is.
    pub fn cli_args(&self) -> Result<Vec<String>, Error> {
        let args = self.checked_clean_args()?;
        Ok(args[..args.len() - PRUNE_WORDS.len()].to_vec())
    }

    /// [`Self::clean_args`] after the CLI lists this engine again with the same endpoint.
    fn checked_clean_args(&self) -> Result<&[String], Error> {
        let refuse = |why: &str| Error::Other(format!("{}: {why}", self.row_path()));
        let args = self
            .clean_args
            .as_ref()
            .ok_or_else(|| refuse("dclean has no clean command for this engine"))?;
        let cli = Path::new(&args[0]);
        let listed = match self.cli.as_str() {
            "docker" => docker_targets(cli, &NEVER),
            _ => podman_targets(cli, &NEVER),
        };
        let now = listed.ok_or_else(|| refuse("the CLI cannot list its engines now"))?;
        let same = now
            .iter()
            .any(|t| t.name == self.name && t.endpoint == self.endpoint && t.local);
        if !same {
            return Err(refuse(
                "the engine changed since the cache list; list the caches again",
            ));
        }
        Ok(args)
    }

    /// The path of the cache row: `<cli>:<name>`, or the CLI alone. It is no file.
    fn row_path(&self) -> String {
        match &self.name {
            Some(name) => format!("{}:{name}", self.cli),
            None => self.cli.clone(),
        }
    }
}

/// The Docker and Podman CLIs, found on PATH or in the usual install folders.
#[derive(Debug, Clone, Default)]
pub struct EngineClis {
    pub docker: Option<PathBuf>,
    pub podman: Option<PathBuf>,
}

impl EngineClis {
    pub fn find() -> Self {
        let path = crate::shell::executable_path();
        let home = expand_home("~");
        Self {
            docker: find_cli("docker", path.as_deref(), &home),
            podman: find_cli("podman", path.as_deref(), &home),
        }
    }
}

/// The install folders of the CLIs: the desktop app on macOS gets the PATH of launchd, without
/// the folders of Homebrew, Docker Desktop, OrbStack, Rancher Desktop, or Podman.
fn install_dirs(home: &Path) -> [PathBuf; 7] {
    [
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/opt/podman/bin"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin"),
        home.join(".docker/bin"),
        home.join(".orbstack/bin"),
        home.join(".rd/bin"),
    ]
}

/// The first file `name` in a folder of `path`, else in [`install_dirs`].
pub(crate) fn find_cli(name: &str, path: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    path.into_iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .chain(install_dirs(home))
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}

/// An engine to read: a context or connection name, its endpoint, and whether it is local.
struct Target {
    name: Option<String>,
    endpoint: Option<String>,
    local: bool,
}

fn run(cli: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, RunError> {
    let mut cmd = Command::new(cli);
    crate::shell::apply_desktop_path(&mut cmd);
    cmd.args(args);
    run_until(cmd, TIMEOUT, cancel)
}

/// The contexts of `docker context ls`; `None` when the list fails or holds no context.
fn docker_targets(cli: &Path, cancel: &AtomicBool) -> Option<Vec<Target>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Context {
        name: String,
        docker_endpoint: String,
    }
    let out = run(cli, &["context", "ls", "--format", "{{json .}}"], cancel).ok()?;
    let mut contexts: Vec<Context> = out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| match serde_json::from_str(line) {
            Ok(context) => Some(context),
            Err(e) => {
                eprintln!("docker context ls: skip a line that is not a context ({e}): {line}");
                None
            }
        })
        .collect();
    if contexts.is_empty() {
        return None;
    }
    // The default context often reaches the socket of a named one through a symlink: keep the
    // named one.
    contexts.sort_by_key(|c| c.name == "default");
    let mut sockets = HashSet::new();
    Some(
        contexts
            .into_iter()
            .filter(|c| {
                let socket = c.docker_endpoint.strip_prefix("unix://").map(Path::new);
                let real = socket.and_then(|s| dunce::canonicalize(s).ok());
                sockets.insert(real.unwrap_or_else(|| PathBuf::from(&c.docker_endpoint)))
            })
            .map(|c| Target {
                local: c.docker_endpoint.starts_with("unix://"),
                name: Some(c.name),
                endpoint: Some(c.docker_endpoint),
            })
            .collect(),
    )
}

/// The connections of `podman system connection list`: a machine or a unix socket is local. The
/// native engine when the list is empty; `None` when the list fails.
fn podman_targets(cli: &Path, cancel: &AtomicBool) -> Option<Vec<Target>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Connection {
        name: String,
        #[serde(rename = "URI")]
        uri: String,
        #[serde(default)]
        is_machine: bool,
    }
    let out = run(
        cli,
        &["system", "connection", "list", "--format", "json"],
        cancel,
    )
    .ok()?;
    let connections: Vec<Connection> = serde_json::from_str(&out)
        .map_err(|e| eprintln!("podman system connection list: output that is not the JSON ({e})"))
        .ok()?;
    if connections.is_empty() {
        return Some(vec![Target {
            name: None,
            endpoint: None,
            local: true,
        }]);
    }
    Some(
        connections
            .into_iter()
            .map(|c| Target {
                local: c.is_machine || c.uri.starts_with("unix://"),
                name: Some(c.name),
                endpoint: Some(c.uri),
            })
            .collect(),
    )
}

/// Docker prints the counts as text, Podman as numbers.
#[derive(Deserialize)]
#[serde(untagged)]
enum Count {
    Number(u64),
    Text(String),
}

impl Count {
    fn value(&self) -> Option<u64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Text(t) => t.trim().parse().ok(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DfRow {
    #[serde(rename = "Type")]
    kind: String,
    total_count: Count,
    active: Count,
    size: String,
    reclaimable: String,
}

/// The categories of `docker system df --format '{{json .}}'` (JSON lines) or of
/// `podman system df --format json` (a JSON array); `None` when the output is neither.
fn parse_df(out: &str) -> Option<Vec<StorageCategory>> {
    let rows: Vec<DfRow> = if out.trim_start().starts_with('[') {
        serde_json::from_str(out).ok()?
    } else {
        out.lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()
            .ok()?
    };
    let mut categories = vec![];
    for row in rows {
        let kind = match row.kind.as_str() {
            "Images" => StorageKind::Images,
            "Containers" => StorageKind::Containers,
            "Local Volumes" => StorageKind::Volumes,
            "Build Cache" => StorageKind::BuildCache,
            _ => continue,
        };
        // "1.214GB (36%)": the percentage is of the size.
        let reclaimable = row.reclaimable.split(" (").next()?;
        categories.push(StorageCategory {
            kind,
            count: row.total_count.value()?,
            active: row.active.value()?,
            size_bytes: parse_size(&row.size)?,
            reclaimable_bytes: parse_size(reclaimable)?,
        });
    }
    (!categories.is_empty()).then_some(categories)
}

/// A decimal size of the Docker and Podman CLIs, such as "3.341GB", "12.29kB", or "0B".
fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = text.split_at(split);
    let power = ["B", "kB", "MB", "GB", "TB", "PB"]
        .iter()
        .position(|u| u.eq_ignore_ascii_case(unit))?;
    let number: f64 = number.trim().parse().ok()?;
    Some((number * 1000f64.powi(power as i32)).round() as u64)
}

/// `text` as one word of `sh`.
fn sh_word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._+-:@=".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// A CLI and the rule that its engines attach to.
struct Source<'a> {
    rule: &'a Rule,
    cli: &'a Path,
    /// `docker` or `podman`.
    name: &'static str,
    df_format: &'static str,
    targets: fn(&Path, &AtomicBool) -> Option<Vec<Target>>,
    cancel: &'a AtomicBool,
}

impl Source<'_> {
    /// The global arguments that pick the engine of `target`: the endpoint of a Docker context,
    /// so a context that changes later cannot redirect a prune, or the name of a Podman connection.
    fn pick<'t>(&self, target: &'t Target) -> Vec<&'t str> {
        match (self.name, &target.endpoint, &target.name) {
            ("docker", Some(endpoint), _) => vec!["-H", endpoint],
            ("podman", _, Some(name)) => vec!["--connection", name],
            _ => vec![],
        }
    }

    /// Reads `system df` of a local target; a remote one is never read.
    fn read(&self, target: &Target) -> (EngineState, Vec<StorageCategory>) {
        if !target.local {
            return (EngineState::Remote, vec![]);
        }
        let mut args = self.pick(target);
        args.extend(["system", "df", "--format", self.df_format]);
        match run(self.cli, &args, self.cancel) {
            Ok(out) => match parse_df(&out) {
                Some(categories) => (EngineState::Ok, categories),
                None => (EngineState::Unsupported, vec![]),
            },
            Err(RunError::Timeout | RunError::Cancelled) => (EngineState::Timeout, vec![]),
            Err(RunError::Failed) => (EngineState::Unavailable, vec![]),
        }
    }

    /// The engine of `target`. The rule decides only whether it is cleaned: the prune is built
    /// here, never from the text of the rule.
    fn engine(&self, target: Target) -> ContainerEngine {
        let (state, categories) = self.read(&target);
        let clean_args = (state == EngineState::Ok && self.rule.clean_cmd.is_some()).then(|| {
            let mut args = vec![self.cli.to_string_lossy().into_owned()];
            args.extend(self.pick(&target).into_iter().map(str::to_owned));
            args.extend(PRUNE_WORDS.map(str::to_owned));
            args
        });
        ContainerEngine {
            cli: self.name.to_owned(),
            name: target.name,
            endpoint: target.endpoint,
            state,
            categories,
            clean_args,
        }
    }

    /// The row of a CLI whose list of engines failed: no engine is read or cleaned.
    fn unlisted(&self) -> ContainerEngine {
        ContainerEngine {
            cli: self.name.to_owned(),
            name: None,
            endpoint: None,
            state: EngineState::Unavailable,
            categories: vec![],
            clean_args: None,
        }
    }
}

/// Each local engine of the enabled rules `docker-system-prune` and `podman` as a cache row,
/// without excluded rows: the size and reclaimable bytes are what the engine reports, never the
/// size of a VM disk. Each CLI call has a time limit, and the engines are read in parallel.
/// `cancel` kills the running CLI calls.
pub fn engine_candidates(
    rules: &[Rule],
    config: &Config,
    clis: &EngineClis,
    cancel: &AtomicBool,
) -> Vec<Candidate> {
    let rule = |id: &str| rules.iter().find(|r| r.id == id);
    let mut sources = vec![];
    if let (Some(rule), Some(cli)) = (rule("docker-system-prune"), &clis.docker) {
        sources.push(Source {
            rule,
            cli,
            name: "docker",
            df_format: "{{json .}}",
            targets: docker_targets,
            cancel,
        });
    }
    if let (Some(rule), Some(cli)) = (rule("podman"), &clis.podman) {
        sources.push(Source {
            rule,
            cli,
            name: "podman",
            df_format: "json",
            targets: podman_targets,
            cancel,
        });
    }
    std::thread::scope(|s| {
        let listed: Vec<_> = sources
            .iter()
            .map(|source| s.spawn(move || (source, (source.targets)(source.cli, cancel))))
            .collect();
        let reads: Vec<_> = listed
            .into_iter()
            .flat_map(|listing| {
                let (source, targets) = listing.join().unwrap();
                let targets = targets
                    .map(|t| t.into_iter().map(Some).collect())
                    .unwrap_or(vec![None]);
                targets.into_iter().map(move |target| (source, target))
            })
            .map(|(source, target)| {
                s.spawn(move || {
                    let engine = match target {
                        Some(target) => source.engine(target),
                        None => source.unlisted(),
                    };
                    candidate(engine, source.rule)
                })
            })
            .collect();
        reads
            .into_iter()
            .map(|read| read.join().unwrap())
            .filter(|c| !config.is_excluded(&c.path))
            .collect()
    })
}

/// The cache row of `engine`.
fn candidate(engine: ContainerEngine, rule: &Rule) -> Candidate {
    let path = engine.row_path();
    let size = engine.categories.iter().map(|c| c.size_bytes).sum();
    let reclaimable_bytes = engine
        .categories
        .iter()
        .filter(|c| c.kind != StorageKind::Volumes)
        .map(|c| c.reclaimable_bytes)
        .sum();
    Candidate {
        path: PathBuf::from(path),
        size,
        logical_bytes: size,
        reclaimable_bytes,
        size_notes: vec![],
        rule_id: rule.id.clone(),
        safety: rule.safety,
        dev: 0,
        ino: 0,
        marker: None,
        node: None,
        command_only: true,
        report_only: false,
        group: None,
        guard: Some(Guard::ContainerEngine(Box::new(engine))),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use super::*;

    const DF: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/docker/df.jsonl");
    const PODMAN_DF: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/docker/podman-df.json"
    );

    fn temp(name: &str) -> PathBuf {
        let dir = dunce::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("dclean-engine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An executable `dir/name` that appends its arguments to `dir/calls` and runs `body`.
    fn fake_cli(dir: &Path, name: &str, body: &str) -> PathBuf {
        let file = dir.join(name);
        let calls = dir.join("calls");
        crate::write_script(
            &file,
            &format!("#!/bin/sh\necho \"$*\" >> '{}'\n{body}\n", calls.display()),
        );
        file
    }

    fn rows(clis: &EngineClis) -> Vec<(String, ContainerEngine)> {
        let mut rows: Vec<_> = engine_candidates(
            &crate::rules::builtin_rules(),
            &Config::default(),
            clis,
            &NEVER,
        )
        .into_iter()
        .map(|c| match c.guard {
            Some(Guard::ContainerEngine(e)) => (c.path.display().to_string(), *e),
            other => panic!("{other:?}"),
        })
        .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    fn context(name: &str, endpoint: &str) -> String {
        format!(
            r#"{{"Current":false,"Description":"","DockerEndpoint":"{endpoint}","Error":"","Name":"{name}"}}"#
        )
    }

    fn rule(id: &str) -> Rule {
        crate::rules::builtin_rules()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
    }

    fn args(words: &[&str]) -> Option<Vec<String>> {
        Some(words.iter().map(|w| (*w).to_owned()).collect())
    }

    /// A fake `docker` whose `context ls` prints the file `dir/contexts`, and that prints `df` for
    /// anything else.
    fn docker_reading_contexts(dir: &Path, contexts: &[String]) -> PathBuf {
        fs::write(dir.join("contexts"), contexts.join("\n")).unwrap();
        fake_cli(
            dir,
            "docker",
            &format!(
                "if [ \"$1\" = context ]; then cat '{}'; exit 0; fi\ncat '{DF}'",
                dir.join("contexts").display()
            ),
        )
    }

    #[cfg(unix)]
    #[test]
    fn container_engine_reads_every_local_docker_context_and_never_a_remote_one() {
        let dir = temp("contexts");
        for socket in ["desktop.sock", "orbstack.sock", "colima.sock", "rd.sock"] {
            fs::write(dir.join(socket), "").unwrap();
        }
        std::os::unix::fs::symlink(dir.join("desktop.sock"), dir.join("link.sock")).unwrap();
        let unix = |s: &str| format!("unix://{}", dir.join(s).display());
        let docker = docker_reading_contexts(
            &dir,
            &[
                context("default", &unix("link.sock")),
                context("desktop-linux", &unix("desktop.sock")),
                context("orbstack", &unix("orbstack.sock")),
                context("colima", &unix("colima.sock")),
                context("rancher-desktop", &unix("rd.sock")),
                context("build-host", "ssh://me@build-host"),
                "a line that is not JSON".into(),
            ],
        );
        let rows = rows(&EngineClis {
            docker: Some(docker.clone()),
            podman: None,
        });
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<_> = rows.iter().map(|r| r.0.as_str()).collect();
        // The default context reaches the socket of desktop-linux: one row for that engine.
        assert_eq!(
            paths,
            [
                "docker:build-host",
                "docker:colima",
                "docker:desktop-linux",
                "docker:orbstack",
                "docker:rancher-desktop"
            ]
        );
        let states: Vec<_> = rows.iter().map(|r| r.1.state).collect();
        assert_eq!(states[0], EngineState::Remote);
        assert!(
            states[1..].iter().all(|s| *s == EngineState::Ok),
            "{states:?}"
        );
        assert!(rows[0].1.categories.is_empty());
        assert!(!calls.contains("build-host"), "{calls}");
        let orbstack = format!(
            "-H {} system df --format {{{{json .}}}}",
            unix("orbstack.sock")
        );
        assert!(calls.contains(&orbstack), "{calls}");
    }

    #[test]
    fn container_engine_reads_podman_machines_through_podman_and_the_native_engine_without_one() {
        let dir = temp("podman");
        let connections = r#"[
            {"Name":"podman-machine-default","URI":"ssh://core@127.0.0.1:60566/run/user/501/podman/podman.sock","Identity":"","IsMachine":true,"Default":true,"ReadWrite":true},
            {"Name":"lab","URI":"ssh://me@lab/run/podman/podman.sock","Identity":"","IsMachine":false,"Default":false,"ReadWrite":true}
        ]"#;
        let machine = fake_cli(
            &dir,
            "podman",
            &format!(
                "if [ \"$2\" = connection ]; then echo '{connections}'; exit 0; fi\ncat '{PODMAN_DF}'"
            ),
        );
        let native = fake_cli(
            &dir,
            "podman-native",
            &format!("if [ \"$2\" = connection ]; then echo '[]'; exit 0; fi\ncat '{PODMAN_DF}'"),
        );
        let with_machine = rows(&EngineClis {
            docker: None,
            podman: Some(machine.clone()),
        });
        let without = rows(&EngineClis {
            docker: None,
            podman: Some(native.clone()),
        });
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<_> = with_machine.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(paths, ["podman:lab", "podman:podman-machine-default"]);
        assert_eq!(with_machine[0].1.state, EngineState::Remote);
        let engine = &with_machine[1].1;
        assert_eq!(engine.state, EngineState::Ok);
        assert_eq!(engine.categories.len(), 3);
        assert!(!calls.contains("--connection lab"), "{calls}");
        assert_eq!(without.len(), 1);
        assert_eq!(without[0].0, "podman");
        assert_eq!(without[0].1.state, EngineState::Ok);
        let native = native.to_string_lossy().into_owned();
        assert_eq!(
            without[0].1.clean_args,
            args(&[&native, "system", "prune", "--force"])
        );
        assert!(calls.contains("\nsystem df --format json\n"), "{calls}");
    }

    #[test]
    fn container_engine_list_failure_gives_one_unavailable_row_without_a_command() {
        let dir = temp("list-failure");
        let docker = fake_cli(&dir, "docker", "exit 1");
        let podman = fake_cli(&dir, "podman", "echo 'not JSON'");
        let rows = rows(&EngineClis {
            docker: Some(docker),
            podman: Some(podman),
        });
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let paths: Vec<_> = rows.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(paths, ["docker", "podman"]);
        for (_, engine) in &rows {
            assert_eq!(engine.state, EngineState::Unavailable);
            assert_eq!(engine.clean_args, None);
        }
        assert!(!calls.contains("system df"), "{calls}");
    }

    #[test]
    fn container_engine_finds_the_cli_on_path_or_in_an_install_folder() {
        let dir = temp("find");
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("home/.orbstack/bin")).unwrap();
        fs::write(dir.join("bin/docker"), "").unwrap();
        fs::write(dir.join("home/.orbstack/bin/docker"), "").unwrap();
        let home = dir.join("home");
        let path = std::env::join_paths([dir.join("empty"), dir.join("bin")]).unwrap();
        // A relative PATH entry that reaches `bin` from the current folder: never a CLI to run.
        let up = std::env::current_dir().unwrap().components().count() - 1;
        let relative =
            PathBuf::from("../".repeat(up)).join(dir.join("bin").strip_prefix("/").unwrap());
        assert!(relative.join("docker").is_file());
        let on_path = find_cli("docker", Some(&path), &home);
        let without_path = find_cli("docker", None, &home);
        let from_relative = find_cli("docker", Some(relative.as_os_str()), &home);
        let system = install_dirs(&home)
            .into_iter()
            .map(|d| d.join("docker"))
            .filter(|f| !f.starts_with(&home))
            .find(|f| f.is_file());
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(on_path, Some(dir.join("bin/docker")));
        // An install in a system folder comes before the one in the home folder.
        let fallback = system.or(Some(home.join(".orbstack/bin/docker")));
        assert_eq!(without_path, fallback);
        assert_eq!(from_relative, fallback);
    }

    #[test]
    fn container_engine_state_reads_each_category_and_leaves_volumes_out_of_the_reclaimable_bytes()
    {
        let categories = parse_df(&fs::read_to_string(DF).unwrap()).unwrap();
        let kinds: Vec<_> = categories.iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            [
                StorageKind::Images,
                StorageKind::Containers,
                StorageKind::Volumes,
                StorageKind::BuildCache
            ]
        );
        assert_eq!(
            categories[2],
            StorageCategory {
                kind: StorageKind::Volumes,
                count: 4,
                active: 1,
                size_bytes: 503_300_000,
                reclaimable_bytes: 402_600_000,
            }
        );
        let engine = ContainerEngine {
            cli: "docker".into(),
            name: Some("colima".into()),
            endpoint: None,
            state: EngineState::Ok,
            categories,
            clean_args: None,
        };
        let row = candidate(engine, &rule("docker-system-prune"));
        assert_eq!(
            row.size,
            3_341_000_000 + 24_580 + 503_300_000 + 1_070_000_000
        );
        assert_eq!(
            row.reclaimable_bytes,
            1_214_000_000 + 12_290 + 1_070_000_000
        );

        let podman = parse_df(&fs::read_to_string(PODMAN_DF).unwrap()).unwrap();
        assert_eq!((podman[0].count, podman[0].active), (5, 1));
        assert_eq!(podman[0].reclaimable_bytes, 900_000_000);
    }

    #[test]
    fn container_engine_state_parses_zero_unknown_types_and_sizes() {
        let empty = include_str!("../fixtures/docker/df-empty.jsonl");
        assert!(parse_df(empty).unwrap().iter().all(|c| c.size_bytes == 0));
        let df = fs::read_to_string(DF).unwrap();
        let extra = format!(
            "{df}{}\n",
            r#"{"Active":"1","Reclaimable":"1GB","Size":"2GB","TotalCount":"3","Type":"Snapshots"}"#
        );
        assert_eq!(parse_df(&extra).unwrap().len(), 4);
        assert_eq!(
            parse_df(include_str!("../fixtures/docker/df-table.txt")),
            None
        );
        assert_eq!(parse_df(""), None);
        assert_eq!(parse_size("16.43 MB"), Some(16_430_000));
        assert_eq!(parse_size("212B"), Some(212));
        assert_eq!(parse_size("1.5 KiB"), None);
    }

    #[test]
    fn container_engine_state_of_a_stopped_slow_or_unreadable_engine_and_reads_in_parallel() {
        let dir = temp("states");
        for socket in ["stopped", "slow", "table", "ok"] {
            fs::write(dir.join(socket), "").unwrap();
        }
        let contexts = ["stopped", "slow", "table", "ok"]
            .map(|n| context(n, &format!("unix://{}", dir.join(n).display())))
            .join("\n");
        let table = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/docker/df-table.txt");
        let stopped = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/docker/df-stopped.stderr"
        );
        // `$2` is the endpoint of `-H`.
        let docker = fake_cli(
            &dir,
            "docker",
            &format!(
                "if [ \"$1\" = context ]; then echo '{contexts}'; exit 0; fi\ncase \"$2\" in\n\
                 *stopped) cat '{stopped}' >&2; exit 1;;\n*slow) exec sleep 30;;\n\
                 *table) cat '{table}';;\n*ok) sleep 3; cat '{DF}';;\nesac"
            ),
        );
        let started = Instant::now();
        let rows = rows(&EngineClis {
            docker: Some(docker),
            podman: None,
        });
        let elapsed = started.elapsed();
        fs::remove_dir_all(&dir).unwrap();

        let states: Vec<_> = rows.iter().map(|r| (r.0.as_str(), r.1.state)).collect();
        assert_eq!(
            states,
            [
                ("docker:ok", EngineState::Ok),
                ("docker:slow", EngineState::Timeout),
                ("docker:stopped", EngineState::Unavailable),
                ("docker:table", EngineState::Unsupported),
            ]
        );
        // One after the other, the slow and the ok engine take 5 s + 3 s.
        assert!(elapsed < TIMEOUT + Duration::from_secs(2), "{elapsed:?}");
    }

    #[test]
    fn container_engine_refuse_rows_that_are_not_ok_have_no_command_and_no_clean() {
        let dir = temp("refuse");
        fs::write(dir.join("ok.sock"), "").unwrap();
        fs::write(dir.join("stopped.sock"), "").unwrap();
        let docker = fake_cli(
            &dir,
            "docker",
            &format!(
                "if [ \"$1\" = context ]; then echo '{}'; exit 0; fi\ncase \"$2\" in\n\
                 *ok.sock) cat '{DF}';;\n*) exit 1;;\nesac",
                [
                    context("ok", &format!("unix://{}", dir.join("ok.sock").display())),
                    context(
                        "stopped",
                        &format!("unix://{}", dir.join("stopped.sock").display())
                    ),
                    context("build-host", "ssh://me@build-host"),
                ]
                .join("\n")
            ),
        );
        let rule = rule("docker-system-prune");
        let found = engine_candidates(
            std::slice::from_ref(&rule),
            &Config::default(),
            &EngineClis {
                docker: Some(docker),
                podman: None,
            },
            &NEVER,
        );
        let refused: Vec<_> = found
            .iter()
            .map(|c| {
                let guard = c.guard.as_ref().unwrap();
                let command = clean_cmd_command_of(c, &rule);
                (
                    c.path.display().to_string(),
                    c.clean_cmd(Some(&rule)).is_none(),
                    guard.refusal().is_some(),
                    command,
                )
            })
            .collect();
        fs::remove_dir_all(&dir).unwrap();

        for (path, no_command, refusal, command) in refused {
            let ok = path == "docker:ok";
            assert_eq!(no_command, !ok, "{path}");
            assert_eq!(refusal, !ok, "{path}");
            assert_eq!(command, ok, "{path}");
        }
    }

    /// True when `clean_cmd_command` gives a command for `c`.
    fn clean_cmd_command_of(c: &Candidate, rule: &Rule) -> bool {
        crate::clean_cmd_command(c, rule, &crate::Mounts::none()).is_ok()
    }

    #[test]
    fn container_engine_pin_prune_is_a_fixed_argv_whatever_the_rule_text() {
        let dir = temp("pin-argv");
        fs::write(dir.join("colima.sock"), "").unwrap();
        let endpoint = format!("unix://{}", dir.join("colima.sock").display());
        let docker = docker_reading_contexts(&dir, &[context("colima", &endpoint)]);
        let odd = "it's a lab";
        let connections = format!(
            r#"[{{"Name":"{odd}","URI":"ssh://core@127.0.0.1:1/run/podman.sock","IsMachine":true}}]"#
        );
        let podman = fake_cli(
            &dir,
            "podman",
            &format!(
                "if [ \"$2\" = connection ]; then cat <<'EOF'\n{connections}\nEOF\nexit 0; fi\n\
                 cat '{PODMAN_DF}'"
            ),
        );
        let clis = EngineClis {
            docker: Some(docker.clone()),
            podman: Some(podman.clone()),
        };
        let texts = [
            "docker system prune --force && docker volume prune -f",
            "docker system prune --force --context other",
            "podman system prune --force --connection lab",
            "echo hi",
        ];
        let mut found = vec![];
        for text in texts {
            let rules: Vec<Rule> = ["docker-system-prune", "podman"]
                .map(|id| Rule {
                    clean_cmd: Some(text.into()),
                    ..rule(id)
                })
                .into();
            let mut rows = engine_candidates(&rules, &Config::default(), &clis, &NEVER);
            rows.sort_by(|a, b| a.path.cmp(&b.path));
            found.push(rows);
        }
        let docker_row = found[0][0].clone();
        let ran = crate::clean_cmd_command(
            &docker_row,
            &rule("docker-system-prune"),
            &crate::Mounts::none(),
        )
        .unwrap()
        .0
        .output()
        .unwrap();
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let (docker, podman) = (docker.to_string_lossy(), podman.to_string_lossy());
        for rows in &found {
            let argv: Vec<_> = rows
                .iter()
                .map(|c| match &c.guard {
                    Some(Guard::ContainerEngine(e)) => e.clean_args.clone(),
                    _ => None,
                })
                .collect();
            assert_eq!(
                argv,
                [
                    args(&[&docker, "-H", &endpoint, "system", "prune", "--force"]),
                    args(&[&podman, "--connection", odd, "system", "prune", "--force"]),
                ]
            );
        }
        assert_eq!(
            found[0][1].clean_cmd(None).unwrap(),
            format!(r"{podman} --connection 'it'\''s a lab' system prune --force")
        );
        assert!(ran.status.success());
        assert!(
            calls.contains(&format!("-H {endpoint} system prune --force\n")),
            "{calls}"
        );
        assert!(
            !calls.contains("volume prune") && !calls.contains("other"),
            "{calls}"
        );
    }

    /// Runs `check` on a Docker and a Podman engine before and after their endpoint moves, and
    /// on the Podman engine after its connection is no longer a machine.
    fn check_engines_that_change(name: &str, check: fn(&ContainerEngine) -> Result<(), Error>) {
        let dir = temp(name);
        fs::write(dir.join("a.sock"), "").unwrap();
        fs::write(dir.join("b.sock"), "").unwrap();
        let unix = |s: &str| format!("unix://{}", dir.join(s).display());
        let docker = docker_reading_contexts(&dir, &[context("colima", &unix("a.sock"))]);
        let connection = |uri: &str, machine: bool| {
            format!(r#"[{{"Name":"pm","URI":"{uri}","IsMachine":{machine}}}]"#)
        };
        fs::write(
            dir.join("connections"),
            connection("ssh://core@127.0.0.1:1/x.sock", true),
        )
        .unwrap();
        let podman = fake_cli(
            &dir,
            "podman",
            &format!(
                "if [ \"$2\" = connection ]; then cat '{}'; exit 0; fi\ncat '{PODMAN_DF}'",
                dir.join("connections").display()
            ),
        );
        let engines: Vec<ContainerEngine> = engine_candidates(
            &[rule("docker-system-prune"), rule("podman")],
            &Config::default(),
            &EngineClis {
                docker: Some(docker),
                podman: Some(podman),
            },
            &NEVER,
        )
        .into_iter()
        .map(|c| match c.guard {
            Some(Guard::ContainerEngine(e)) => *e,
            other => panic!("{other:?}"),
        })
        .collect();
        let unchanged: Vec<_> = engines.iter().map(|e| check(e).is_ok()).collect();
        fs::write(dir.join("contexts"), context("colima", &unix("b.sock"))).unwrap();
        fs::write(
            dir.join("connections"),
            connection("ssh://core@127.0.0.1:2/x.sock", true),
        )
        .unwrap();
        let moved: Vec<_> = engines.iter().map(check).collect();
        fs::write(
            dir.join("connections"),
            connection("ssh://core@127.0.0.1:1/x.sock", false),
        )
        .unwrap();
        let not_machine = check(&engines[1]);
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(unchanged, [true, true]);
        for refused in moved.into_iter().chain([not_machine]) {
            assert!(refused.unwrap_err().to_string().contains("changed"));
        }
    }

    #[test]
    fn container_engine_pin_refuses_a_prune_when_the_endpoint_changed() {
        check_engines_that_change("pin-changed", |e| e.prune_command().map(|_| ()));
    }

    #[test]
    fn engine_items_refuse_a_changed_engine() {
        check_engines_that_change("items-changed", |e| e.cli_args().map(|_| ()));
    }
}
