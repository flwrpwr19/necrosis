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

    let removed = store.prune(5_000, false).unwrap();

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
    assert_eq!(store.prune(before.bytes, false).unwrap(), Amount::default());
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

    let would = store.prune(5_000, true).unwrap();

    assert_eq!(store.usage().unwrap(), before);
    assert!(old.exists());
    assert_eq!(store.prune(5_000, false).unwrap(), would);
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
    let removed = store.prune(u64::MAX, false).unwrap();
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

    let removed = store.clear().unwrap();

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
    assert_eq!(store.prune(1, false).unwrap(), Amount::default());
    assert_eq!(store.clear().unwrap(), Amount::default());
    assert!(!v1.exists());
}

#[test]
fn two_pruners_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    aged(&store, folder.path(), 200);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| store.prune(1, false).unwrap());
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
    assert_eq!(prune_packages(&pkg, true).unwrap(), left);
    assert!(old.exists());
    assert_eq!(prune_packages(&pkg, false).unwrap(), left);
    assert!(!old.exists() && young.exists() && revision.exists());

    assert_eq!(clear_packages(&pkg).unwrap(), Amount { files: 2, bytes: 8 });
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
        store.prune(1, false).unwrap();
        prune_packages(&pkg, false).unwrap();
        store.clear().unwrap();
        clear_packages(&pkg).unwrap();

        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            assert_eq!(text, "theirs", "{name}: {}", file.display());
            let age = fs::metadata(file).unwrap().modified().unwrap().elapsed();
            assert!(age.unwrap() > DAY, "{name}: {}", file.display());
        }
    }
}
