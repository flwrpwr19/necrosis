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
fn standalone_wasm_runs_bit_operators() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("bits.nc"),
        r"
        rite main(a: int, b: int, op: int) -> int {
            return match op { 0 => a & b, 1 => a | b, 2 => a ^ b, 3 => a << b, _ => a >> b, };
        }
    ",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "bits.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let artifact = dir.path().join("target/wasm/bits.wasm");
    match Command::new("node").args(["-e", r"
        const { instance } = await WebAssembly.instantiate((await import('node:fs')).readFileSync(process.argv[1]));
        const low = -(1n << 63n);
        const cases = [[12n, 10n, 0n, 8n], [12n, 10n, 1n, 14n], [12n, 10n, 2n, 6n],
            [1n, 63n, 3n, low], [12n, 64n, 3n, 12n], [low, 63n, 4n, -1n],
            [-5n, 1n, 4n, -3n], [12n, -1n, 4n, 0n]];
        for (const [a, b, op, expected] of cases) {
            if (instance.exports.main(a, b, op) !== expected) process.exit(1);
        }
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
fn wasm_refuses_only_the_conversions_that_the_program_reaches() {
    let dir = tempfile::tempdir().unwrap();
    let rite = "rite half(n: int) -> int { return (n.to_float() / 2.0).to_int(); }";
    for (main, builds) in [("half(3)", false), ("3", true)] {
        let source = format!("{rite}\nrite main() -> int {{ return {main}; }}");
        fs::write(dir.path().join("half.nc"), source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(dir.path())
            .args(["build", "half.nc", "--wasm"])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(), builds, "{main}: {errors}");
        let reason = "`to_float` is unsupported in standalone WebAssembly";
        assert_eq!(errors.contains(reason), !builds, "{main}: {errors}");
    }
}

#[test]
fn wasm_refuses_a_text_from_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let source = "graft std::collections::Vec;\nrite main() -> int { vessel b: Vec[int] = Vec::new(); match std::str::from_bytes(&b) { Ok(_) => { return 0; }, Err(_) => { return 1; }, } }";
    fs::write(dir.path().join("bytes.nc"), source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "bytes.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let errors = String::from_utf8_lossy(&result.stderr);
    let reason = "`from_bytes` is unsupported in standalone WebAssembly";
    assert!(errors.contains(reason), "{errors}");
}

#[test]
fn wasm_refuses_a_collection_inside_a_record() {
    let dir = tempfile::tempdir().unwrap();
    let source = "graft std::collections::Vec;\ntissue Page { rows: Vec[int], }\nrite main() -> int { vessel page = Page { rows: Vec::new(), }; return page.rows.len(); }";
    fs::write(dir.path().join("page.nc"), source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir.path())
        .args(["build", "page.nc", "--wasm"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let errors = String::from_utf8_lossy(&result.stderr);
    let reason =
        "a collection inside a record, a list or a map is unsupported in standalone WebAssembly";
    assert!(errors.contains(reason), "{errors}");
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
                io::print("é");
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
                    write: (stream, offset, length) => {
                        const bytes = new Uint8Array(memory.buffer, offset >>> 0, length >>> 0);
                        lines.push(['open', stream, decoder.decode(bytes)]);
                    },
                    print_int: n => lines.push(n),
                    print_bool: b => lines.push(b === 1n),
                },
            });
            memory = instance.exports.memory;
            assert.equal(instance.exports.main(0n), 0n);
            assert.deepEqual(lines, []);
            assert.equal(instance.exports.main(1n), 5n);
            assert.deepEqual(lines, [[1, '雪é'], ['open', 1, 'é'], true, 5n, [2, '']]);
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

#[test]
fn wasm_slices_at_utf8_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("filter.nc");
    fs::write(
        &source,
        r#"
        rite main(start: int, end: int) -> int {
            vessel part = "Aé💀Z".slice(start, end);
            match part {
                Some(text) => return if text == "é💀" { 42 } else { text.len() },
                _ => return -1,
            }
        }
        "#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(["build", "--wasm"])
        .arg(source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    match Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            r"
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]));
            assert.deepEqual(Object.keys(instance.exports), ['main']);
            for (const [start, end, result] of [
                [1n, 7n, 42n], [8n, 8n, 0n], [0n, 1n, 1n], [2n, 7n, -1n],
                [1n, 6n, -1n], [-1n, 7n, -1n], [7n, 1n, -1n], [0n, 9n, -1n],
            ]) {
                assert.equal(instance.exports.main(start, end), result);
            }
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
fn wasm_filters_host_supplied_text_without_overwriting_input() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("filter.nc");
    fs::write(
        &source,
        r#"
        rite main(input: str, limit: int, suffix: str) -> int {
            vessel filtered = input.trim() ++ suffix;
            if filtered == "雪!" { return limit; }
            return filtered.len();
        }
        "#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(["build", "--wasm"])
        .arg(source)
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
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]));
            const { main, memory, input_base } = instance.exports;
            const base = Number(input_base.value);
            const encoder = new TextEncoder();
            const pack = (offset, length) => (BigInt(length) << 32n) | BigInt(offset);
            const input = encoder.encode('　雪 ');
            const suffixOffset = base + input.length;
            new Uint8Array(memory.buffer).set(input, base);
            new Uint8Array(memory.buffer)[suffixOffset] = 33;
            const args = [pack(base, input.length), 15n, pack(suffixOffset, 1)];
            assert.equal(main(...args), 15n);
            assert.equal(main(...args), 15n);
            assert.deepEqual(new Uint8Array(memory.buffer, base, input.length), input);
            assert.throws(() => main(pack(base - 1, 1), 0n, args[2]), WebAssembly.RuntimeError);
            assert.throws(() => main(pack(memory.buffer.byteLength, 1), 0n, args[2]), WebAssembly.RuntimeError);
            assert.equal(main(...args), 15n);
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
fn wasm_integer_vectors_grow_preserve_elements_and_check_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("filter.nc");
    fs::write(
        &source,
        r"
        graft std::collections::Vec;
        rite main(index: int) -> int {
            vessel mut items: Vec[int] = Vec::new();
            for i in 0..20_000 { items.push(1 - i); }
            assert_eq(items.len(), 20_000);
            return items[index];
        }
    ",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(["build", "--wasm"])
        .arg(source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    match Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            r"
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[1]));
            const { main } = instance.exports;
            assert.equal(main(0n), 1n);
            assert.equal(main(19_999n), -19_998n);
            assert.throws(() => main(-1n), WebAssembly.RuntimeError);
            assert.throws(() => main(20_000n), WebAssembly.RuntimeError);
            assert.equal(main(1n), 0n);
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
fn wasm_reports_unsupported_native_scalar_literals() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("filter.nc");
    for program in [
        "rite main() { io::println(1.5); }",
        "rite main() -> bool { return 'a' == 'b'; }",
    ] {
        fs::write(&source, program).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .args(["build", "--wasm"])
            .arg(&source)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("E906") && stderr.contains("float or char"),
            "{stderr}"
        );
    }
}
