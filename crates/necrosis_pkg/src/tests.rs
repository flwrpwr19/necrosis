use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use tempfile::tempdir;

use crate::{git::checkout, Operation, Package, Result};

/// The public functions, each with a cache folder of the test's own.
struct Cache(Option<PathBuf>);

impl Cache {
    fn at(folder: &Path) -> Cache {
        Cache(Some(folder.join("cache")))
    }

    fn project(&self, root: &Path, op: &Operation) -> Result<Vec<Package>> {
        crate::project(&|| Ok(self.0.clone()), root, op)
    }

    fn add(&self, root: &Path, source: &str, req: Option<&str>) -> Result<Vec<Package>> {
        self.project(root, &Operation::Add { source, req })
    }

    fn remove(&self, root: &Path, name: &str) -> Result<Vec<Package>> {
        self.project(root, &Operation::Remove(name))
    }

    fn update(&self, root: &Path) -> Result<Vec<Package>> {
        self.project(root, &Operation::Update)
    }

    fn resolve(&self, root: &Path) -> Result<Vec<Package>> {
        self.project(root, &Operation::Resolve { dev: false })
    }

    fn resolve_for_tests(&self, root: &Path) -> Result<Vec<Package>> {
        self.project(root, &Operation::Resolve { dev: true })
    }

    fn resolve_cached(&self, root: &Path, include_dev: bool) -> Result<Vec<Package>> {
        crate::cached(&|| Ok(self.0.clone()), root, include_dev)
    }
}

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(path)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "tag.gpgSign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn release(dir: &Path, name: &str, version: &str, dependencies: &str) {
    if !dir.exists() {
        fs::create_dir(dir).unwrap();
        git(dir, &["init", "-q"]);
    }
    fs::write(
        dir.join("Necrosis.toml"),
        format!(
            "[project]\nname = '{name}'\nversion = '{version}'\n[dependencies]\n{dependencies}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.nc"), "").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", version]);
    git(dir, &["tag", "-a", &format!("v{version}"), "-m", version]);
}

#[test]
fn lifecycle_pins_offline_and_updates_within_range() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let app = temp.path().join("app");
    fs::create_dir(&app).unwrap();
    let manifest = app.join("Necrosis.toml");
    fs::write(
        &manifest,
        "# preserve this comment\n[project]\nname = 'app'\n",
    )
    .unwrap();
    let repo = temp.path().join("dep");
    release(&repo, "dep", "1.0.0", "");
    let installed = cache.add(&app, "../dep", None).unwrap();
    assert_eq!(installed[0].version, "1.0.0");
    assert!(installed[0].root.join("src/lib.nc").is_file());
    assert!(fs::read_to_string(&manifest)
        .unwrap()
        .contains("# preserve this comment"));
    let hidden = temp.path().join("hidden");
    fs::rename(&repo, &hidden).unwrap();
    assert_eq!(cache.resolve(&app).unwrap(), installed);
    fs::rename(hidden, &repo).unwrap();
    release(&repo, "dep", "1.2.0", "");
    release(&repo, "dep", "2.0.0", "");
    let updated = cache.update(&app).unwrap();
    assert_eq!(updated[0].version, "1.2.0");
    let before = fs::read_to_string(&manifest).unwrap();
    let lock = fs::read_to_string(app.join("Necrosis.lock")).unwrap();
    assert!(cache.add(&app, "../dep", Some("3")).is_err());
    assert_eq!(fs::read_to_string(&manifest).unwrap(), before);
    assert_eq!(fs::read_to_string(app.join("Necrosis.lock")).unwrap(), lock);
    assert!(cache.remove(&app, "dep").unwrap().is_empty());
    assert!(cache.resolve(&app).unwrap().is_empty());
}

