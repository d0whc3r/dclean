//! The mount table, read when a clean job starts, so a cleanup never enters a filesystem that
//! was mounted below a candidate after the scan.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::Error;

/// The mount points of the system at one moment.
#[derive(Debug, Clone)]
pub struct Mounts(pub(crate) Vec<PathBuf>);

/// A table of the mount points `points`, such as one that a test builds.
#[cfg(any(test, feature = "test-util"))]
impl From<Vec<PathBuf>> for Mounts {
    fn from(points: Vec<PathBuf>) -> Self {
        Self(points)
    }
}

impl Mounts {
    /// Reads the mount table of the system now. A failure is an error: an empty table would let
    /// a cleanup enter a mount.
    pub fn read() -> Result<Self, Error> {
        read_table().map(Self)
    }

    /// The first mount point that is `canonical` or is below it, compared by path components.
    pub(crate) fn at_or_below(&self, canonical: &Path) -> Option<&Path> {
        self.0
            .iter()
            .find(|m| m.starts_with(canonical))
            .map(PathBuf::as_path)
    }

    /// Refuses `path`, whose canonical path is `canonical`, when a mount point is at it or below
    /// it. Every removal (a cleanup and the Explorer) takes this check and its reason text.
    pub fn refuse(&self, path: &Path, canonical: &Path) -> Result<(), Error> {
        match self.at_or_below(canonical) {
            Some(mount) => Err(Error::Mounted {
                path: path.to_path_buf(),
                mount: mount.to_path_buf(),
            }),
            None => Ok(()),
        }
    }

    /// The mount points at or below `root`, as `root` joined with their path below the canonical
    /// root: the paths that a walk of `root`, which follows no symlink, builds.
    pub fn below(&self, root: &Path) -> std::io::Result<HashSet<PathBuf>> {
        let real = dunce::canonicalize(root)?;
        Ok(self
            .0
            .iter()
            .filter_map(|m| m.strip_prefix(&real).ok())
            .map(|below| root.join(below))
            .collect())
    }

    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self(Vec::new())
    }
}

#[cfg(target_os = "linux")]
fn read_table() -> Result<Vec<PathBuf>, Error> {
    const MOUNTINFO: &str = "/proc/self/mountinfo";
    let text = std::fs::read(MOUNTINFO)
        .map_err(|e| Error::Other(format!("cannot read the mount table: {MOUNTINFO}: {e}")))?;
    Ok(parse_mountinfo(&text))
}

#[cfg(target_os = "macos")]
fn read_table() -> Result<Vec<PathBuf>, Error> {
    let out = crate::run_with_timeout(
        std::process::Command::new("/sbin/mount"),
        std::time::Duration::from_secs(10),
    )
    .map_err(|e| Error::Other(format!("cannot read the mount table: /sbin/mount: {e:?}")))?;
    Ok(parse_mount_output(&out))
}

// ponytail: Windows has no mount table here. The scan treats a mount point as a symlink, and the
// delete does not enter reparse points. Read the volume mount points with
// GetVolumePathNamesForVolumeName or FindFirstVolumeMountPoint if a cleanup must refuse them.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn read_table() -> Result<Vec<PathBuf>, Error> {
    Ok(Vec::new())
}

/// The mount points of `/proc/self/mountinfo`: field 5 of each line, with the octal escapes of
/// the kernel (`\040` for a space) decoded.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn parse_mountinfo(text: &[u8]) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    text.split(|&b| b == b'\n')
        .filter_map(|line| line.split(|&b| b == b' ').nth(4))
        .map(|field| PathBuf::from(std::ffi::OsStr::from_bytes(&unescape(field))))
        .collect()
}

/// `field` with each `\NNN` octal escape replaced by its byte.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn unescape(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        let octal = field
            .get(i + 1..i + 4)
            .filter(|d| field[i] == b'\\' && d.iter().all(|c| (b'0'..=b'7').contains(c)))
            .and_then(|d| u8::from_str_radix(std::str::from_utf8(d).ok()?, 8).ok());
        match octal {
            Some(byte) => {
                out.push(byte);
                i += 4;
            }
            None => {
                out.push(field[i]);
                i += 1;
            }
        }
    }
    out
}

/// The mount points of the output of `/sbin/mount` on macOS: each line is
/// `<device> on <path> (<type>, ...)`. The device can hold " on ", and the path can hold spaces
/// and parentheses, so the path starts at the first " on /" and ends at the last " (".
#[cfg(any(target_os = "macos", test))]
fn parse_mount_output(out: &str) -> Vec<PathBuf> {
    out.lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once(" on /")?;
            let (path, _) = rest.rsplit_once(" (")?;
            Some(Path::new("/").join(path))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn parses_proc_mountinfo() {
        let text = b"22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n\
            36 22 8:2 / /media/my\\040disk rw shared:2 - ext4 /dev/sdb1 rw\n\
            37 22 8:3 / /mnt/a\\011b\\012c\\134d rw - xfs /dev/sdc1 rw\n\
            38 22 8:4 / /mnt/disk123 rw - xfs /dev/sdd1 rw\n";

        let mounts = parse_mountinfo(text);

        assert_eq!(
            mounts,
            [
                PathBuf::from("/"),
                PathBuf::from("/media/my disk"),
                PathBuf::from("/mnt/a\tb\nc\\d"),
                PathBuf::from("/mnt/disk123"),
            ]
        );
    }

    #[test]
    fn parses_macos_mount_output() {
        let out = "/dev/disk3s1s1 on / (apfs, sealed, local, read-only, journaled)\n\
            /dev/disk5s1 on /Volumes/My Disk (apfs, local, nodev, nosuid, journaled)\n\
            //me@nas/share on /Volumes/Backup (old) (smbfs, nodev, nosuid, mounted by me)\n\
            me@host:/data on mac on /Volumes/sshfs (macfuse, nodev, nosuid, synchronous)\n";

        let mounts = parse_mount_output(out);

        assert_eq!(
            mounts,
            [
                PathBuf::from("/"),
                PathBuf::from("/Volumes/My Disk"),
                PathBuf::from("/Volumes/Backup (old)"),
                PathBuf::from("/Volumes/sshfs"),
            ]
        );
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn reads_the_live_mount_table() {
        let mounts = Mounts::read().unwrap();

        assert!(mounts.0.iter().any(|m| m == Path::new("/")), "{mounts:?}");
    }

    #[test]
    fn at_or_below_compares_path_components() {
        let mounts = Mounts(vec![PathBuf::from("/"), PathBuf::from("/a/foobar")]);

        assert_eq!(mounts.at_or_below(Path::new("/a/foo")), None);
        assert_eq!(
            mounts.at_or_below(Path::new("/a")),
            Some(Path::new("/a/foobar"))
        );
    }
}
