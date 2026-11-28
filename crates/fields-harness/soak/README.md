# Fields soak run

The Fields-only soak run from the spike ([issue 14](https://github.com/adamico/Cataclysm-RD/issues/14)): both sides run the same layout for 100 turns over the fixed seeds in `seeds.txt`, and `compare_soak.py` compares them statistically. `SOAK_RESULT.md` and `results/` are the spike's record, kept unchanged; its commands name the spike's paths and the C++ runner, which stays on the spike branch with the recorder.

- **Rust side:** `cargo run --release -p fields-harness --bin soak -- layouts/busy.layout busy-defs.case.jsonl seeds.txt 100 <out-dir> [--dump-every]`, with BN's Content at `$RD_CONTENT_DIR`. `summarise_dumps.py` and `compare_soak.py` read its dumps as they read the recorder's.
- **`busy-defs.case.jsonl`:** BN's terrain and furniture definitions for the busy layout: a zero-turn `bn-draws/2` case of it from the recorder (`tools/fields-recorder`, `--seeds 1 --turns 0 --record --case busy`). The spike used a recorded busy case too large to commit.
- **On every commit:** `tests/soak.rs` reruns the Rust side on the busy layout and checks that its turn-100 summary equals the spike's (`results/busy-100turns.rust.summary.tsv`) row for row. That run passed the comparison against BN, so the verdict carries over. A fresh comparison against BN needs the C++ runner and is a milestone check.
