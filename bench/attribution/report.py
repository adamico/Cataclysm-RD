"""Turn throughput over seeds, and context shares of the Simulation profile."""

import collections
import statistics

from profile_split import MAPGEN


def throughput(turns_per_second):
    values = list(turns_per_second)
    mean = statistics.fmean(values)
    stdev = statistics.stdev(values) if len(values) > 1 else 0.0
    return {
        "mean": mean,
        "stdev": stdev,
        "min": min(values),
        "max": max(values),
        "relative_stdev": stdev / mean,
    }


def shares(*profiles):
    """Shares of the Simulation cycles by bucket, largest first; mapgen apart."""
    total = collections.Counter()
    for profile in profiles:
        total.update(profile)
    mapgen = total.pop(MAPGEN, 0)
    simulation = sum(total.values())
    ordered = sorted(total.items(), key=lambda kv: (-kv[1], kv[0]))
    return {
        "simulation_cycles": simulation,
        "mapgen_cycles": mapgen,
        "contexts": [(name, n / simulation) for name, n in ordered],
    }
