"""Field-processing time per turn, BN against the spike's Rust, gated on the soak.

    python3 -I fields_speed.py <bn-timings.tsv> <rust-timings.tsv> --soak-exit <code>

Each timings file holds `seed<TAB>turn<TAB>ns` rows, one per processed turn:
the wall-clock time of one turn of field processing, nothing else. Prints a
Markdown result. When the soak comparison failed (`--soak-exit` not 0), it
prints no speed number and exits 1.
"""
import statistics
import sys
from dataclasses import dataclass


@dataclass(frozen=True)
class SeedResult:
    seed: int
    bn_ns_per_turn: float
    rust_ns_per_turn: float

    @property
    def ratio(self):
        return self.bn_ns_per_turn / self.rust_ns_per_turn


@dataclass(frozen=True)
class Comparison:
    seeds: list

    @property
    def ratios(self):
        return [s.ratio for s in self.seeds]

    @property
    def median_ratio(self):
        return statistics.median(self.ratios)

    @property
    def min_ratio(self):
        return min(self.ratios)

    @property
    def max_ratio(self):
        return max(self.ratios)


def compare(bn, rust):
    if sorted(bn) != sorted(rust):
        raise ValueError(f"seeds differ: BN {sorted(bn)}, Rust {sorted(rust)}")
    for seed in bn:
        if len(bn[seed]) != len(rust[seed]):
            raise ValueError(
                f"turns differ for seed {seed}: BN {len(bn[seed])}, Rust {len(rust[seed])}"
            )
    seeds = [
        SeedResult(seed, statistics.fmean(bn[seed]), statistics.fmean(rust[seed]))
        for seed in sorted(bn)
    ]
    return Comparison(seeds)


def main(argv, out):
    bn_path, rust_path = argv[0], argv[1]
    soak_exit = int(argv[argv.index("--soak-exit") + 1])
    if soak_exit != 0:
        print(
            f"The soak comparison failed (exit {soak_exit}): no speed number is reported.",
            file=out,
        )
        return 1
    result = compare(read_timings(bn_path), read_timings(rust_path))
    print("| seed | BN µs/turn | Rust µs/turn | BN / Rust |", file=out)
    print("|---|---|---|---|", file=out)
    for s in result.seeds:
        print(
            f"| {s.seed} | {s.bn_ns_per_turn / 1000:.2f} | {s.rust_ns_per_turn / 1000:.2f} "
            f"| {s.ratio:.2f} |",
            file=out,
        )
    print(file=out)
    bn_median = statistics.median(s.bn_ns_per_turn for s in result.seeds) / 1000
    rust_median = statistics.median(s.rust_ns_per_turn for s in result.seeds) / 1000
    print(
        f"Time per turn, median over seeds: BN {bn_median:.2f} µs, Rust {rust_median:.2f} µs",
        file=out,
    )
    print(
        f"BN / Rust: median {result.median_ratio:.2f}x (min {result.min_ratio:.2f}x, "
        f"max {result.max_ratio:.2f}x) over {len(result.seeds)} seeds",
        file=out,
    )
    return 0


def read_timings(path):
    per_seed = {}
    with open(path) as f:
        next(f)
        for line in f:
            seed, _turn, ns = line.split("\t")
            per_seed.setdefault(int(seed), []).append(int(ns))
    return per_seed


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], sys.stdout))
