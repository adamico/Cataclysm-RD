import io
import os
import tempfile
import unittest

from census_layout import derive_layout, main

HEADER = "# x y z ter furn rad fields\n"


def submap(sx, sy, z, fields=None, ter="t_floor", furn="f_null", rad=0, cells=None):
    """Every tile of one submap; `fields` maps a local (x, y) to a field list."""
    fields = fields or {}
    cells = cells or {}
    lines = []
    for ly in range(12):
        for lx in range(12):
            t, f, r = cells.get((lx, ly), (ter, furn, rad))
            fl = fields.get((lx, ly), "-")
            lines.append(f"{sx * 12 + lx} {sy * 12 + ly} {z} {t} {f} {r} {fl}\n")
    return "".join(lines)


def directives(layout, kind):
    return [line.split()[1:] for line in layout.splitlines() if line.split()[:1] == [kind]]


class WindowTest(unittest.TestCase):
    def test_one_submap_window_takes_the_busiest_submap_at_local_coordinates(self):
        text = HEADER + submap(10, 20, -4, {(3, 4): "fd_blood:1:500"}) + submap(
            11, 20, -4, {(0, 0): "fd_acid:2:30", (5, 7): "fd_blood:1:12,fd_smoke:3:-4"}
        )
        layout = derive_layout(text, 1, 1)
        self.assertEqual(directives(layout, "region"), [["1", "1"]])
        self.assertEqual(
            directives(layout, "field"),
            [
                ["0", "0", "fd_acid", "2", "30"],
                ["5", "7", "fd_blood", "1", "12"],
                ["5", "7", "fd_smoke", "3", "-4"],
            ],
        )

    def test_terrain_furniture_and_radiation_are_kept_with_the_commonest_terrain_as_default(self):
        cells = {(1, 2): ("t_wall", "f_null", 0), (4, 4): ("t_floor", "f_table", 0), (6, 0): ("t_floor", "f_null", 7)}
        text = HEADER + submap(3, 3, 0, {(0, 0): "fd_web:1:0"}, ter="t_thconc_floor", cells=cells)
        layout = derive_layout(text, 1, 1)
        ters = directives(layout, "ter")
        self.assertEqual(ters[0], ["all", "t_thconc_floor"])
        self.assertEqual(sorted(ters[1:]), [["1", "2", "t_wall"], ["4", "4", "t_floor"], ["6", "0", "t_floor"]])
        self.assertEqual(directives(layout, "furn"), [["4", "4", "f_table"]])
        self.assertEqual(directives(layout, "rad"), [["6", "0", "7"]])

    def test_wider_window_takes_the_complete_window_with_most_fields_on_one_z_level(self):
        five = {(i, 0): "fd_blood:1:1" for i in range(5)}
        text = (
            HEADER
            + submap(0, 0, -2)
            + submap(1, 0, -2, {(2, 2): "fd_acid:1:1"})
            + submap(2, 0, -2, {(3, 9): "fd_blood:2:5", (11, 11): "fd_web:1:0"})
            + submap(5, 5, -4, five)  # busier, but has no neighbour to fill a 2x1 window
        )
        layout = derive_layout(text, 2, 1)
        self.assertEqual(directives(layout, "region"), [["2", "1"]])
        self.assertEqual(
            directives(layout, "field"),
            [["2", "2", "fd_acid", "1", "1"], ["15", "9", "fd_blood", "2", "5"], ["23", "11", "fd_web", "1", "0"]],
        )


class MainTest(unittest.TestCase):
    def test_writes_the_layout_and_says_which_submaps_it_was_cut_from(self):
        with tempfile.TemporaryDirectory() as d:
            src = os.path.join(d, "field-map.tsv")
            dst = os.path.join(d, "cut.layout")
            with open(src, "w") as f:
                f.write(HEADER + submap(203, 328, -4, {(1, 1): "fd_blood:1:1", (2, 1): "fd_acid:1:1"}))
            out = io.StringIO()
            code = main([src, dst, "--region", "1", "1"], out)
            self.assertEqual(code, 0)
            with open(dst) as f:
                layout = f.read()
            self.assertIn("(203,328,-4)", layout.splitlines()[0])
            self.assertIn("2 field entries", layout.splitlines()[0])
            self.assertEqual(len(directives(layout, "field")), 2)
            self.assertIn("(203,328,-4)", out.getvalue())


if __name__ == "__main__":
    unittest.main()
