//! `docker_storage`: the storage that the local Docker engine reports, read-only.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use dclean_core::{RunError, expand_home, run_with_timeout};
use serde::{Deserialize, Serialize};
use specta::Type;

const TIMEOUT: Duration = Duration::from_secs(5);

/// What dclean could read from Docker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DockerState {
    Ok,
    /// No `docker` on PATH or in the usual install folders.
    MissingCli,
    /// `docker system df` failed: the engine is stopped or refuses access.
    EngineUnavailable,
    /// `docker system df` ran past the time limit.
    Timeout,
    /// `docker system df` printed something that is not its JSON lines.
    Unsupported,
    /// The current context is not a local unix socket: dclean does not query it.
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DockerKind {
    Images,
    Containers,
    /// Possible user data: never in `DockerStorage::reclaimable_bytes`.
    Volumes,
    BuildCache,
}

/// One row of `docker system df`, as the engine reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DockerCategory {
    pub kind: DockerKind,
    pub count: u64,
    pub active: u64,
    pub size_bytes: u64,
    /// The engine estimate. For images it leaves out layers shared with images in use.
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DockerStorage {
    pub state: DockerState,
    /// The endpoint of the current context, for example `unix:///var/run/docker.sock`.
    pub endpoint: Option<String>,
    /// Empty unless `state` is `ok`.
    pub categories: Vec<DockerCategory>,
    /// The engine estimate without volumes; 0 unless `state` is `ok`.
    pub reclaimable_bytes: u64,
}

/// Reads `docker context inspect` and `docker system df`, each bounded by [`TIMEOUT`].
pub fn docker_storage() -> DockerStorage {
    let cli = find_cli(std::env::var_os("PATH").as_deref(), &expand_home("~"));
    let docker_host = std::env::var("DOCKER_HOST").ok();
    read(cli.is_some(), docker_host.as_deref(), &|args| {
        let mut cmd = Command::new(cli.as_deref().unwrap_or(Path::new("docker")));
        cmd.args(args);
        run_with_timeout(cmd, TIMEOUT)
    })
}

