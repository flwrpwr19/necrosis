use std::{fs, path::Path, process::Command};

use necrosis_pkg::{add, remove, resolve, resolve_cached, resolve_for_tests, update};
use tempfile::tempdir;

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
    let installed = add(&app, "../dep", None).unwrap();
    assert_eq!(installed[0].version, "1.0.0");
    assert!(installed[0].root.join("src/lib.nc").is_file());
    assert!(fs::read_to_string(&manifest)
        .unwrap()
        .contains("# preserve this comment"));
    let hidden = temp.path().join("hidden");
    fs::rename(&repo, &hidden).unwrap();
    assert_eq!(resolve(&app).unwrap(), installed);
    fs::rename(hidden, &repo).unwrap();
    release(&repo, "dep", "1.2.0", "");
    release(&repo, "dep", "2.0.0", "");
    let updated = update(&app).unwrap();
    assert_eq!(updated[0].version, "1.2.0");
    let before = fs::read_to_string(&manifest).unwrap();
    let lock = fs::read_to_string(app.join("Necrosis.lock")).unwrap();
    assert!(add(&app, "../dep", Some("3")).is_err());
    assert_eq!(fs::read_to_string(&manifest).unwrap(), before);
    assert_eq!(fs::read_to_string(app.join("Necrosis.lock")).unwrap(), lock);
    assert!(remove(&app, "dep").unwrap().is_empty());
    assert!(resolve(&app).unwrap().is_empty());
}

#[test]
fn backtracks_across_transitive_constraints_and_includes_dev_on_request() {
    let temp = tempdir().unwrap();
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
    let runtime = resolve(root).unwrap();
    assert_eq!(runtime.len(), 2);
    assert_eq!(runtime[0].name, "lib");
    assert_eq!(runtime[0].version, "1.0.0");
    let all = resolve_for_tests(root).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(resolve(root).unwrap(), runtime);
    let lock = fs::read_to_string(root.join("Necrosis.lock")).unwrap();
    assert_eq!(resolve_cached(root, false).unwrap(), runtime);
    assert_eq!(resolve_cached(root, true).unwrap(), all);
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
    assert!(resolve_cached(root, false)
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
    let root = temp.path();
    let manifest = root.join("Necrosis.toml");
    fs::write(&manifest, "[dependencies]\n").unwrap();
    assert!(add(root, "ext::forbidden", None).is_err());
    assert!(add(root, "gh:../dep", None).is_err());
    assert!(add(root, "../dep", Some("??")).is_err());
    assert_eq!(fs::read_to_string(manifest).unwrap(), "[dependencies]\n");
    assert!(!root.join("Necrosis.lock").exists());
}

#[test]
fn relocating_a_project_keeps_pins_and_changing_origin_replaces_them() {
    let temp = tempdir().unwrap();
    let workspace = temp.path().join("workspace");
    let app = workspace.join("app");
    fs::create_dir_all(&app).unwrap();
    let repo = workspace.join("dep");
    release(&repo, "dep", "1.0.0", "");
    fs::write(app.join("Necrosis.toml"), "[dependencies]\n").unwrap();
    let old = add(&app, "../dep", Some("1")).unwrap();
    release(&repo, "dep", "1.1.0", "");
    fs::remove_dir_all(app.join("target")).unwrap();
    let moved = temp.path().join("moved");
    fs::rename(workspace, &moved).unwrap();
    let app = moved.join("app");
    assert_eq!(resolve(&app).unwrap()[0].rev, old[0].rev);
    let replacement = moved.join("replacement");
    release(&replacement, "dep", "1.2.0", "");
    fs::write(
        app.join("Necrosis.toml"),
        "[dependencies]\ndep = { git = '../replacement', version = '1' }\n",
    )
    .unwrap();
    assert_eq!(resolve(&app).unwrap()[0].version, "1.2.0");
}

#[cfg(unix)]
#[test]
fn rejects_package_symlinks_before_checkout() {
    let temp = tempdir().unwrap();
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
    assert!(add(root, "./dep", Some("2"))
        .unwrap_err()
        .contains("symlink"));
    assert!(!root.join("Necrosis.lock").exists());
}