#[test]
fn backtracks_across_transitive_constraints_and_includes_dev_on_request() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let root = temp.path();
    let utils = root.join("utils");
    release(&utils, "utils", "1.0.0", "");
    release(&utils, "utils", "2.0.0", "");
    let lib = root.join("lib");
    release(
        &lib,
        "lib",
        "1.0.0",
        "utils = { git = '../utils', version = '1' }",
    );
    release(
        &lib,
        "lib",
        "1.1.0",
        "utils = { git = '../utils', version = '2' }",
    );
    release(&root.join("mock"), "mock", "0.1.0", "");
    fs::write(root.join("Necrosis.toml"), "[dependencies]\nlib = { git = 'lib', version = '1' }\nutils = { git = 'utils', version = '1' }\n[dev-dependencies]\nmock = { git = 'mock' }").unwrap();
    let runtime = cache.resolve(root).unwrap();
    assert_eq!(runtime.len(), 2);
    assert_eq!(runtime[0].name, "lib");
    assert_eq!(runtime[0].version, "1.0.0");
    let all = cache.resolve_for_tests(root).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(cache.resolve(root).unwrap(), runtime);
    let lock = fs::read_to_string(root.join("Necrosis.lock")).unwrap();
    assert_eq!(cache.resolve_cached(root, false).unwrap(), runtime);
    assert_eq!(cache.resolve_cached(root, true).unwrap(), all);
    assert_eq!(
        fs::read_to_string(root.join("Necrosis.lock")).unwrap(),
        lock
    );
    let manifest = root.join("Necrosis.toml");
    let edited = fs::read_to_string(&manifest).unwrap().replace(
        "lib = { git = 'lib', version = '1' }",
        "lib = { git = 'lib', version = '2' }",
    );
    fs::write(manifest, edited).unwrap();
    assert!(cache
        .resolve_cached(root, false)
        .unwrap_err()
        .contains("no compatible locked revision for lib"));
    assert_eq!(
        fs::read_to_string(root.join("Necrosis.lock")).unwrap(),
        lock
    );
}

#[test]
fn rejects_invalid_ranges_and_unsafe_sources_before_editing() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let root = temp.path();
    let manifest = root.join("Necrosis.toml");
    fs::write(&manifest, "[dependencies]\n").unwrap();
    assert!(cache.add(root, "ext::forbidden", None).is_err());
    assert!(cache.add(root, "gh:../dep", None).is_err());
    assert!(cache.add(root, "../dep", Some("??")).is_err());
    assert_eq!(fs::read_to_string(manifest).unwrap(), "[dependencies]\n");
    assert!(!root.join("Necrosis.lock").exists());
}

#[test]
fn relocating_a_project_keeps_pins_and_changing_origin_replaces_them() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let workspace = temp.path().join("workspace");
    let app = workspace.join("app");
    fs::create_dir_all(&app).unwrap();
    let repo = workspace.join("dep");
    release(&repo, "dep", "1.0.0", "");
    fs::write(app.join("Necrosis.toml"), "[dependencies]\n").unwrap();
    let old = cache.add(&app, "../dep", Some("1")).unwrap();
    release(&repo, "dep", "1.1.0", "");
    fs::remove_dir_all(app.join("target")).unwrap();
    let moved = temp.path().join("moved");
    fs::rename(workspace, &moved).unwrap();
    let app = moved.join("app");
    assert_eq!(cache.resolve(&app).unwrap()[0].rev, old[0].rev);
    let replacement = moved.join("replacement");
    release(&replacement, "dep", "1.2.0", "");
    fs::write(
        app.join("Necrosis.toml"),
        "[dependencies]\ndep = { git = '../replacement', version = '1' }\n",
    )
    .unwrap();
    assert_eq!(cache.resolve(&app).unwrap()[0].version, "1.2.0");
}

#[cfg(unix)]
#[test]
fn rejects_package_symlinks_before_checkout() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let root = temp.path();
    let repo = root.join("dep");
    release(&repo, "dep", "1.0.0", "");
    std::os::unix::fs::symlink("../../outside", repo.join("linked")).unwrap();
    fs::write(
        repo.join("Necrosis.toml"),
        "[project]\nname='dep'\nversion='2.0.0'\n",
    )
    .unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "link"]);
    git(&repo, &["tag", "v2.0.0"]);
    fs::write(root.join("Necrosis.toml"), "[dependencies]\n").unwrap();
    assert!(cache
        .add(root, "./dep", Some("2"))
        .unwrap_err()
        .contains("symlink"));
    assert!(!root.join("Necrosis.lock").exists());
}

