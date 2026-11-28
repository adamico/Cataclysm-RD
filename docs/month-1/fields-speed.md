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

## Repeat on the Benchmark save's busiest field spots (#18)

Issue #18 (spec #15, story 14). The same timed soak pair, on a layout cut from the [Benchmark save](../../bench/README.md) instead of the spike's busy layout.

### Fields hardly matter in the Benchmark save

**In the Benchmark save, Fields take about 2 % of the turn loop's cycles** (#16: 5 seeds of 500 turns, see [`bench/README.md`](../../bench/README.md)). Perception takes 65 %, the Reality bubble 14 %, Monsters 3 %. A port that made Fields free would make the save's turns about 2 % faster. So the result below says how the spike's Fields compares on the save's own field mix. It doesn't move the overall speed of the port much either way.

### Result

**The soak comparison passed in all three runs (0 of 24 comparisons differ), so the numbers count. On this layout the two sides are level: BN / Rust time per turn was 1.21x, 0.98x and 0.87x (median over 10 seeds) in three runs that did byte-identical work. Both take about 6 to 8 µs per turn, and at that size the run-to-run noise is bigger than any gap between them.** On the spike's busy layout, BN was clearly faster (0.69x).

| run | BN µs/turn (median over seeds) | Rust µs/turn | BN / Rust, median (min to max) | soak gate            | load average (1 min) before BN, before Rust |
| --- | ------------------------------ | ------------ | ------------------------------ | -------------------- | ------------------------------------------- |
| 1   | 7.71                           | 6.26         | 1.21 (0.81 to 1.74)            | pass, 0 of 24 differ | 6.98, 6.40                                  |
| 2   | 6.14                           | 6.38         | 0.98 (0.83 to 1.04)            | pass, 0 of 24 differ | 5.87, 6.25                                  |
| 3   | 6.46                           | 7.27         | 0.87 (0.69 to 0.94)            | pass, 0 of 24 differ | 4.97, 4.78                                  |

The machine has 24 hardware threads, so a load of 5 to 7 left it mostly idle. Every dump of runs 2 and 3, on both sides, is byte-identical to the same dump in run 1, so the swings are timing noise, not different work. Per-seed tables, timings and load averages are in [`bench/fields-speed/results/benchmark-lab-500/`](../../bench/fields-speed/results/benchmark-lab-500/).

The gate has little to work with here. Of its 24 comparisons, the 12 on blood have no spread between seeds at all: blood stays put for the whole 100 turns, so those rows only check that both sides leave it alone. The 12 on acid do have spread, as the acid decays from 31 tiles to about 18.

### The layout

[`bench/fields-speed/layouts/benchmark-lab-500.layout`](../../bench/fields-speed/layouts/benchmark-lab-500.layout) is cut from the save as follows:

1. **Run the save for 500 turns** with `turn_bench run --seed 1 --turns 500 --field-map <tsv>` (seed 1, the pinned environment of `bench/profile.sh`, without perf). The new `--field-map` flag writes, at the end, every tile of each Reality bubble z-level that holds a field: terrain, furniture, radiation and each field's intensity and age. Four z-levels of the lab held fields (z −10, −9, −4, −2). The run's census is in the results folder.
2. **Pick the busiest window.** [`census_layout.py`](../../bench/fields-speed/census_layout.py) takes the 3×3 window of submaps, on one z-level, that holds the most field entries. A 3×3 window is the size of the spike's busy layout, and it keeps the submaps' real neighbours, so fields that cross a submap edge still find the right tiles. The winner was absolute submaps (202,325,−2) to (204,327,−2): 50 of the bubble's 229 field entries at turn 500, 31 acid and 19 blood. The census of #16's own seed-1 run had electricity too (27 entries). This run had none, because runs of one seed don't repeat (see #16).
3. **Write it in the spike's layout format.** Terrain (the commonest, `t_strconc_floor`, is the default), furniture, radiation (none was set) and the fields at region tile coordinates. Items and creatures are left out, as the soak stubs require. The lab's walls, glass, doors, counters and lockers are all kept.

### What this layout leaves out

- **What keeps the save's fields coming.** In the save, the blood and acid come from fights between monsters, turrets and lab bots. With no creatures, the layout only lets the fields that are already there age and decay. So the timed work is the field processing of a field-dense lab corner, not the rate at which the save makes new fields.
- **Most of what the save's 2 % covers.** The 2 % counts every cycle in BN's field source files, and that covers more than the processing of one corner. The rough sizes: 2 % of about 340 M cycles per turn is about 7 M cycles, roughly 1.5 to 2 ms per turn. This layout's processing takes about 6 µs. The rest is probably the processing of the other submaps with fields, the walk over every submap in the bubble, and the effects of fields on the save's hundreds of creatures. That breakdown hasn't been measured: #16's profile groups time by file, not by function.
- **Fixed cost per turn.** At about 6 µs per turn, the fixed cost of each side's turn (the Rust stub re-sorts its submap order every turn; BN walks nine submaps) may be a large part of what's timed. This wasn't measured on its own.

The caveats of the first comparison all still hold: the stubbed neighbours, the different RNG engines, the recorder's draw hook, no core pinning on a hybrid CPU, and builds at `-O2` against `opt-level = 3`. One thing changed: the whole of `run.sh` ran under `nice -n 19 ionice -c3`, the timed passes included, because the machine is shared. `run.sh` now writes the load average before and after each timed pass.

### Reproduce

```bash
C=~/.cache/cataclysm-rd
bench/turn_bench/build.sh $C/bn $C/bn-build $C/scratch/turn_bench
setarch -R env -i HOME=$HOME PATH=/usr/bin:/bin MALLOC_PERTURB_=165 \
    $C/scratch/turn_bench/turn_bench run --bn $C/bn --user-dir $C/scratch/ud \
    --save bench/saves/benchmark_lab --seed 1 --turns 500 \
    --out $C/scratch/census/result.json --field-map $C/scratch/census/field-map.tsv
python3 -I bench/fields-speed/census_layout.py $C/scratch/census/field-map.tsv my.layout   # --region W H
nice -n 19 ionice -c3 bench/fields-speed/run.sh $C/spike $C/bn $C/bn-build $C/scratch/fs-run1 \
    "$PWD/bench/fields-speed/layouts/benchmark-lab-500.layout" 100
```

The `--out` folder must exist. Because runs of one seed don't repeat, a fresh census run gives a different cut, so the committed layout is the one that was timed. The tests of the cut: `python3 -m unittest discover -s bench/fields-speed`.
