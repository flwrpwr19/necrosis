"""Measure Necrosis beside other languages on macOS ARM64 and draw the README's chart.

Build `target/release/necrosis` and the Necrosis compiler first, then run this with the
output of `git rev-parse --short HEAD` as COMMIT. With --draw, only the chart is made
again from the figures in docs/perf/readme-benchmark.json. Drawing needs fonttools and brotli.
"""
import argparse
import io
import json
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
from base64 import b64encode
from pathlib import Path
from time import perf_counter_ns

from benchmark_programs import environment, rustc

ROOT = Path(__file__).resolve().parents[1]
FIGURES = ROOT / "docs/perf/readme-benchmark.json"
CHART = ROOT / "docs/assets/benchmarks.svg"
FONT = ROOT / "website/assets/pixelify-sans.woff2"
HELLO = b"Hello, necrosis\n"
FIB = b"102334155\n"

SOURCES = {
    "hello.nc": 'rite main() {\n    io::println("Hello, necrosis");\n}\n',
    "hello.c": '#include <stdio.h>\nint main(void) { puts("Hello, necrosis"); }\n',
    "hello.rs": 'fn main() { println!("Hello, necrosis"); }\n',
    "hello.go": 'package main\n\nimport "fmt"\n\nfunc main() { fmt.Println("Hello, necrosis") }\n',
    "hello.swift": 'print("Hello, necrosis")\n',
    "hello.mjs": 'console.log("Hello, necrosis");\n',
    "hello.py": 'print("Hello, necrosis")\n',
    "fib.nc": "rite fib(n: int) -> int {\n    if n < 2 {\n        return n;\n    }\n    return fib(n - 1) + fib(n - 2);\n}\n\n"
              "rite main() {\n    io::println(fib(40));\n}\n",
    "fib.c": "#include <stdio.h>\nstatic long fib(long n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }\n"
             'int main(void) { printf("%ld\\n", fib(40)); }\n',
    "fib.rs": "fn fib(n: i64) -> i64 { if n < 2 { n } else { fib(n - 1) + fib(n - 2) } }\n"
              'fn main() { println!("{}", fib(40)); }\n',
    "fib.go": 'package main\n\nimport "fmt"\n\nfunc fib(n int) int {\n\tif n < 2 {\n\t\treturn n\n\t}\n\treturn fib(n-1) + fib(n-2)\n}\n\n'
              "func main() { fmt.Println(fib(40)) }\n",
    "fib.swift": "func fib(_ n: Int) -> Int { n < 2 ? n : fib(n - 1) + fib(n - 2) }\nprint(fib(40))\n",
    "fib.mjs": "const fib = (n) => (n < 2 ? n : fib(n - 1) + fib(n - 2));\nconsole.log(fib(40));\n",
    "fib.py": "def fib(n):\n    return n if n < 2 else fib(n - 1) + fib(n - 2)\n\n\nprint(fib(40))\n",
}


def build(work, name):
    """The command that runs program `name` in each language."""
    rust = ROOT / "target/release/necrosis"
    source = work / f"{name}.nc"
    commands = {
        "Necrosis": [rust, "build", "--release", "--backend", "llvm", source],
        "Necrosis, own backend": [sys.executable, ROOT / "scripts/native-backend.py", "--rust", rust, "--release",
                                  "--build", source, work / f"{name}-own"],
        "C": ["cc", "-O3", f"{name}.c", "-o", f"{name}-c"],
        "Rust": [rustc(), "-C", "opt-level=3", f"{name}.rs", "-o", f"{name}-rust"],
        "Go": ["go", "build", "-ldflags=-s -w", "-o", f"{name}-go", f"{name}.go"],
        "Swift": ["swiftc", "-O", f"{name}.swift", "-o", f"{name}-swift"],
    }
    outputs = {"Necrosis": f"target/release/{name}", "Necrosis, own backend": f"{name}-own"}
    programs = {}
    for language, command in commands.items():
        subprocess.run(command, cwd=work, check=True, capture_output=True, env=environment(work / "cache"))
        program = work / outputs.get(language, f"{name}-{language.lower()}")
        subprocess.run(["strip", "-x", program], check=True, capture_output=True)
        programs[language] = [program]
    programs["Node.js"] = [shutil.which("node"), work / f"{name}.mjs"]
    programs["Python"] = [shutil.which("python3"), work / f"{name}.py"]
    return programs


def milliseconds(programs, expected, trials):
    """The median time of each program, with the order turned in each round."""
    names = list(programs)
    samples = {name: [] for name in names}
    for name in names:
        assert subprocess.check_output(programs[name]) == expected, name
    for trial in range(trials):
        turn = trial % len(names)
        for name in names[turn:] + names[:turn]:
            start = perf_counter_ns()
            subprocess.run(programs[name], stdout=subprocess.DEVNULL, check=True)
            samples[name].append((perf_counter_ns() - start) / 1e6)
    return {name: round(statistics.median(times), 2) for name, times in samples.items()}


