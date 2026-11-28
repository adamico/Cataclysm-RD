import io
import os
import tempfile
import unittest

from fields_speed import compare, main


def write_timings(directory, name, rows):
    path = os.path.join(directory, name)
    with open(path, "w") as f:
        f.write("seed\tturn\tns\n")
        for seed, turn, ns in rows:
            f.write(f"{seed}\t{turn}\t{ns}\n")
    return path


class GateTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.bn = write_timings(self.dir.name, "bn.tsv", [(1, 1, 3000), (1, 2, 3000)])
        self.rust = write_timings(self.dir.name, "rust.tsv", [(1, 1, 1000), (1, 2, 1000)])

    def tearDown(self):
        self.dir.cleanup()

    def run_main(self, soak_exit):
        out = io.StringIO()
        code = main([self.bn, self.rust, "--soak-exit", str(soak_exit)], out)
        return code, out.getvalue()

    def test_failed_soak_reports_no_speed_number(self):
        code, text = self.run_main(1)
        self.assertEqual(code, 1)
        self.assertIn("soak comparison failed", text)
        self.assertNotIn("3.00", text)
        self.assertNotIn("ratio", text.lower())

    def test_passed_soak_reports_time_per_turn_and_ratio(self):
        code, text = self.run_main(0)
        self.assertEqual(code, 0)
        self.assertIn("| 1 | 3.00 | 1.00 | 3.00 |", text)
        self.assertIn("BN / Rust: median 3.00x (min 3.00x, max 3.00x) over 1 seeds", text)
        self.assertIn("Time per turn, median over seeds: BN 3.00 µs, Rust 1.00 µs", text)


class CompareTest(unittest.TestCase):
    def test_ratio_per_seed_is_bn_time_per_turn_over_rust_time_per_turn(self):
        bn = {1: [300, 500], 2: [800, 800]}
        rust = {1: [100, 100], 2: [200, 200]}
        result = compare(bn, rust)
        self.assertEqual([s.seed for s in result.seeds], [1, 2])
        self.assertEqual([s.bn_ns_per_turn for s in result.seeds], [400, 800])
        self.assertEqual([s.rust_ns_per_turn for s in result.seeds], [100, 200])
        self.assertEqual([s.ratio for s in result.seeds], [4.0, 4.0])

    def test_ratio_spread_over_seeds_is_median_min_and_max(self):
        bn = {1: [200], 2: [500], 3: [300]}
        rust = {1: [100], 2: [100], 3: [100]}
        result = compare(bn, rust)
        self.assertEqual(result.median_ratio, 3.0)
        self.assertEqual(result.min_ratio, 2.0)
        self.assertEqual(result.max_ratio, 5.0)

    def test_sides_with_different_seeds_are_refused(self):
        with self.assertRaisesRegex(ValueError, "seeds"):
            compare({1: [1], 2: [1]}, {1: [1], 3: [1]})

    def test_sides_with_different_turn_counts_are_refused(self):
        with self.assertRaisesRegex(ValueError, "turns"):
            compare({1: [1, 1]}, {1: [1]})


if __name__ == "__main__":
    unittest.main()
