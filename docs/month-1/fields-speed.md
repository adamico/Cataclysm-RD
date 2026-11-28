# Fields speed: the spike's Rust against BN

Issue #17 (spec #15, stories 9 to 13). Field-processing time per turn, the spike's Rust Fields against BN's Fields, on the spike's busy layout.

## Result

**The soak comparison passed in the same run (0 of 108 comparisons differ), so the number counts. BN is faster: BN's time per turn is 0.69x the Rust time (median over 10 seeds; 0.64x to 0.74x in the clean run, 0.62x to 0.99x in the noisier one). Put the other way, the spike's Rust takes about 1.45x as long per turn.**

| run                          | BN µs/turn (median over seeds) | Rust µs/turn | BN / Rust, median (min to max) | soak gate             |
| ---------------------------- | ------------------------------ | ------------ | ------------------------------ | --------------------- |
| 1 (before merging `month-1`) | 255.2                          | 361.6        | 0.69 (0.62 to 0.99)            | pass, 0 of 108 differ |
| 2 (after merging `month-1`)  | 226.8                          | 326.4        | 0.69 (0.64 to 0.74)            | pass, 0 of 108 differ |

The two runs did the same work. On both sides, every dump of run 2 is byte-identical to the same dump in run 1. The median ratio is the same in both runs. The absolute times moved by about 10 % between the runs, on both sides together, which is what you'd expect from the machine's load.

Per-seed tables are in [`bench/fields-speed/results/`](../../bench/fields-speed/results/). The time per turn grows from about 15 µs (BN) and 23 µs (Rust) at turn 1 to a plateau from turn 25 on, about 270 µs and 400 µs, as the fire and the gases spread. The ratio holds on the plateau too. In run 1, one BN seed (5) was slow over its whole run and gave the 0.99x. It was the machine, not the work: in run 2 the same seed, doing byte-identical work, gave 0.72x.

This is a first measurement of throwaway code. The spike was written for equivalence, not speed, and the spec rules out tuning it (D16, D17). It tells us that a straight translation, stubs included, does not come out faster by itself. It does not tell us how fast a designed Rust Fields would be.

## What ran

- **Layout:** `spike/soak/layouts/busy.layout`, a 3×3-submap region with fire on flammable floor, five gases, bees, electricity, a shock vent and a gas vent. That's about 250,000 BN draws per seed over 100 turns. No items and no creatures.
- **Seeds and turns:** the spike's fixed seed set (1, 2, 3, 5, 8, 13, 21, 34, 55, 89), 100 turns each.
- **C++ side:** the spike's recorder, its headless Fields driver, run without recording. It calls BN's own field processing for each submap of the region, in a fixed row-major order.
- **Rust side:** the spike's soak binary, with live dice (`BnDice` over SplitMix64).
- **Timed window:** one turn, meaning the loop over every submap plus the clock step, timed with a monotonic clock on each side. Loading, Content parsing, building the region and writing dumps all fall outside it.
- **Gate:** both runs write a dump every turn. The spike's own `compare_soak.py`, read from the untouched spike checkout, compares them: exact permutation tests at turns 25, 50 and 100, with Holm correction at α = 0.05. If it fails, `fields_speed.py` prints no number and exits 1.

## BN settings

- **Parallelism off.** The timing build sets `MULTITHREADING_ENABLED`, `PARALLEL_MONSTER_PLANNING`, `PARALLEL_MAP_CACHE` and `PARALLEL_SCENT_UPDATE` to false after loading options. BN's field processing reads none of them and has no threaded path. The driver also never starts a game turn, so the settings are stated here rather than load-bearing.
- **Approximations off.** `MONSTER_LOD_ENABLED` is set to false (there are no monsters on the layout anyway).
- **Batch field decay:** not exercised. It runs only when a submap comes back into the Simulation, and the driver never unloads one. It's an Approximation that the Reference build can't turn off (ADR 0004), and neither side includes it in what is timed.
- **Build:** the Reference build, BN at Baseline `e7b4976`, clang, `RelWithDebInfo` (`-O2 -g`). The recorder is compiled with BN's own flags. Rust uses the default `--release` profile (`opt-level = 3`, no LTO).

## Caveats

- **Stubbed neighbours.** On the Rust side, the Reality bubble, items and Combat are the spike's stubs. Its map store is a `BTreeMap` of submaps, and the region's submap order is collected and sorted again every turn. On the C++ side they are BN's real map buffer and submaps. Part of the gap may be the stubs, not Fields.
- **A toy RNG engine.** The Rust side draws from SplitMix64. BN draws from its engine, which at this Baseline is `std::minstd_rand0` (the issue says mt19937). The two streams differ, so the two sides do equivalent work only in distribution, which is what the soak gate checks. They don't do identical work turn by turn.
- **The recorder's draw hook.** The C++ side links the spike's recording copy of BN's RNG. When it isn't recording, each draw pays one extra branch. That slows BN slightly, if anything.
- **The machine was in use.** Other agents and the person's own work were running. The timed runs ran one at a time, without `nice` or `ionice`, and without pinning to a core. The CPU (Ryzen AI 9 HX 370) mixes two core types, and the scheduler may move a run between them. Run 1's slow BN seed 5 was that. The spread over seeds is the honest error bar.
- **Spread, not a confidence interval.** The ratio's spread is the min and max of ten per-seed ratios, each from one run per side. Two runs agree on the median.

## Reproduce

```bash
C=~/.cache/cataclysm-rd
bench/fields-speed/run.sh $C/spike $C/bn $C/bn-build $C/scratch/fields-speed/run1 [layout] [turns] [seeds-file]
```

The script never writes to the spike checkout. It copies its `spike/` tree into the work directory and applies the two timing patches to the copy. Then it builds the timing recorder and the soak binary (niced), records the layout's definitions for the Rust side (one seed, one turn, not timed), runs the two timed passes one after the other, runs the soak gate and prints the result. For another layout (story 14), pass it as the fifth argument. It has to be a soak layout with no items and no creatures, because the Rust stubs only replay those and don't simulate them. Keep the turns at 100 or more, since the gate checks turns 25, 50 and 100. Exit 0 means the gate passed and a number was printed. Exit 1 means the gate failed and no number was printed.

What the timing build adds to the spike's code (nothing else changes):

- [`recorder-timing.patch`](../../bench/fields-speed/recorder-timing.patch), on the recorder's driver: a `--time <tsv>` flag (refused together with `--record`) that writes `seed turn ns` per turn, around the per-turn submap loop. It also forces the settings above off.
- [`soak-timing.patch`](../../bench/fields-speed/soak-timing.patch), on the soak binary: the same `--time <tsv>` flag, timing the call that runs one turn.
- [`fields_speed.py`](../../bench/fields-speed/fields_speed.py) (tests: `python3 -m unittest discover -s bench/fields-speed`): pairs the two timings by seed, refuses mismatched seed sets or turn counts, and prints the gated table.
