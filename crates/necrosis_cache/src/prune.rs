//! What the cache holds, and keeping it small.
//!
//! Only files and folders whose names have our form are removed, and no link is
//! followed: neither to count nor to remove.

use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::ops::AddAssign;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::Store;

/// The limit in bytes if `NECROSIS_CACHE_LIMIT_GB` is unset.
pub(crate) const DEFAULT_LIMIT: u64 = 10 * GB;
const GB: u64 = 1_000_000_000;

/// A temporary file of this age was left by a build that was stopped. The
/// objects are also pruned by themselves this often.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A number of files and the sum of their sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    pub files: u64,
    pub bytes: u64,
}

impl AddAssign for Amount {
    fn add_assign(&mut self, other: Amount) {
        self.files += other.files;
        self.bytes += other.bytes;
    }
}

/// What was removed, and the first reason why something else stayed.
#[must_use]
#[derive(Debug, Default)]
pub struct Removal {
    pub amount: Amount,
    pub error: Option<io::Error>,
}

impl Removal {
    /// What was removed, if nothing stayed that should have gone.
    ///
    /// # Errors
    ///
    /// The first failure.
    pub fn result(self) -> io::Result<Amount> {
        self.error.map_or(Ok(self.amount), Err)
    }

    /// Keeps the first failure; the work goes on with the rest.
    fn fail(&mut self, path: &Path, error: &io::Error) {
        self.error.get_or_insert_with(|| at(path, error));
    }

    /// Removes `file`, or with `dry_run` only counts it. Whether it is gone, or
    /// would be.
    fn remove(&mut self, file: &Found, dry_run: bool) -> bool {
        if !dry_run {
            match fs::remove_file(&file.path) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => return true,
                Err(error) => {
                    self.fail(&file.path, &error);
                    return false;
                }
            }
        }
        self.amount += Amount {
            files: 1,
            bytes: file.bytes,
        };
        true
    }
}

impl AddAssign for Removal {
    fn add_assign(&mut self, other: Removal) {
        self.amount += other.amount;
        self.error = self.error.take().or(other.error);
    }
}

/// The limit of the objects in bytes, from `NECROSIS_CACHE_LIMIT_GB`. `None`
/// means no limit.
///
/// # Errors
///
/// The variable is not a whole number, or too large.
pub fn limit() -> io::Result<Option<u64>> {
    parse_limit(std::env::var_os("NECROSIS_CACHE_LIMIT_GB"))
}

fn parse_limit(value: Option<OsString>) -> io::Result<Option<u64>> {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return Ok(Some(DEFAULT_LIMIT));
    };
    let text = value.to_string_lossy();
    let wrong = |what: &str| {
        let message = format!("NECROSIS_CACHE_LIMIT_GB {what}{text}");
        Err(io::Error::new(ErrorKind::InvalidInput, message))
    };
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return wrong("must be a whole number, not ");
    }
    match text.parse::<u64>().ok().and_then(|gb| gb.checked_mul(GB)) {
        Some(0) => Ok(None),
        Some(bytes) => Ok(Some(bytes)),
        None => wrong("is too large: "),
    }
}

struct Found {
    path: PathBuf,
    bytes: u64,
    modified: SystemTime,
}

impl Found {
    fn new(path: PathBuf, metadata: &Metadata) -> Found {
        Found {
            path,
            bytes: metadata.len(),
            modified: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        }
    }
}

impl Store {
    /// The objects in the store. A folder within that cannot be read is left
    /// out.
    ///
    /// # Errors
    ///
    /// The store cannot be read.
    pub fn usage(&self) -> io::Result<Amount> {
        readable(&self.folder)?;
        let mut amount = Amount::default();
        for entry in self.entries(&mut Removal::default()) {
            amount += Amount {
                files: 1,
                bytes: entry.bytes,
            };
        }
        Ok(amount)
    }

    /// Removes old temporary files and, if the objects are over `limit` bytes,
    /// the oldest of them until 85% of it is left. Gives what was removed, or
    /// with `dry_run` what would be. What cannot be removed stays, and the next
    /// oldest goes.
    pub fn prune(&self, limit: u64, dry_run: bool) -> Removal {
        let mut removal = Removal::default();
        for file in self.temporaries(&mut removal) {
            if old(file.modified) {
                removal.remove(&file, dry_run);
            }
        }
        let mut entries = self.entries(&mut removal);
        let mut total: u64 = entries.iter().map(|entry| entry.bytes).sum();
        if total > limit {
            let target = limit / 100 * 85 + limit % 100 * 85 / 100;
            entries.sort_by_key(|entry| entry.modified);
            for entry in entries {
                if total <= target {
                    break;
                }
                if removal.remove(&entry, dry_run) {
                    total -= entry.bytes;
                }
            }
        }
        removal
    }

