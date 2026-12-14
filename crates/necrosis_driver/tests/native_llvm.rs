#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

use std::fs;
use std::process::Command;

#[test]
fn llvm_release_links_tomes_and_preserves_wrapping_arithmetic_and_ownership() {
    if std::env::var_os("NECROSIS_TEST_LLVM").is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("math.nc"),
        "expose rite add(a: int, b: int) -> int { return a + b; }",
    )
    .unwrap();
    fs::write(
        src.join("main.nc"),
        r#"
        graft math::add;
        rite main() {
            vessel value = ~"LLVM 🧫";
            io::println(*value);
            io::println(add(9223372036854775807, 1));
        }
    "#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root.path())
        .args(["run", "--release", "--backend", "llvm"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, "LLVM 🧫\n-9223372036854775808\n".as_bytes());
    assert!(output.stderr.is_empty());
    assert!(root.path().join("target/.necrosis-release-llvm").is_dir());
}

#[test]
fn llvm_release_links_both_directions_of_the_c_abi() {
    if std::env::var_os("NECROSIS_TEST_LLVM").is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("Necrosis.toml"),
        "[project]\nname = 'ffi'\n[native]\nsources = ['callback.c']\n",
    )
    .unwrap();
    fs::write(
        root.path().join("callback.c"),
        r"
#include <stdint.h>
extern int64_t fixture_double(int64_t);
long labs(long n) { return fixture_double(n) + 2; }
",
    )
    .unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(
        root.path().join("src/main.nc"),
        r#"
        extern "C" rite labs(n: int) -> int;
        extern "C" rite fixture_double(n: int) -> int { return n * 2; }
        rite main() -> int { io::println(labs(20)); return 7; }
    "#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root.path())
        .args(["run", "--release", "--backend", "llvm"])
        .output()
        .unwrap();
    assert_eq!(
        result.status.code(),
        Some(7),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, b"42\n");
    assert!(result.stderr.is_empty());
}

#[test]
fn llvm_selection_is_release_only_and_a_missing_clang_preserves_the_binary() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.nc"), "rite main() {}").unwrap();
    let cli = env!("CARGO_BIN_EXE_necrosis");
    let bad = Command::new(cli)
        .current_dir(root.path())
        .args(["build", "main.nc", "--backend", "llvm"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--release"));
    let released = Command::new(cli)
        .current_dir(root.path())
        .args(["build", "main.nc", "--release"])
        .output()
        .unwrap();
    assert!(
        released.status.success(),
        "{}",
        String::from_utf8_lossy(&released.stderr)
    );
    let artifact = root.path().join("target/release/main");
    let before = fs::read(&artifact).unwrap();
    let failed = Command::new(cli)
        .current_dir(root.path())
        .env("NECROSIS_CLANG", root.path().join("missing-clang"))
        .args(["build", "main.nc", "--release", "--backend", "llvm"])
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("could not launch Clang"));
    assert_eq!(fs::read(artifact).unwrap(), before);
}
