"""Measure the programs in benchmarks/ in Necrosis, C and Rust, and show each time beside C's.

Each program does the same work in the three languages with what the language gives: C has no
map or queue, so its programs have the usual ones. All must print the same.

Build `target/release/necrosis` and the Necrosis compiler first. This is separate from
scripts/readme-benchmark.py, which draws the README's chart.
"""
import argparse
import json
import math
import platform
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[1]
PROGRAMS = ROOT / "benchmarks"
FIGURES = ROOT / "docs/perf/speed.json"
NAMES = ["calls", "sieve", "matrix", "numbers", "words", "points", "maze", "pieces", "trees"]

# How many times as long as C a release build in Necrosis may take: each program, and their mean.
EACH_LIMIT = 1.5
ALL_LIMIT = 1.1


def build(work, name):
    """Program `name` in each language."""
    rust = ROOT / "target/release/necrosis"
    source = work / f"{name}.nc"
    source.write_text((PROGRAMS / f"{name}.nc").read_text())
    outputs = {
        "Necrosis": work / f"target/release/{name}",
        "Necrosis, own backend": work / f"{name}-own",
        "C": work / f"{name}-c",
        "Rust": work / f"{name}-rust",
    }
    commands = {
        "Necrosis": [rust, "build", "--release", "--backend", "llvm", source],
        "Necrosis, own backend": [sys.executable, ROOT / "scripts/native-backend.py", "--rust", rust, "--release",
                                  "--build", source, outputs["Necrosis, own backend"]],
        "C": ["cc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-O3", PROGRAMS / f"{name}.c", "-o", outputs["C"]],
        "Rust": ["rustc", "-D", "warnings", "-C", "opt-level=3", PROGRAMS / f"{name}.rs", "-o", outputs["Rust"]],
    }
    for language, command in commands.items():
        done = subprocess.run(command, cwd=work, capture_output=True, text=True)
        assert done.returncode == 0, f"{name} in {language}:\n{done.stdout}{done.stderr}"
    return outputs


def output(name, programs):
    """What program `name` prints, which has to be the same in every language."""
    printed = {language: subprocess.check_output([program], text=True) for language, program in programs.items()}
    assert len(set(printed.values())) == 1, f"{name} does not print the same: {printed}"
    return printed["C"]


def milliseconds(programs, trials):
    """The median time of each program, with the order turned in each round."""
    languages = list(programs)
    samples = {language: [] for language in languages}
    for trial in range(trials):
        turn = trial % len(languages)
        for language in languages[turn:] + languages[:turn]:
            start = perf_counter_ns()
            subprocess.run([programs[language]], stdout=subprocess.DEVNULL, check=True)
            samples[language].append((perf_counter_ns() - start) / 1e6)
    return {language: round(statistics.median(times), 1) for language, times in samples.items()}


def ratios(times):
    """For each language, its time over C's in each program, and their geometric mean."""
    found = {}
    for language in next(iter(times.values())):
        each = {name: measured[language] / measured["C"] for name, measured in times.items()}
        found[language] = each | {"all": math.exp(statistics.fmean(map(math.log, each.values())))}
    return found


def table(times):
    """The times in Markdown, with each time over C's after it."""
    against = ratios(times)
    languages = list(against)
    rows = ["| Program | " + " | ".join(languages) + " |", "| --- |" + " --: |" * len(languages)]
    for name, measured in times.items():
        cells = [f"{measured[language]:.0f} ms ({against[language][name]:.2f})" for language in languages]
        rows.append(f"| `{name}` | " + " | ".join(cells) + " |")
    rows.append("| **All** | " + " | ".join(f"**{against[language]['all']:.2f}**" for language in languages) + " |")
    return "\n".join(rows)


def over_limits(against, language, each, total):
    """What takes longer in `language` than the limits allow, where `against` comes from `ratios`."""
    found = [f"{name} takes {ratio:.2f} times as long as C, over {each:.2f}"
             for name, ratio in against[language].items() if name != "all" and ratio > each]
    if against[language]["all"] > total:
        found.append(f"all take {against[language]['all']:.2f} times as long as C, over {total:.2f}")
    return found


def machine():
    if sys.platform == "darwin":
        return subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.machine()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*", metavar="NAME", help=f"programs to measure: {', '.join(NAMES)}")
    parser.add_argument("--trials", type=int, default=11, help="runs of each program (default 11)")
    parser.add_argument("--check", action="store_true", help="only check that the programs print the same")
    parser.add_argument("--record", metavar="COMMIT", help="write the figures, measured at COMMIT, to docs/perf")
    parser.add_argument("--limit", action="store_true",
                        help=f"fail if a program takes over {EACH_LIMIT} times as long as C, or all over {ALL_LIMIT}")
    args = parser.parse_args()
    for name in args.names:
        if name not in NAMES:
            parser.error(f"there is no program {name}")
    if args.record and (args.names or args.check):
        parser.error("--record measures every program")
    if args.limit and (args.names or args.check):
        parser.error("--limit measures every program")
    names, times, printed = args.names or NAMES, {}, {}
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        programs = {}
        for name in names:
            programs[name] = build(work, name)
            printed[name] = output(name, programs[name])
        if args.check:
            print(f"{len(names)} programs print the same in every language")
            return
        for name in names:
            times[name] = milliseconds(programs[name], args.trials)
    print(table(times))
    if args.record:
        tools = [subprocess.check_output([tool, "--version"], text=True).splitlines()[0] for tool in ("cc", "rustc")]
        FIGURES.write_text(json.dumps({
            "commit": args.record,
            "machine": machine(),
            "system": f"macOS {platform.mac_ver()[0]}" if sys.platform == "darwin" else platform.platform(),
            "tools": tools,
            "trials": args.trials,
            "milliseconds": times,
            "times_over_c": {language: {name: round(value, 2) for name, value in each.items()}
                             for language, each in ratios(times).items()},
        }, indent=2) + "\n")
    if args.limit:
        over = over_limits(ratios(times), "Necrosis", EACH_LIMIT, ALL_LIMIT)
        if over:
            sys.exit("\n".join(over))


if __name__ == "__main__":
    main()