def measure(commit):
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        for name, text in SOURCES.items():
            (work / name).write_text(text)
        hello, fib = build(work, "hello"), build(work, "fib")
        sizes = {name: command[0].stat().st_size for name, command in hello.items() if len(command) == 1}
        start = milliseconds(hello, HELLO, 101)
        slow = {name: fib.pop(name) for name in ("Node.js", "Python")}
        work_times = milliseconds(fib, FIB, 15) | milliseconds(slow, FIB, 3)
    versions = [["cc", "--version"], [rustc(), "--version"], ["go", "version"], ["swiftc", "--version"],
                ["node", "--version"], ["python3", "--version"]]
    return {
        "commit": commit,
        "machine": subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip(),
        "system": f"macOS {platform.mac_ver()[0]}",
        "tools": [subprocess.check_output(command, text=True, stderr=subprocess.DEVNULL).splitlines()[0]
                  for command in versions],
        "fib_milliseconds": work_times,
        "hello_milliseconds": start,
        "hello_bytes": sizes,
    }


def heading_font(text):
    """The heading font with only the letters of `text`, since GitHub loads no other files for an image."""
    from fontTools import subset

    options = subset.Options(flavor="woff2")
    font = subset.load_font(FONT, options)
    subsetter = subset.Subsetter(options)
    subsetter.populate(text=text)
    subsetter.subset(font)
    output = io.BytesIO()
    subset.save_font(font, output, options)
    return b64encode(output.getvalue()).decode()


def draw(figures):
    """One row for each language and one column of bars for each measurement; less is better in all."""
    columns = [
        ("Fibonacci 40", figures["fib_milliseconds"], lambda value: f"{value:.0f} ms"),
        ("Start and exit", figures["hello_milliseconds"], lambda value: f"{value:.1f} ms"),
        ("Program size", figures["hello_bytes"], lambda value: f"{value / 1000:,.0f} kB"),
    ]
    rows = ["Necrosis", "Necrosis, own backend", "C", "Rust", "Swift", "Go"]
    colors = {"Necrosis": "#d5ef72", "Necrosis, own backend": "#a3bd4b"}
    left, pitch, bar, top, step = 236, 316, 190, 104, 44
    height = top + step * len(rows) + 18
    summary = "; ".join(
        f"{title}: " + ", ".join(f"{name} {label(values[name])}" for name in rows) for title, values, label in columns
    )
    font = heading_font("".join(title for title, _, _ in columns))
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 {height}" role="img" aria-label="{summary}">',
        f"""<style>
@font-face {{ font-family: Pixel; src: url(data:font/woff2;base64,{font}) format("woff2"); }}
text {{ font: 18px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; fill: #c3b7cc; }}
.title {{ font: 30px Pixel, ui-monospace, monospace; font-variant-ligatures: none; fill: #f0eaf4; }}
.own {{ fill: #f0eaf4; font-weight: 600; }}
.bar {{ transform-box: fill-box; transform-origin: left; animation: grow .9s cubic-bezier(.2, .8, .2, 1) backwards; }}
@keyframes grow {{ from {{ transform: scaleX(0); }} }}
@media (prefers-reduced-motion: reduce) {{ .bar {{ animation: none; }} }}
</style>""",
        f'<rect x="1" y="1" width="1198" height="{height - 2}" rx="14" fill="#100e16" stroke="#3b3147" stroke-width="2"/>',
    ]
    for column, (title, _, _) in enumerate(columns):
        out.append(f'<text class="title" x="{left + column * pitch}" y="62">{title}</text>')
    for row, name in enumerate(rows):
        y = top + row * step
        own = ' class="own"' if name in colors else ""
        shown = name.replace("Necrosis, own backend", "\u21b3 own backend")
        out.append(f'<text{own} x="32" y="{y + 20}">{shown}</text>')
        for column, (_, values, label) in enumerate(columns):
            x = left + column * pitch
            width = max(3, bar * values[name] / max(values[other] for other in rows))
            out.append(f'<rect x="{x}" y="{y + 4}" width="{bar}" height="20" fill="#191520"/>')
            out.append(f'<rect class="bar" style="animation-delay:{row * 70}ms" x="{x}" y="{y + 4}" '
                       f'width="{width:.1f}" height="20" fill="{colors.get(name, "#6f5f7f")}"/>')
            out.append(f'<text{own} x="{x + bar + 12}" y="{y + 20}">{label(values[name])}</text>')
    out.append("</svg>")
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", help="the commit the compilers were built from")
    parser.add_argument("--draw", action="store_true", help="only draw the chart again")
    args = parser.parse_args()
    if not args.draw:
        if not args.commit:
            parser.error("COMMIT is needed to measure")
        FIGURES.write_text(json.dumps(measure(args.commit), indent=2) + "\n")
    CHART.write_text(draw(json.loads(FIGURES.read_text())))
    print(FIGURES.read_text(), end="")


if __name__ == "__main__":
    main()
