# Benchmark save and profiling

One command profiles the **Reference build** on the **Benchmark save** ([issue #16](https://github.com/adamico/Cataclysm-RD/issues/16), D16 and D17 of [rust-port-decisions.md](../docs/research/rust-port-decisions.md)):

```bash
bench/profile.sh                      # 5 seeds x 500 turns, then a re-run of seed 1
bench/profile.sh --seeds 1,2 --turns 100 --no-repeat --out /tmp/x
```

It builds the Reference build when it is missing (RelWithDebInfo, curses, no tiles, with the flags of the spike's `reference/README.md`; heavy steps run under `nice -n 19 ionice -c3`, `ninja -j12`), reuses it otherwise, and builds `turn_bench` next to it. It then runs the save once per seed under `perf`, prints **Turn throughput** with its spread over the seeds, prints the profile split by the sixteen bounded contexts with mapgen apart, and re-runs the first seed to check that it does the same work. Results go to `~/.cache/cataclysm-rd/bench/runs/<time>/summary.json`, with one directory per run (`result.json`, `result.json.census.json`, `perf.data`).

Needs `perf` with `perf_event_paranoid` at most 2 (user-space sampling only), `clang`, `cmake`, `ninja`, `llvm-symbolizer` and `python3`.

## The Benchmark save (approved on the condition of an idle re-measurement, met by [#37](https://github.com/adamico/Cataclysm-RD/issues/37))

| What            | Value                                                                                                       |
| --------------- | ----------------------------------------------------------------------------------------------------------- |
| Save            | [`saves/benchmark_lab/`](saves/benchmark_lab), plain-file world format (save format V1, no `map.sqlite3`)   |
| Where           | The bottom of a science lab: start location `sloc_lab_finale`, core Content (`bn` mod) only                 |
| Made by         | `turn_bench create --world benchmark_lab --seed 16 --start sloc_lab_finale` (default traits)                |
| Character       | A "play now" character with the debug traits `DEBUG_NODMG`, `DEBUG_CLOAK`, `DEBUG_NOSCENT`, `DEBUG_SILENT`  |
| Seeds           | 1, 2, 3, 4, 5, set with BN's engine seed before anything draws (BN does not save RNG state)                 |
| Scripted action | Every turn: BN's pause action until the player has no moves left, then one `game::do_turn()`; 500 turns     |
| Reality bubble  | 15 x 15 submaps (the desktop default size 6), all z-levels                                                  |
| At load         | 484 monsters (zombie scientists, blobs, manhacks, lab security), about 3,500 items, 36 fields (mostly webs) |
| After 500 turns | about 350 monsters, 4,100 items and 200 to 250 fields (blood, acid, electricity from the lab's fights)      |

The character is a passive observer: invulnerable, unseen, unsmelled and silent, so the run never ends early and the lab is simulated on its own. A visible (only invulnerable) character gave the same profile within a few points on a 150-turn run, so the choice does not decide which kind of Dense area dominates.

Re-creating the save does not give identical files (save timestamps and map details differ), so the save in this directory is the record, not the command.

## The Reference build's settings

`turn_bench` writes these options before the game object (and its thread pool) exists:

- **Parallelism off:** `MULTITHREADING_ENABLED`, `PARALLEL_MONSTER_PLANNING`, `PARALLEL_MAP_CACHE`, `PARALLEL_SCENT_UPDATE` false. The run is single-threaded.
- **Approximations off:** `MONSTER_LOD_ENABLED` false (every monster at full detail); the shrinking bubbles (`ACTIVITY_MOBILE_BUBBLE_SIZE`, `ACTIVITY_IDLE_BUBBLE_SIZE`, `UNDERGROUND_BUBBLE_SIZE`, `VEHICLE_BUBBLE_SIZE`, `COMBAT_BUBBLE_SIZE`) at 0; the sleep skips (`SLEEP_SKIP_*`) and `ACTIVITY_SKIP_VISIBILITY` false. The activity fixed-window skip and the batch catch-up on load never trigger here (no activity, no time away).
- **Not switchable, noted:** fields are processed per submap on every loaded submap in `game::world_tick()`, and items and vehicles only on batch-eligible submaps (batch field decay). Out-of-bubble fire spread is forced off by BN itself.
- **Loading and drawing kept out:** `LAZY_BORDER` false (no border preloading during the turn loop), `AUTOSAVE` false, `ANIMATIONS` false, `COMPUTE_ACCELERATION` cpu, `SAFEMODE` false. No UI is ever drawn: Content loads headlessly, as in BN's test runner.
- **Memory layout pinned:** each run has a frozen wall clock (`turn_bench` defines `time()`), ASLR off, a fixed environment and fixed relative paths, so that one seed does the same work (see [Same seed, same work](#same-seed-same-work)).

`turn_bench` is a harness built from the untouched Baseline sources: it links every BN object except `main.cpp.o`. To call the private `game::start_game()` it opens access with a macro around one include, and it replaces libc's `time()` with a frozen clock; no BN file changes.

## The profile

`perf record -e cycles:u --user-callchains --call-graph dwarf,16384 -F 199 -k mono`. Each sample weighs the user cycles it stands for, so shares are shares of cycles, and the run also prints user cycles per turn, which machine load moves less than wall-clock throughput. The turn loop's `CLOCK_MONOTONIC` window, written by `turn_bench`, cuts the samples into **Simulation** (the turn loop) and loading (Content and the save).

Each sample goes to one bucket ([attribution/](attribution/), tested with `python3 -m unittest` there):

- **mapgen**, when any frame of its stack is mapgen (`src/mapgen/`, `map_extras`, `map::generate`, `overmap::generate`, `populate`, `place_*`). Reported apart and left out of the shares (D16).
- otherwise the context of the first BN source file on the stack, leaf first and innermost inline first. Code outside BN (the standard library, libc, vendored Lua) is charged to its BN caller.
- **Machinery** for BN infrastructure, **Frontend** for drawing code, **outside BN** when the stack has no BN frame.

Files go to contexts by the estimate's file-stem rule, each to its main context ([contexts.py](attribution/contexts.py)). Recounted with that table, the per-context line totals match [the estimate](../docs/estimate.md#size-of-the-job) within about 15%, except two: Turn loop is 26k against 9.1k because the table keeps `game.cpp` (17k lines, home of `do_turn`) in Turn loop, and Perception is 19k against 10.5k because it includes the 8.6k lines of GPU lighting the estimate leaves out (unused here: the CPU path runs).

## Same seed, same work

`result.json` holds a fingerprint of the end state (every monster's type, position and hit points, every field, the item counts, the clock). The re-run of the first seed must give the same fingerprint.

The Baseline repeats only when its memory layout does ([issue #30](https://github.com/adamico/Cataclysm-RD/issues/30)). When a monster plans, it walks each hostile faction's monsters in heap-address order (`Creature_tracker`'s faction sets compare monster pointers, `creature_tracker.h:23-33`, walked at `monmove.cpp:781-793`), and that order decides its target and how many tie-break draws it makes: the **Arbitrary order** of ADR 0007's candidate targets. Two runs with different layouts first part at such a walk, with the same engine state and a different number of `one_in` draws. Three things moved the layout, and each is now pinned, as a setting of the Reference build's runs:

- **The wall clock.** Lua seeds its string hashes from `time(NULL)` when BN makes its Lua state (`src/lua/lstate.c`, `luai_makeseed`), and Lua shares BN's heap, so a run started one second later did different work from turn 4 on. `turn_bench` defines `time()` itself, frozen at 2026-06-01 00:00 UTC for every caller in the binary; no BN source changes. This is why runs started together agreed and runs started apart did not, including `profile.sh`'s re-run of seed 1.
- **Addresses.** ASLR off (`setarch -R`); Lua's seed mixes in addresses too.
- **The environment and every path the run sees.** A fixed environment (`env -i HOME=. PATH=/usr/bin:/bin MALLOC_PERTURB_=165`), and fixed relative paths: `profile.sh` runs each seed in a temporary work directory, with the Baseline and `turn_bench` linked in and the save copied there, so `--out`, the checkout's place and the cache's place don't reach the layout. A longer `--user-dir` or environment alone gave a different run.

With all three pinned, runs of one seed repeat: three `profile.sh` runs one after another, minutes apart and each with a different `--out` and `TMPDIR` length, gave one fingerprint for all six runs of seed 1 and all three of seed 2 (300 turns), and a 500-turn run's re-run of seed 1 matched too. The layout still depends on the binary and the host's libraries, so a rebuilt `turn_bench`, another glibc or another machine may do different (still repeatable) work for one seed; the re-run line checks it each time. Run one `profile.sh` at a time: a second `perf` session with DWARF call graphs fails for want of perf's locked memory.

## Baseline (2026-11-29, idle machine, 5 seeds x 500 turns)

The idle re-measurement ([issue #37](https://github.com/adamico/Cataclysm-RD/issues/37)) is the Benchmark save's baseline: its spread is now small enough to tell a change in the work from noise. It used the `turn_bench` rebuilt with [#30](https://github.com/adamico/Cataclysm-RD/issues/30)'s frozen clock and pinned layout, so its runs repeat, and a rebuilt binary does different (still repeatable) work for a seed. Nothing else ran: the load average was 0.52 just before (1, 5, 15 min: 0.52, 0.56, 0.68), and the 1-minute load during each run, sampled every 5 s, was 0.5 to 0.9 (seed 1), then 1.0 to 1.3 (seeds 2 to 5 and the re-run), the run's own thread included.

| figure                      | loaded run (2026-11-28, load about 20)  | idle baseline (2026-11-29, load about 1)                           |
| --------------------------- | --------------------------------------- | ------------------------------------------------------------------ |
| Turn throughput             | 12.2 turns/s, stdev 3.5 (29%), 9.8-18.4 | **18.8 turns/s**, stdev 0.27 (1.4%), 18.3-19.0                     |
| User cycles per turn        | 340 M, stdev 39 M (12%), 271-364 M      | **269 M**, stdev 4 M (1.4%), 267-276 M                             |
| Perception                  | 65%                                     | 66.3%                                                              |
| Reality bubble              | 13%                                     | 13.3%                                                              |
| Machinery                   | 9%                                      | 9.1%                                                               |
| Turn loop                   | 4%                                      | 3.9%                                                               |
| Monsters                    | 3%                                      | 2.6%                                                               |
| Characters                  | 2%                                      | 1.7%                                                               |
| Fields                      | 2%                                      | 1.7%                                                               |
| Items                       | 1%                                      | 0.5%                                                               |
| the rest                    | under 1% each                           | Scripting 0.5%, the rest 0.1% or less each                         |
| Mapgen, turn loop / loading | 0% / 40%                                | 0.0% / 47%                                                         |
| Re-run of seed 1            | different work                          | same work (fingerprint `9bb54badd89e9334`), 18.94 vs 19.24 turns/s |

Per seed: 18.94, 19.03, 18.80, 18.92, 18.34 turns/s. The profile by context barely moved, so load changed the speed, not where the cycles go. User cycles per turn fell too (340 M to 269 M): a loaded machine costs cycles as well as time (shared caches, frequency), so even that figure is only comparable between runs on an idle machine. Loading's mapgen share moved from 40% to 47%; not investigated, since loading is outside the Simulation.

## First result (2026-11-28, proposed save, 5 seeds x 500 turns)

Measured while the machine ran other builds (load average about 20 on 24 threads), so the spread is mostly machine load. Superseded as the baseline by the idle re-measurement above.

- Turn throughput 12.2 turns/s, stdev 3.5 (29%), range 9.8 to 18.4; user cycles per turn 340 M, stdev 39 M (12%), range 271 to 364 M.
- Simulation by context (share of user cycles): Perception 65%, Reality bubble 13%, Machinery 9%, Turn loop 4%, Monsters 3%, Characters 2%, Fields 2%, Items 1%, the rest under 1% each. Mapgen 0% of the turn loop; 40% of loading.
- Light and visibility dominate (D17): the lightmap, the sunlight cache and shadowcasting, rebuilt for every z-level of the bubble by `map::build_map_cache` each turn. Fields are a small share on this save.
