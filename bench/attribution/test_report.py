import unittest

from report import shares, throughput


class Throughput(unittest.TestCase):
    def test_mean_and_spread_over_seeds(self):
        t = throughput([10.0, 12.0, 14.0])
        self.assertAlmostEqual(t["mean"], 12.0)
        self.assertAlmostEqual(t["stdev"], 2.0)
        self.assertEqual((t["min"], t["max"]), (10.0, 14.0))
        self.assertAlmostEqual(t["relative_stdev"], 2.0 / 12.0)

    def test_one_seed_has_no_spread(self):
        self.assertEqual(throughput([5.0])["stdev"], 0.0)


class Shares(unittest.TestCase):
    def test_mapgen_is_left_out_of_the_simulation_total(self):
        s = shares({"Monsters": 60, "Fields": 20, "outside BN": 20, "mapgen": 100})
        self.assertEqual(s["simulation_cycles"], 100)
        self.assertEqual(s["mapgen_cycles"], 100)
        self.assertEqual(
            s["contexts"], [("Monsters", 0.6), ("Fields", 0.2), ("outside BN", 0.2)]
        )

    def test_sums_profiles_of_several_seeds(self):
        s = shares({"Monsters": 1}, {"Monsters": 2, "Fields": 1})
        self.assertEqual(s["contexts"], [("Monsters", 0.75), ("Fields", 0.25)])


if __name__ == "__main__":
    unittest.main()
