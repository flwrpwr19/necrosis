"""Check that native loops reuse memory: peak RSS must not grow with the trip count."""

import argparse
from pathlib import Path
import os
import subprocess
import sys
import tempfile


PRELUDE = """\
graft std::io;
graft std::fmt;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Vec;
tissue Point { x: int, y: int, }
rite point(i: int) -> Point { return Point { x: i, y: i + 1 }; }
rite above(i: int) -> Option[int] { if i > 3 { return Some(i); } return None; }
"""

LOOPS = {
    "format": 'vessel s: str = fmt::format("specimen {}", i); n = n + s.len();',
    "record": "vessel p: Point = point(i); n = n + p.x;",
    "option": "n = n + match above(i) { Some(v) => v, None => 0, };",
    "vector": "vessel mut v: Vec[str] = Vec::new(); for j in 0..6 { v.push(\"cell\"); } n = n + v.len();",
    "map": "vessel mut m: Map[str, int] = Map::new(); m.insert(fmt::format(\"{}\", i), i); n = n + m.len();",
    "queue": "vessel mut q: Queue[str] = Queue::new(); q.push(fmt::format(\"{}\", i)); vessel _first = q.pop(); n = n + q.len();",
}


def peak_rss(executable):
    with subprocess.Popen([executable], stdout=subprocess.DEVNULL) as child:
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise RuntimeError(f"{executable} exited with {child.returncode}")
    return usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def build(compiler, backend, directory, body, trips):
    directory.mkdir()
    source = f"{PRELUDE}rite main() {{ vessel mut n: int = 0; for i in 0..{trips} {{ {body} }} io::println(n); }}\n"
    (directory / "main.nc").write_text(source)
    subprocess.run(
        [compiler, "build", "--release", "--backend", backend, "main.nc"],
        cwd=directory, check=True, stdout=subprocess.DEVNULL,
    )
    return directory / "target/release/main"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--backends", nargs="+", default=["cranelift", "llvm"])
    parser.add_argument("--trips", type=int, default=100_000)
    parser.add_argument("--max-growth-mib", type=float, default=1)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    failed = False
    with tempfile.TemporaryDirectory() as root:
        for backend in args.backends:
            for name, body in LOOPS.items():
                small, large = (
                    peak_rss(build(compiler, backend, Path(root, f"{backend}-{name}-{trips}"), body, trips))
                    for trips in (args.trips, args.trips * 8)
                )
                growth = (large - small) / 2**20
                over = growth > args.max_growth_mib
                failed |= over
                print(f"{backend:9} {name:6} {small / 2**20:6.1f} MiB, {growth:+.1f} MiB at 8x{'  FAIL' if over else ''}")
    if failed:
        sys.exit(f"peak RSS grew by more than {args.max_growth_mib} MiB")


if __name__ == "__main__":
    main()
