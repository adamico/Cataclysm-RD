import unittest

from perf_script import Sample
from profile_split import MAPGEN, OUTSIDE_BN, split_profile

BIN = "/bench/turn_bench"
LIBC = "/usr/lib/libc.so.6"

# Inline chains per address, innermost first: what the symbolizer would say.
CODE = {
    (BIN, 0x10): [("std::vector::size", "/usr/include/c++/16/bits/stl_vector.h"),
                  ("map::process_fields_in_submap", "/bn/src/map/map_field.cpp")],
    (BIN, 0x20): [("game::monmove", "/bn/src/game.cpp")],
    (BIN, 0x30): [("monster::move", "/bn/src/monmove.cpp")],
    (BIN, 0x40): [("mapgen_function_json::generate", "/bn/src/mapgen/mapgen.cpp")],
    (BIN, 0x50): [("overmap::generate", "/bn/src/overmap.cpp")],
    (BIN, 0x60): [("overmap::ter", "/bn/src/overmap.cpp")],
    (LIBC, 0x1): [("malloc", None)],
}


def resolve(dso, offset):
    return CODE.get((dso, offset), [])


def sample(time, *frames, cycles=1):
    return Sample(time, cycles, list(frames))


class SplitByContext(unittest.TestCase):
    def split(self, samples, window=(0.0, 100.0)):
        return split_profile(samples, resolve, window)

    def test_a_sample_goes_to_the_first_bn_file_in_its_inline_chain(self):
        counts = self.split([sample(1, (BIN, 0x10), (BIN, 0x20))])
        self.assertEqual(counts, {"Fields": 1})

    def test_code_outside_bn_is_charged_to_its_bn_caller(self):
        counts = self.split([sample(1, (LIBC, 0x1), (BIN, 0x30), (BIN, 0x20))])
        self.assertEqual(counts, {"Monsters": 1})

    def test_mapgen_anywhere_on_the_stack_is_reported_apart(self):
        counts = self.split(
            [
                sample(1, (BIN, 0x30), (BIN, 0x40), (BIN, 0x20)),
                sample(2, (LIBC, 0x1), (BIN, 0x50)),
                sample(3, (BIN, 0x60), (BIN, 0x20)),
            ]
        )
        self.assertEqual(counts, {MAPGEN: 2, "World generation": 1})

    def test_samples_without_any_bn_frame(self):
        counts = self.split([sample(1, (LIBC, 0x1)), sample(2, (None, None))])
        self.assertEqual(counts, {OUTSIDE_BN: 2})

    def test_a_sample_weighs_the_cycles_it_stands_for(self):
        counts = self.split([sample(1, (BIN, 0x20), cycles=300), sample(2, (BIN, 0x30), cycles=100)])
        self.assertEqual(counts, {"Turn loop": 300, "Monsters": 100})

    def test_only_samples_inside_the_window_count(self):
        counts = self.split(
            [sample(1, (BIN, 0x20)), sample(5, (BIN, 0x30)), sample(9, (BIN, 0x20))],
            window=(2.0, 8.0),
        )
        self.assertEqual(counts, {"Monsters": 1})


if __name__ == "__main__":
    unittest.main()
