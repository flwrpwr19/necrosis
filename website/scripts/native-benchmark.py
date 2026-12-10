"""Compare the same native Hello World program on macOS ARM64."""
import argparse
import json
import platform
import statistics
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = b"Hello, necrosis\n"
TRIALS = 31


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path, help="Necrosis release compiler")
    parser.add_argument("--label", default="Necrosis", help="compiler version label")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this benchmark uses the macOS ARM64 toolchain")
    compiler = args.compiler.resolve()

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        nc = work / "hello.nc"
        nc.write_bytes((ROOT / "crates/necrosis_syntax/tests/cases/positive/hello.nc").read_bytes())
        (work / "hello.c").write_text('#include <stdio.h>\nint main(void) { puts("Hello, necrosis"); }\n')
        (work / "hello.rs").write_text('fn main() { println!("Hello, necrosis"); }\n')

        for command in (
            [compiler, "build", nc],
            ["cc", "-O3", "hello.c", "-o", "c-hello"],
            ["rustc", "-C", "opt-level=3", "hello.rs", "-o", "rust-hello"],
        ):
            subprocess.run(command, cwd=work, check=True, capture_output=True)

        binaries = {
            args.label: work / "target/debug/hello",
            "C": work / "c-hello",
            "Rust": work / "rust-hello",
        }
        samples = {name: [] for name in binaries}
        for binary in binaries.values():
            subprocess.run(["strip", "-x", binary], check=True)
            assert subprocess.check_output([binary]) == OUTPUT
        names = list(binaries)
        for trial in range(TRIALS):
            offset = trial % len(names)
            for name in names[offset:] + names[:offset]:
                start = perf_counter_ns()
                subprocess.run([binaries[name]], stdout=subprocess.DEVNULL, check=True)
                samples[name].append((perf_counter_ns() - start) / 1_000_000)
        results = [
            {
                "name": name,
                "bytes": binary.stat().st_size,
                "milliseconds": round(statistics.median(samples[name]), 2),
            }
            for name, binary in binaries.items()
        ]
    print(json.dumps({
        "system": f"macOS {platform.mac_ver()[0]} ARM64",
        "rust": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "clang": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
        "trials": TRIALS,
        "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
