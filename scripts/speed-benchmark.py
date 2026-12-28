"""Measure the programs in benchmarks/ in Necrosis, C and Rust, and show each time beside C's.

Each program does the same work in the three languages with what the language gives: C has no
map or queue, so its programs have the usual ones. All must print the same.

Build `target/release/necrosis` and the Necrosis compiler first. This is separate from
scripts/readme-benchmark.py, which draws the README's chart.
"""
import argparse
import json
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

from benchmark_programs import NAMES, ROOT, build, machine, output, ratios, system, tools

FIGURES = ROOT / "docs/perf/speed.json"

# How many times as long as C a release build in Necrosis may take: each program, and their mean.
EACH_LIMIT = 1.5
ALL_LIMIT = 1.1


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
        FIGURES.write_text(json.dumps({
            "commit": args.record,
            "machine": machine(),
            "system": system(),
            "tools": tools(),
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