/// A project named `name` below `dir` that depends on the repository `dep`.
fn consumer(dir: &Path, name: &str) -> PathBuf {
    let app = dir.join(name);
    fs::create_dir(&app).unwrap();
    fs::write(
        app.join("Necrosis.toml"),
        "[dependencies]\ndep = { git = '../dep', version = '1' }\n",
    )
    .unwrap();
    app
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The revision that the tag `v1.0.0` of the repository names.
fn released(repo: &Path) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args(["rev-parse", "v1.0.0^{commit}"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn two_projects_share_a_checkout() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let repo = temp.path().join("dep");
    release(&repo, "dep", "1.0.0", "");
    let first = consumer(temp.path(), "first");
    let installed = cache.resolve(&first).unwrap();
    let second = consumer(temp.path(), "second");
    fs::copy(first.join("Necrosis.lock"), second.join("Necrosis.lock")).unwrap();
    fs::remove_dir_all(&repo).unwrap();
    assert_eq!(cache.resolve(&second).unwrap(), installed);
    assert_eq!(cache.resolve_cached(&second, false).unwrap(), installed);
    let shared = temp.path().join("cache/pkg");
    assert_eq!(
        names(&shared),
        [installed[0].rev.clone(), "publish.lock".into()]
    );
    for app in [first, second] {
        assert!(!app
            .join("target/necrosis/pkg")
            .join(&installed[0].rev)
            .exists());
    }
}

#[test]
fn losing_the_race_for_a_checkout_is_no_error() {
    let temp = tempdir().unwrap();
    let repo = temp.path().canonicalize().unwrap().join("dep");
    release(&repo, "dep", "1.0.0", "");
    let rev = released(&repo);
    let cache = temp.path().join("cache");
    fs::create_dir(&cache).unwrap();
    let source = repo.to_str().unwrap();
    // Each thread must miss the checkout before any of them has made it.
    let start = std::sync::Barrier::new(4);
    let paths: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    checkout(&cache, source, &rev)
                })
            })
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    });
    for path in paths {
        assert_eq!(path, Ok(cache.join(&rev)));
    }
    assert_eq!(names(&cache), [rev, "publish.lock".into()]);
}

#[cfg(unix)]
#[test]
fn files_of_a_checkout_are_read_only() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode();
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    let installed = cache.resolve(&consumer(temp.path(), "app")).unwrap();
    let root = &installed[0].root;
    for file in ["Necrosis.toml", "src/lib.nc"] {
        assert_eq!(mode(&root.join(file)) & 0o222, 0, "{file}");
    }
    let shared = temp.path().join("cache");
    for folder in [&shared, &shared.join("pkg"), root, &root.join("src")] {
        assert_eq!(mode(folder) & 0o777, 0o700, "{}", folder.display());
    }
}

#[test]
fn without_a_cache_folder_packages_stay_in_the_project() {
    let temp = tempdir().unwrap();
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    let file = temp.path().join("file");
    fs::write(&file, "").unwrap();
    // No home folder, and a cache folder that cannot be made.
    for (name, cache) in [("first", Cache(None)), ("second", Cache(Some(file)))] {
        let app = consumer(temp.path(), name);
        let installed = cache.resolve(&app).unwrap();
        let local = app.canonicalize().unwrap().join("target/necrosis/pkg");
        assert_eq!(installed[0].root, local.join(&installed[0].rev));
        assert!(installed[0].root.join("src/lib.nc").is_file());
        assert_eq!(cache.resolve_cached(&app, false).unwrap(), installed);
    }
}

#[cfg(unix)]
#[test]
fn a_cache_that_cannot_be_written_leaves_packages_in_the_project() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    let shared = temp.path().join("cache/pkg");
    fs::create_dir_all(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o500)).unwrap();
    let app = consumer(temp.path(), "app");
    let installed = cache.resolve(&app).unwrap();
    let local = app.canonicalize().unwrap().join("target/necrosis/pkg");
    assert_eq!(installed[0].root, local.join(&installed[0].rev));
    assert_eq!(cache.resolve_cached(&app, false).unwrap(), installed);
}

#[test]
fn an_error_about_the_cache_folder_reaches_the_user() {
    let temp = tempdir().unwrap();
    let app = consumer(temp.path(), "app");
    let relative = || Err(io::Error::other("not an absolute path"));
    let resolved = crate::project(&relative, &app, &Operation::Resolve { dev: false });
    assert_eq!(resolved, Err("not an absolute path".into()));
    let cached = crate::cached(&relative, &app, false);
    assert_eq!(cached, Err("not an absolute path".into()));
}

#[test]
fn reading_the_cache_makes_no_folder() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    let app = consumer(temp.path(), "app");
    assert!(cache.resolve_cached(&app, false).is_err());
    assert!(!temp.path().join("cache").exists());
    assert!(!app.join("target").exists());
}

