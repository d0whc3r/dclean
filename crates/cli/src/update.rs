//! `dclean update`: replace this binary with the CLI of the latest GitHub release.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;
use std::process;

use anyhow::{Context, Result, anyhow, bail};
use clap::Args;
use semver::Version;
use sha2::{Digest, Sha256};

const REPO: &str = "d0whc3r/dclean";

/// The target triple of the release archive, the same names as `install.sh`.
const TARGET: &str = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "aarch64-apple-darwin"
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    "x86_64-apple-darwin"
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    "aarch64-unknown-linux-gnu"
} else {
    "x86_64-unknown-linux-gnu"
};

#[derive(Args)]
pub struct UpdateArgs {
    /// Only print the current and the latest version. Install nothing.
    #[arg(long)]
    check: bool,
}

pub fn run(args: UpdateArgs) -> Result<()> {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let tag = latest_tag()?;
    let latest = tag_version(&tag)?;
    if latest <= current {
        println_clean!("dclean {current} is the latest version.");
        return Ok(());
    }
    if args.check {
        println_clean!(
            "dclean {latest} is available. You have {current}. Run `dclean update` to install it."
        );
        return Ok(());
    }
    install(&ureq::Agent::new_with_defaults(), &tag)?;
    println_clean!("Updated dclean from {current} to {latest}.");
    Ok(())
}

fn latest_tag() -> Result<String> {
    // GitHub answers /releases/latest with a redirect to /releases/tag/<tag>; this agent stops
    // there. The downloads use an agent that follows redirects: GitHub serves the assets from a CDN.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .build()
        .into();
    let url = format!("https://github.com/{REPO}/releases/latest");
    let response = agent
        .get(&url)
        .call()
        .with_context(|| format!("cannot find the latest release of {REPO}"))?;
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| anyhow!("{REPO} has no release yet"))?;
    tag_from_location(location)
}

/// The tag at the end of `https://github.com/<repo>/releases/tag/<tag>`.
fn tag_from_location(location: &str) -> Result<String> {
    let (_, tag) = location
        .rsplit_once("/releases/tag/")
        .ok_or_else(|| anyhow!("{REPO} has no release yet"))?;
    tag_version(tag)?;
    Ok(tag.to_owned())
}

fn tag_version(tag: &str) -> Result<Version> {
    let version = tag
        .strip_prefix('v')
        .ok_or_else(|| anyhow!("the release tag {tag} does not start with v"))?;
    Version::parse(version).with_context(|| format!("the release tag {tag} is not a version"))
}

fn install(agent: &ureq::Agent, tag: &str) -> Result<()> {
    let work = std::env::temp_dir().join(format!("dclean-update-{}", process::id()));
    // Private and new: another user must not swap the archive between the check and the extraction.
    // `create` fails on an existing path, a planted symlink included.
    DirBuilder::new()
        .mode(0o700)
        .create(&work)
        .with_context(|| format!("cannot create {}", work.display()))?;
    let result = download_and_replace(agent, tag, &work);
    if let Err(e) = fs::remove_dir_all(&work) {
        eprintln_clean!("dclean: cannot remove {}: {e}", work.display());
    }
    result
}

fn download_and_replace(agent: &ureq::Agent, tag: &str, work: &Path) -> Result<()> {
    let name = format!("dclean-{tag}-{TARGET}");
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}.tar.gz");
    let archive = work.join(format!("{name}.tar.gz"));
    println_clean!("Downloading {url}");
    let mut body = agent
        .get(&url)
        .call()
        .with_context(|| format!("cannot download {url}"))?
        .into_body()
        .into_reader();
    io::copy(&mut body, &mut fs::File::create(&archive)?)?;
    let sums = agent
        .get(format!("{url}.sha256"))
        .call()
        .with_context(|| format!("cannot download {url}.sha256"))?
        .body_mut()
        .read_to_string()?;
    verify_sha256(&archive, &sums)?;

    let status = process::Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(work)
        .status()
        .context("cannot run tar")?;
    if !status.success() {
        bail!("tar cannot extract {}", archive.display());
    }
    let exe = std::env::current_exe()?.canonicalize()?;
    replace_file(&work.join(&name).join("dclean"), &exe)
}

/// Checks the file against the first word of a `sha256sum` line.
fn verify_sha256(file: &Path, sums: &str) -> Result<()> {
    let expected = sums
        .split_whitespace()
        .next()
        .ok_or_else(|| anyhow!("the .sha256 file is empty"))?;
    let actual = sha256_hex(&fs::read(file)?);
    if !actual.eq_ignore_ascii_case(expected) {
        bail!(
            "the SHA-256 sum of {} does not match: {actual}, expected {expected}",
            file.display()
        );
    }
    Ok(())
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Copies `new` next to `target`, then renames it over `target`: the rename is atomic, and a
/// running binary keeps its old inode.
fn replace_file(new: &Path, target: &Path) -> Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| anyhow!("{} has no folder", target.display()))?;
    let staged = dir.join(format!(".dclean-update-{}", process::id()));
    fs::copy(new, &staged).with_context(|| format!("cannot write in {}", dir.display()))?;
    let result = fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
        .and_then(|()| fs::rename(&staged, target));
    if let Err(e) = result {
        let _ = fs::remove_file(&staged);
        return Err(e).with_context(|| format!("cannot replace {}", target.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dclean-update-test-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn update_reads_the_tag_of_the_redirect() {
        let tag =
            tag_from_location("https://github.com/d0whc3r/dclean/releases/tag/v1.2.3").unwrap();
        assert_eq!(tag, "v1.2.3");
        assert!(tag_from_location("https://github.com/d0whc3r/dclean/releases").is_err());
        assert!(tag_from_location("https://github.com/x/y/releases/tag/1.2.3").is_err());
        assert!(tag_from_location("https://github.com/x/y/releases/tag/vnext").is_err());
    }

    #[test]
    fn update_only_counts_a_higher_version_as_newer() {
        let current = Version::parse("0.2.0").unwrap();
        assert!(tag_version("v0.10.0").unwrap() > current);
        assert!(tag_version("v0.2.0").unwrap() <= current);
        assert!(tag_version("v0.1.9").unwrap() <= current);
    }

    #[test]
    fn update_refuses_an_archive_with_a_wrong_sum() {
        let dir = temp_dir("sum");
        let file = dir.join("a.tar.gz");
        fs::write(&file, b"dclean").unwrap();
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let real = sha256_hex(b"dclean");
        let wrong = sha256_hex(b"other");
        assert!(verify_sha256(&file, &format!("{real}  a.tar.gz\n")).is_ok());
        assert!(verify_sha256(&file, &format!("{wrong}  a.tar.gz\n")).is_err());
        assert!(verify_sha256(&file, "").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_replaces_the_target_with_an_executable_copy() {
        let dir = temp_dir("replace");
        let (new, target) = (dir.join("new"), dir.join("dclean"));
        fs::write(&new, b"v2").unwrap();
        fs::write(&target, b"v1").unwrap();
        replace_file(&new, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"v2");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
