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

/// The mount points that a person can pick to scan, sorted: the mount table without the pseudo
/// filesystems and the system volumes. On Windows, the drive letters that exist.
pub fn volumes() -> Result<Vec<PathBuf>, Error> {
    #[cfg(target_os = "linux")]
    let mut points = volumes_of_mountinfo(&read_mountinfo()?);
    #[cfg(target_os = "macos")]
    let mut points = volumes_of_mount_output(&run_mount()?);
    #[cfg(windows)]
    let mut points: Vec<PathBuf> = ('A'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .filter(|drive| drive.exists())
        .collect();
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let mut points: Vec<PathBuf> = Vec::new();
    points.sort();
    points.dedup();
    Ok(points)
}

#[cfg(target_os = "linux")]
fn read_mountinfo() -> Result<Vec<u8>, Error> {
    const MOUNTINFO: &str = "/proc/self/mountinfo";
    std::fs::read(MOUNTINFO)
        .map_err(|e| Error::Other(format!("cannot read the mount table: {MOUNTINFO}: {e}")))
}

#[cfg(target_os = "linux")]
fn read_table() -> Result<Vec<PathBuf>, Error> {
    Ok(parse_mountinfo(&read_mountinfo()?))
}

#[cfg(target_os = "macos")]
fn run_mount() -> Result<String, Error> {
    crate::run_with_timeout(
        std::process::Command::new("/sbin/mount"),
        std::time::Duration::from_secs(10),
    )
    .map_err(|e| Error::Other(format!("cannot read the mount table: /sbin/mount: {e:?}")))
}

#[cfg(target_os = "macos")]
fn read_table() -> Result<Vec<PathBuf>, Error> {
    Ok(parse_mount_output(&run_mount()?))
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
    mountinfo_entries(text).map(|(point, _)| point).collect()
}

/// The mount point and the filesystem type of each line of `/proc/self/mountinfo`. The type is
/// the field after the `-` that ends the optional fields.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn mountinfo_entries(text: &[u8]) -> impl Iterator<Item = (PathBuf, &[u8])> {
    use std::os::unix::ffi::OsStrExt;
    text.split(|&b| b == b'\n').filter_map(|line| {
        let mut fields = line.split(|&b| b == b' ');
        let point = fields.nth(4)?;
        let fstype = fields.skip_while(|f| *f != b"-").nth(1).unwrap_or_default();
        let point = PathBuf::from(std::ffi::OsStr::from_bytes(&unescape(point)));
        Some((point, fstype))
    })
}

/// The volumes of `/proc/self/mountinfo`: no kernel or runtime folder (`/proc`, `/sys`, `/dev`,
/// `/run`, the snap packages of `/snap`) and no automount, snap image, or container layer. The
/// removable drives of udisks2 below `/run/media` stay, and `/` always stays, also when it is the
/// overlay root of a container.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn volumes_of_mountinfo(text: &[u8]) -> Vec<PathBuf> {
    const SYSTEM: [&str; 5] = ["/proc", "/sys", "/dev", "/run", "/snap"];
    const PSEUDO: [&[u8]; 4] = [b"autofs", b"squashfs", b"overlay", b"nsfs"];
    mountinfo_entries(text)
        .filter(|(point, fstype)| {
            point == Path::new("/")
                || point.starts_with("/run/media")
                || !(SYSTEM.iter().any(|s| point.starts_with(s)) || PSEUDO.contains(fstype))
        })
        .map(|(point, _)| point)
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
    mount_output_entries(out).map(|(point, _)| point).collect()
}

/// The mount point and the options, such as `apfs, local, nobrowse`, of each line of the output
/// of `/sbin/mount`.
#[cfg(any(target_os = "macos", test))]
fn mount_output_entries(out: &str) -> impl Iterator<Item = (PathBuf, &str)> {
    out.lines().filter_map(|line| {
        let (_, rest) = line.split_once(" on /")?;
        let (path, options) = rest.rsplit_once(" (")?;
        let options = options.strip_suffix(')').unwrap_or(options);
        Some((Path::new("/").join(path), options))
    })
}

/// The volumes of the output of `/sbin/mount`: the volumes that Finder shows, without
/// `nobrowse`, and the data volume `/System/Volumes/Data`, which holds the user folders. The
/// scan does not cross from `/` into it, so it is a volume of its own.
#[cfg(any(target_os = "macos", test))]
fn volumes_of_mount_output(out: &str) -> Vec<PathBuf> {
    const DATA: &str = "/System/Volumes/Data";
    mount_output_entries(out)
        .filter(|(point, options)| {
            point == Path::new(DATA) || !options.split(", ").any(|o| o == "nobrowse")
        })
        .map(|(point, _)| point)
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

    #[cfg(unix)]
    #[test]
    fn volumes_of_mountinfo_leave_out_pseudo_filesystems() {
        let text = b"22 1 8:1 / / rw shared:1 - ext4 /dev/sda1 rw\n\
            21 1 0:4 / / rw - overlay overlay rw\n\
            23 22 0:5 / /proc rw - proc proc rw\n\
            24 22 0:6 / /sys rw - sysfs sysfs rw\n\
            25 22 0:7 / /dev/shm rw - tmpfs tmpfs rw\n\
            26 22 0:8 / /run/user/1000 rw - tmpfs tmpfs rw\n\
            27 22 0:9 / /tmp rw - tmpfs tmpfs rw\n\
            28 22 0:10 / /misc rw - autofs systemd-1 rw\n\
            29 22 7:1 / /snap/core/1 ro - squashfs /dev/loop1 ro\n\
            30 22 0:11 / /var/lib/docker/overlay2/x/merged rw - overlay overlay rw\n\
            36 22 8:2 / /media/my\\040disk rw shared:2 - ext4 /dev/sdb1 rw\n\
            37 26 8:3 / /run/media/me/USB rw - ext4 /dev/sdc1 rw\n";

        let volumes = volumes_of_mountinfo(text);

        assert_eq!(
            volumes,
            [
                PathBuf::from("/"),
                PathBuf::from("/"),
                PathBuf::from("/tmp"),
                PathBuf::from("/media/my disk"),
                PathBuf::from("/run/media/me/USB"),
            ]
        );
    }

    #[test]
    fn volumes_of_macos_mount_output_keep_the_data_volume_and_browsable_volumes() {
        let out = "/dev/disk3s1s1 on / (apfs, sealed, local, read-only, journaled)\n\
            devfs on /dev (devfs, local, nobrowse)\n\
            /dev/disk3s6 on /System/Volumes/VM (apfs, local, noexec, journaled, noatime, nobrowse)\n\
            /dev/disk3s2 on /System/Volumes/Preboot (apfs, local, journaled, nobrowse)\n\
            /dev/disk3s5 on /System/Volumes/Data (apfs, local, journaled, nobrowse, protect, root data)\n\
            map auto_home on /System/Volumes/Data/home (autofs, automounted, nobrowse)\n\
            /dev/disk3s3 on /Volumes/Recovery (apfs, local, journaled, nobrowse)\n\
            /dev/disk5s1 on /Volumes/My Disk (apfs, local, nodev, nosuid, journaled)\n";

        let volumes = volumes_of_mount_output(out);

        assert_eq!(
            volumes,
            [
                PathBuf::from("/"),
                PathBuf::from("/System/Volumes/Data"),
                PathBuf::from("/Volumes/My Disk"),
            ]
        );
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
