"""Cut a soak layout from the Benchmark save's busiest field spots (issue #18).

    census_layout.py <field-map.tsv> <out.layout> [--region W H]

The field map is what `turn_bench run --field-map` writes after N turns: every
tile of each Reality bubble z-level holding a field. This picks the W x H window
of submaps, on one z-level, that holds the most field entries, and writes it in
the spike's layout format: terrain, furniture, radiation and fields, at region
tile coordinates. Items and creatures are left out, since the spike's soak
stubs only replay them.
"""

import sys
from collections import Counter

SEE = 12  # map squares per submap side


def read_tiles(text):
    tiles = {}
    for line in text.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        x, y, z, ter, furn, rad, fields = line.split()
        entries = []
        if fields != "-":
            for f in fields.split(","):
                fid, intensity, age = f.split(":")
                entries.append((fid, int(intensity), int(age)))
        tiles[(int(x), int(y), int(z))] = (ter, furn, int(rad), entries)
    return tiles


def derive_layout(text, w, h):
    tiles = read_tiles(text)
    fields_in = Counter()
    present = set()
    for (x, y, z), (_, _, _, entries) in tiles.items():
        sm = (x // SEE, y // SEE, z)
        present.add(sm)
        fields_in[sm] += len(entries)

    def window(sx, sy, z):
        return [(sx + i, sy + j, z) for j in range(h) for i in range(w)]

    candidates = []
    for sx, sy, z in present:
        cells = window(sx, sy, z)
        if all(c in present for c in cells):
            candidates.append((-sum(fields_in[c] for c in cells), z, sy, sx))
    if not candidates:
        raise ValueError(f"no complete {w}x{h} window of submaps in the field map")
    best, z, sy, sx = min(candidates)

    x0, y0 = sx * SEE, sy * SEE
    cut = [(x, y, tiles[(x0 + x, y0 + y, z)]) for y in range(h * SEE) for x in range(w * SEE)]
    commonest = Counter(ter for _, _, (ter, _, _, _) in cut).most_common()
    default_ter = min(commonest, key=lambda c: (-c[1], c[0]))[0]
    ters, furns, rads, fields = [], [], [], []
    for x, y, (ter, furn, rad, entries) in cut:
        if ter != default_ter:
            ters.append(f"ter {x} {y} {ter}")
        if furn != "f_null":
            furns.append(f"furn {x} {y} {furn}")
        if rad != 0:
            rads.append(f"rad {x} {y} {rad}")
        for fid, intensity, age in entries:
            fields.append(f"field {x} {y} {fid} {intensity} {age}")
    lines = [
        f"# cut from submaps ({sx},{sy},{z}) to ({sx + w - 1},{sy + h - 1},{z}): {-best} field entries",
        f"region {w} {h}",
        f"ter all {default_ter}",
    ]
    return "\n".join(lines + ters + furns + rads + fields) + "\n"


def main(argv, out=sys.stdout):
    args = list(argv)
    w, h = 3, 3
    if "--region" in args:
        i = args.index("--region")
        w, h = int(args[i + 1]), int(args[i + 2])
        del args[i : i + 3]
    if len(args) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    src, dst = args
    with open(src) as f:
        layout = derive_layout(f.read(), w, h)
    with open(dst, "w") as f:
        f.write(layout)
    print(layout.splitlines()[0].lstrip("# "), file=out)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
