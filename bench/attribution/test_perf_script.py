import unittest

from perf_script import parse_samples

# Shape of `perf script -F time,period,ip,dsoff --no-inline` with dwarf call graphs.
OUTPUT = """\
 3479.287289:          1
\t    7fa0ed29b7e0 (/usr/lib/ld-linux-x86-64.so.2+0x217e0)

 3489.900001:    2500000
\t    55ff8ea214e6 (/bench/turn_bench+0x3d1c4e6)
\t    55ff8ea210f2 (/bench/turn_bench+0x3d1c0f2)
\t    7fa0ed29b7e7 ([unknown])

"""


class PerfScriptOutput(unittest.TestCase):
    def test_reads_each_sample_with_its_time_and_frames_leaf_first(self):
        samples = parse_samples(OUTPUT)
        self.assertEqual(len(samples), 2)
        self.assertAlmostEqual(samples[1].time, 3489.900001)
        self.assertEqual(
            samples[1].frames,
            [("/bench/turn_bench", 0x3D1C4E6), ("/bench/turn_bench", 0x3D1C0F2), (None, None)],
        )

    def test_reads_the_event_count_each_sample_stands_for(self):
        self.assertEqual([s.period for s in parse_samples(OUTPUT)], [1, 2500000])

    def test_a_single_frame_sample(self):
        samples = parse_samples(OUTPUT)
        self.assertEqual(samples[0].frames, [("/usr/lib/ld-linux-x86-64.so.2", 0x217E0)])

    def test_last_sample_without_trailing_blank_line(self):
        samples = parse_samples(OUTPUT.rstrip("\n"))
        self.assertEqual(len(samples), 2)


if __name__ == "__main__":
    unittest.main()
