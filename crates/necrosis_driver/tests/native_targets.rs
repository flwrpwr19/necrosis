#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

use std::{fs, process::Command};

#[test]
fn explicit_host_target_uses_its_own_artifact_directory() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("main.nc"),
        "rite main() -> int { return 42; }",
    )
    .unwrap();
    let target = if cfg!(target_os = "macos") {
        "aarch64-apple-darwin"
    } else {
        "x86_64-unknown-linux-gnu"
    };
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root.path())
        .args(["run", "main.nc", "--target", target])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(42),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(root
        .path()
        .join("target")
        .join(target)
        .join("debug/main")
        .is_file());
    assert!(!root.path().join("target/debug/main").exists());
}

#[test]
fn foreign_run_and_unconfigured_cross_linker_fail_before_building() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.nc"), "rite main() {}").unwrap();
    let target = if cfg!(target_os = "macos") {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-apple-darwin"
    };
    for (subcommand, message) in [("run", "Use build"), ("build", "NECROSIS_TARGET_CC")] {
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .env_remove("NECROSIS_TARGET_CC")
            .current_dir(root.path())
            .args([subcommand, "main.nc", "--target", target])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{output:?}"
        );
    }
    assert!(!root
        .path()
        .join("target")
        .join(target)
        .join("debug/main")
        .exists());
}

#[test]
fn wrong_architecture_from_cross_linker_preserves_the_previous_artifact() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.nc"),
        r#"extern "C" rite callback() -> int; rite main() -> int { return callback(); }"#,
    )
    .unwrap();
    let target = if cfg!(target_os = "macos") {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-apple-darwin"
    };
    let wrapper = root.join("wrong-target-cc");
    fs::write(&wrapper, "#!/bin/sh\nfor argument do output=\"$argument\"; done\nprintf 'wrong target executable' > \"$output\"\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
    let artifact = root.join("target").join(target).join("debug/main");
    fs::create_dir_all(artifact.parent().unwrap()).unwrap();
    fs::write(&artifact, "previous executable").unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .env("NECROSIS_TARGET_CC", &wrapper)
        .current_dir(root)
        .args(["build", "main.nc", "--target", target])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("did not produce"),
        "{result:?}"
    );
    assert_eq!(fs::read(artifact).unwrap(), b"previous executable");
}

#[test]
fn wrong_architecture_runtime_is_rejected_before_it_reaches_the_cache() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();
    let target = if cfg!(target_os = "macos") {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-apple-darwin"
    };
    let wrapper = root.join("wrong-target-cc");
    fs::write(
        &wrapper,
        "#!/bin/sh\nfor argument do output=\"$argument\"; done\nprintf 'wrong target object' > \"$output\"\n",
    ).unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();

    let cache = root.join("cache");
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .env("NECROSIS_TARGET_CC", &wrapper)
        .env("NECROSIS_CACHE_DIR", &cache)
        .current_dir(root)
        .args(["build", "main.nc", "--target", target])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("runtime object"),
        "{result:?}"
    );
    for entry in cache_folder::entries(&cache) {
        let bytes = fs::read(entry).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("wrong target object"));
    }
}
