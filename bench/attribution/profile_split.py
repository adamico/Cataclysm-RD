"""Splits perf samples by bounded context, with mapgen reported apart (D16)."""

import collections
import re

from contexts import context_of, source_stem

MAPGEN = "mapgen"
OUTSIDE_BN = "outside BN"

MAPGEN_FUNCTION = re.compile(r"^(overmap::(generate|populate|place_\w+)|(tiny)?map::generate)\b")


def is_mapgen(function, path):
    stem = source_stem(path)
    if stem is not None and (stem.startswith("mapgen/") or stem == "map_extras"):
        return True
    return bool(function and MAPGEN_FUNCTION.match(function))


def bucket_of(sample, resolve):
    """The sample's bucket: mapgen if any frame on its stack is mapgen, otherwise
    the context of the first BN file, leaf first and innermost inline first."""
    owner = None
    for dso, offset in sample.frames:
        if dso is None:
            continue
        for function, path in resolve(dso, offset):
            if is_mapgen(function, path):
                return MAPGEN
            if owner is None:
                owner = context_of(path)
    return owner or OUTSIDE_BN


def split_profile(samples, resolve, window):
    """User cycles per bucket, for samples whose time is inside [start, end]."""
    start, end = window
    cycles = collections.Counter()
    for s in samples:
        if start <= s.time <= end:
            cycles[bucket_of(s, resolve)] += s.period
    return dict(cycles)
