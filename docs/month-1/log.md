# Month 1 log

Hours and token use per ticket of [spec #15](https://github.com/adamico/Cataclysm-RD/issues/15), by kind of work: profiling, comparison, harness and recorder, Monsters design, refactor.

## #17 Time the spike's Fields against BN's Fields

Result: [fields-speed.md](fields-speed.md).

| kind of work | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                                                           |
| ------------ | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| comparison   | 0           | about 25 min     | about 150k       | reading the spike's recorder, soak and compare scripts; timing patches; `fields_speed.py` test-first; `run.sh`; two timed runs (about 1.5 min each, builds included); write-up |

The agent wall clock covers the whole ticket, both runs included. The token figure is an estimate, because the agent can't read its own meter.

## #25 Monsters design

Result: [ADR 0007](../adr/0007-monsters-design.md), and **Plan** and **Arrival order** in the [Game glossary](../game/GLOSSARY.md).

| kind of work    | human hours | agent wall clock | tokens (approx.) | what                                                                         |
| --------------- | ----------- | ---------------- | ---------------- | ---------------------------------------------------------------------------- |
| Monsters design | 0           | about 7 min      | about 200k       | fact-finding in BN's monster turn, RNG, hordes and neighbours                |
| Monsters design | about 0.3 h | about 20 min     | not measured     | grilling in three rounds (17 decisions), drafting the ADR and glossary terms |

The person's hours come from the session's message timestamps, not a timer. The grilling ran from 14:04 to 14:26 UTC on 2026-11-28 (22 min elapsed). The person was reading and deciding for about 17 min of that: 4 min on round 1, 10 min on round 2, under 1 min on round 3, and 1 min reviewing the ADR. The rest was waiting on the fact-finding agent. All 17 recommendations were accepted as drafted.

## #19 Carry Fields onto main

Result: the Rust workspace in [crates/](../../crates/README.md), and [ADR 0008](../adr/0008-fields-quirks.md).

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                                                           |
| -------------------- | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| harness and recorder | 0           | about 30 min     | about 300k       | setup-rust-deep-modules (layer table from ADR 0006, xtask, bite checks); carrying the crates and cases; Content loading through serde; renames; tests out of `src/`; CI; merge |
| harness and recorder | 0           | about 8 min      | about 1.36M      | lint pass in four parallel agents (Fields twice, dice and stubs, harness), about 7 min each, overlapping                                                                       |

The person spent no time on this ticket. The agent wall clock runs from about 14:55 to 15:35 CET, with the four lint agents inside it. Their tokens are the harness's own counts; the main agent's are an estimate.

## #23 Agent roles for the swarm

Result: the [roles and escalation rules](../agents/roles.md), the three role definitions in [`.claude/agents/`](../../.claude/agents/), and `rd-checks --roles`, which CI runs on pull requests.

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                |
| -------------------- | ----------- | ---------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| harness and recorder | 0           | about 15 min     | about 150k       | reading the skills, ADRs and harness; the role check test-first in rd-checks; roles.md and the three role definitions; CI step; log |
| harness and recorder | 0           | about 9 min      | about 228k       | dry run: translator (2.8 min, 82k), test-writer (3.2 min, 71k, mutation gate 77 s), reviewer (2.9 min, 75k), one after the other    |

The person spent no time on this ticket. The agent wall clock runs from about 15:33 to 15:58 CET, with the dry run from 15:42 to 15:52. The dry run's tokens are the harness's counts for each role's session; the main agent's are an estimate.

**The dry run.** The change: name the fire rule's "burn the surface away" roll once instead of in four branches, and spell out the fire's intensity (commit 7364293, `Agent-Role: translator`). Each role ran as a fresh session with only its role's file and the handoff from the role before it.

- The translator made the change and handed off the rules it touched, the layouts expected to exercise them, and the mutation targets. All replay tests still passed.
- The test-writer ran `cargo mutants --in-diff` on the translator's diff: 39 mutants, 38 caught, 1 missed. The missed one swaps `*` for `/` in a fire's aging by `10 × intensity × turns this tick`. It survives because the harness always runs at one turn per tick and every recorded case was made that way. The gap predates the change: the rename only brought the line into the diff. Closing it needs cases recorded at more than one turn per tick, which touches the case format #20 is changing, so the test-writer committed nothing and escalated.
- The reviewer found the change clean on the Standards, Spec and ADR axes (ADRs 0002 to 0008), with the relay checks passing, and escalated the same open mutant rather than approving.

Lessons for the swarm: the mutation gate on a diff surfaces older gaps on any line a change touches, so a rename can block a relay; and one turn per tick is a blind spot of every Fields case, for #20 or a follow-up to cover.

## #20 Keyed replay

Result: the recorder on main in [tools/fields-recorder](../../tools/fields-recorder/README.md), case format `bn-draws/2` ([CASE_FORMAT.md](../../tools/fields-recorder/CASE_FORMAT.md)), and every Fields case re-recorded from the Reference build.

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                                                     |
| -------------------- | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| harness and recorder | 0           | about 15 min     | about 120k       | finding a per-entry hook in BN's loop without touching BN (link-time wrap of `field_entry::get_field_type`, call site found by gdb); recorder changes and rebuild (37 s) |
| harness and recorder | 0           | about 10 min     | about 10k        | re-recording all 47 layouts (9.5 min, `addr2line` dominates); checking every draw equals the spike's `bn-draws/1` cases                                                  |
| harness and recorder | 0           | about 15 min     | about 120k       | `Dice::begin_unit`, `fields::ReplayUnit`, the keyed case reader and `ReplayDice`, the reversed-order and mismatch tests, docs, checks, merge                             |

The person spent no time on this ticket. The agent wall clock runs from about 15:33 to 16:05 CET, with the re-recording inside it. The token figures are estimates: the agent can't read its own meter.

## #22 Oracle and layering gates in CI

Result: the `mutants` CI job and `.cargo/mutants.toml`, Fields' [COVERAGE.md](../../crates/fields/COVERAGE.md), the Ports section of its [INTERFACE.md](../../crates/fields/INTERFACE.md), and the fixture tests in `xtask/tests/`.

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                               |
| -------------------- | ----------- | ---------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| harness and recorder | 0           | about 45 min     | about 300k       | cargo-mutants set-up; `check-oracle`, `coverage` and the Ports page in xtask, test-first on fixture workspaces; layering fixtures; CI job; merge   |
| harness and recorder | 0           | about 28 min     | (in the above)   | four full mutation runs on Fields (about 7 min each, 4 jobs), inside the wall clock above: a first look, the report, and a re-run after each merge |

The person spent no time on this ticket. The gate fails today: of 1492 mutants (after merging #20's keyed replay), 582 survive and 4 time out, mostly in rules no recorded case reaches (`player_in_field`, the `map_rules` entry points, the heap Quirk). Only batch decay is listed as statistical-only. The token figure is an estimate.

## #21 Run the creature cases through Fields' Creature-facing port

Result: `fields::creatures_in_fields`, one pass of the fields over the **Creatures** in an area, is Fields' entry point for creatures, and the per-creature rules are private. All 17 creature layouts (the spec counted 7) are re-recorded from the Reference build with replay units on the creature's tile (`fields::CreatureUnit`), and their replay tests drive the pass. Draws and dumps equal the previous cases'.

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                |
| -------------------- | ----------- | ---------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| harness and recorder | 0           | about 12 min     | about 90k        | reading the notes, BN's creature loops and the recorder; creature unit sites in the recorder and `build.sh` (gdb), rebuild          |
| harness and recorder | 0           | about 6 min      | about 10k        | re-recording the 17 creature layouts (4.8 min); checking their draws and dumps, and three area layouts, against the committed cases |
| harness and recorder | 0           | about 10 min     | about 60k        | `creatures_in_fields`, `CreatureUnit`, the turn on `MapContext`; the harness's creature keys and replay test; docs, checks, merge   |

The person spent no time on this ticket. The agent wall clock runs from about 15:50 to 16:20 CET. The token figures are estimates: the agent can't read its own meter.

## #26 Monsters' interface, ports and skeleton slice

Result: the [monsters](../../crates/monsters/INTERFACE.md) context crate with its eight Ports, a stub Adapter for each in its own `monsters-*-stub` crate, `monsters-harness` wiring them, and the thread-pool seam in [thread-pool](../../crates/thread-pool/INTERFACE.md).

| kind of work    | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                   |
| --------------- | ----------- | ---------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Monsters design | 0           | about 8 min      | about 100k       | reading ADR 0006 and 0007, the Monsters facts, the deep-module skill and Fields' Ports; deciding the Ports' signatures                 |
| Monsters design | 0           | about 17 min     | about 150k       | test-first: thread-pool seam, Monsters' interface and Observables, the Ports, eight stubs, the harness's skeleton tests; checks, merge |
| Monsters design | 0           | about 35 min     | about 250k       | correction: the Reality bubble Port narrowed to terrain facts; new Items, Characters and Vehicles Ports and stubs; trap outcome; ADRs  |
| Monsters review | about 3     | about 1.5 h      | not measured     | the person's review of INTERFACE.md against BN and the month-end decisions; the agent checking BN and applying them in one pass        |

The person read Monsters' interface page and settled the month-end decisions: about 3 hours, not continuous, from about 18:55 to 22:04 CET. About 1.4 hours of that was back-and-forth with the agent (35 minutes before a context reset, 52 after), and about 1 h 40 min went to reading the month-end questions. The agent wall clock runs from about 16:10 to 16:35 CET. The token figures are estimates: the agent can't read its own meter.

## #24 Refactor pass on Fields

Result: Fields' creature rules are one rule per field over one walk of a tile's live entries; a submap pass is a sequence of named rules per field entry; adding and removing a field entry go through one step on the submap's fields; the hidden `map_rules` → `creatures` path call is now a visible, one-way module dependency (storage operations moved to `map_context.rs`). `#[expect]`s went from 43 to 25 (every `too_many_lines` is gone). No replay test, case or Port changed. The pass ran through the three roles twice: the first reviewer asked for the remaining add/remove duplication to be removed; the second approved.

**The refactor figure.** Human hours 0; agent wall clock about 70 min (16:15 to 17:27 CET), about 960k tokens, of which the relay itself took 54 min and about 860k.

| kind of work | human hours | agent wall clock | tokens (approx.) | what                                                                                                                       |
| ------------ | ----------- | ---------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------- |
| refactor     | 0           | about 9 min      | about 40k        | conductor: reading the notes and the leftovers of #19 to #22; full baseline mutation run (6 min)                           |
| refactor     | 0           | about 23 min     | 309k             | translator, round 1: the restructure (4 commits), plus a throwaway old-versus-new differential check that wasn't committed |
| refactor     | 0           | about 10 min     | 156k             | test-writer, round 1: in-diff gate (4.3 min, 1070 mutants), classifying each survivor against the baseline                 |
| refactor     | 0           | about 6 min      | 101k             | reviewer, round 1: changes (add/remove duplication) and escalation (the gate)                                              |
| refactor     | 0           | about 4 min      | 103k             | translator, round 2: one add/remove step on `SubmapFields`, smaller duplicates                                             |
| refactor     | 0           | about 3 min      | 111k             | test-writer, round 2: in-diff gate (22 s, 72 mutants), no new survivor                                                     |
| refactor     | 0           | about 4 min      | 81k              | reviewer, round 2: approve                                                                                                 |
| refactor     | 0           | about 9 min      | about 60k        | conductor: merge of `month-1`, final full mutation run (6 min), COVERAGE.md, log, checks                                   |

The person spent no time on this ticket. The role sessions' tokens are the harness's counts; the conductor's are estimates.

**The gate.** Full run at the start (a2b9bf1): 1495 mutants, 889 caught, 581 missed, 4 timeouts, 21 unviable. Full run at the end: 1357 mutants, 795 caught, 510 missed, 4 timeouts, 48 unviable. The refactor reshaped the code, so mutants were matched to the baseline by rule and mutated expression, not line. 13 survivors in round 1's diff have no exact baseline counterpart. The reviewer judged all 13 to be gaps that existed before in substance, and found none the translator could close with clean structure. 5 of them (sludge and dazzling flags, fungal haze) were caught at the baseline only because the mutation also broke the field-type check that the refactor moved into its own branch. The others are new names (`fire_immune`, `monster_in_fungal_haze`), the unobserved `has_fire` return, a character's vehicle Shelter, and the wander guard. Closing them needs new recorded layouts, which this pass didn't allow, so they are escalated to the person.

## #16 Profile the Reference build on a lab Benchmark save

Result: [bench/](../../bench/README.md): `bench/profile.sh`, the `turn_bench` harness, the per-context attribution, and the proposed Benchmark save. The save awaits the person's approval.

| kind of work | human hours | agent wall clock | tokens (approx.) | what                                                                                                                                                |
| ------------ | ----------- | ---------------- | ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| profiling    | 0           | about 20 min     | about 150k       | reading BN's turn loop, options, save formats and start code; `turn_bench` (create and run) and its build; four candidate labs created and censused |
| profiling    | 0           | about 15 min     | about 100k       | chasing run-to-run nondeterminism (seed placement fixed; draw recording, ASLR, environment and `MALLOC_PERTURB_` experiments; not fully resolved)   |
| profiling    | 0           | about 20 min     | about 100k       | the file-stem table and the perf attribution test-first (19 unittest cases), `profile.sh`, README                                                   |
| profiling    | 0           | about 12 min     | about 10k        | the full run: 5 seeds x 500 turns plus a re-run of seed 1 under perf (about 9 min), and a 150-turn visible-player comparison                        |

The person spent no time yet: approving the save is theirs. The agent wall clock runs from about 15:13 to 16:15 CET. The token figures are estimates: the agent can't read its own meter.

## #18 Repeat the speed comparison where the Benchmark save is field-dense

Result: [fields-speed.md, the #18 section](fields-speed.md#repeat-on-the-benchmark-saves-busiest-field-spots-18). Fields are about 2 % of the Benchmark save's turn loop. On a 3×3-submap cut of the save's busiest field spots after 500 turns, the spike's Rust and BN are level (BN / Rust 0.87x to 1.21x over three runs, gate passed each time).

| kind of work         | human hours | agent wall clock | tokens (approx.) | what                                                                                                      |
| -------------------- | ----------- | ---------------- | ---------------- | --------------------------------------------------------------------------------------------------------- |
| profiling            | 0           | about 6 min      | about 40k        | reading #16's census and turn_bench; `--field-map` in turn_bench; one 500-turn census run (about 70 s)    |
| harness and recorder | 0           | about 4 min      | about 25k        | `census_layout.py` test-first (4 tests); cutting the layout                                               |
| comparison           | 0           | about 10 min     | about 55k        | load averages in `run.sh`; three timed soak pairs (about 1.5 min each, builds included); write-up; checks |

The person spent no time on this ticket. The agent wall clock runs from about 17:52 to 18:12 CET. The token figures are estimates, because the agent can't read its own meter.

## #27 Month-end note

Result: [month-end.md](month-end.md). The go or no-go is the person's to record there.

| kind of work   | human hours | agent wall clock | tokens (approx.) | what                                                                                              |
| -------------- | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------- |
| month-end note | 0           | about 10 min     | about 90k        | reading the notes, spec, ADRs, log and results; summing the log by kind of work; the note; checks |

The person has spent no time on this ticket so far. Reading the note and recording the go or no-go goes here once they have. The agent wall clock runs from about 18:07 to 18:17 CET. The token figure is an estimate, because the agent can't read its own meter. The month-end note is none of the month's five kinds of work, so the note's budget table leaves it out.

## Review fixes

Result: the code-review findings on `month-1` fixed on branch `review-fixes`, behaviour-preserving: field type int ids assigned by the `content` crate, no panic on an unloaded submap, the abbreviated names spelled out and denied, one store lookup by tile, newtypes for body parts, traits, bionics and monster groups, one `VehicleShelter` per vehicle position, and the `example` crate removed. Full mutation run before: 1357 tested, 795 caught, 510 missed, 4 timeouts, 48 unviable. After: 1360 tested, 797 caught, 510 missed, 4 timeouts, 49 unviable. The only survivors that moved are the five message-type match arms, now mapped at Content load in `content.rs` instead of at rule time in `creatures.rs`.

| kind of work | human hours | agent wall clock | tokens (approx.) | what                                                                                                         |
| ------------ | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------ |
| refactor     | 0           | about 30 min     | about 350k       | reading the notes, standards and ADRs; baseline mutation run (7 min); the seven fixes (7 commits) and checks |
| refactor     | 0           | about 10 min     | about 40k        | final mutation run (7 min) and comparison; COVERAGE.md, INTERFACE.md, log, merge of `month-1`, checks        |

The person spent no time on this. The agent wall clock runs from about 18:11 to 18:50 CET. The token figures are estimates, because the agent can't read its own meter.
