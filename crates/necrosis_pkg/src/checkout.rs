//! A checkout holds a list of its files, so that a damaged one is seen.
use std::fs;
use std::io;
use std::path::Path;

use crate::{error, lock, Result};

/// The list in the root of a checkout: the number of files, then the size and
/// the path of each, all ended by a zero byte.
pub(crate) const LIST: &str = ".necrosis-files";

/// Whether `root` has its list and every file in it has its size.
pub(crate) fn complete(root: &Path) -> bool {
    let Ok(list) = fs::read_to_string(root.join(LIST)) else {
        return false;
    };
    let Some(list) = list.strip_suffix('\0') else {
        return false;
    };
    let mut entries = list.split('\0');
    let count = entries.next().and_then(|count| count.parse().ok());
    let mut found = 0;
    for entry in entries {
        let Some((size, path)) = entry.split_once(' ') else {
            return false;
        };
        let there = fs::metadata(root.join(path))
            .is_ok_and(|file| file.is_file() && size.parse() == Ok(file.len()));
        if !there {
            return false;
        }
        found += 1;
    }
    count == Some(found)
}

/// Writes the list of the files below `root` and makes them read-only. The
/// folders stay writable for their user, so that the checkout can be removed.
pub(crate) fn seal(root: &Path) -> io::Result<()> {
    let mut files = Vec::new();
    protect(root, "", &mut files)?;
    let mut list = format!("{}\0", files.len());
    for file in files {
        list.push_str(&file);
        list.push('\0');
    }
    let path = root.join(LIST);
    fs::write(&path, list)?;
    read_only(&path)
}

/// Protects what is in `folder` and adds the entry of each file to `files`.
fn protect(folder: &Path, prefix: &str, files: &mut Vec<String>) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|name| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("package path requires UTF-8: {}", name.to_string_lossy()),
            )
        })?;
        let path = format!("{prefix}{name}");
        if entry.file_type()?.is_dir() {
            protect(&entry.path(), &format!("{path}/"), files)?;
        } else {
            files.push(format!("{} {path}", entry.metadata()?.len()));
            read_only(&entry.path())?;
        }
    }
    Ok(())
}

fn read_only(file: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(file)?.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(file, permissions)
}

/// Gives the sealed checkout in `new` the name `path` in `cache`, unless a
/// complete one has it. A damaged one is moved aside and removed.
pub(crate) fn publish(cache: &Path, new: &Path, path: &Path) -> Result<()> {
    // Nothing is moved unless it is still damaged while no one else publishes.
    let _guard = lock::acquire(&cache.join("publish.lock"))?;
    if complete(path) {
        return Ok(());
    }
    // Removed with its content when this function returns.
    let aside = tempfile::tempdir_in(cache).map_err(|e| error(cache, e))?;
    if path.symlink_metadata().is_ok() {
        fs::rename(path, aside.path().join("damaged")).map_err(|e| error(path, e))?;
    }
    fs::rename(new, path).map_err(|e| error(path, e))
}
