"""Compare the same native Hello World program on macOS ARM64."""
import argparse
import json
import platform
import shutil
import statistics
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = b"Hello, necrosis\n"
TRIALS = 101


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path, help="Necrosis release compiler")
    parser.add_argument("--label", default="Necrosis", help="compiler version label")
    parser.add_argument("--commit", required=True, help="commit the compiler was built from")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this benchmark uses the macOS ARM64 toolchain")
    compiler = args.compiler.resolve()

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        nc = work / "hello.nc"
        nc.write_bytes((ROOT / "crates/necrosis_syntax/tests/cases/positive/hello.nc").read_bytes())
        (work / "hello.c").write_text('#include <stdio.h>\nint main(void) { puts("Hello, necrosis"); }\n')
        (work / "hello.go").write_text('package main\n\nimport "fmt"\n\nfunc main() { fmt.Println("Hello, necrosis") }\n')
        (work / "hello.swift").write_text('print("Hello, necrosis")\n')
        (work / "hello.mjs").write_text('console.log("Hello, necrosis");\n')
        (work / "hello.py").write_text('print("Hello, necrosis")\n')
        (work / "hello.rs").write_text('fn main() { println!("Hello, necrosis"); }\n')

        for command in (
            [compiler, "build", "--release", nc],
            ["cc", "-O3", "hello.c", "-o", "c-hello"],
            ["rustc", "-C", "opt-level=3", "hello.rs", "-o", "rust-hello"],
            ["go", "build", "-ldflags=-s -w", "-o", "go-hello", "hello.go"],
            ["swiftc", "-O", "hello.swift", "-o", "swift-hello"],
        ):
            subprocess.run(command, cwd=work, check=True, capture_output=True)

        binaries = {
            args.label: work / "target/release/hello",
            "C": work / "c-hello",
            "Rust": work / "rust-hello",
            "Go": work / "go-hello",
            "Swift": work / "swift-hello",
        }
        # Interpreted programs have no executable of their own, so only time is compared.
        programs = {name: [binary] for name, binary in binaries.items()}
        programs["Python"] = [shutil.which("python3"), work / "hello.py"]
        programs["Node.js"] = [shutil.which("node"), work / "hello.mjs"]
        samples = {name: [] for name in programs}
        for binary in binaries.values():
            subprocess.run(["strip", "-x", binary], check=True)
        for command in programs.values():
            assert subprocess.check_output(command) == OUTPUT
        names = list(programs)
        for trial in range(TRIALS):
            offset = trial % len(names)
            for name in names[offset:] + names[:offset]:
                start = perf_counter_ns()
                subprocess.run(programs[name], stdout=subprocess.DEVNULL, check=True)
                samples[name].append((perf_counter_ns() - start) / 1_000_000)
        results = [
            {
                "name": name,
                "bytes": binaries[name].stat().st_size if name in binaries else None,
                "milliseconds": round(statistics.median(samples[name]), 2),
            }
            for name in programs
        ]
    print(json.dumps({
        "commit": args.commit,
        "system": f"macOS {platform.mac_ver()[0]} ARM64",
        "rust": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "clang": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
        "others": [
            subprocess.check_output(command, text=True, stderr=subprocess.DEVNULL).splitlines()[0]
            for command in (["go", "version"], ["swiftc", "--version"], ["python3", "--version"], ["node", "--version"])
        ],
        "trials": TRIALS,
        "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
