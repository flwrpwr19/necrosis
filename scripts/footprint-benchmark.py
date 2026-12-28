"""Compare peak memory, size and time to start of the programs in benchmarks/ with C and Rust.

Peak memory is the median of three runs. Size is that of a copy after `strip -x`. The time to
start is that of Hello World, which ran a few times before it is measured.

A backend of Necrosis is "ahead" in a program if it is better than both C and Rust, "level" if
it is within a hundredth of the better one, and "behind" otherwise. A metric is reached if the
backend is ahead in every program.

Build `target/release/necrosis` and the Necrosis compiler first. This runs only on macOS: Linux
counts the memory of the process that starts a program as the program's own. The time that
programs run is in scripts/speed-benchmark.py.
"""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

from benchmark_programs import NAMES, ROOT, build, machine, output, ratios, system, tools

FIGURES = ROOT / "docs/perf/footprint.json"
HELLO = "hello"
BACKENDS = ["Necrosis", "Necrosis, own backend"]
MEMORY_RUNS = 3
START_RUNS = 1001
# The first runs of a new program take longer, as macOS checks it.
RUNS_BEFORE = 5

# Each metric: its name in the figures, its title, its unit, and how many of the measured units
# that is.
METRICS = {
    "memory": ("memory_bytes", "Peak memory", "kB", 1024),
    "size": ("size_bytes", "Size of the program", "bytes", 1),
    "start": ("start_milliseconds", "Time to start", "ms", 1),
}


def ended(program, status):
    """Stop if a program did not end well, as its figures would mean nothing."""
    code = os.waitstatus_to_exitcode(status)
    if code:
        raise RuntimeError(f"{program.name} ended with {code}")


def run(program):
    """Run a program without its output, and give what the system says that it used."""
    quiet = [(os.POSIX_SPAWN_OPEN, 1, os.devnull, os.O_WRONLY, 0)]
    child = os.posix_spawn(program, [program], os.environ, file_actions=quiet)
    _, status, usage = os.wait4(child, 0)
    ended(program, status)
    return usage


def peak_memory(program):
    """The most memory that a program had at once, in bytes."""
    return run(program).ru_maxrss


def size(program):
    """The bytes of a program without its local symbols."""
    with tempfile.TemporaryDirectory() as directory:
        copy = Path(shutil.copy(program, directory))
        subprocess.run(["strip", "-x", copy], check=True, capture_output=True)
        return copy.stat().st_size


def starts(programs, trials):
    """The median time of each program, with the order turned in each round."""
    languages = list(programs)
    samples = {language: [] for language in languages}
    for language, program in programs.items():
        try:
            for _ in range(RUNS_BEFORE):
                run(program)
        except RuntimeError as reason:
            raise RuntimeError(f"{language}: {reason}") from None
    for trial in range(trials):
        turn = trial % len(languages)
        for language in languages[turn:] + languages[:turn]:
            start = perf_counter_ns()
            run(programs[language])
            samples[language].append((perf_counter_ns() - start) / 1e6)
    return {language: round(statistics.median(times), 3) for language, times in samples.items()}


def verdict(measured, language):
    """Where a backend stands in one program."""
    ratio = measured[language] / min(measured["C"], measured["Rust"])
    return "ahead" if ratio <= 0.99 else "behind" if ratio > 1.01 else "level"


def reached(metric, language):
    return all(verdict(measured, language) == "ahead" for measured in metric.values())


def table(metric, unit):
    """The values in Markdown, with each value over C's after it, and where each backend stands."""
    against = ratios(metric)
    languages = list(against)
    rows = ["| Program | " + " | ".join(languages) + " |", "| --- |" + " --: |" * len(languages)]
    for name, measured in metric.items():
        digits = 2 if unit == "ms" and measured["C"] < 10 else 0
        cells = [f"{measured[language]:,.{digits}f} {unit} ({against[language][name]:.2f})" for language in languages]
        rows.append(f"| `{name}` | " + " | ".join(cells) + " |")
    if len(metric) > 1:
        rows.append("| **All** | " + " | ".join(f"**{against[language]['all']:.2f}**" for language in languages) + " |")
    rows.append("")
    for language in languages:
        if language in BACKENDS:
            found = [verdict(measured, language) for measured in metric.values()]
            stands = f"{language}: ahead of both in {found.count('ahead')} of {len(found)} programs, level in {found.count('level')}."
            rows.append(f"- {stands}" + (" Reached." if reached(metric, language) else ""))
    return "\n".join(rows)


def each(measure, name, programs):
    """What `measure` gives for a program in each language."""
    found = {}
    for language, program in programs.items():
        try:
            found[language] = measure(program)
        except RuntimeError as reason:
            sys.exit(f"{name} in {language}: {reason}")
    return found


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    every = [HELLO, *NAMES]
    parser.add_argument("names", nargs="*", metavar="NAME", help=f"programs to measure: {', '.join(every)}")
    parser.add_argument("--metric", choices=METRICS, help="measure only this")
    parser.add_argument("--record", metavar="COMMIT", help="write the figures, measured at COMMIT, to docs/perf")
    args = parser.parse_args(arguments)
    for name in args.names:
        if name not in every:
            parser.error(f"there is no program {name}")
    if args.record and (args.names or args.metric):
        parser.error("--record measures every program and metric")
    if args.metric == "start" and args.names and HELLO not in args.names:
        parser.error(f"the time to start is only that of {HELLO}")
    if sys.platform != "darwin":
        sys.exit("this measures only on macOS, as Linux adds the memory of this script to that of a program")

    names = args.names or every
    figures = {metric: {} for metric in METRICS if args.metric in (None, metric)}
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        programs = {name: build(work, name) for name in names}
        for name in names:
            output(name, programs[name])
        for name in names:
            if "memory" in figures:
                figures["memory"][name] = each(
                    lambda program: statistics.median(peak_memory(program) for _ in range(MEMORY_RUNS)), name, programs[name])
            if "size" in figures:
                figures["size"][name] = each(size, name, programs[name])
        if "start" in figures and HELLO in names:
            try:
                figures["start"][HELLO] = starts(programs[HELLO], START_RUNS)
            except RuntimeError as reason:
                sys.exit(f"{HELLO} in {reason}")
    for metric, found in figures.items():
        if found:
            _, title, unit, units = METRICS[metric]
            print(f"### {title}\n")
            print(table({name: {language: value / units for language, value in measured.items()}
                         for name, measured in found.items()}, unit), end="\n\n")
    if args.record:
        FIGURES.write_text(json.dumps({
            "commit": args.record,
            "machine": machine(),
            "system": system(),
            "tools": tools(),
            **{METRICS[metric][0]: found for metric, found in figures.items()},
        }, indent=2) + "\n")


if __name__ == "__main__":
    main()
