"""Compare the programs in benchmarks/ with C and Rust in all but the time that they run.

Peak memory is the median of three runs. Size is that of a copy after `strip -x`. The time to
start is that of Hello World, which ran a few times before it is measured.

The time to build is from the source to a linked release build, in a new directory each time. It
also has a generated program of 400 rites, `large`. C and Rust come with their libraries built, so
the runtime and the standard library of Necrosis are in its cache before a build is timed. A small
program that is not measured puts them there. Each round has a new cache, so that nothing of the
measured program is in it. The first build with an empty cache is below the table.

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

from benchmark_programs import NAMES, PROGRAMS, ROOT, build, commands, environment, machine, output, ratios, system, tools

FIGURES = ROOT / "docs/perf/footprint.json"
HELLO = "hello"
LARGE = "large"
LARGE_RITES = 400
BACKENDS = ["Necrosis", "Necrosis, own backend"]
# Fills the cache before a build is timed.
FILLER = "filler"
MEMORY_RUNS = 3
START_RUNS = 1001
# The first runs of a new program take longer, as macOS checks it.
RUNS_BEFORE = 5
BUILDS = 3

# Each metric: its name in the figures, its title, its unit, and how many of the measured units
# that is.
METRICS = {
    "memory": ("memory_bytes", "Peak memory", "kB", 1024),
    "size": ("size_bytes", "Size of the program", "bytes", 1),
    "start": ("start_milliseconds", "Time to start", "ms", 1),
    "build": ("build_milliseconds", "Time to build", "ms", 1),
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


def large(rites):
    """The same program of many rites in each language, under the ending of its file."""
    parts = {
        "nc": ("graft std::collections::Vec;\n", """