    /// Removes all objects and temporary files that can be removed.
    pub fn clear(&self) -> Removal {
        let mut removal = Removal::default();
        let mut doomed = self.entries(&mut removal);
        doomed.extend(self.temporaries(&mut removal));
        for file in &doomed {
            removal.remove(file, false);
        }
        if is_folder(&self.folder) {
            let stamp = self.folder.join("last-prune");
            if fs::symlink_metadata(&stamp).is_ok_and(|metadata| metadata.is_file()) {
                let _ = fs::remove_file(stamp);
            }
            // A folder that is not empty holds what is not ours or what stayed.
            for (name, path, metadata) in list(&self.folder, &mut removal) {
                if metadata.is_dir() && (name == "tmp" || is_entry_name(&name, 2)) {
                    let _ = fs::remove_dir(path);
                }
            }
            let _ = fs::remove_dir(&self.folder);
        }
        removal
    }

    /// Prunes if `last-prune` says that this was not done for a day. A build
    /// does not need this to work, so a failure is not reported.
    pub(crate) fn prune_daily(&self) {
        if !is_folder(&self.folder) {
            return;
        }
        let stamp = self.folder.join("last-prune");
        let marked = match fs::symlink_metadata(&stamp) {
            // A time in the future counts as old.
            Ok(metadata) if metadata.is_file() => {
                if metadata
                    .modified()
                    .is_ok_and(|time| time.elapsed().is_ok_and(|age| age < DAY))
                {
                    return;
                }
                File::options()
                    .write(true)
                    .open(&stamp)
                    .and_then(|file| file.set_modified(SystemTime::now()))
            }
            // Fails on a link, and if another process was first.
            _ => File::options()
                .write(true)
                .create_new(true)
                .open(&stamp)
                .map(drop),
        };
        if marked.is_ok() {
            // Silent, as all of this is.
            let _ = self.prune(self.limit.unwrap_or(u64::MAX), false);
        }
    }

    fn entries(&self, removal: &mut Removal) -> Vec<Found> {
        let mut entries = Vec::new();
        for (folder, path, metadata) in list(&self.folder, removal) {
            if !metadata.is_dir() || !is_entry_name(&folder, 2) {
                continue;
            }
            for (name, path, metadata) in list(&path, removal) {
                if metadata.is_file() && is_entry_name(&name, 16) && name.starts_with(&folder) {
                    entries.push(Found::new(path, &metadata));
                }
            }
        }
        entries
    }

    /// The files that `put` writes before it renames them.
    fn temporaries(&self, removal: &mut Removal) -> Vec<Found> {
        if !is_folder(&self.folder) {
            return Vec::new();
        }
        list(&self.folder.join("tmp"), removal)
            .into_iter()
            .filter(|(name, _, metadata)| metadata.is_file() && name.starts_with(".tmp"))
            .map(|(_, path, metadata)| Found::new(path, &metadata))
            .collect()
    }
}

/// The downloaded packages in `folder`, which is `pkg` in the cache. A folder
/// within that cannot be read is left out.
///
/// # Errors
///
/// `folder` cannot be read.
pub fn package_usage(folder: &Path) -> io::Result<Amount> {
    readable(folder)?;
    let mut amount = Amount::default();
    for (name, path, metadata) in list(folder, &mut Removal::default()) {
        if metadata.is_dir() && is_revision(&name) {
            amount += measure(&path);
        }
    }
    Ok(amount)
}

/// Removes what a download that was stopped a day ago or longer left in
/// `folder`.
// The crate exports it by this name, beside `clear_packages`.
#[allow(clippy::module_name_repetitions)]
pub fn prune_packages(folder: &Path, dry_run: bool) -> Removal {
    let mut removal = Removal::default();
    for (name, path, metadata) in list(folder, &mut removal) {
        if metadata.is_dir() && name.starts_with(".tmp") && metadata.modified().is_ok_and(old) {
            if dry_run {
                removal.amount += measure(&path);
            } else {
                remove_folder(&path, &mut removal);
            }
        }
    }
    removal
}

