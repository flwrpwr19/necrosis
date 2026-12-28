"""Measure the Phase 3 native size, startup, and incremental build gates."""

from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

from benchmark_programs import environment


def elapsed(arguments, cache=None):
    variables = environment(cache) if cache else None
    start = time.perf_counter()
    subprocess.run(arguments, check=True, stdout=subprocess.DEVNULL, env=variables)
    return time.perf_counter() - start


def incremental(compiler, work):
    project = work / "incremental"
    sources = project / "src"
    sources.mkdir(parents=True)
    # Match the Phase 1 benchmark's 10 tomes and 250 four-line rites per tome.
    for tome in range(10):
        (sources / f"tome_{tome}.nc").write_text(
            "".join(
                f"rite f{rite}(start: int) -> int {{\n"
                "    vessel value = start + 1;\n"
                "    return value;\n"
                "}\n"
                for rite in range(250)
            ),
            encoding="utf-8",
        )
    (sources / "main.nc").write_text("rite main() {}\n", encoding="utf-8")
    command = [compiler, "build", project]
    changed = sources / "tome_0.nc"
    previous = changed.read_text(encoding="utf-8")
    clean = []
    rebuild = []
    for constant in range(2, 7):
        # All projects share the cache, so a build is only clean with a new one.
        cache = work / f"cache-{constant}"
        changed.write_text(previous, encoding="utf-8")
        clean.append(elapsed(command, cache))
        changed.write_text(previous.replace("start + 1", f"start + {constant}", 1), encoding="utf-8")
        rebuild.append(elapsed(command, cache))
        shutil.rmtree(project / "target")
    return statistics.median(clean), statistics.median(rebuild)


def main():
    compiler = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/necrosis").resolve()
    root = Path(__file__).resolve().parent.parent
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        hello = work / "hello.nc"
        example = root / "crates/necrosis_syntax/tests/cases/positive/hello.nc"
        hello.write_bytes(example.read_bytes())
        elapsed([compiler, "build", hello], work / "cache")
        binary = work / "target/debug/hello"
        size = binary.stat().st_size
        startup = statistics.median(elapsed([binary]) for _ in range(15))
        clean, rebuild = incremental(compiler, work)
        ratio = rebuild / clean
    print(f"Hello binary: {size:,} bytes")
    print(f"Hello startup: {1_000 * startup:.2f} ms median across 15 fresh processes")
    print(f"10,000-line corpus (five trials): {clean:.3f} s median clean, {rebuild:.3f} s median rebuild ({ratio:.1%})")
    return 0 if size < 1_000_000 and startup < 0.005 and ratio < 0.30 else 1


if __name__ == "__main__":
    sys.exit(main())