/// A consumer that has resolved `dep` 1.1.0, with an older release that a
/// solver could turn to instead.
fn pinned(dir: &Path) -> (Cache, PathBuf, Package) {
    let cache = Cache::at(dir);
    release(&dir.join("dep"), "dep", "1.0.0", "");
    release(&dir.join("dep"), "dep", "1.1.0", "");
    let app = consumer(dir, "app");
    let installed = cache.resolve(&app).unwrap().remove(0);
    assert_eq!(installed.version, "1.1.0");
    (cache, app, installed)
}

fn lockfile(app: &Path) -> String {
    fs::read_to_string(app.join("Necrosis.lock")).unwrap()
}

type Damage = fn(&Path);

#[test]
fn a_damaged_checkout_is_fetched_again() {
    let damages: [(&str, Damage); 3] = [
        ("emptied", |root| {
            fs::remove_dir_all(root).unwrap();
            fs::create_dir(root).unwrap();
        }),
        ("a folder is gone", |root| {
            fs::remove_dir_all(root.join("src")).unwrap();
        }),
        ("a file is cut", |root| {
            fs::remove_file(root.join("Necrosis.toml")).unwrap();
            fs::write(root.join("Necrosis.toml"), "[project]\n").unwrap();
        }),
    ];
    for (case, damage) in damages {
        let temp = tempdir().unwrap();
        let (cache, app, installed) = pinned(temp.path());
        let lock = lockfile(&app);
        damage(&installed.root);
        assert_eq!(cache.resolve(&app), Ok(vec![installed.clone()]), "{case}");
        assert_eq!(lockfile(&app), lock, "{case}");
        assert!(installed.root.join("src/lib.nc").is_file(), "{case}");
    }
}

#[test]
fn a_damaged_checkout_that_cannot_be_fetched_is_an_error() {
    let temp = tempdir().unwrap();
    let (cache, app, installed) = pinned(temp.path());
    let lock = lockfile(&app);
    fs::remove_dir_all(installed.root.join("src")).unwrap();
    fs::remove_dir_all(temp.path().join("dep")).unwrap();
    for error in [
        cache.resolve(&app).unwrap_err(),
        cache.resolve_cached(&app, false).unwrap_err(),
    ] {
        let named = format!("dep 1.1.0 ({})", installed.rev);
        assert!(error.contains(&named), "{error}");
        assert_eq!(lockfile(&app), lock);
    }
}

#[cfg(unix)]
#[test]
fn a_locked_dependency_of_a_dependency_is_never_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let utils = temp.path().join("utils");
    release(&utils, "utils", "1.0.0", "");
    release(&utils, "utils", "2.0.0", "");
    let lib = temp.path().join("dep");
    let needs = |version| format!("utils = {{ git = '../utils', version = '{version}' }}");
    release(&lib, "dep", "1.0.0", &needs(1));
    release(&lib, "dep", "1.1.0", &needs(2));
    let app = consumer(temp.path(), "app");
    let installed = cache.resolve(&app).unwrap();
    let lock = lockfile(&app);
    // Damaged, and in a state that no repair and no other folder can mend.
    let shared = &installed[1].root;
    fs::remove_dir_all(shared.join("src")).unwrap();
    fs::set_permissions(shared, fs::Permissions::from_mode(0o500)).unwrap();
    let own = app.join("target/necrosis/pkg").join(&installed[1].rev);
    fs::create_dir(&own).unwrap();
    fs::set_permissions(&own, fs::Permissions::from_mode(0o500)).unwrap();
    let error = cache.resolve(&app).unwrap_err();
    assert!(error.contains("utils 2.0.0"), "{error}");
    assert_eq!(lockfile(&app), lock);
}

#[test]
fn a_locked_release_that_conflicts_still_gives_way() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    let utils = temp.path().join("utils");
    release(&utils, "utils", "1.0.0", "");
    release(&utils, "utils", "2.0.0", "");
    let lib = temp.path().join("dep");
    let needs = |version| format!("utils = {{ git = '../utils', version = '{version}' }}");
    release(&lib, "dep", "1.0.0", &needs(2));
    release(&lib, "dep", "1.1.0", &needs(1));
    let app = consumer(temp.path(), "app");
    assert_eq!(cache.resolve(&app).unwrap()[0].version, "1.1.0");
    fs::write(
        app.join("Necrosis.toml"),
        "[dependencies]\ndep = { git = '../dep', version = '1' }\nutils = { git = '../utils', version = '2' }\n",
    )
    .unwrap();
    assert_eq!(cache.resolve(&app).unwrap()[0].version, "1.0.0");
}

