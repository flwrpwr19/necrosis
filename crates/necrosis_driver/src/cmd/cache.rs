//! `necrosis cache`: what the shared build cache holds, and making it smaller.

use std::io::{self, ErrorKind};
use std::path::Path;

use necrosis_cache::{Amount, Removal, Store};

use crate::cli::CacheCommand;

pub(crate) fn run(operation: Option<&CacheCommand>) -> io::Result<()> {
    let limit = necrosis_cache::limit()?;
    let Some(folder) = necrosis_cache::directory()? else {
        println!("There is no cache folder: set NECROSIS_CACHE_DIR to an absolute path");
        return Ok(());
    };
    let store = Store::at(folder.join("v1"));
    let packages = folder.join("pkg");
    match operation {
        None => show(&folder, &store, &packages, limit)?,
        Some(&CacheCommand::Prune { dry_run }) => {
            let mut removal = store.prune(limit.unwrap_or(u64::MAX), dry_run);
            removal += necrosis_cache::prune_packages(&packages, dry_run);
            let done = if dry_run { "Would remove" } else { "Removed" };
            report(done, removal)?;
        }
        Some(&CacheCommand::Clear { packages: all }) => {
            let mut removal = store.clear();
            if all {
                removal += necrosis_cache::clear_packages(&packages);
            }
            report("Removed", removal)?;
        }
    }
    Ok(())
}

/// Says what was removed, also when something else stayed.
fn report(done: &str, removal: Removal) -> io::Result<()> {
    println!("{done} {}", amount(removal.amount));
    removal.result().map(drop)
}

fn show(folder: &Path, store: &Store, packages: &Path, limit: Option<u64>) -> io::Result<()> {
    let made = if folder.exists() {
        ""
    } else {
        " (not made yet)"
    };
    println!("Folder: {}{made}", folder.display());
    // A build says nothing about this.
    if let Err(error) = try_writing(&folder.join("v1")) {
        println!("Cannot be written: {error}");
    }
    println!("Objects: {}", amount(store.usage()?));
    println!(
        "Packages: {}",
        amount(necrosis_cache::package_usage(packages)?)
    );
    match limit {
        Some(limit) => println!("Limit: {}", size(limit)),
        None => println!("Limit: none"),
    }
    Ok(())
}

/// Writes a file in `folder`, or in the nearest folder above it that is there,
/// so that no folder is made. The file is removed again.
fn try_writing(folder: &Path) -> io::Result<()> {
    let there = folder
        .ancestors()
        .find(|path| path.exists())
        .ok_or(ErrorKind::NotFound)?;
    tempfile::NamedTempFile::new_in(there)?.close()
}

fn amount(amount: Amount) -> String {
    let plural = if amount.files == 1 { "" } else { "s" };
    format!("{} file{plural}, {}", amount.files, size(amount.bytes))
}

/// In decimal units, as the limit is.
fn size(bytes: u64) -> String {
    let mut unit = 1;
    for name in ["B", "kB", "MB", "GB"] {
        if bytes / unit < 1000 || name == "GB" {
            if unit == 1 {
                return format!("{bytes} B");
            }
            let tenths = bytes / (unit / 10);
            return format!("{}.{} {name}", tenths / 10, tenths % 10);
        }
        unit *= 1000;
    }
    unreachable!("GB takes all that is left")
}
