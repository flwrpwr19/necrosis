use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use necrosis_cache::Store;

/// The files in the folders named by two hexadecimal digits.
fn entries(store: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in fs::read_dir(store).unwrap() {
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

fn only_entry(store: &Path) -> PathBuf {
    let mut found = entries(store);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn keeps_what_was_put() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    assert_eq!(store.get(b"key"), None);
    store.put(b"key", b"content");
    assert_eq!(store.get(b"key"), Some(b"content".to_vec()));
    assert_eq!(store.get(b"other"), None);
}

#[test]
fn a_damaged_entry_is_not_there() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    store.put(b"key", b"content");
    let entry = only_entry(folder.path());
    let whole = fs::read(&entry).unwrap();

    let cut = whole[..whole.len() - 1].to_vec();
    let mut flipped = whole.clone();
    *flipped.last_mut().unwrap() ^= 1;
    for damaged in [cut, flipped, Vec::new()] {
        fs::write(&entry, &damaged).unwrap();
        assert_eq!(store.get(b"key"), None, "{damaged:?}");
        store.put(b"key", b"content");
        assert_eq!(store.get(b"key"), Some(b"content".to_vec()));
    }
}

#[test]
fn an_empty_content_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    store.put(b"key", b"");
    assert_eq!(store.get(b"key"), Some(Vec::new()));
}

#[test]
fn two_writers_do_not_disturb_each_other() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    let content: Vec<u8> = (0..=u8::MAX).cycle().take(1 << 20).collect();
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..50 {
                    store.put(b"key", &content);
                    if let Some(found) = store.get(b"key") {
                        assert!(found == content, "a part of the content came back");
                    }
                }
            });
        }
    });
    assert!(store.get(b"key").as_ref() == Some(&content));
    only_entry(folder.path());
    assert_eq!(fs::read_dir(folder.path().join("tmp")).unwrap().count(), 0);
}

#[test]
fn a_folder_that_cannot_be_written_is_no_error() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    fs::write(&file, b"").unwrap();
    let store = Store::at(file.join("store"));
    store.put(b"key", b"content");
    assert_eq!(store.get(b"key"), None);
}

#[test]
fn a_used_entry_becomes_young_again() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::at(folder.path().to_path_buf());
    store.put(b"key", b"content");
    let entry = only_entry(folder.path());
    let set = |time| {
        let file = File::options().write(true).open(&entry).unwrap();
        file.set_modified(time).unwrap();
    };
    let time = || fs::metadata(&entry).unwrap().modified().unwrap();

    set(SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60));
    assert!(store.get(b"key").is_some());
    assert!(time().elapsed().unwrap() < Duration::from_secs(60));

    set(SystemTime::now() - Duration::from_secs(60 * 60));
    let before = time();
    assert!(store.get(b"key").is_some());
    assert_eq!(time(), before);
}

#[cfg(unix)]
#[test]
fn the_folder_is_only_for_its_user() {
    use std::os::unix::fs::PermissionsExt;

    let folder = tempfile::tempdir().unwrap();
    let new = folder.path().join("new");
    Store::at(new.clone()).put(b"key", b"content");
    let entry = only_entry(&new);
    for made in [new.as_path(), entry.parent().unwrap(), &new.join("tmp")] {
        let mode = fs::metadata(made).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "{}", made.display());
    }
}
