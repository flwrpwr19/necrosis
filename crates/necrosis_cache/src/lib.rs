//! The build cache that all projects of a user share.
mod location;
mod prune;

use std::collections::hash_map::DefaultHasher;
use std::fs::{self, DirBuilder, File};
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::NamedTempFile;

pub use prune::{clear_packages, limit, package_usage, prune_packages, Amount, Removal};

/// An entry that was used is marked as young again, but at most this often.
const TOUCH_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// The folder of the cache: `NECROSIS_CACHE_DIR`, else below `XDG_CACHE_HOME`,
/// else below the home folder. `None` without a home folder.
///
/// # Errors
///
/// `NECROSIS_CACHE_DIR` is a relative path.
pub fn directory() -> io::Result<Option<PathBuf>> {
    location::locate(|name| std::env::var_os(name), cfg!(target_os = "macos"))
}

/// Results of builds, each under a key that holds all that went into it.
///
/// An entry is one file: a line with the format, the lengths and a checksum,
/// then the key, then the content. An entry that is damaged is not there.
pub struct Store {
    folder: PathBuf,
    limit: Option<u64>,
}

impl Store {
    /// The store of the user's cache, or `None` if there is no folder for it
    /// or it cannot be made.
    ///
    /// # Errors
    ///
    /// `NECROSIS_CACHE_DIR` is a relative path.
    pub fn open() -> io::Result<Option<Store>> {
        // A wrong limit is for `necrosis cache` to report; a build goes on.
        let limit = limit().unwrap_or(Some(prune::DEFAULT_LIMIT));
        Ok(directory()?
            .map(|folder| folder.join("v1"))
            .filter(|folder| make_folder(folder).is_ok())
            .map(|folder| Store::at(folder).limited(limit)))
    }

    /// The store in `folder`, which the first `put` makes if it is missing.
    #[must_use]
    pub fn at(folder: PathBuf) -> Store {
        Store {
            folder,
            limit: Some(prune::DEFAULT_LIMIT),
        }
    }

    /// The same store with a limit in bytes, or `None` for no limit.
    #[must_use]
    pub fn limited(self, limit: Option<u64>) -> Store {
        Store { limit, ..self }
    }

    /// The content that was put under `key`.
    #[must_use]
    pub fn get(&self, key: &[u8]) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut bytes = fs::read(&path).ok()?;
        let line = bytes.iter().position(|&byte| byte == b'\n')? + 1;
        let content = bytes[line..].strip_prefix(key)?;
        if bytes[..line] != *header(key, content).as_bytes() {
            return None;
        }
        touch(&path);
        Some(bytes.split_off(line + key.len()))
    }

    /// Keeps `content` under `key`. A build does not need this to work, so a
    /// failure is not reported. Once a day this also prunes the store.
    pub fn put(&self, key: &[u8], content: &[u8]) {
        let _ = self.write(key, content);
        self.prune_daily();
    }

    /// Writes beside the entry and then renames, so that no reader sees half
    /// of it.
    fn write(&self, key: &[u8], content: &[u8]) -> io::Result<()> {
        let path = self.path(key);
        let temporary = self.folder.join("tmp");
        make_folder(&temporary)?;
        if let Some(parent) = path.parent() {
            make_folder(parent)?;
        }
        let mut file = NamedTempFile::new_in(temporary)?;
        file.write_all(header(key, content).as_bytes())?;
        file.write_all(key)?;
        file.write_all(content)?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    fn path(&self, key: &[u8]) -> PathBuf {
        let name = format!("{:016x}", hash(&[key]));
        self.folder.join(&name[..2]).join(name)
    }
}

fn header(key: &[u8], content: &[u8]) -> String {
    format!(
        "necrosis-cache 1 {} {} {:016x}\n",
        key.len(),
        content.len(),
        hash(&[key, content])
    )
}

/// Enough to find damage; the mode of the folder keeps others out.
fn hash(parts: &[&[u8]]) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

/// Makes `folder` and what is missing above it, for its user only.
///
/// # Errors
///
/// The folder is not there and cannot be made.
pub fn make_folder(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Pruning takes the oldest entries first, so the time of an entry says when it
/// was last used.
fn touch(path: &Path) {
    let old = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|time| time.elapsed().is_ok_and(|age| age > TOUCH_AFTER));
    if old {
        if let Ok(file) = File::options().write(true).open(path) {
            let _ = file.set_modified(SystemTime::now());
        }
    }
}
