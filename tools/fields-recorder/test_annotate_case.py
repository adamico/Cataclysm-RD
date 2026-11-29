"""annotate_case.py through its command line, with a stand-in addr2line on PATH.

    python3 -m unittest discover -s tools/fields-recorder
"""
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("annotate_case.py")

# Answers like `addr2line -a -i -C -f`: the address, then function and location
# per frame. 0x100 (pc 0x101) is inlined from rng.h into a rule; the rest are
# one frame each. Every run is logged, one line of addresses per process.
FAKE_ADDR2LINE = textwrap.dedent(
    """\
    #!/usr/bin/env python3
    import os, sys
    addrs = sys.argv[sys.argv.index("-e") + 2:]
    with open(os.environ["FAKE_ADDR2LINE_LOG"], "a") as log:
        log.write(" ".join(addrs) + "\\n")
    for a in addrs:
        n = int(a, 16)
        print("0x%016x" % n)
        if n == 0x100:
            print("rng(int, int)")
            print("/bn/src/rng.h:12")
            print("fire_rule(field_entry&)")
            print("/bn/src/field.cpp:40 (discriminator 3)")
        else:
            print("rule_%x()" % n)
            print("/bn/src/sol/../monmove.cpp:%d" % n)
    """
)

CASE_A = (
    '{"k":"header","format":"x"}\n'
    '{"k":"draw","i":0,"d":0,"fn":"rng","r":1,"pc":"0x101"}\n'
    '{"k":"draw","i":1,"d":1,"fn":"rng","r":2,"pc":"0x999"}\n'
    '{"k":"mark","label":"call","pc":"0x201"}\n'
)
CASE_B = '{"k":"draw","i":0,"d":0,"fn":"one_in","r":0,"pc":"0x201"}\n'

ANNOTATED_A = (
    '{"k":"header","format":"x"}\n'
    '{"k":"draw","i":0,"d":0,"fn":"rng","r":1,"pc":"0x101",'
    '"src":"src/field.cpp:40 (fire_rule) via src/rng.h:12"}\n'
    '{"k":"draw","i":1,"d":1,"fn":"rng","r":2,"pc":"0x999"}\n'
    '{"k":"mark","label":"call","pc":"0x201","src":"src/monmove.cpp:512 (rule_200)"}\n'
)
ANNOTATED_B = '{"k":"draw","i":0,"d":0,"fn":"one_in","r":0,"pc":"0x201","src":"src/monmove.cpp:512 (rule_200)"}\n'


class AnnotateCase(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        fake = bin_dir / "addr2line"
        fake.write_text(FAKE_ADDR2LINE)
        fake.chmod(0o755)
        self.log = self.dir / "addr2line.log"
        self.env = dict(os.environ, PATH=f"{bin_dir}:{os.environ['PATH']}", FAKE_ADDR2LINE_LOG=str(self.log))

    def annotate(self, *args):
        return subprocess.run(
            [sys.executable, "-I", str(SCRIPT), "recorder", *args],
            env=self.env, check=True, capture_output=True, text=True,
        ).stdout

    def case(self, name, text):
        path = self.dir / name
        path.write_text(text)
        return path

    def addr2line_runs(self):
        return self.log.read_text().splitlines()

    def test_one_case_is_printed_with_the_call_site_of_each_depth_0_draw_and_pc_mark(self):
        self.assertEqual(self.annotate(str(self.case("a.case.jsonl", CASE_A))), ANNOTATED_A)

    def test_in_place_rewrites_every_case_as_one_case_alone_would_print(self):
        a = self.case("a.case.jsonl", CASE_A)
        b = self.case("b.case.jsonl", CASE_B)
        self.assertEqual(self.annotate("--in-place", str(a), str(b)), "")
        self.assertEqual(a.read_text(), ANNOTATED_A)
        self.assertEqual(b.read_text(), ANNOTATED_B)

    def test_in_place_resolves_every_pc_of_every_case_in_one_addr2line_run(self):
        a = self.case("a.case.jsonl", CASE_A)
        b = self.case("b.case.jsonl", CASE_B)
        self.annotate("--in-place", str(a), str(b))
        self.assertEqual(self.addr2line_runs(), ["0x100 0x200"])

    def test_summary_counts_depth_0_draws_per_call_site(self):
        out = self.annotate(str(self.case("a.case.jsonl", CASE_A)), "--summary")
        self.assertEqual(out, "       1  rng              src/field.cpp:40 (fire_rule) via src/rng.h:12\n")


if __name__ == "__main__":
    unittest.main()
