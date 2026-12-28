use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use necrosis_cache::{clear_packages, package_usage, prune_packages, Amount, Store};

const MINUTE: Duration = Duration::from_secs(60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The files in the folders named by two hexadecimal digits.
fn entries(store: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in fs::read_dir(store).into_iter().flatten() {
        let folder = folder.unwrap();
        let name = folder.file_name().into_string().unwrap();
        if name.len() == 2 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            for file in fs::read_dir(folder.path()).unwrap() {
                found.push(file.unwrap().path());
            }
        }
    }
    found
}

/// Sets the time of a file or a folder.
fn set_time(path: &Path, time: SystemTime) {
    File::open(path).unwrap().set_modified(time).unwrap();
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Puts `count` entries of 1,000 bytes, each a day older than the next, and
/// gives their paths, the oldest first.
fn aged(store: &Store, folder: &Path, count: u32) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for index in 0..count {
        store.put(index.to_string().as_bytes(), &[7; 1000]);
        let new = entries(folder)
            .into_iter()
            .find(|path| !paths.contains(path))
            .unwrap();
        paths.push(new);
    }
    for (path, age) in paths.iter().zip((1..=count).rev()) {
        set_time(path, SystemTime::now() - DAY * age);
    }
    paths
}

#[test]
fn prunes_the_oldest_down_to_85_percent() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    let paths = aged(&store, folder.path(), 10);
    let before = store.usage().unwrap();
    assert_eq!(before.files, 10);

    let removed = store.prune(5_000, false).result().unwrap();

    let after = store.usage().unwrap();
    assert!(after.bytes <= 4_250, "{after:?}");
    assert_eq!(after.files, 4);
    assert!(paths[9].exists(), "the youngest is gone");
    assert!(!paths[0].exists(), "the oldest is still there");
    assert_eq!(removed.files, before.files - after.files);
    assert_eq!(removed.bytes, before.bytes - after.bytes);
}

#[test]
fn below_the_limit_nothing_goes() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    aged(&store, folder.path(), 3);
    let before = store.usage().unwrap();
    assert_eq!(
        store.prune(before.bytes, false).result().unwrap(),
        Amount::default()
    );
    assert_eq!(store.usage().unwrap(), before);
}

#[test]
fn a_dry_run_removes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    aged(&store, folder.path(), 10);
    let old = folder.path().join("tmp/.tmpold");
    write(&old, "left");
    set_time(&old, SystemTime::now() - DAY * 2);
    let before = store.usage().unwrap();

    let would = store.prune(5_000, true).result().unwrap();

    assert_eq!(store.usage().unwrap(), before);
    assert!(old.exists());
    assert_eq!(store.prune(5_000, false).result().unwrap(), would);
}

#[test]
fn removes_old_temporary_files() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    let tmp = folder.path().join("tmp");
    let [old, young, other] = [".tmpold", ".tmpyoung", "notes"].map(|name| tmp.join(name));
    for (path, age) in [(&old, DAY * 2), (&young, MINUTE), (&other, DAY * 2)] {
        write(path, "left");
        set_time(path, SystemTime::now() - age);
    }
    let removed = store.prune(u64::MAX, false).result().unwrap();
    assert_eq!(removed, Amount { files: 1, bytes: 4 });
    assert!(!old.exists());
    assert!(young.exists());
    assert!(other.exists(), "a file that is not ours");
}

#[test]
fn prunes_by_itself_once_a_day() {
    let folder = tempfile::tempdir().unwrap();
    Store::at(folder.path().to_path_buf()).put(b"old", b"content");
    let store = Store::at(folder.path().to_path_buf()).limited(Some(1));
    let stamp = folder.path().join("last-prune");
    set_time(&stamp, SystemTime::now() - DAY * 2);

    store.put(b"new", b"content");
    assert_eq!(entries(folder.path()), Vec::<PathBuf>::new());

    store.put(b"next", b"content");
    assert_eq!(store.get(b"next"), Some(b"content".to_vec()));
}

