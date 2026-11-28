"""Reads `perf script -F time,period,ip,dsoff --no-inline` output into samples."""

import re
from dataclasses import dataclass, field

HEADER = re.compile(r"^\s*(\d+\.\d+):\s+(\d+)\s*$")
FRAME = re.compile(r"^\s+[0-9a-f]+\s+\((.*?)(?:\+0x([0-9a-f]+))?\)\s*$")


@dataclass
class Sample:
    time: float
    period: int  # events (user cycles) the sample stands for
    frames: list = field(default_factory=list)  # (dso, offset), leaf first


def parse_samples(text):
    samples = []
    for line in text.splitlines():
        header = HEADER.match(line)
        if header:
            samples.append(Sample(float(header.group(1)), int(header.group(2))))
            continue
        frame = FRAME.match(line)
        if frame and samples:
            dso, offset = frame.groups()
            if offset is None or dso == "[unknown]":
                samples[-1].frames.append((None, None))
            else:
                samples[-1].frames.append((dso, int(offset, 16)))
    return samples
