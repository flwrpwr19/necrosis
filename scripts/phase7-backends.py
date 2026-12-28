"""Compare native release builds and executable runtime on one host."""

import argparse
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time

from benchmark_programs import environment


INLINE_RECURRENCE = """\
rite mix(limit: int) -> int {
    vessel mut total = 1;
    for index in 0..limit {
        total = total * 1664525 + index;
    }
    return total;
}
rite main() { io::println(mix(50000000)); }
"""


CALL_RECURRENCE = "rite step(total: int, index: int) -> int { return total * 1664525 + index; }\n" + (
    INLINE_RECURRENCE.replace("total * 1664525 + index", "step(total, index)")
)


def timed(command, cwd, cache=None):
    variables = environment(cache) if cache else None
    start = time.perf_counter()
    result = subprocess.run(command, cwd=cwd, check=True, stdout=subprocess.PIPE, env=variables)
    return time.perf_counter() - start, result.stdout


def compare(compiler, root, workload, source, trials):
    projects = {backend: root / backend for backend in ("cranelift", "llvm")}
    cold = {backend: [] for backend in projects}
    warm = {backend: [] for backend in projects}
    runtime = {backend: [] for backend in projects}
    expected = None
    for project in projects.values():
        project.mkdir(parents=True)
        (project / "recurrence.nc").write_text(source, encoding="utf-8")
    # Alternate backend order to reduce systematic temperature and scheduling effects.
    for trial in range(trials):
        order = list(projects) if trial % 2 == 0 else list(reversed(projects))
        for backend in order:
            cwd = projects[backend]
            target = cwd / "target"
            if target.exists():
                shutil.rmtree(target)
            # All projects share the cache, so a build is only cold with a new one.
            cache = root / f"cache-{backend}-{trial}"
            build = [compiler, "build", "recurrence.nc", "--release", "--backend", backend]
            cold[backend].append(timed(build, cwd, cache)[0])
            warm[backend].append(timed(build, cwd, cache)[0])
            binary = target / "release/recurrence"
            for _ in range(3):
                elapsed, output = timed([binary], cwd)
                if expected is None:
                    expected = output
                elif output != expected:
                    raise RuntimeError(f"{backend} returned {output!r}, expected {expected!r}")
                runtime[backend].append(elapsed)
    for backend, cwd in projects.items():
        size = (cwd / "target/release/recurrence").stat().st_size
        cold_ms = 1000 * statistics.median(cold[backend])
        warm_ms = 1000 * statistics.median(warm[backend])
        run_ms = 1000 * statistics.median(runtime[backend])
        print(f"| {workload} | {backend} | {cold_ms:.1f} ms | {warm_ms:.1f} ms | {run_ms:.2f} ms | {size:,} B |")
    return expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path, nargs="?", default=Path("target/release/necrosis"))
    parser.add_argument("--trials", type=int, default=5)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    with tempfile.TemporaryDirectory(prefix="necrosis-backends-") as directory:
        print("| Workload | Backend | Cold build | Warm build | Executable runtime | Executable size |")
        print("| --- | --- | ---: | ---: | ---: | ---: |")
        compiler = args.compiler.resolve()
        root = Path(directory)
        inline = compare(compiler, root / "inline", "Inline arithmetic", INLINE_RECURRENCE, args.trials)
        call = compare(compiler, root / "call", "Helper call", CALL_RECURRENCE, args.trials)
        if inline != call:
            raise RuntimeError(f"Equivalent workloads diverged: {inline!r} and {call!r}")
        print(f"\nShared output: {inline.decode().strip()}")


if __name__ == "__main__":
    main()