#[test]
fn a_time_in_the_future_does_not_stop_pruning() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf()).limited(Some(1));
    let stamp = folder.path().join("last-prune");
    write(&stamp, "");
    set_time(&stamp, SystemTime::now() + DAY * 30);

    store.put(b"key", b"content");

    assert_eq!(entries(folder.path()), Vec::<PathBuf>::new());
    let time = fs::metadata(&stamp).unwrap().modified().unwrap();
    assert!(time <= SystemTime::now() + MINUTE);
}

#[test]
fn without_a_limit_entries_stay() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf()).limited(None);
    let old = folder.path().join("tmp/.tmpold");
    write(&old, "left");
    set_time(&old, SystemTime::now() - DAY * 2);
    store.put(b"key", b"content");
    assert_eq!(entries(folder.path()).len(), 1);
    assert!(!old.exists());
}

#[test]
fn clear_removes_what_we_made_and_nothing_else() {
    let folder = tempfile::tempdir().unwrap();
    let v1 = folder.path().join("v1");
    let store = Store::at(v1.clone());
    aged(&store, &v1, 3);
    write(&v1.join("tmp/.tmpyoung"), "left");
    let usage = store.usage().unwrap();
    // Not the form of an entry: a short name, and a name of another folder.
    let others = [v1.join("ab/notes"), v1.join("ab/cd00000000000000")];
    for other in &others {
        write(other, "theirs");
    }
    assert_eq!(store.usage().unwrap(), usage);

    let removed = store.clear().result().unwrap();

    assert_eq!(removed.files, usage.files + 1);
    assert_eq!(removed.bytes, usage.bytes + 4);
    assert_eq!(store.usage().unwrap(), Amount::default());
    assert!(others.iter().all(|other| other.exists()));
    assert!(!v1.join("tmp").exists());
    assert!(!v1.join("last-prune").exists());
}

#[test]
fn a_missing_store_is_empty_and_is_not_made() {
    let folder = tempfile::tempdir().unwrap();
    let v1 = folder.path().join("v1");
    let store = Store::at(v1.clone());
    assert_eq!(store.usage().unwrap(), Amount::default());
    assert_eq!(store.prune(1, false).result().unwrap(), Amount::default());
    assert_eq!(store.clear().result().unwrap(), Amount::default());
    assert!(!v1.exists());
}

#[test]
fn two_pruners_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    aged(&store, folder.path(), 200);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| store.prune(1, false).result().unwrap());
        }
    });
    assert_eq!(store.usage().unwrap(), Amount::default());
}

#[test]
fn packages_are_only_what_we_made() {
    let folder = tempfile::tempdir().unwrap();
    let pkg = folder.path().join("pkg");
    let revision = pkg.join("a".repeat(40));
    let file = revision.join("src/lib.nc");
    write(&file, "text");
    let mut permissions = fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions).unwrap();
    let [old, young] = [".tmpold", ".tmpyoung"].map(|name| pkg.join(name));
    write(&old.join("file"), "left");
    write(&young.join("file"), "left");
    set_time(&old, SystemTime::now() - DAY * 2);
    let other = pkg.join("notes/file");
    write(&other, "theirs");
    write(&pkg.join("publish.lock"), "");

    let used = package_usage(&pkg).unwrap();
    assert_eq!(used, Amount { files: 1, bytes: 4 });

    let left = Amount { files: 1, bytes: 4 };
    assert_eq!(prune_packages(&pkg, true).result().unwrap(), left);
    assert!(old.exists());
    assert_eq!(prune_packages(&pkg, false).result().unwrap(), left);
    assert!(!old.exists() && young.exists() && revision.exists());

    assert_eq!(
        clear_packages(&pkg).result().unwrap(),
        Amount { files: 2, bytes: 8 }
    );
    assert!(!revision.exists() && !young.exists());
    assert!(!pkg.join("publish.lock").exists());
    assert!(other.exists(), "a file that is not ours");
}

