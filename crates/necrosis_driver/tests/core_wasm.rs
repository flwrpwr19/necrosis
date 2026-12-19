use std::{fs, process::Command};

#[test]
fn standalone_wasm_runs_a_scalar_filter() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("Necrosis.toml"),
        "[project]\nname = \"filter\"\n[native]\nsources = [\"not-on-this-platform.c\"]\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("src/filter.nc"),
        r#"
        rite twice(x: int) -> int { return x * 2; }
        rite main(n: int, enabled: bool) -> int {
            if !enabled { return 0; }
            if n == 0 { return match n { 0 => 15 + " é　".trim().len(), _ => 19, }; }
            if n < 0 { return -9223372036854775808 / n; }
            vessel mut sum = 0;
            for i in 0..n { if i > 2 { sum = sum + twice(i); } }
            return sum;
        }
    "#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "--wasm"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let artifact = dir.path().join("target/wasm/filter.wasm");
    assert!(fs::read(&artifact).unwrap().starts_with(b"\0asm\x01\0\0\0"));
    match Command::new("node").args(["-e", r"
        const { instance } = await WebAssembly.instantiate((await import('node:fs')).readFileSync(process.argv[1]));
        if ('memory' in instance.exports) process.exit(5);
        if (instance.exports.main(6n, 1n) !== 24n) process.exit(1);
        if (instance.exports.main(-1n, 1n) !== -(1n << 63n)) process.exit(2);
        if (instance.exports.main(0n, 1n) !== 17n) process.exit(3);
        if (instance.exports.main(6n, 0n) !== 0n) process.exit(4);
    ", "--input-type=module"]).arg(artifact).status() {
        Ok(status) => assert!(status.success()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn unsupported_native_calls_preserve_the_previous_wasm_module() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("filter.nc");
    let artifact = dir.path().join("target/wasm/filter.wasm");
    fs::create_dir_all(artifact.parent().unwrap()).unwrap();
    fs::write(&artifact, b"previous module").unwrap();
    fs::write(
        source,
        r#"rite main() { io::println("native output".uppercase()); }"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "filter.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("unsupported in standalone WebAssembly")
    );
    assert_eq!(fs::read(artifact).unwrap(), b"previous module");
}

#[test]
fn standalone_wasm_handles_utf8_and_host_output() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("filter.nc"),
        r#"
        rite label(duplicate: bool) -> str {
            if duplicate { return "雪é"; }
            return "other";
        }
        rite main(duplicate: bool) -> int {
            vessel text = label(duplicate);
            if text == "雪é" {
                io::println(text);
                io::println(true);
                io::println(text.len());
                io::eprintln("");
            }
            if text != "雪é" { return 0; }
            return text.len();
        }
        "#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "filter.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    match Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            r"
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            const lines = [];
            const decoder = new TextDecoder();
            let memory;
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]), {
                necrosis: {
                    write_line: (stream, offset, length) => {
                        const bytes = new Uint8Array(memory.buffer, offset >>> 0, length >>> 0);
                        lines.push([stream, decoder.decode(bytes)]);
                    },
                    print_int: n => lines.push(n),
                    print_bool: b => lines.push(b === 1n),
                },
            });
            memory = instance.exports.memory;
            assert.equal(instance.exports.main(0n), 0n);
            assert.deepEqual(lines, []);
            assert.equal(instance.exports.main(1n), 5n);
            assert.deepEqual(lines, [[1, '雪é'], true, 5n, [2, '']]);
        ",
        ])
        .arg(dir.path().join("target/wasm/filter.wasm"))
        .status()
    {
        Ok(status) => assert!(status.success()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn wasm_concatenation_grows_and_reuses_scratch_memory() {
    let dir = tempfile::tempdir().unwrap();
    let repeated = "雪".repeat(14_000);
    let source = r#"
        rite join(a: str, b: str) -> str { return a ++ b; }
        rite main(adjust: int) -> int {
            vessel left = "雪";
            vessel right = join("", "é");
            vessel text = join(" " ++ left, right ++ " ").trim();
            if text != "雪é" || text == "雨é" { return -1; }
            if join("雪", "é") != text { return -2; }
            vessel long = join("LONG", "LONG");
            io::println(long);
            return long.len() + adjust;
        }
    "#
    .replace("LONG", &repeated);
    fs::write(dir.path().join("filter.nc"), source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "filter.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    match Command::new("node")
        .args(["--input-type=module", "-e", r"
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            const output = [];
            let memory;
            let fail = true;
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]), {
                necrosis: {
                    write_line: (_stream, offset, length) => {
                        output.push(new TextDecoder().decode(new Uint8Array(memory.buffer, offset, length)));
                        if (fail) {
                            fail = false;
                            throw new Error('host interrupted output');
                        }
                    },
                },
            });
            memory = instance.exports.memory;
            assert.equal(memory.buffer.byteLength, 65_536);
            assert.throws(() => instance.exports.main(0n), /host interrupted output/);
            assert.equal(memory.buffer.byteLength, 2 * 65_536);
            assert.equal(instance.exports.main(7n), 84_007n);
            assert.equal(memory.buffer.byteLength, 2 * 65_536);
            assert.deepEqual(output, ['雪'.repeat(28_000), '雪'.repeat(28_000)]);
        "])
        .arg(dir.path().join("target/wasm/filter.wasm"))
        .status()
    {
        Ok(status) => assert!(status.success()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn wasm_trims_unicode_and_reports_failed_checks() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("filter.nc"),
        r#"
        rite main(mode: int) -> int {
            vessel text = "　".trim();
            assert_eq(text, "");
            vessel label = " 雪 é💀 ".trim();
            assert_eq(label, "雪 é💀");
            assert_eq("💀".trim(), "💀");
            assert_eq("ZERO_WIDTH_SPACE".trim(), "ZERO_WIDTH_SPACE");
            assert_eq("  label	".trim(), "label");
            if mode == 1 { assert_eq(label, "雨 é💀"); }
            if mode == 2 { panic("bad input"); }
            assert_eq(mode, 0);
            return label.len();
        }
        "#
        .replace("ZERO_WIDTH_SPACE", "\u{200b}"),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "filter.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    match Command::new("node")
        .args(["--input-type=module", "-e", r"
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            const output = [];
            let memory;
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]), {
                necrosis: {
                    write_line: (stream, offset, length) => {
                        output.push([stream, new TextDecoder().decode(new Uint8Array(memory.buffer, offset, length))]);
                    },
                },
            });
            memory = instance.exports.memory;
            assert.equal(instance.exports.main(0n), 10n);
            assert.throws(() => instance.exports.main(1n), WebAssembly.RuntimeError);
            assert.throws(() => instance.exports.main(3n), WebAssembly.RuntimeError);
            assert.deepEqual(output, []);
            assert.throws(() => instance.exports.main(2n), WebAssembly.RuntimeError);
            assert.deepEqual(output, [[2, 'bad input']]);
            assert.equal(instance.exports.main(0n), 10n);
            assert.equal(memory.buffer.byteLength, 65_536);
        "])
        .arg(dir.path().join("target/wasm/filter.wasm"))
        .status()
    {
        Ok(status) => assert!(status.success()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("{error}"),
    }
}
