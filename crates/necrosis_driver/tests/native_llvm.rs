#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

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
    let cache = root.path().join("cache");
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root.path())
        .env("NECROSIS_CACHE_DIR", &cache)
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
    let entries = cache_folder::entries(&cache).len();
    assert_eq!(entries, 6, "two tomes and four parts of the runtime");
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

fn release(root: &std::path::Path, command: &str) -> std::process::Output {
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root)
        .env("NECROSIS_DEBUG_LEAKS", "1")
        .args([command, "--release", "--backend", "llvm"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn llvm_release_inlines_the_runtime() {
    if std::env::var_os("NECROSIS_TEST_LLVM").is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(
        root.path().join("Necrosis.toml"),
        "[project]\nname = 'sum'\n",
    )
    .unwrap();
    fs::write(
        root.path().join("src/main.nc"),
        r"
        graft std::collections::Vec;
        rite main() {
            vessel mut values: Vec[int] = Vec::new();
            for n in 0..100 { values.push(n); }
            vessel mut sum = 0;
            for i in 0..values.len() { sum = sum + values[i]; }
            io::println(sum);
        }
    ",
    )
    .unwrap();
    assert_eq!(release(root.path(), "run").stdout, b"4950\n");
    let code = Command::new("objdump")
        .args(["-d", "--no-show-raw-insn"])
        .arg(root.path().join("target/release/sum"))
        .output()
        .unwrap();
    let code = String::from_utf8(code.stdout).unwrap();
    let entry = code
        .split_once("necrosis_entry>:")
        .map_or_else(|| code.split_once("<_main>:").unwrap().1, |(_, code)| code)
        .split("\n\n")
        .next()
        .unwrap();
    assert!(!entry.contains("necrosis_rt_vec_index"), "{entry}");
}

#[test]
fn llvm_release_shows_an_edit_in_one_tome() {
    if std::env::var_os("NECROSIS_TEST_LLVM").is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("main.nc"),
        "graft number::number; rite main() { io::println(number(1)); }",
    )
    .unwrap();
    let cache = root.path().join("cache");
    let run = || {
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(root.path())
            .env("NECROSIS_CACHE_DIR", &cache)
            .args(["run", "--release", "--backend", "llvm"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        output.stdout
    };
    let mut compiled = Vec::new();
    for number in ["1", "2", "1"] {
        fs::write(
            src.join("number.nc"),
            // A rite that calls itself is not inlined into `main`.
            format!(
                "expose rite number(n: int) -> int {{
                    if n == 0 {{ return 0; }}
                    return number(n - 1) + {number};
                }}"
            ),
        )
        .unwrap();
        let printed = run();
        assert_eq!(printed, format!("{number}\n").as_bytes());
        let times: Vec<_> = cache_folder::entries(&cache)
            .into_iter()
            .map(|path| (fs::metadata(&path).unwrap().modified().unwrap(), path))
            .collect();
        compiled.push(times);
    }
    // An edit compiles its own tome again, and neither the others nor the runtime. The text
    // from before the edit still has its object.
    let counts: Vec<_> = compiled.iter().map(Vec::len).collect();
    assert_eq!(counts, [6, 7, 7], "{compiled:?}");
    for times in compiled.windows(2) {
        let kept = times[0].iter().all(|entry| times[1].contains(entry));
        assert!(kept, "{compiled:?}");
    }
    // An edit of a rite that is inlined into another tome shows there too.
    for number in ["3", "4"] {
        let source = format!("expose rite number(n: int) -> int {{ return n * {number}; }}");
        fs::write(src.join("number.nc"), source).unwrap();
        let printed = run();
        assert_eq!(printed, format!("{number}\n").as_bytes());
    }
}

#[test]
fn llvm_release_has_one_runtime_with_c_sources() {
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
extern int64_t filled(int64_t);
int64_t twice(int64_t n) { return filled(n) + filled(n); }
",
    )
    .unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(
        root.path().join("src/main.nc"),
        r#"
        graft std::collections::Vec;
        graft std::fmt;
        extern "C" rite twice(n: int) -> int;
        extern "C" rite filled(n: int) -> int {
            vessel mut values: Vec[str] = Vec::new();
            for i in 0..n { values.push(fmt::format("{}", i)); }
            return values.len();
        }
        rite main() { io::println(twice(50)); }
    "#,
    )
    .unwrap();
    let output = release(root.path(), "run");
    assert_eq!(output.stdout, b"100\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn a_loop_that_leaves_its_range_keeps_what_it_did() {
    let root = tempfile::tempdir().unwrap();
    let run = |start: i64, base: i64, arguments: &[&str]| {
        let source = format!(
            "graft std::io;
             graft std::collections::Vec;
             rite fill(cells: &mut Vec[int], start: int, end: int, base: int) {{
                 for i in start..end {{
                     io::println(i);
                     cells[base + i] = i + 10;
                     io::println(cells[base + i]);
                 }}
             }}
             rite main() {{
                 vessel mut cells: Vec[int] = Vec::new();
                 for _ in 0..3 {{ cells.push(0); }}
                 fill(&mut cells, 0, 3, 0);
                 fill(&mut cells, {start}, 4, {base});
                 io::println(999);
             }}"
        );
        fs::write(root.path().join("main.nc"), source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(root.path())
            .args(["run", "main.nc", "--no-color"])
            .args(arguments)
            .output()
            .unwrap();
        let lesion = String::from_utf8(output.stderr).unwrap();
        (output.stdout, lesion, output.status.code())
    };
    let mut backends = vec![&["--release"][..]];
    if std::env::var_os("NECROSIS_TEST_LLVM").is_some() {
        backends.push(&["--release", "--backend", "llvm"]);
    }
    for (start, base, lines) in [
        (0, 0, "0\n10\n1\n11\n2\n12\n3\n"),
        (-1, 0, "-1\n"),
        (1, i64::MAX, "1\n"),
    ] {
        let (printed, _, code) = run(start, base, &[]);
        let expected = format!("0\n10\n1\n11\n2\n12\n{lines}");
        assert_eq!(String::from_utf8(printed).unwrap(), expected);
        for backend in &backends {
            let (printed, lesion, released) = run(start, base, backend);
            assert_eq!(String::from_utf8(printed).unwrap(), expected, "{backend:?}");
            assert!(lesion.contains("lesion: index out of bounds"), "{lesion}");
            assert_eq!(released, code, "{backend:?}");
        }
    }
}
