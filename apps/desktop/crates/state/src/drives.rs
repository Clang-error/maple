//! The local drives a folder can be kept on, with how much room each has, for choosing where
//! played tracks live. Windows lists its fixed drive letters, macOS `/` and the volumes under
//! `/Volumes`, and Linux the real file systems in `/proc/mounts`. Every call asks the disks, so
//! run it off the main thread.

use std::path::{Path, PathBuf};

/// One local drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Where the drive is reached, such as `D:\` or `/Volumes/Music`.
    pub mount: PathBuf,
    /// The volume's own name, empty when it has none.
    pub label: String,
    /// Bytes this user may still write.
    pub free: u64,
    pub total: u64,
}

impl Drive {
    /// The short name the drive goes by: its letter on Windows, the mount point elsewhere.
    pub fn name(&self) -> String {
        let shown = self.mount.display().to_string();
        match cfg!(windows) {
            true => shown.trim_end_matches('\\').to_owned(),
            false => shown,
        }
    }
}

/// The drive among `drives` that holds `path`: the one with the longest mount point it sits
/// under.
pub fn holding<'a>(drives: &'a [Drive], path: &Path) -> Option<&'a Drive> {
    drives
        .iter()
        .filter(|drive| under(path, &drive.mount))
        .max_by_key(|drive| drive.mount.as_os_str().len())
}

/// The free and total bytes of the drive holding `path`, asked of the nearest folder of it that
/// exists, or `None` when the system will not say.
pub fn space(path: &Path) -> Option<(u64, u64)> {
    let existing = path.ancestors().find(|folder| folder.exists())?;
    space_of(existing)
}

/// Every fixed local drive, in the order the system lists them.
#[cfg(windows)]
pub fn list() -> Vec<Drive> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    /// `GetDriveTypeW`'s answer for a fixed disk, from `WindowsProgramming`, a feature this one
    /// constant does not earn.
    const DRIVE_FIXED: u32 = 3;
    const LABEL: usize = 261;

    // SAFETY: takes no arguments and only reads the drive mask.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .filter_map(|bit| {
            let mount = format!("{}:\\", char::from(b'A' + bit));
            let wide = wide(Path::new(&mount));
            // SAFETY: `wide` is a nul-terminated root path that outlives the call.
            if unsafe { GetDriveTypeW(wide.as_ptr()) } != DRIVE_FIXED {
                return None;
            }
            let mut name = [0u16; LABEL];
            // SAFETY: the buffer is as long as the length passed, and the null pointers ask
            // for nothing else.
            let named = unsafe {
                GetVolumeInformationW(
                    wide.as_ptr(),
                    name.as_mut_ptr(),
                    LABEL as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            } != 0;
            let end = name.iter().position(|unit| *unit == 0).unwrap_or(LABEL);
            let label = match named {
                true => String::from_utf16_lossy(&name[..end]),
                false => String::new(),
            };
            let (free, total) = space_of(Path::new(&mount))?;
            Some(Drive {
                mount: PathBuf::from(mount),
                label,
                free,
                total,
            })
        })
        .collect()
}

/// Every local volume: the startup disk at `/` and each one mounted under `/Volumes`, leaving
/// out the link there back to the startup disk.
#[cfg(target_os = "macos")]
pub fn list() -> Vec<Drive> {
    let volumes = std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|item| (item.path(), item.file_name().to_string_lossy().into_owned()));
    std::iter::once((PathBuf::from("/"), String::new()))
        .chain(volumes)
        .filter_map(|(mount, label)| {
            let (free, total) = space_of(&mount)?;
            Some(Drive {
                mount,
                label,
                free,
                total,
            })
        })
        .collect()
}

/// Every real file system in `/proc/mounts`.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn list() -> Vec<Drive> {
    let Ok(table) = std::fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    mounts(&table)
        .into_iter()
        .filter_map(|mount| {
            let (free, total) = space_of(&mount)?;
            let label = mount
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            Some(Drive {
                mount,
                label,
                free,
                total,
            })
        })
        .collect()
}

/// The mount points of `/proc/mounts` that are disks someone keeps files on: a block device
/// that is not a loop device or a read-only image, and each device once, since btrfs mounts one
/// device at many points. `/boot` and its kin are left out.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn mounts(table: &str) -> Vec<PathBuf> {
    const IMAGES: [&str; 3] = ["squashfs", "iso9660", "erofs"];
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for line in table.lines() {
        let mut fields = line.split_whitespace();
        let (Some(device), Some(point), Some(kind)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let point = unescape(point);
        if !device.starts_with("/dev/")
            || device.starts_with("/dev/loop")
            || IMAGES.contains(&kind)
            || point.starts_with("/boot")
            || point.starts_with("/snap")
            || seen.contains(&device)
        {
            continue;
        }
        seen.push(device);
        found.push(PathBuf::from(point));
    }
    found
}

/// A `/proc/mounts` field with its octal escapes, such as `\040` for a space, turned back.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = bytes
            .get(at + 1..at + 4)
            .filter(|_| bytes[at] == b'\\')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        match code {
            Some(code) => {
                out.push(code);
                at += 4;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether `path` sits under `mount`, ignoring case on Windows where drive letters have none.
fn under(path: &Path, mount: &Path) -> bool {
    match cfg!(windows) {
        true => path
            .to_string_lossy()
            .to_lowercase()
            .starts_with(&mount.to_string_lossy().to_lowercase()),
        false => path.starts_with(mount),
    }
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt as _;
    path.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(windows)]
fn space_of(path: &Path) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide = wide(path);
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `wide` is nul-terminated and outlives the call, and the out pointers are valid.
    let answered =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) }
            != 0;
    answered.then_some((free, total))
}

#[cfg(unix)]
fn space_of(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt as _;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs is plain data, so all zeroes is a valid value to fill.
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is nul-terminated and `stats` is a valid place to write.
    if unsafe { libc::statvfs(path.as_ptr(), &mut stats) } != 0 {
        return None;
    }
    let unit = stats.f_frsize as u64;
    Some((stats.f_bavail as u64 * unit, stats.f_blocks as u64 * unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounts_keep_real_disks_once() {
        let table = "\
sysfs /sys sysfs rw,nosuid 0 0
proc /proc proc rw 0 0
/dev/nvme0n1p2 / btrfs rw,subvol=/@ 0 0
/dev/nvme0n1p2 /home btrfs rw,subvol=/@home 0 0
/dev/nvme0n1p1 /boot/efi vfat rw 0 0
tmpfs /tmp tmpfs rw 0 0
/dev/loop3 /snap/core/1 squashfs ro 0 0
/dev/sdb1 /mnt/My\\040Music ext4 rw 0 0
/dev/sr0 /media/disc iso9660 ro 0 0
";
        assert_eq!(
            mounts(table),
            [PathBuf::from("/"), PathBuf::from("/mnt/My Music")]
        );
    }

    #[test]
    fn the_longest_mount_holds_a_path() {
        let drive = |mount: &str| Drive {
            mount: PathBuf::from(mount),
            label: String::new(),
            free: 0,
            total: 0,
        };
        let drives = [drive("/"), drive("/mnt/music")];
        let held = holding(&drives, Path::new("/mnt/music/maple/cache"));
        assert_eq!(
            held.map(|drive| drive.mount.clone()),
            Some("/mnt/music".into())
        );
        let held = holding(&drives, Path::new("/home/me"));
        assert_eq!(held.map(|drive| drive.mount.clone()), Some("/".into()));
    }
}