/// Where the Docker CLI is when it is not on PATH: the desktop app on macOS gets the PATH of
/// launchd, without the folders of Docker Desktop or Homebrew.
fn fallback_paths(home: &Path) -> [PathBuf; 4] {
    [
        PathBuf::from("/usr/local/bin/docker"),
        PathBuf::from("/opt/homebrew/bin/docker"),
        home.join(".docker/bin/docker"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin/docker"),
    ]
}

/// The first `docker` file on `path`, else in [`fallback_paths`].
fn find_cli(path: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    let on_path = path.into_iter().flat_map(std::env::split_paths);
    on_path
        .map(|dir| dir.join("docker"))
        .chain(fallback_paths(home))
        .find(|file| file.is_file())
}

/// `docker` runs the CLI with the arguments. `docker_host` is the value of `DOCKER_HOST`.
fn read(
    found: bool,
    docker_host: Option<&str>,
    docker: &dyn Fn(&[&str]) -> Result<String, RunError>,
) -> DockerStorage {
    let report = |state, endpoint| DockerStorage {
        state,
        endpoint,
        categories: vec![],
        reclaimable_bytes: 0,
    };
    if !found {
        return report(DockerState::MissingCli, None);
    }
    // A CLI without contexts fails the inspect; DOCKER_HOST then names the engine, if it is set.
    let endpoint = docker(&[
        "context",
        "inspect",
        "--format",
        "{{.Endpoints.docker.Host}}",
    ])
    .ok()
    .map(|out| out.trim().to_owned())
    .filter(|host| !host.is_empty())
    .or_else(|| docker_host.map(str::to_owned));
    if endpoint
        .as_deref()
        .is_some_and(|h| !h.starts_with("unix://"))
    {
        return report(DockerState::Remote, endpoint);
    }
    let out = match docker(&["system", "df", "--format", "{{json .}}"]) {
        Ok(out) => out,
        Err(RunError::Timeout) => return report(DockerState::Timeout, endpoint),
        Err(RunError::Failed) => return report(DockerState::EngineUnavailable, endpoint),
    };
    let Some(categories) = parse_df(&out) else {
        return report(DockerState::Unsupported, endpoint);
    };
    let reclaimable_bytes = categories
        .iter()
        .filter(|c| c.kind != DockerKind::Volumes)
        .map(|c| c.reclaimable_bytes)
        .sum();
    DockerStorage {
        state: DockerState::Ok,
        endpoint,
        categories,
        reclaimable_bytes,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DfLine {
    #[serde(rename = "Type")]
    kind: String,
    total_count: String,
    active: String,
    size: String,
    reclaimable: String,
}

/// The categories of the JSON lines of `docker system df`; `None` when a line is not one.
fn parse_df(out: &str) -> Option<Vec<DockerCategory>> {
    let mut categories = vec![];
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let line: DfLine = serde_json::from_str(line).ok()?;
        let kind = match line.kind.as_str() {
            "Images" => DockerKind::Images,
            "Containers" => DockerKind::Containers,
            "Local Volumes" => DockerKind::Volumes,
            "Build Cache" => DockerKind::BuildCache,
            _ => continue,
        };
        // "1.214GB (36%)": the percentage is of the size.
        let reclaimable = line.reclaimable.split(" (").next()?;
        categories.push(DockerCategory {
            kind,
            count: line.total_count.trim().parse().ok()?,
            active: line.active.trim().parse().ok()?,
            size_bytes: parse_size(&line.size)?,
            reclaimable_bytes: parse_size(reclaimable)?,
        });
    }
    (!categories.is_empty()).then_some(categories)
}

/// A decimal size of the Docker CLI, such as "3.341GB", "12.29kB", or "0B".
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

#[cfg(test)]
mod tests {
    use super::*;

    const DF: &str = include_str!("../fixtures/docker/df.jsonl");
    const LOCAL: &str = "unix:///var/run/docker.sock\n";
    const FAILED: Result<&str, RunError> = Err(RunError::Failed);

    /// A `docker` that answers `context inspect` with `context` and anything else with `df`.
    fn fake<'a>(
        context: Result<&'a str, RunError>,
        df: Result<&'a str, RunError>,
    ) -> impl Fn(&[&str]) -> Result<String, RunError> + 'a {
        move |args| match args[0] {
            "context" => context.map(str::to_owned),
            _ => df.map(str::to_owned),
        }
    }

    fn local(df: &str) -> DockerStorage {
        read(true, None, &fake(Ok(LOCAL), Ok(df)))
    }

    #[test]
    fn docker_storage_reads_each_category_and_leaves_volumes_out_of_the_total() {
        let storage = local(DF);
        assert_eq!(storage.state, DockerState::Ok);
        assert_eq!(storage.endpoint.as_deref(), Some(LOCAL.trim()));
        let kinds: Vec<_> = storage.categories.iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            [
                DockerKind::Images,
                DockerKind::Containers,
                DockerKind::Volumes,
                DockerKind::BuildCache
            ]
        );
        assert_eq!(
            storage.categories[2],
            DockerCategory {
                kind: DockerKind::Volumes,
                count: 4,
                active: 1,
                size_bytes: 503_300_000,
                reclaimable_bytes: 402_600_000,
            }
        );
        assert_eq!(
            storage.reclaimable_bytes,
            1_214_000_000 + 12_290 + 1_070_000_000
        );
    }

    #[test]
    fn docker_storage_keeps_the_engine_estimate_of_shared_image_data() {
        let images = &local(DF).categories[0];
        // 2 of 7 images are in use; the engine counts their shared layers once and keeps them.
        assert_eq!((images.count, images.active), (7, 2));
        assert_eq!(images.size_bytes, 3_341_000_000);
        assert_eq!(images.reclaimable_bytes, 1_214_000_000);
    }

    #[test]
    fn docker_storage_reports_a_valid_zero_as_ok() {
        let storage = local(include_str!("../fixtures/docker/df-empty.jsonl"));
        assert_eq!(storage.state, DockerState::Ok);
        assert_eq!(storage.categories.len(), 4);
        assert!(storage.categories.iter().all(|c| c.size_bytes == 0));
    }

    #[test]
    fn docker_storage_skips_a_line_of_an_unknown_type() {
        let df = format!(
            "{DF}{}\n",
            r#"{"Active":"1","Reclaimable":"1GB","Size":"2GB","TotalCount":"3","Type":"Snapshots"}"#
        );
        let storage = local(&df);
        assert_eq!(storage.state, DockerState::Ok);
        assert_eq!(storage.categories.len(), 4);
        assert_eq!(storage.reclaimable_bytes, local(DF).reclaimable_bytes);
    }

    #[test]
    fn docker_storage_tells_each_unavailable_state_apart() {
        let table = include_str!("../fixtures/docker/df-table.txt");
        let state = |found, host, context, df| read(found, host, &fake(context, df)).state;
        assert_eq!(state(false, None, FAILED, FAILED), DockerState::MissingCli);
        // A stopped engine: `docker system df` exits 1 (fixtures/docker/df-stopped.stderr).
        assert_eq!(
            state(true, None, Ok(LOCAL), FAILED),
            DockerState::EngineUnavailable
        );
        assert_eq!(
            state(true, None, Ok(LOCAL), Err(RunError::Timeout)),
            DockerState::Timeout
        );
        assert_eq!(
            state(true, None, Ok(LOCAL), Ok(table)),
            DockerState::Unsupported
        );
        assert_eq!(
            state(true, None, Ok(LOCAL), Ok("")),
            DockerState::Unsupported
        );
        // A failed inspect falls back to DOCKER_HOST, and to the local engine without it.
        let remote = read(true, Some("tcp://10.0.0.5:2375"), &fake(FAILED, Ok(DF)));
        assert_eq!(remote.state, DockerState::Remote);
        assert_eq!(remote.endpoint.as_deref(), Some("tcp://10.0.0.5:2375"));
        assert_eq!(
            state(true, Some("unix:///run/docker.sock"), FAILED, Ok(DF)),
            DockerState::Ok
        );
        assert_eq!(state(true, None, FAILED, Ok(DF)), DockerState::Ok);
    }

    #[test]
    fn docker_storage_reports_a_remote_context_without_counting_it() {
        let storage = read(true, None, &fake(Ok("ssh://me@build-host\n"), Ok(DF)));
        assert_eq!(storage.state, DockerState::Remote);
        assert_eq!(storage.endpoint.as_deref(), Some("ssh://me@build-host"));
        assert!(storage.categories.is_empty());
        assert_eq!(storage.reclaimable_bytes, 0);
    }

    #[test]
    fn docker_storage_finds_the_cli_on_path_or_in_an_install_folder() {
        let dir = std::env::temp_dir().join(format!("dclean-docker-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::create_dir_all(dir.join("home/.docker/bin")).unwrap();
        std::fs::write(dir.join("bin/docker"), "").unwrap();
        std::fs::write(dir.join("home/.docker/bin/docker"), "").unwrap();
        let home = dir.join("home");
        let path = std::env::join_paths([dir.join("empty"), dir.join("bin")]).unwrap();

        let on_path = find_cli(Some(&path), &home);
        let without_path = find_cli(None, &home);
        let system = fallback_paths(&home)
            .into_iter()
            .filter(|f| !f.starts_with(&home))
            .find(|f| f.is_file());
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(on_path, Some(dir.join("bin/docker")));
        // A Docker install in a system folder comes before the one in the home folder.
        let expected = system.or_else(|| Some(home.join(".docker/bin/docker")));
        assert_eq!(without_path, expected);
    }

    #[test]
    fn docker_storage_parses_sizes_with_and_without_a_space() {
        assert_eq!(parse_size("16.43 MB"), Some(16_430_000));
        assert_eq!(parse_size("212B"), Some(212));
        assert_eq!(parse_size("1.5 KiB"), None);
    }
}