#[test]
fn a_failure_inside_the_shared_folder_falls_back_to_the_project() {
    let temp = tempdir().unwrap();
    let cache = Cache::at(temp.path());
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    // The folder can be written, but the checkout cannot be published there.
    fs::create_dir_all(temp.path().join("cache/pkg/publish.lock")).unwrap();
    let app = consumer(temp.path(), "app");
    let installed = cache.resolve(&app).unwrap();
    let local = app.canonicalize().unwrap().join("target/necrosis/pkg");
    assert_eq!(installed[0].root, local.join(&installed[0].rev));
    assert_eq!(cache.resolve_cached(&app, false).unwrap(), installed);
}

#[cfg(unix)]
#[test]
fn a_repair_that_fails_falls_back_to_the_project() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempdir().unwrap();
    let (cache, app, installed) = pinned(temp.path());
    fs::remove_dir_all(installed.root.join("src")).unwrap();
    fs::set_permissions(&installed.root, fs::Permissions::from_mode(0o500)).unwrap();
    let repaired = cache.resolve(&app).unwrap();
    let local = app.canonicalize().unwrap().join("target/necrosis/pkg");
    assert_eq!(repaired[0].root, local.join(&installed.rev));
    assert_eq!(cache.resolve_cached(&app, false).unwrap(), repaired);
}

#[test]
fn reading_finds_a_checkout_in_the_project() {
    let temp = tempdir().unwrap();
    release(&temp.path().join("dep"), "dep", "1.0.0", "");
    let app = consumer(temp.path(), "app");
    let installed = Cache(None).resolve(&app).unwrap();
    fs::create_dir_all(temp.path().join("cache/pkg")).unwrap();
    let cache = Cache::at(temp.path());
    assert_eq!(cache.resolve_cached(&app, false), Ok(installed.clone()));
    assert_eq!(cache.resolve(&app), Ok(installed));
    assert!(names(&temp.path().join("cache/pkg")).is_empty());
}

#[cfg(unix)]
#[test]
fn a_checkout_in_a_cache_that_cannot_be_written_is_used() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempdir().unwrap();
    let (cache, app, installed) = pinned(temp.path());
    fs::remove_dir_all(temp.path().join("dep")).unwrap();
    let shared = temp.path().join("cache/pkg");
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(
        cache.resolve_cached(&app, false),
        Ok(vec![installed.clone()])
    );
    assert_eq!(cache.resolve(&app), Ok(vec![installed]));
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn two_repairs_at_once_both_succeed() {
    let temp = tempdir().unwrap();
    let repo = temp.path().canonicalize().unwrap().join("dep");
    release(&repo, "dep", "1.0.0", "");
    let rev = released(&repo);
    let cache = temp.path().join("cache");
    fs::create_dir(&cache).unwrap();
    let source = repo.to_str().unwrap();
    let root = checkout(&cache, source, &rev).unwrap();
    fs::remove_dir_all(root.join("src")).unwrap();
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let repair = || {
            start.wait();
            checkout(&cache, source, &rev)
        };
        for thread in [scope.spawn(repair), scope.spawn(repair)] {
            assert_eq!(thread.join().unwrap(), Ok(root.clone()));
        }
    });
    assert!(root.join("src/lib.nc").is_file());
    assert_eq!(names(&cache), [rev, "publish.lock".into()]);
}

#[test]
fn a_package_cannot_bring_its_own_list_of_files() {
    let temp = tempdir().unwrap();
    let repo = temp.path().join("dep");
    release(&repo, "dep", "1.0.0", "");
    fs::write(repo.join(".necrosis-files"), "0\0").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "list"]);
    git(&repo, &["tag", "v1.1.0"]);
    fs::write(
        repo.join("Necrosis.toml"),
        "[project]\nname = 'dep'\nversion = '1.1.0'\n",
    )
    .unwrap();
    git(&repo, &["commit", "-qam", "version"]);
    git(&repo, &["tag", "-f", "v1.1.0"]);
    let cache = temp.path().join("cache");
    fs::create_dir(&cache).unwrap();
    let repo = repo.canonicalize().unwrap();
    let output = Command::new("git")
        .current_dir(&repo)
        .args(["rev-parse", "v1.1.0^{commit}"])
        .output()
        .unwrap();
    let rev = String::from_utf8(output.stdout).unwrap();
    let error = checkout(&cache, repo.to_str().unwrap(), rev.trim()).unwrap_err();
    assert!(error.contains(".necrosis-files"), "{error}");
}
