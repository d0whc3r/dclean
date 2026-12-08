//! `dclean docker`: what the local Docker engine reports, read-only.

use anyhow::Result;
use dclean_app::{DockerKind, DockerState, DockerStorage, docker_storage};
use dclean_core::format_size;

use crate::print_json;

pub fn run(json: bool) -> Result<()> {
    let storage = docker_storage();
    if json {
        return print_json(&storage);
    }
    print!("{}", format(&storage));
    Ok(())
}

fn format(storage: &DockerStorage) -> String {
    let endpoint = storage
        .endpoint
        .as_deref()
        .unwrap_or("the default endpoint");
    match storage.state {
        DockerState::MissingCli => {
            return "Docker: no `docker` command on PATH or in the usual install folders.\n".into();
        }
        DockerState::EngineUnavailable => {
            return format!(
                "Docker: the engine at {endpoint} is stopped, refuses access, or does not answer.\n"
            );
        }
        DockerState::Timeout => {
            return format!(
                "Docker: the engine at {endpoint} did not answer within the time limit. It may be busy; try again.\n"
            );
        }
        DockerState::Unsupported => {
            return "Docker: `docker system df` printed output that dclean cannot read.\n".into();
        }
        DockerState::Remote => {
            return format!(
                "Docker: the current context uses the remote engine {endpoint}. dclean reads only a local engine.\n"
            );
        }
        DockerState::Ok => {}
    }
    let mut out =
        format!("Docker engine at {endpoint} (engine estimates, apart from host disk usage):\n");
    for c in &storage.categories {
        let (name, note) = match c.kind {
            DockerKind::Images => ("Images", ""),
            DockerKind::Containers => ("Containers", ""),
            DockerKind::Volumes => ("Volumes", "  possible user data, not in the total"),
            DockerKind::BuildCache => ("Build cache", ""),
        };
        out += &format!(
            "  {name:<12} {:>5} ({} active)  {:>10}  reclaimable {:>10}{note}\n",
            c.count,
            c.active,
            format_size(c.size_bytes),
            format_size(c.reclaimable_bytes),
        );
    }
    out += &format!(
        "Reclaimable without volumes: {}\n",
        format_size(storage.reclaimable_bytes)
    );
    out
}