/// Removes all packages in `folder`.
pub fn clear_packages(folder: &Path) -> Removal {
    let mut removal = Removal::default();
    for (name, path, metadata) in list(folder, &mut removal) {
        if metadata.is_dir() && (is_revision(&name) || name.starts_with(".tmp")) {
            remove_folder(&path, &mut removal);
        } else if metadata.is_file() && name == "publish.lock" {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != ErrorKind::NotFound => removal.fail(&path, &error),
                _ => {}
            }
        }
    }
    if is_folder(folder) {
        let _ = fs::remove_dir(folder);
    }
    removal
}

/// A time in the future is not old.
fn old(time: SystemTime) -> bool {
    time.elapsed().is_ok_and(|age| age > DAY)
}

fn is_entry_name(name: &str, length: usize) -> bool {
    name.len() == length && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The package manager names a checkout after its commit.
fn is_revision(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether `path` is a folder itself, not a link to one.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// What is in `folder`, or nothing if it is no folder itself. What vanishes
/// while we look, as another process removes it, is left out. So is what cannot
/// be read, which `removal` notes.
fn list(folder: &Path, removal: &mut Removal) -> Vec<(String, PathBuf, Metadata)> {
    let mut found = Vec::new();
    match fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return found,
        // Below a file there is nothing either.
        Err(error)
            if error.kind() == ErrorKind::NotFound || folder.ancestors().any(Path::is_file) =>
        {
            return found
        }
        Err(error) => {
            removal.fail(folder, &error);
            return found;
        }
    }
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                removal.fail(folder, &error);
            }
            return found;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                removal.fail(folder, &error);
                continue;
            }
        };
        // The names that we give are all UTF-8.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        match entry.metadata() {
            Ok(metadata) => found.push((name, entry.path(), metadata)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => removal.fail(&entry.path(), &error),
        }
    }
    found
}

/// Whether what is in `folder` can be listed.
fn readable(folder: &Path) -> io::Result<()> {
    let mut failed = Removal::default();
    list(folder, &mut failed);
    failed.result().map(drop)
}

/// The files below `folder` that can be read.
fn measure(folder: &Path) -> Amount {
    let mut amount = Amount::default();
    for (_, path, metadata) in list(folder, &mut Removal::default()) {
        if metadata.is_dir() {
            amount += measure(&path);
        } else if metadata.is_file() {
            amount += Amount {
                files: 1,
                bytes: metadata.len(),
            };
        }
    }
    amount
}

/// Removes a folder of `pkg`. It is first moved into a new `.tmp*` folder, so
/// that it leaves its path in one step: a download that works there fails, and
/// never gives a part of a package its name.
fn remove_folder(folder: &Path, removal: &mut Removal) {
    let Some(parent) = folder.parent() else {
        return;
    };
    let aside = match tempfile::tempdir_in(parent) {
        Ok(aside) => aside,
        Err(error) => return removal.fail(folder, &error),
    };
    let before = measure(folder);
    if let Err(error) = fs::rename(folder, aside.path().join("removed")) {
        if error.kind() != ErrorKind::NotFound {
            removal.fail(folder, &error);
        }
        return;
    }
    // A process that still works there may write meanwhile. What cannot go now
    // keeps a `.tmp*` name, which `prune` takes later.
    let aside = aside.into_path();
    // This removes a link below the folder, not what it points to.
    let left = match fs::remove_dir_all(&aside) {
        Ok(()) => Amount::default(),
        Err(_) => measure(&aside),
    };
    removal.amount += Amount {
        files: before.files.saturating_sub(left.files),
        bytes: before.bytes.saturating_sub(left.bytes),
    };
}

fn at(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: &str) -> Result<Option<u64>, String> {
        parse_limit(Some(value.into())).map_err(|error| error.to_string())
    }

    #[test]
    fn the_limit_is_a_whole_number_of_gigabytes() {
        assert_eq!(parse_limit(None).unwrap(), Some(10_000_000_000));
        assert_eq!(parse(""), Ok(Some(10_000_000_000)));
        assert_eq!(parse("3"), Ok(Some(3_000_000_000)));
        assert_eq!(parse("0"), Ok(None));
        for wrong in ["many", "1.5", "-1", " 1"] {
            let message = format!("NECROSIS_CACHE_LIMIT_GB must be a whole number, not {wrong}");
            assert_eq!(parse(wrong), Err(message));
        }
    }

    #[test]
    fn a_limit_over_u64_bytes_is_an_error() {
        assert_eq!(parse("18446744073"), Ok(Some(18_446_744_073 * GB)));
        for large in ["18446744074", "99999999999999999999"] {
            let message = format!("NECROSIS_CACHE_LIMIT_GB is too large: {large}");
            assert_eq!(parse(large), Err(message));
        }
    }
}