rite step{i}(values: &Vec[int], start: int) -> int {{
    vessel mut sum = start;
    for i in 0..values.len() {{
        if values[i] % {divisor} == 0 {{ sum = sum + values[i] * {factor}; }} else {{ sum = sum - {less}; }}
    }}
    return sum % 1000003;
}}
""", """
rite main() {
    vessel mut values: Vec[int] = Vec::new();
    for i in 0..100 { values.push(i); }
    vessel mut sum = 0;
""", "    sum = step{i}(&values, sum);\n", "    io::println(sum);\n}\n"),
        "c": ("#include <stddef.h>\n#include <stdint.h>\n#include <stdio.h>\n", """
static int64_t step{i}(const int64_t *values, size_t count, int64_t start) {{
    int64_t sum = start;
    for (size_t i = 0; i < count; i++) {{
        if (values[i] % {divisor} == 0) {{ sum = sum + values[i] * {factor}; }} else {{ sum = sum - {less}; }}
    }}
    return sum % 1000003;
}}
""", """
int main(void) {
    int64_t values[100];
    for (int i = 0; i < 100; i++) { values[i] = i; }
    int64_t sum = 0;
""", "    sum = step{i}(values, 100, sum);\n", '    printf("%lld\\n", (long long)sum);\n}\n'),
        "rs": ("", """
fn step{i}(values: &Vec<i64>, start: i64) -> i64 {{
    let mut sum = start;
    for i in 0..values.len() {{
        if values[i] % {divisor} == 0 {{ sum = sum + values[i] * {factor}; }} else {{ sum = sum - {less}; }}
    }}
    return sum % 1000003;
}}
""", """
fn main() {
    let mut values: Vec<i64> = Vec::new();
    for i in 0..100 { values.push(i); }
    let mut sum = 0;
""", "    sum = step{i}(&values, sum);\n", '    println!("{}", sum);\n}\n'),
    }
    return {
        ending: first
        + "".join(step.format(i=i, divisor=i % 7 + 2, factor=i + 1, less=i % 11) for i in range(rites))
        + main + "".join(call.format(i=i) for i in range(rites)) + last
        for ending, (first, step, main, call, last) in parts.items()
    }


def timed(command, directory, cache):
    """The milliseconds that a command takes, with what Necrosis keeps in `cache`."""
    variables = environment(cache)
    start = perf_counter_ns()
    done = subprocess.run(command, cwd=directory, capture_output=True, text=True, env=variables)
    taken = (perf_counter_ns() - start) / 1e6
    if done.returncode:
        raise RuntimeError(f"{done.stdout}{done.stderr}".strip())
    return taken


def timed_in(language, command, directory, cache):
    """As `timed`, but a refused build names the language."""
    try:
        return timed(command, directory, cache)
    except RuntimeError as reason:
        raise RuntimeError(f"{language}: {reason}") from None


def fill(directory, cache):
    """Build a small program with each backend, so that the runtime and the library are in `cache`."""
    sources = directory / "sources"
    sources.mkdir(parents=True)
    (sources / f"{FILLER}.nc").write_text("rite main() { io::println(1); }\n")
    found = commands(directory, FILLER, sources)
    for language in BACKENDS:
        timed_in(language, found[language][0], directory, cache)


def medians(samples):
    return {language: round(statistics.median(times), 1) for language, times in samples.items()}


def build_times(work, name, trials, programs=PROGRAMS):
    """The median time to build a program in each language. The first round does not count.

    Each round has a cache of its own, as a second build with one would find the program there."""
    samples = {}
    for trial in range(trials + 1):
        directory, cache = work / f"round-{trial}", work / f"cache-{trial}"
        directory.mkdir(parents=True)
        fill(work / f"before-{trial}", cache)
        for language, (command, _) in commands(directory, name, programs, strict=False).items():
            taken = timed_in(language, command, directory, cache)
            if trial:
                samples.setdefault(language, []).append(taken)
    return medians(samples)


def first_builds(work, trials):
    """The median time to build Hello World with an empty cache. The first round does not count."""
    samples = {language: [] for language in BACKENDS}
    for trial in range(trials + 1):
        directory = work / f"round-{trial}"
        directory.mkdir(parents=True)
        found = commands(directory, HELLO)
        for language in BACKENDS:
            cache = work / f"cache-{trial}-{BACKENDS.index(language)}"
            taken = timed_in(language, found[language][0], directory, cache)
            if trial:
                samples[language].append(taken)
    return medians(samples)


def against_better(measured, language):
    return measured[language] / min(measured["C"], measured["Rust"])


def verdict(measured, language):
    """Where a backend stands in one program."""
    ratio = against_better(measured, language)
    return "ahead" if ratio <= 0.99 else "behind" if ratio > 1.01 else "level"


def reached(metric, language):
    return all(verdict(measured, language) == "ahead" for measured in metric.values())


def table(metric, unit, whole=True):
    """The values in Markdown, with each value over C's after it, and where each backend stands.

    Only a whole run, with every program, can say that a metric is reached."""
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
            near = [f"`{name}`" for name, measured in metric.items() if abs(against_better(measured, language) - 1) <= 0.03]
            rows.append(f"- {stands}" + (" Reached." if whole and reached(metric, language) else "")
                        + (f" Close to a limit: {', '.join(near)}." if near else ""))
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
    every = [HELLO, *NAMES, LARGE]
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
    if args.metric in ("memory", "size") and args.names == [LARGE]:
        parser.error(f"{LARGE} is only for the time to build")
    if sys.platform != "darwin":
        sys.exit("this measures only on macOS, as Linux adds the memory of this script to that of a program")

    names = args.names or every
    first = None
    figures = {metric: {} for metric in METRICS if args.metric in (None, metric)}
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        sources = {name: PROGRAMS for name in names}
        if LARGE in names:
            sources[LARGE] = work / "sources"
            sources[LARGE].mkdir()
            for ending, text in large(LARGE_RITES).items():
                (sources[LARGE] / f"{LARGE}.{ending}").write_text(text)
        programs = {name: build(work, name, sources[name]) for name in names}
        for name in names:
            output(name, programs[name])
        for name in names:
            if name == LARGE:
                continue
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
        if "build" in figures:
            for name in names:
                try:
                    figures["build"][name] = build_times(work / f"builds-{name}", name, BUILDS, sources[name])
                except RuntimeError as reason:
                    sys.exit(f"{name} in {reason}")
            if HELLO in names:
                try:
                    first = first_builds(work / "first-builds", BUILDS)
                except RuntimeError as reason:
                    sys.exit(f"{HELLO} in {reason}")
    for metric, found in figures.items():
        if found:
            _, title, unit, units = METRICS[metric]
            print(f"### {title}\n")
            print(table({name: {language: value / units for language, value in measured.items()}
                         for name, measured in found.items()}, unit, not args.names or metric == "start"), end="\n\n")
    if first:
        print(f"First build of `{HELLO}` with an empty cache: "
              + ", ".join(f"{language} {taken:.0f} ms" for language, taken in first.items()))
    if args.record:
        FIGURES.write_text(json.dumps({
            "commit": args.record,
            "machine": machine(),
            "system": system(),
            "tools": tools(),
            **{METRICS[metric][0]: found for metric, found in figures.items()},
            "first_build_milliseconds": first,
        }, indent=2) + "\n")


if __name__ == "__main__":
    main()