/// What is outside the cache, in the form of entries, temporary files and packages.
#[cfg(unix)]
fn outside(folder: &Path) -> Vec<PathBuf> {
    let files = [
        "ab/ab00000000000000".to_owned(),
        "tmp/.tmpfile".to_owned(),
        ".tmpfile".to_owned(),
        "ab00000000000000".to_owned(),
        "last-prune".to_owned(),
        "publish.lock".to_owned(),
        format!("{}/file", "a".repeat(40)),
    ]
    .map(|name| folder.join(name));
    for file in &files {
        write(file, "theirs");
        set_time(file, SystemTime::now() - DAY * 2);
    }
    files.to_vec()
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed() {
    use std::os::unix::fs::symlink;

    let folder = tempfile::tempdir().unwrap();
    let theirs = folder.path().join("theirs");
    let files = outside(&theirs);
    let revision = "b".repeat(40);
    // Every place where a folder or file of ours could be a link instead.
    let cases: [(&str, PathBuf); 8] = [
        ("v1", theirs.clone()),
        ("v1/tmp", theirs.join("tmp")),
        ("v1/ab", theirs.join("ab")),
        ("v1/ab/ab00000000000000", theirs.join("ab/ab00000000000000")),
        ("v1/last-prune", theirs.join("last-prune")),
        ("pkg", theirs.clone()),
        (&format!("pkg/{revision}"), theirs.clone()),
        ("pkg/.tmplink", theirs.clone()),
    ];
    for (index, (name, target)) in cases.iter().enumerate() {
        let cache = folder.path().join(index.to_string());
        let link = cache.join(name);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(target, &link).unwrap();
        let store = Store::at(cache.join("v1")).limited(Some(1));
        let pkg = cache.join("pkg");

        store.put(b"key", b"content");
        store.prune(1, false).result().unwrap();
        prune_packages(&pkg, false).result().unwrap();
        store.clear().result().unwrap();
        clear_packages(&pkg).result().unwrap();

        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            assert_eq!(text, "theirs", "{name}: {}", file.display());
            let age = fs::metadata(file).unwrap().modified().unwrap().elapsed();
            assert!(age.unwrap() > DAY, "{name}: {}", file.display());
        }
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Gives every folder below it its mode back, also one that was moved, so that
/// the temporary folder can be removed.
#[cfg(unix)]
struct Unlock(PathBuf);

#[cfg(unix)]
impl Drop for Unlock {
    fn drop(&mut self) {
        fn open(folder: &Path) {
            set_mode(folder, 0o700);
            for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
                if entry.file_type().unwrap().is_dir() {
                    open(&entry.path());
                }
            }
        }
        open(&self.0);
    }
}

/// An unreadable folder, and one whose files cannot be removed.
#[cfg(unix)]
#[test]
fn an_item_that_cannot_be_removed_does_not_stop_the_limit() {
    for mode in [0, 0o500] {
        let folder = tempfile::tempdir().unwrap();
        let _unlock = Unlock(folder.path().to_path_buf());
        let store = Store::at(folder.path().to_path_buf());
        let paths = aged(&store, folder.path(), 10);
        // That of the oldest entry, which pruning meets first.
        let locked = paths[0].parent().unwrap();
        assert_ne!(paths[9].parent().unwrap(), locked);
        set_mode(locked, mode);
        let named = |error: Option<std::io::Error>| {
            let message = error.expect("no error").to_string();
            assert!(message.contains(locked.to_str().unwrap()), "{message}");
        };
        let before = store.usage().unwrap();

        let removal = store.prune(5_000, false);

        named(removal.error);
        let after = store.usage().unwrap();
        assert!(after.bytes <= 4_250, "{mode:o}: {after:?}");
        assert!(paths[9].exists(), "the youngest is gone");
        assert_eq!(removal.amount.files, before.files - after.files);
        assert_eq!(removal.amount.bytes, before.bytes - after.bytes);

        let stamp = folder.path().join("last-prune");
        set_time(&stamp, SystemTime::now() - DAY * 2);
        let limited = Store::at(folder.path().to_path_buf()).limited(Some(1));
        limited.put(b"9", &[7; 1000]);
        assert!(!paths[9].exists(), "{mode:o}: put did not prune");

        store.put(b"9", &[7; 1000]);
        named(store.clear().error);
        assert!(!paths[9].exists(), "{mode:o}: clear left the others");
        set_mode(locked, 0o700);
        assert!(paths[0].exists());
    }
}

#[cfg(unix)]
#[test]
fn a_temporary_file_that_cannot_be_removed_does_not_stop_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let _unlock = Unlock(folder.path().to_path_buf());
    let store = Store::at(folder.path().to_path_buf());
    let paths = aged(&store, folder.path(), 3);
    let old = folder.path().join("tmp/.tmpold");
    write(&old, "left");
    set_time(&old, SystemTime::now() - DAY * 2);
    set_mode(old.parent().unwrap(), 0o500);

    for clear in [false, true] {
        let removal = if clear {
            store.clear()
        } else {
            store.prune(1, false)
        };
        let message = removal.error.expect("no error").to_string();
        assert!(message.contains(old.to_str().unwrap()), "{message}");
        assert!(paths.iter().all(|path| !path.exists()));
        assert!(old.exists());
    }
}

