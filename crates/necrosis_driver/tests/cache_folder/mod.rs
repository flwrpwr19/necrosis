use std::fs;
use std::path::{Path, PathBuf};

/// The entries of the cache in `cache`: files in a folder named by two hex digits.
pub fn entries(cache: &Path) -> Vec<PathBuf> {
    let list = |folder: &Path| -> Vec<PathBuf> {
        fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .collect()
    };
    let mut entries: Vec<_> = list(&cache.join("v1"))
        .into_iter()
        .filter(|folder| {
            let name = folder.file_name().unwrap().to_str().unwrap();
            name.len() == 2 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .flat_map(|folder| list(&folder))
        .collect();
    entries.sort();
    entries
}
