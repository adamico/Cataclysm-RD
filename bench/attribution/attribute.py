"""Turns per-seed runs of turn_bench under perf into the printed profile.

    python3 -I attribute.py <binary> <out.json> <run-dir>...

Each <run-dir> holds result.json (from turn_bench run) and perf.data. The perf
samples of the turn loop are split by context; mapgen is reported apart, and the
samples taken while loading are summarised on their own.
"""

import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from perf_script import parse_samples
from profile_split import split_profile
from report import shares, throughput


class Symbolizer:
    """Inline chains of the benchmark binary's addresses, innermost first."""

    def __init__(self, binary):
        self.binary = os.path.realpath(binary)
        self.chains = {}

    def prefetch(self, offsets):
        missing = sorted(set(offsets) - set(self.chains))
        if not missing:
            return
        out = subprocess.run(
            ["llvm-symbolizer", "--obj=" + self.binary, "--inlines", "--output-style=JSON"],
            input="".join(f"0x{o:x}\n" for o in missing),
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        for offset, line in zip(missing, out.splitlines()):
            frames = json.loads(line).get("Symbol", [])
            self.chains[offset] = [(f.get("FunctionName"), f.get("FileName") or None) for f in frames]

    def resolve(self, dso, offset):
        if dso is None or os.path.realpath(dso) != self.binary:
            return []
        return self.chains.get(offset, [])


def caller_addresses(samples):
    """A non-leaf frame holds a return address; its call is the byte before."""
    for s in samples:
        s.frames = [s.frames[0]] + [(d, o - 1 if o else o) for d, o in s.frames[1:]] if s.frames else []
    return samples


def load_run(run_dir, symbolizer):
    with open(os.path.join(run_dir, "result.json")) as f:
        result = json.load(f)
    text = subprocess.run(
        ["perf", "script", "-i", os.path.join(run_dir, "perf.data"), "-F", "time,period,ip,dsoff", "--no-inline"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    samples = caller_addresses(parse_samples(text))
    symbolizer.prefetch(
        o for s in samples for d, o in s.frames if d and os.path.realpath(d) == symbolizer.binary
    )
    loop = (result["loop_start"], result["loop_end"])
    load = (float("-inf"), result["loop_start"])
    return result, split_profile(samples, symbolizer.resolve, loop), split_profile(
        samples, symbolizer.resolve, load
    )


def main(binary, out_path, run_dirs):
    symbolizer = Symbolizer(binary)
    runs = [load_run(d, symbolizer) for d in run_dirs]
    results = [r for r, _, _ in runs]
    for result, loop, _ in runs:
        result["megacycles_per_turn"] = sum(loop.values()) / result["turns"] / 1e6
    summary = {
        "runs": results,
        "throughput": throughput(r["turns_per_second"] for r in results),
        "megacycles_per_turn": throughput(r["megacycles_per_turn"] for r in results),
        "simulation": shares(*(loop for _, loop, _ in runs)),
        "loading": shares(*(load for _, _, load in runs)),
    }
    with open(out_path, "w") as f:
        json.dump(summary, f, indent=1)
    print_summary(summary)


def print_summary(summary):
    t = summary["throughput"]
    seeds = ", ".join(f"{r['seed']}: {r['turns_per_second']:.2f}" for r in summary["runs"])
    print(f"Turn throughput: {t['mean']:.2f} turns/s, stdev {t['stdev']:.2f} "
          f"({100 * t['relative_stdev']:.1f}%), range {t['min']:.2f}-{t['max']:.2f} over seeds [{seeds}]")
    c = summary["megacycles_per_turn"]
    print(f"User cycles per turn (less sensitive to machine load): {c['mean']:.0f} M, stdev {c['stdev']:.0f} M "
          f"({100 * c['relative_stdev']:.1f}%), range {c['min']:.0f}-{c['max']:.0f} M")
    sim = summary["simulation"]
    print(f"Simulation profile, share of user cycles in the turn loop "
          f"({sim['simulation_cycles'] / 1e9:.1f} G cycles):")
    for name, share in sim["contexts"]:
        print(f"  {name:18} {100 * share:5.1f}%")
    total = sim["simulation_cycles"] + sim["mapgen_cycles"]
    print(f"Mapgen during the turn loop: {100 * sim['mapgen_cycles'] / max(total, 1):.1f}% of its cycles, "
          f"not in the shares above")
    load = summary["loading"]
    load_total = load["simulation_cycles"] + load["mapgen_cycles"]
    print(f"Loading (Content and save, not Simulation): {load_total / 1e9:.1f} G cycles, mapgen "
          f"{100 * load['mapgen_cycles'] / max(load_total, 1):.1f}% of them")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