#[cfg(unix)]
#[test]
fn a_package_that_cannot_be_removed_does_not_stop_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let _unlock = Unlock(folder.path().to_path_buf());
    let pkg = folder.path().join("pkg");
    let revisions = ["a", "b", "c", "d", "e"].map(|digit| pkg.join(digit.repeat(40)));
    let downloads = [".tmpone", ".tmptwo", ".tmpthree"].map(|name| pkg.join(name));
    for package in revisions.iter().chain(&downloads) {
        write(&package.join("file"), "text");
    }
    for download in &downloads {
        set_time(download, SystemTime::now() - DAY * 2);
    }
    set_mode(&downloads[1], 0o500);
    let named = |error: Option<std::io::Error>, path: &Path| {
        let message = error.expect("no error").to_string();
        assert!(message.contains(path.to_str().unwrap()), "{message}");
    };

    let pruned = prune_packages(&pkg, false);
    named(pruned.error, &downloads[1]);
    assert_eq!(pruned.amount, Amount { files: 2, bytes: 8 });
    assert!(!downloads[0].exists() && !downloads[2].exists());
    assert!(downloads[1].join("file").exists());

    set_mode(&downloads[1], 0o700);
    set_mode(&revisions[2], 0o500);
    let cleared = clear_packages(&pkg);
    named(cleared.error, &revisions[2]);
    assert_eq!(
        cleared.amount,
        Amount {
            files: 5,
            bytes: 20
        }
    );
    // Only the package that stayed, as it was.
    let left: Vec<_> = fs::read_dir(&pkg)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left, [revisions[2].clone()]);
    assert!(revisions[2].join("file").exists());

    set_mode(&revisions[2], 0);
    assert_eq!(package_usage(&pkg).unwrap(), Amount::default());
}

/// A download works on its folder by its path, and must not find a part of it.
#[cfg(unix)]
#[test]
fn a_package_folder_goes_in_one_step_even_if_not_all_of_it_can_go() {
    let folder = tempfile::tempdir().unwrap();
    let _unlock = Unlock(folder.path().to_path_buf());
    let pkg = folder.path().join("pkg");
    let folders = [".tmpfetch".to_owned(), "a".repeat(40)].map(|name| pkg.join(name));
    for package in &folders {
        write(&package.join("file"), "text");
        write(&package.join("locked/file"), "text");
        set_mode(&package.join("locked"), 0o500);
    }

    let cleared = clear_packages(&pkg);

    assert!(cleared.error.is_none(), "{:?}", cleared.error);
    for package in &folders {
        assert!(!package.exists(), "{}", package.display());
        // As `seal` writes its list, which must fail now.
        assert!(fs::write(package.join(".necrosis-files"), "").is_err());
    }
    // What is left has a name that `prune` takes later.
    for entry in fs::read_dir(&pkg).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(name.starts_with(".tmp"), "{name}");
    }
}

/// Watches a folder while it is removed: it is all there or not there.
#[test]
fn a_package_folder_is_never_seen_half_removed() {
    const FILES: usize = 4_000;
    let folder = tempfile::tempdir().unwrap();
    let pkg = folder.path().join("pkg");
    let download = pkg.join(".tmpfetch");
    for index in 0..FILES {
        write(&download.join(index.to_string()), "");
    }
    thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            while let Ok(files) = fs::read_dir(&download) {
                if files.count() < FILES {
                    assert!(!download.exists(), "a part of the folder was there");
                    break;
                }
            }
        });
        clear_packages(&pkg).result().unwrap();
        watcher.join().unwrap();
    });
}
