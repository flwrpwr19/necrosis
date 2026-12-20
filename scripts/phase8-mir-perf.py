"""Measure throughput and peak RSS of the standalone MIR structure reader."""

import argparse
from pathlib import Path
import os
import statistics
import subprocess
import sys
import tempfile
import time


RITE = """\
rite {symbol} 0 int 0:0:1
name sample
locals int
temps int bool int int int
block
  at 0:0:1 add 0 41 1
  at 0:0:1 store 0 %0
  at 0:0:1 eq 1 %0 42
  branch %1 1 2
block
  at 0:0:1 call 4 @{callee}
  at 0:0:1 load 2 0
  return %2
block
  at 0:0:1 sub 3 0 %0
  return %3
end
"""


def measure(executable, path, rites, blocks):
    with path.open("rb") as source, tempfile.TemporaryFile() as output:
        started = time.perf_counter()
        with subprocess.Popen([executable], stdin=source, stdout=output) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            elapsed = time.perf_counter() - started
            if child.returncode:
                raise RuntimeError(f"{executable} exited with {child.returncode}")
        output.seek(0)
        expected = f"MIR structure accepted\n{rites}\n{blocks}\n".encode()
        if output.read() != expected:
            raise RuntimeError(f"{executable} emitted unexpected MIR counts")
    rss = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    return elapsed, rss


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reader", type=Path, nargs="?", default=Path("bootstrap/target/release/mir-reader"))
    parser.add_argument("--baseline", type=Path, help="Run an older reader on the identical inputs")
    parser.add_argument("--rites", type=int, nargs="+", default=[1000, 10000, 100000])
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--chain-blocks", type=int, default=0, help="Also time one rite with this many chained blocks")
    parser.add_argument("--max-growth-mib", type=float, help="Fail if reader RSS grows by more than this amount")
    parser.add_argument("--max-chain-rss-mib", type=float, help="Fail if peak RSS of the chained-block workload exceeds this amount")
    args = parser.parse_args()
    if args.trials < 1 or min(args.rites) < 1:
        parser.error("rite counts and trials must be positive")
    if args.chain_blocks < 0:
        parser.error("chain length cannot be negative")
    if args.max_chain_rss_mib is not None and not args.chain_blocks:
        parser.error("--max-chain-rss-mib requires --chain-blocks")
    readers = {"reader": args.reader.resolve()}
    if args.baseline:
        readers["baseline"] = args.baseline.resolve()
    sizes = sorted(set(args.rites))
    peaks = []
    with tempfile.TemporaryDirectory(prefix="necrosis-mir-perf-") as tmp:
        path = Path(tmp) / "workload.mir"
        print("| Reader | Rites | MIR bytes | Median wall | Median MiB/s | Peak RSS |")
        print("| --- | ---: | ---: | ---: | ---: | ---: |")
        for rites in sizes:
            with path.open("w", encoding="ascii", newline="\n") as output:
                output.write("mir 1\n")
                for symbol in range(rites):
                    output.write(RITE.format(symbol=symbol, callee=(symbol + 1) % rites))
            size = path.stat().st_size
            samples = {label: [] for label in readers}
            for trial in range(args.trials):
                order = list(readers) if trial % 2 == 0 else list(reversed(readers))
                for label in order:
                    samples[label].append(measure(readers[label], path, rites, rites * 3))
            for label, results in samples.items():
                elapsed = statistics.median(seconds for seconds, _ in results)
                peak = max(rss for _, rss in results)
                if label == "reader":
                    peaks.append(peak)
                print(f"| {label} | {rites:,} | {size:,} | {elapsed * 1000:.2f} ms | "
                      f"{size / elapsed / 2**20:.1f} | {peak / 2**20:.2f} MiB |")
        if args.chain_blocks:
            blocks = args.chain_blocks
            with path.open("w", encoding="ascii", newline="\n") as output:
                local_count = (blocks + 9) // 10
                owner_count = (blocks + 18) // 20
                owner_base = blocks + local_count
                payload_base = owner_base + owner_count
                output.write("mir 1\nrite 0 0 int 0:0:1\nname chain\nlocals")
                output.write(" int" * local_count)
                output.write("\ntemps")
                output.write(" int" * owner_base)
                output.write(" owned_int" * owner_count)
                output.write(" int" * owner_count)
                output.write("\n")
                for block in range(blocks):
                    previous = "40" if block == 0 else f"%{block - 1}"
                    output.write(f"block\n  at 0:0:1 add {block} {previous} 1\n")
                    local, position = divmod(block, 10)
                    if position == 0:
                        output.write(f"  at 0:0:1 store {local} %{block}\n")
                    owner, phase = divmod(block, 20)
                    if phase == 0 and owner < owner_count:
                        output.write(f"  at 0:0:1 call {owner_base + owner} own_bits %{block}\n")
                    if phase == 1:
                        output.write(f"  at 0:0:1 read_owned {payload_base + owner} %{owner_base + owner}\n")
                        output.write(f"  at 0:0:1 drop_owned %{owner_base + owner}\n")
                    if block + 1 < blocks:
                        output.write(f"  jump {block + 1}\n")
                for local in range(local_count):
                    output.write(f"  at 0:0:1 load {blocks + local} {local}\n")
                output.write(f"  return %{blocks - 1}\n")
                output.write("end\n")
            size = path.stat().st_size
            results = [measure(readers["reader"], path, 1, blocks) for _ in range(args.trials)]
            elapsed = statistics.median(seconds for seconds, _ in results)
            peak = max(rss for _, rss in results)
            chain_rss_mib = peak / 2**20
            print(f"| reader chain ({blocks:,} blocks) | 1 | {size:,} | {elapsed * 1000:.2f} ms | "
                  f"{size / elapsed / 2**20:.1f} | {chain_rss_mib:.2f} MiB |")
            if args.max_chain_rss_mib is not None and chain_rss_mib > args.max_chain_rss_mib:
                raise SystemExit(
                    f"Reader chain peak RSS was {chain_rss_mib:.2f} MiB "
                    f"(budget {args.max_chain_rss_mib:.2f} MiB)"
                )
    if args.max_growth_mib is not None:
        growth = (max(peaks) - peaks[0]) / 2**20
        if growth > args.max_growth_mib:
            raise SystemExit(f"Reader RSS grew by {growth:.2f} MiB (budget {args.max_growth_mib:.2f} MiB)")


if __name__ == "__main__":
    main()
