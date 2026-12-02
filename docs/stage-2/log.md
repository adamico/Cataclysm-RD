# Stage 2 log

The person's hours and the harness's measured tokens for each ticket of [Stage 2](https://github.com/adamico/Cataclysm-RD/issues/34) ([ADR 0009](../adr/0009-gate-by-stage.md)). A token field with no harness count stays empty.

## #35 Re-review the Monsters design's riskiest parts

Result: [ADR 0007](../adr/0007-monsters-design.md) changed on every part it re-reviewed, and **Arbitrary order** added to the [Rusted Dawn glossary](../../GLOSSARY.md) with **Statistical-only** narrowed to match. No new Game terms.

| kind of work    | human hours   | agent wall clock | tokens (harness) | what                                                                                                        |
| --------------- | ------------- | ---------------- | ---------------- | ----------------------------------------------------------------------------------------------------------- |
| Monsters design | 0             | about 5.5 min    | 297,124          | three fact-finding agents in parallel over BN's target choice, monster turn and Horde code (80k, 94k, 123k) |
| Monsters design | at most 0.1 h | about 8 min      |                  | grilling in two rounds (18 decisions), spot-checking the agents against the source, the ADR and glossary    |

The session ran from 12:01 to about 12:15 CET on 2026-11-29. The person's time comes from that window, not a timer: about 5.5 min of it was spent waiting on the fact-finding agents, before the first question. That leaves at most 8 min for reading and deciding, over two rounds, so 0.1 h is an upper bound. All 18 recommendations were accepted as drafted. The main session's own tokens have no harness count here, so that field is empty. Reviewing the ADR diff is not counted yet.

What changed, in short: target choice and death message text are no longer statistical-only (the first is an Arbitrary order, recorded; the second the `SnippetPick` Quirk). The draw key gains `hear`, `death` and a newborn's identity. The Horde key gains the overmap, a pass-start index and a `signal` unit. Seven Quirks and two recorder assertions are new.

## #32 Require role trailers on relay branches

Result: `rd-checks --roles` fails every commit without an `Agent-Role` trailer on a relay branch, one whose name after the ticket number starts with `relay-` ([roles.md](../agents/roles.md#relay-branches)). A `conductor` role covers the conductor's own commits outside the crates. CI passes the pull request's branch.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                          |
| ------------ | ----------- | ---------------- | ---------------- | ------------------------------------------------------------- |
| harness      | 0           | about 5 min      | 84,757           | test-first change to `rd-checks`, CI step, roles.md, the log  |
| harness      | 0           | about 1 min      | 48,848           | merging into the integration branch and re-running the checks |

## #33 Block the in-diff mutation gate only on new survivors

Result: `cargo xtask new-survivors mutants.out` matches an in-diff run's survivors to the last full run, the survivor list in each context's committed `COVERAGE.md`, by file and mutant description (rule and mutated expression) instead of line. A match is a known gap and is listed; a survivor without one fails. Tested on a rename that moves an old survivor to a new line and column. CI's pull request step, the test-writer, the reviewer, `roles.md` and `crates/README.md` use it.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                             |
| ------------ | ----------- | ---------------- | ---------------- | ---------------------------------------------------------------- |
| harness      | 0           | about 6 min      | 127,330          | the `new-survivors` task test-first, CI step, role and gate docs |
| harness      | 0           | about 2 min      | 52,904           | merging into the integration branch and re-running the checks    |

The implementer ran for about 6 min from about 13:45 CET on 2026-11-29, agent-only.

## #30 Find out why the Benchmark save's runs don't repeat

Result: runs of one seed repeat once the run's memory layout is pinned, now settings of the Reference build's runs in [bench/README.md](../../bench/README.md#same-seed-same-work): a frozen wall clock in `turn_bench`, ASLR off, a fixed environment and fixed relative paths. Layout matters because a monster's plan walks each hostile faction's monsters in heap-address order, ADR 0007's **Arbitrary order** of candidate targets, already recorded; no Quirk or ADR change. The idle-machine throughput re-measurement is left to #37.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                                                                                         |
| ------------ | ----------- | ---------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| profiling    | 0           | about 35 min     | 189,863          | a divergence loop, a draw-logging diagnosis build to find the first differing draw, pinning the clock, paths and environment |
| harness      | 0           | about 1 min      | 51,753           | merging into the integration branch and re-running the checks                                                                |

The first differing draw had the same engine state in both runs and a different caller. Two causes moved the layout. Lua seeds its string hashes from `time(NULL)` and shares BN's heap, so runs started a second apart diverged from turn 4, while runs started together agreed: that is what looked like one run in four diverging, and why `profile.sh`'s re-run diverged. And the length of any path or of the environment the run sees moved it too. A second `profile.sh` at the same time fails, because two `perf` sessions with DWARF call graphs exceed perf's locked memory; it now says so.

## #36 Monsters recorder and its repeatability check

Result: `tools/monsters-recorder` records `bn-monsters/1` cases from the Reference build, every draw keyed by ADR 0007's units (Hordes by the Horde key), the Arbitrary orders in the units that walk them, and the calls out of Monsters as foreign calls on its twelve Ports. A first set of eight layouts is recorded over three seeds. Recording the set twice gives identical files (48), once the recorder runs from a work directory of fixed path length: before that, one live faction order differed with the path's length, [#30](https://github.com/adamico/Cataclysm-RD/issues/30)'s third cause.

| kind of work         | human hours | agent wall clock | tokens (harness) | what                                                                                        |
| -------------------- | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------- |
| harness and recorder | 0           | about 64 min     | 485,505          | recorder, build and record scripts, repeat check, eight layouts recorded, format test, docs |
| harness              | 0           | about 1 min      | 53,855           | merging into the integration branch and re-running the checks                               |

The implementer ran for about 64 min from about 13:45 CET on 2026-11-29, agent only; about 10 min of it were builds and recordings.

## #37 Re-measure the Benchmark save on an idle machine

Result: on an idle machine the Benchmark save runs at 18.8 turns/s (stdev 1.4%) and 269 M user cycles per turn (stdev 1.4%), against 12.2 turns/s (29%) and 340 M (12%) under a load of about 20. This is now the baseline, in [bench/README.md](../../bench/README.md#baseline-2026-11-29-idle-machine-5-seeds-x-500-turns). The profile by context is unchanged within a point (Perception 66%, Reality bubble 13%). Measured with the `turn_bench` rebuilt after #30; the re-run of seed 1 did the same work.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                                                                               |
| ------------ | ----------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------ |
| profiling    | 0           | about 8 min      | 83,545           | rebuilding `turn_bench`, one `profile.sh` (5 seeds x 500 turns and a re-run) with the load sampled every 5 s, docs |
| harness      | 0           | about 1 min      | 48,657           | merging into the integration branch and re-running the checks                                                      |

The implementer ran from about 15:17 to 15:25 CET on 2026-11-29, agent only; the profile run took 4 min (15:18:29 to 15:22:35). The 1-minute load average was 0.52 just before it and 0.5 to 1.3 during it, the run's own thread included; no other agent ran.

## #38 Replay an idle monster's turn

Result: the first Monsters relay. An idle monster's turn is ported: lifecycle's timers, moves and the fields on its tile, the move loop, planning with no target, stumbling in place, footsteps and triggers. It is driven turn by turn through `Monsters::take_turn` by replay tests over five recorded idle layouts and three seeds, comparing Observables each turn. `crates/monsters-harness` now has keyed replay dice (a mismatch names the unit key, the draw index and BN's call site), stubs that answer each Port from the case, and a reordered-units test. The recorder writes `bn-monsters/2`, with `placed` units and each type's species order, and every case is re-recorded; recording twice still gives identical files. Monsters is in the mutation gate, and its first [COVERAGE.md](../../crates/monsters/COVERAGE.md) holds 88 known gaps. The in-diff gate passes with no new survivor.

The person made five decisions, all on [#38](https://github.com/adamico/Cataclysm-RD/issues/38):

1. A layout's placement draws go under a `placed` unit.
2. A type's species order is an Arbitrary order ([ADR 0007](../adr/0007-monsters-design.md)).
3. The gate's survivors become Monsters' known-gap backlog.
4. Lifecycle's effects and regeneration move to [#41](https://github.com/adamico/Cataclysm-RD/issues/41).
5. How far a monster sees moves to [#39](https://github.com/adamico/Cataclysm-RD/issues/39).

Removing the unused `MonsterType::id` was decided alongside the third.

| kind of work         | human hours  | agent wall clock | tokens (harness) | what                                                                                                         |
| -------------------- | ------------ | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------ |
| Monsters translation | five answers | about 46 min     | 708,701          | translator, four sessions: the idle turn, placing and species order, coverage, removing `MonsterType::id`    |
| Monsters harness     | 0            | about 52 min     | 698,417          | test-writer, four sessions: the recorder change and re-recording, the replay harness and gate, re-gate, docs |
| review               | 0            | about 12 min     | 152,724          | reviewer, two sessions, each ending in an escalation                                                         |
| conducting           | 0            | about 15 min     | 211,825          | the mutation gate config, ADR 0007, briefs, notes and this entry                                             |
| harness              | 0            | about 2 min      | 60,146           | merging into the integration branch and re-running the checks                                                |

The relay ran from 14:50 to 18:00 CET on 2026-11-29, with pauses while the person decided. The agent times are the harness's per-session durations. The person's time is the five decisions; its timestamps are on the issue's comments and aren't measured here.

## Relay tooling speed-ups

Result: harness work for [#34](https://github.com/adamico/Cataclysm-RD/issues/34), with no ticket of its own. Three speed-ups the person approved, each measured under a load of 10 to 35 from three concurrent Monsters relays, so the times are rough.

1. **Resolving call sites.** `annotate_case.py` already ran one `addr2line` per case, not per draw, but every run reloads about 2 s of debug info and costs about 0.15 s per pc, and cases share most of their pcs: Monsters' 36 committed cases hold 951 pcs case by case and 103 distinct ones, Fields' 369 hold 2,518 and 122. The new `--in-place <case>...` resolves every case of a recording in one run, and both `record_cases.sh` use it. Re-annotating the 36 Monsters cases took 877 s one by one and 28 s in one run; 33 Fields cases 477 s and 12 s. The output is byte for byte the same as one case at a time, on all 36 Monsters cases and the 33 cases of five Fields layouts, and a whole recording with the old and the new script gives identical files (Monsters, four layouts: 2 min 23 s to 1 min 8 s; Fields, three layouts: 2 min 2 s to 48 s). `tools/fields-recorder/test_annotate_case.py` tests the script with a stand-in `addr2line`, and CI runs it.
2. **Build directories.** One `CARGO_TARGET_DIR` for every worktree would serialise the relays (cargo locks the build directory for a whole build) and make them overwrite each other's crates, since a workspace crate's artifact has the same hash in every worktree (checked: the same 23 `monsters` hashes in two checkouts). Instead `tools/seed-target.sh` copies the main checkout's build directories into a fresh worktree as a reflink (1.2 s for 1.2 GB plus 317 MB on btrfs) and touches the tracked files, so dependencies are reused and the workspace's crates rebuild once. `cargo xtask check` took 2 min 58 s from cold, 2 min 14 s seeded and 2 min 8 s with nothing to build: the build was never most of it. The rd-checks run took 20 s cold and 5 s seeded. sccache would also share the workspace's crates between worktrees without a lock; it isn't installed, and the copy already saves most of the build.
3. **Mutation gate.** Measured on two Monsters diffs from a warm `target/`. 5 mutants: 33 s copying the tree (`--jobs 2`), 34 s with `--copy-target`, 22 s `--in-place`. 52 mutants: 106 s copying with `--jobs 2`, 148 s `--in-place`. `--in-place` can't run more than one job, and the copy's first build of the two packages takes only about 13 s, so neither option pays on a relay-sized diff. The gate's command and CI are unchanged; `.cargo/mutants.toml` says why.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                                                                |
| ------------ | ----------- | ---------------- | ---------------- | --------------------------------------------------------------------------------------------------- |
| harness      | 0           | about 35 min     | 167,960          | batched annotation and its test, the seed script, measuring the three speed-ups, roles.md and notes |
| harness      | 0           | about 1 min      | 50,161           | merging into the integration branch and re-running the checks                                       |

The implementer ran from about 19:10 to 19:45 CET on 2026-11-29, agent only; about 25 min of it were measurements running in the background.

## #43 Hordes move and answer loud sounds

Result: Hordes move in the Baseline's order: only those on overmaps near the player, nearest overmap first, then by position on it, then in the order they came, with a moved Horde re-inserted after its overmap's pass and one crossing onto another overmap handed over after every overmap has moved. They pick a behaviour, ask Scripting's Horde behaviour hook for a target, wander toward a city through World generation's Port (which now also answers overmap terrain, which slows them), and answer a loud sound in range. `RerollReinserts`, `EmptyHordeLingers` and `WanderArgumentOrder` are in. A Horde's replay unit carries the overmap and `move` or `signal` with the sound's index. Replay tests compare each Horde unit's draws and every Horde's position and population each turn, over six new layouts and three seeds. A re-inserted Horde changing the next move's order is `horde_reinserted`; a sound on an upper floor is `horde_signal_upstairs`. The recorder writes `bn-monsters/3`, with the overmap terrain under a moving Horde, `omt`, `origin` and a sound's `z=`. Every case is re-recorded. The in-diff gate passes with 7 known gaps. `horde_moves` seeds 2 and 3 and `horde_signal` seed 3 wait on spawning ([#44](https://github.com/adamico/Cataclysm-RD/issues/44)).

The person made three decisions, all on [#43](https://github.com/adamico/Cataclysm-RD/issues/43):

1. The pre-commit hook's clippy runs on libraries and binaries only, so a translator's interface change can be committed before the test-writer updates the harness tests.
2. The survivors that hold only because every recorded Horde is on level 0 are rewritten away, after checking the Baseline.
3. The Baseline was then found to let a sound and a target leave level 0. So distance and midpoint stay three-dimensional, and only the faithful rewrites (city distance, the overmap sort's constant level, a group's leftover frequency) are made. The other 7 survivors are known gaps.

| kind of work         | human hours   | agent wall clock | tokens (harness) | what                                                                                                                            |
| -------------------- | ------------- | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | three answers | about 36 min     | 463,158          | translator, three sessions: the Horde rules, a check of the Baseline's levels ending in an escalation, the rewrite and coverage |
| Monsters harness     | 0             | about 65 min     | 456,680          | test-writer, two sessions: the recorder change, five layouts, the replay tests and gate; a sound's level and its layout         |
| review               | 0             | about 5 min      | 73,919           | reviewer, one session, approving                                                                                                |
| conducting           | 0             | about 10 min     | 143,612          | briefs, the role commits, ADR 0007's Horde text, notes and this entry                                                           |
| harness              | 0             | about 2 min      | 53,134           | merging into the integration branch and re-running the checks                                                                   |

The relay ran from 18:04 to about 21:25 CET on 2026-11-29, with pauses while the person decided. The agent times are the harness's per-session durations. The person's time is the three decisions; their timestamps are on the issue's comments and aren't measured here. `crates/monsters/COVERAGE.md` comes from a full run made before `horde_signal_upstairs`, so it still lists the 5 level survivors that test now catches; the next full run refreshes it.

## #41 Monsters die

Result: monsters die at a turn's cleanups, before acting and after it, each death a `death` unit: their death drops go to the Items Port, their death effects through the hand-written specials seam, Scripting's death hook is called, and monsters of their faction that see them grow angry or afraid (FRIEND_DIED). Lifecycle's effects (taking hold, wearing off, bleeding and burning) and regeneration are ported, and a layout's monsters are placed with their hit points and effects through the one new public name, `Monster::of_type_with`. A monster's effects and a type's regeneration modifiers are walked in an **Arbitrary order**, recorded. The recorder writes `bn-monsters/4`, which reconciles #43's and #41's formats, and every case is re-recorded with one build; recording twice gives identical files (150). `dying_zombie`'s bleeding zombie now replays, and so do nine new layouts, two dying dogs among them. The in-diff gate passes with no new survivor; [COVERAGE.md](../../crates/monsters/COVERAGE.md) holds the rest as known gaps.

The person made four decisions, all on [#41](https://github.com/adamico/Cataclysm-RD/issues/41):

1. The corpse, and the death message's text and category, stay behind the death-effect seam (`mdeath::normal`) until it is ported, so `Items::leave_corpse` is unused and the death message text is out of #41. The order of a monster's effects and a type's regeneration modifiers is an Arbitrary order ([ADR 0007](../adr/0007-monsters-design.md)).
2. The gate's survivors no recorded case can kill become known gaps, after two translator bugs were fixed.
3. FRIEND_DIED is ported in a third translator round; a type with several death-drop groups is an Approximation only a mod reaches.
4. Deaths in fire fields, which BN applies inside the field call, move to [#49](https://github.com/adamico/Cataclysm-RD/issues/49), with the reviewer's non-blocking notes. Death from Harm arrives with #39's attacks.

| kind of work         | human hours  | agent wall clock | tokens (harness) | what                                                                                                                               |
| -------------------- | ------------ | ---------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | four answers | about 54 min     | 958,493          | translator, seven sessions: death, effects and regeneration, the Arbitrary orders, two bug fixes, FRIEND_DIED, the merge, coverage |
| Monsters harness     | 0            | about 2 h        | 686,924          | test-writer, three sessions: recorder formats 3 and 4, re-recording, the replay harness, nine layouts, the gate                    |
| review               | 0            | about 15 min     | 158,044          | reviewer, three sessions, each ending in an escalation                                                                             |
| conducting           | 0            |                  | 190,905          | ADR 0007 twice, briefs, the merges, notes and this entry                                                                           |
| harness              |              | 98 s             | 58,478           | merging into the integration branch and re-running the checks                                                                      |

The relay ran from 18:04 CET on 2026-11-29 to about 07:20 CET on 2026-11-30, with pauses while the person decided. The agent times are the harness's per-session durations. The person's time is the four decisions; their timestamps are on the issue's comments and aren't measured here.

## #44 Spawn into the Reality bubble and take monsters back

Result: as a submap loads, Monsters spawns into it the monsters taken back out of it earlier, in the order the Baseline loads them, and every group standing on it, through the Baseline's spawn filter (a uniform submap judged by one tile; free, passable tiles with a floor, outdoors and out of the player's spawning sight; no player-owned vehicle for a Horde), checking the terrain of the map it spawns into. A monster coming in catches up on the time it was away: its upgrade time, cooldowns, a try to reproduce, calming down and regenerating, then Scripting's loaded hooks. A monster that leaves the bubble is taken back, and with `WANDER_SPAWNS` monsters outside it join Hordes in the recorded joining order. Groups that are not Hordes are stored and take an index. Placing a monster calls Scripting's spawn hooks, and replay checks every hook call. Each submap's spawn is a replay unit, `turn T spawn submap (x,y,z)`, and joining is `turn T horde join overmap (x,y)`. The recorder's map was 35 submaps wide instead of the bubble's 11, which is why a Horde's monsters landed outside the bubble's area; it is fixed, and the recorder also builds the map's caches before the first spawn and sets a layout's clock before the ground. It writes `bn-monsters/5`, the union of #41's and #44's formats, with a `player` directive that moves the player through the Baseline's own map update, and `group` and `uniform`. Every case is re-recorded. `horde_moves` seeds 2 and 3 and `horde_signal` seed 3 replay, with eight new layouts. The in-diff gate passes with 160 known gaps. A Horde's monsters wandering toward its target waits on #39's sight.

The person made four decisions, all on [#44](https://github.com/adamico/Cataclysm-RD/issues/44):

1. The catch-up on coming back into the Reality bubble is a rule, not an Approximation: ADR 0007's Approximations keep only the level-of-detail tiers, the action budget and the activity-skip window.
2. `CopyForgetsLastUpdate` is a Quirk: a monster coming back catches up on all the time since the cataclysm.
3. The gate's survivors no recordable case kills become known gaps (upgrades and reproduction behind named stubs, anger and wander targets not observable, group replacement and evolving no Baseline Content reaches, equivalent mutants), after two translator findings were fixed; only true duplicates were removed.
4. A third translator round for the reviewer's two small fixes.

| kind of work         | human hours  | agent wall clock | tokens (harness) | what                                                                                                                                 |
| -------------------- | ------------ | ---------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Monsters translation | four answers | about 48 min     | 839,542          | translator, five sessions: spawning, loading and taking back, two findings, the merge of #41's context side, coverage, review fixes  |
| Monsters harness     | 0            | about 2 h 17 min | 822,651          | test-writer, two sessions: the recorder's fixes and formats 4 and 5, the merge's harness side, re-recording, eight layouts, the gate |
| review               | 0            | about 8 min      | 100,316          | reviewer, two sessions: changes, then approve                                                                                        |
| conducting           | 0            |                  | 184,395          | briefs, ADR 0007 twice, the merge, notes and this entry                                                                              |
| harness              |              | 74 s             | 58,151           | merging into the integration branch and re-running the checks                                                                        |

The relay ran from 21:26 CET on 2026-11-29 to about 08:45 CET on 2026-11-30, with pauses while the person decided. The agent times are the harness's per-session durations. The person's time is the four decisions; their timestamps are on the issue's comments and aren't measured here.

## #45 The daily step

Result: once a day, in the lifecycle, Monsters refills a milkable monster's udders (a named stub) and lets it try to reproduce, through `Monsters::daily_step`. A monster that breeds leaves its litter as a spawn point on its submap, and the newborns arrive at the next spawn into that submap, placed through the spawn filter with the Baseline's draws: the litter's own tile if it is free, else 10 tries near it in the map's own coordinates, which the Reality bubble now answers with its north-west tile, then one pick among the free tiles. An egg layer lays a stack of eggs through the Items Port's new `lay_eggs`. A monster coming back into the bubble breeds the same way while it catches up. Dying groups shrink by a fifth each day, and empty groups are erased (`Horde::dying`). The recorder writes `bn-monsters/6`, which adds a `clock_jump` directive for time spent away, a `dying` group, a spawn unit for a submap with only a litter waiting, and the Items call that lays eggs. Every case is re-recorded, and recording twice gives identical files (252). Five new layouts cover breeding on a day start, newborns coming in, eggs laid while away, calves born while away and dying groups. `calves_are_born_while_away` stays ignored: a cow coming back from a long time away draws for its anger, which is #39's. The in-diff gate passes with 10 known gaps.

Two things wait on later work:

- Nothing sets a group dying yet. In the Baseline a queen's death does, and that belongs to the later death-effects piece. BN also shrinks a dying group's radius by a tenth, which isn't Observable and isn't modelled.
- Three breeding tests in `spawning.rs` replay with `Turns::MonstersButAttitudes`, skipping attitudes, until #39 lands; then they switch back to `Turns::Monsters`.

The person made four decisions, all on [#45](https://github.com/adamico/Cataclysm-RD/issues/45):

1. Egg layers lay a stack of eggs through a new Items Port method, `Items::lay_eggs`, with a phrase in ADR 0007's Items bullet.
2. ADR 0007 is amended so that newborns from breeding arrive at the next spawn into their mother's submap, in its spawn unit; the `NewbornsUnseenInPlan` Quirk is dropped.
3. The gate's nine survivors no recordable case reaches become known gaps: five need pets, which the recorder can't make without the player's faction, and four sit in the `ANIMAL_LIFE_CYCLE_SCALING` branch, which stays as BN's rule behind a game option.
4. A third translator round fixes where newborns are drawn near their litter, adding the Reality bubble's north-west tile and its ADR 0007 line.

| kind of work         | human hours | agent wall clock | tokens (harness)              | what                                                                                                                   |
| -------------------- | ----------- | ---------------- | ----------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           |                  | 250,351 + 123,615, incomplete | translator, three rounds: the daily step, eggs through Items, the newborns' draws and required Port methods, coverage  |
| Monsters harness     | 0           |                  | 331,108, incomplete           | test-writer, two sessions: recorder format 6, re-recording, five layouts, the gate; the bubble's corner in the harness |
| review               | 0           |                  | 33,772, incomplete            | reviewer, two sessions: changes, then approve                                                                          |
| conducting           | 0           |                  | 231,555                       | briefs, ADR 0007 twice, notes and this entry                                                                           |
| harness              |             | 69 s             | 74,672                        | merging into the integration branch and re-running the checks                                                          |

The relay ran from 08:44 CET to about 11:45 CET on 2026-11-30, with pauses while the person decided. The person's time is the four decisions; their timestamps are on the issue's comments and aren't measured here. The harness didn't capture three sessions, so their rows are incomplete sums of the sessions it did: translator round 3, test-writer round 2 and reviewer round 1 are missing.

## #39 Monsters chase and fight a target

Result: a monster that sees, smells or hears a character or a hostile monster goes for it and fights, driven through `Monsters::take_turn` by replay tests over recorded cases. Planning walks the candidate targets in the recorded **Arbitrary order** with its tie-break draws, the anger and morale nearby hostiles add, and the `DoubledCubThreat` Quirk; target choice is checked exactly, and nothing is statistical-only. Attitude is an Observable, worked out as it is read from friendliness, anger, morale, effects (a hit-and-run animal flees while `run` lasts) and faction-to-faction attitude, a Monsters rule over the `MONSTER_FACTION` Content. How far a monster sees blends its day and night vision by the light, and blindness cuts it to one tile. Monsters hear the turn's sounds at the start of the turn. Acting chases through the Pathfinding seam, pushes, and fights through the Combat Port: the hit roll, the swing, what the hit dealt by damage type and body part, and bleed, venom and attack effects put on the creature hit. A monster killed in a fight dies inside its attacker's act unit, and a grabbing monster keeps its hold only while a grabbed creature is next to it. The recorder now writes `bn-monsters/7`, after joining #41's, #43's, #44's and #45's formats in three merges, each followed by re-recording every case with one rebuilt recorder; recording twice gives identical files (336). It also fixes two recorder bugs: later seeds no longer inherit seed 1's hurt player, and a monster killed in a fight is recorded dying once. The full Monsters mutation run (2382 mutants, 1637 caught, 677 missed, 68 unviable) is the committed [COVERAGE.md](../../crates/monsters/COVERAGE.md), and the in-diff gate has no new survivor.

The person made these decisions, all on [#39](https://github.com/adamico/Cataclysm-RD/issues/39):

1. The Reality bubble answers how loud a sound is at a tile and the ambient noise there (`RealityBubble::sound_at`), recorded in ADR 0007.
2. Combat puts an effect on a creature a monster hit, and answers what a hit dealt (`Combat::add_effect`, `HarmOutcome`), recorded in ADR 0007.
3. Dice gains `rng_bits`, for the body-part pick of melee actors.
4. Port changes land in green commits: the new method beside the old, the harness moved over, then the old one removed.
5. The gate's remaining survivors become Monsters' known gaps.
6. Grab renewal asks `Characters::has_effect`.
7. A monster killed earlier in a turn stays a target for a plan from live state: the `DeadListedUntilCleanup` Quirk.
8. `Characters::power_rating` is accepted; ADR 0007's Characters entry names it and `has_effect`. The reviewer's four fixes get a translator round.
9. The Baseline's per-turn sight-range cache is a divergence in ADR 0007; its case (`zombie_walks_off_poor_sight` seed 3) stays out of replay.
10. Follow-ups: a logger for named fallbacks ([#50](https://github.com/adamico/Cataclysm-RD/issues/50)), attitude rules not yet ported ([#51](https://github.com/adamico/Cataclysm-RD/issues/51)), a bite on a grabbed player ([#52](https://github.com/adamico/Cataclysm-RD/issues/52)) and the aggro of a monster that comes back ([#53](https://github.com/adamico/Cataclysm-RD/issues/53), why `calves_are_born_while_away` stays ignored).

Where monster-faction attitude lives was the conductor's call, before the relay: a Monsters rule over its own Content, which needed no ADR change. #39 also took death from Harm, and from #38 how far a monster sees.

| kind of work         | human hours | agent wall clock          | tokens (harness) | what                                                                                                                                   |
| -------------------- | ----------- | ------------------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           | about 145 min, incomplete | 2,381,577        | translator, thirteen sessions: targeting, attitude, sight, melee, hearing, hit effects, death in a fight, grabs, pushing, review fixes |
| Monsters harness     | 0           | about 210 min, incomplete | 1,274,403        | test-writer, four rounds: the recorder's formats and fixes, case stubs for every new Port answer, 20 layouts, three gates, full runs   |
| review               | 0           | about 12.5 min            | 215,485          | reviewer, two sessions, each ending in an escalation                                                                                   |
| merging              | 0           | about 37 min, incomplete  | 961,711          | a helper for the three merges of the integration branch: joining the formats into one, re-recording every case                         |
| conducting           | 0           |                           | 301,248          | briefs, five ADR 0007 edits, notes and this entry                                                                                      |

The relay ran from 18:06 CET on 2026-11-29 to about 13:50 CET on 2026-11-30, with long pauses while the person decided and overnight. The agent times are the harness's per-session durations; sessions resumed by message aren't all counted, so three rows are incomplete. The person's time is the decisions above; their timestamps are on the issue's comments and aren't measured here.

## #42 Content special attacks: melee, gun and leap

Result: a monster's Content special attacks run in Monsters through BN's three shared actors, from the special-attack pick in the act phase through each actor's own checks, driven through `Monsters::take_turn` by replay tests over recorded cases. The melee actor, which #39 left partial, now refuses to swing across a rotated vehicle's frame, clears the Harm on a multiplier of 0 or less, carries the damage units' armour and damage multipliers, puts the attack's own effects on a hit, renews or worsens a bite on a grabbed monster, and poisons a biter of toxic flesh. A Content attack named by id inside a monster reloads over its definition, as BN's `create_actor` does, which changes the play of the 44 monsters that name one. The leap actor picks its landing tile from the tiles it sees, that are empty, have a clear path and no deep water it could drown in, with one `random_entry` draw. The gun actor aims at its target, or where Combat answers for a friendly monster, picks its mode by range, targets first (the targeting sound, `targeted` and laser locks), then fires through Combat's `fire_gun_attack`, which answers what each round did to the monsters it hit; the round's effects and death on a monster happen inside the shooter's act. Monsters carry their type's starting ammunition. Messages are still not emitted. The recorder now writes `bn-monsters/8`; all 78 layouts were recorded with one rebuilt recorder, and recording twice gives identical files (468). The full Monsters mutation run (2567 mutants, 1786 caught, 695 missed, 86 unviable) is the committed [COVERAGE.md](../../crates/monsters/COVERAGE.md); its survivors grew by the 40 the person accepted and lost 22 that #42's cases now catch or that moved, and the in-diff gate has no new survivor.

The person made these decisions, all on [#42](https://github.com/adamico/Cataclysm-RD/issues/42):

1. The test-writer's 40 survivors that no recordable Base Content case can kill (Port defaults, paths no Content attack reaches, equivalent mutants) become Monsters' known gaps. `Combat::ranged_attack` is deleted and `fire_gun` answers what a shot did to a monster, as `fire_gun_attack`.
2. The Ports #42 grew are accepted and recorded in ADR 0007, citing #42: `RealityBubble::clear_path`, `vehicle_rotation_obstructs` and `moving_vehicle_aim`, `Perception::sees_tile`, `Light::in_sunlight`, `Characters::has_trait`, `Combat::special_harm`, `fire_gun_attack` and `hostile_target_for_ally`. A friendly gun monster's target is Combat's answer.
3. A sound made inside a hand-written special, the feral human's speech, waits on a follow-up ([#54](https://github.com/adamico/Cataclysm-RD/issues/54)); `feral_human_speaks_inside_its_special` stays ignored and cites it.

Follow-ups: `centipede_bites_player` waits on the bite on a grabbed player ([#52](https://github.com/adamico/Cataclysm-RD/issues/52)); `zombie_dog_flees_along_an_unanswered_route` (`zombie_dogs_bite_dog` seed 3) waits on #40's `Pathfinding::route`. #40 adds `RealityBubble::is_in_sunlight` beside #42's `Light::in_sunlight`, so whichever merges second keeps one and fixes ADR 0007. The reviewer named more candidates, not yet issues: the harness's answers that default silently on malformed data, the special-attack pick's missing `enabled` and hallucination checks, actor messages, and the order of a gun round's effects before its damage, which no recorded case observes.

| kind of work         | human hours | agent wall clock          | tokens (harness)    | what                                                                                                                 |
| -------------------- | ----------- | ------------------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           | about 44.5 min            | 830,273             | translator, four sessions: the three actors and actor loading, `fire_gun_attack`, deleting the old methods, COVERAGE |
| Monsters harness     | 0           | about 97 min, incomplete  | 686,640, incomplete | test-writer, three rounds: recorder format 8, 78 layouts, the gun's harm on monsters, two gates, ignore reasons      |
| review               | 0           | about 6.5 min             | 129,392             | reviewer, two sessions: an escalation, then approve                                                                  |
| conducting           | 0           | about 106 min, incomplete | 274,799, incomplete | briefs, the full mutation run, the ADR 0007 Ports entry, notes and this entry                                        |
| merging              | 0           | about 2.5 min             | 94,081              | merging into the integration branch and re-running the checks                                                        |

The relay ran from 13:47 CET on 2026-11-30 to about 07:50 CET on 2026-12-01, with pauses while the person decided and overnight. The agent times are the harness's per-session durations. Two test-writer round 2 sessions stopped before committing and aren't counted, nor are the conductor's resumed sessions on 2026-11-30's evening, so those rows are incomplete. The full Monsters mutation run took 6684 s on its own, as a background job, and isn't in any row. The person's time is the three decisions; their timestamps are on the issue's comments and aren't measured here.

## #40 Monsters get past terrain, traps and grabs

Result: a monster's own judgement on hard ground runs in Monsters over the Reality bubble's facts, driven through `Monsters::take_turn` by replay tests over recorded cases. A monster asks a new route when its goal changes, through `Pathfinding::route`, and chooses whether to step onto a tile. It opens doors, bashes alone or as a group bash along BN's 3D line, climbs, bouldering and sharp or rough tiles harming it on the way, swims and drowns. It shies from fire, lava, pits and fields that harm it (`RealityBubble::dangers`), and a `SUNDEATH` monster from sunlight, which burns it, with one sunlight Port, `Light::in_sunlight`, reconciled with #42 on merge. It avoids a trap by its dodge against the trap's avoidance, or springs it: the trap's outcome is applied from the Reality bubble's answer, its Harms leg by leg through Combat with their bleed kept, and the moves it costs taken. A grabbed, tied or trapped monster struggles free as BN's `move_effects` does, a tied snake or blob slipping its bonds with no roll; a bear trap broken free of leaves its item through `Items::spawn_item`, and a monster that dies held drops its trap through `Items::drop_item`, which draws nothing. Breaking free takes the grabber's `grabbing` off through Combat. An AQUATIC monster rolls its fish population when made. Hearing takes every sound with who made it. The recorder now writes `bn-monsters/9`; all 120 layouts were recorded with one recorder rebuilt from the merged source, and recording twice gives identical files. `zombie_kills_dog` and `zombie_dogs_bite_dog` now replay every seed on `Pathfinding::route` answers. 95 replay tests pass and 8 are ignored, each citing its reason. The Monsters mutation run (2972 mutants, 2175 caught, 691 missed, 96 unviable, 10 timeouts) is the committed [COVERAGE.md](../../crates/monsters/COVERAGE.md); its new survivors are all in the named groups below.

The person made these decisions, all on [#40](https://github.com/adamico/Cataclysm-RD/issues/40):

1. ADR 0007 and the Ports grow for fire, lava, pits and fields (`RealityBubble::dangers`; whether a field harms this monster stays a Monsters rule), sunlight, the moves a trap costs (`TrapOutcome.moves_lost`), and taking a character's effect off through Combat ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7280250974)).
2. The second-level rules (drowning, climbing over, an enemy on the level above, stumbling down) are known gaps pointing to [#48](https://github.com/adamico/Cataclysm-RD/issues/48); a third translator round fixes the translator's six findings (the trap victim by tile, the trap's lost bleed, one Harm per leg, `spawn_item`'s `one_in(3)`, two sounds on one tile, the Port defaults); `danger` and `dangerous` join the vocabulary ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7287113826)).
3. A monster that dies held drops its trap items through an Items Port method that draws no dice, recorded in ADR 0007 citing #40; the unreachable `bash_at` and `opens_door` guards and the old `hear_sound` are removed; pets and snares (D) and the equivalent mutants (E) become named known gaps ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7302422099)).
4. `line.rs` keeps BN's 3D line, since the group-bash estimate walks it off-level (monmove.cpp:2214); its survivors (B) are known gaps pointing to #48. #40 merges after #42 and reconciles the sunlight Port and the format ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7303326072)).
5. The fish population roll (`dice(1,20)`, monster.cpp:397) is ported; DIGS (N2), the `is_immune_to` gas arms (N3) and `bashing.rs:104:40` (N4) become named known gaps; the two flier survivors join the second-level gaps under #48 ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7306468425)).
6. On the reviewer's first round, as recommended: a tied snake or blob slips free with no roll (`bodytype`, monster.cpp:2735-2737); `Light::in_sunlight` loses its default; `TrapOutcome.held` is removed; trap avoidance's operand order `dice(3, dodge+1) >= dice(3, avoidance)` is the Quirk `TrapAvoidanceOperandOrder` in ADR 0007; a translator may make compile-only edits to a harness's `src/`, named in the commit ([roles.md](../agents/roles.md)); whether merge commits name both roles is left for triage; the tied-item branches and CAN_DIG underwater are named here, not ported ([comment](https://github.com/adamico/Cataclysm-RD/issues/40#issuecomment-7309243779)).

COVERAGE.md is generated and can't carry reasons, so the known gaps #40 added are named here, with the in-diff gate's counts:

- **A, second level (39 + 2, #48):** `enemy_above`, `drowns`, `survives_the_ground`, `can_drown`, `above`, `climb_cost`, `climbs_over`, and the climbing cost in `step_cost` and `move_to` need a level above or below, which the harness's one level doesn't have. The two fliers, `movement.rs:187:34` and `:219:45` (a flier's `!flies` over deep water and over a tile with no floor), need open air over a level below.
- **B, the 3D line (55, #48):** `line.rs`'s z-axis walk and `bashing.rs:31`. `bash_at` returns off the monster's level, so only the group-bash estimate for a step off-level walks it, and no recorded case has a second level.
- **D, pets and snares (7):** `is_pet`, the `FRIENDLY` and `PET_FRIENDLINESS` constants, and the heavy snare in `held_fast`. A friendly monster fails the recorder (BN's "faction player which wasn't loaded"), and the Baseline Content has no snare.
- **E, equivalent (2):** `rules.rs` `fire_nearby` offsets, a sum over a symmetric square, so `+` to `-` changes nothing.
- **N2, DIGS (3):** `can_stand_on`'s digger arms. A worm's step diverges at once (BN draws its footsteps `rng(0,3)`, mtype.cpp:261, before Rust's `one_in(10)`), and a digger turns ground into a dirt mound (monmove.cpp:2580-2604), a Reality bubble write no Port has; `worms_dig_about` stays ignored.
- **N3, `is_immune_to` gas arms (6):** the fungal haze, fungicidal and insecticidal gas arms change play only for a monster that avoids complex dangers and breathes, or is fungal, an insect or a spider. Every breathing one has a special Monsters doesn't run yet (spells, SHRIEK and PARROT under [#54](https://github.com/adamico/Cataclysm-RD/issues/54)), and no fungus, insect or spider avoids complex dangers.
- **N4, `bashing.rs:104:40` (1):** `!is_bashable || is_pet` with `&&` differs only for a pet, or for a tile that can't be bashed, which `bash_at` sees only when a grabbed monster follows a route to its goal; a layout that tried it never took a route.

Left out, not ported: the tied-item branches of `move_effects` (a net at 0.5, bolas at 2.0, `rng(melee, min(10000, melee*250)) > 800`, the item dropped) need a monster carrying a tied item, which only the player gives; with none, Rust matches BN. And `avoids_trap` (traps.rs:16) checks only DIGS, where BN's `digging()` is `digs() || (can_dig() && is_underwater())` (monster.cpp:1500): Monsters has no underwater state, so a NO_BREATHE CAN_DIG monster dug in underwater (nether.json:904) would roll trap avoidance where BN draws none. `carp_stays_in_its_pond` stays ignored under #48 though decision 5 meant to replay it: past the fish roll, a carp's stumble in deep water counts the tile below (monmove.cpp:2810-2813). `carp_stays_in_its_shallows` and `carp_stays_in_salt_water` replay every seed instead and catch the AQUATIC mutants.

The coverage step ran a full run on 8f6c5d7, then a partial run over the seven files changed since, merged into the full run's outcomes. A partial run needs `cargo mutants --no-config --package monsters --test-package monsters-harness ... -f <files> -- -- replay::`: `.cargo/mutants.toml`'s `examine_globs` silently overrides `-f`, and `--no-config` drops its `test_package` and `replay::` filter too, so they are passed again; without `--test-package` the run measures nothing. Never export `CARGO_TARGET_DIR` around `cargo mutants`: its jobs then share one build directory and test each other's mutants, which made the first round 2 gate report a caught mutant as missed. Set only `TMPDIR` and let it build in its own copies.

Follow-ups, not yet issues: digging (`worms_dig_about`, the dirt mound); monsters emitting fields (`emit_fields`, monster.cpp:3225-3240); one of `MonsterHarmOutcome` (#40) and `MonsterHarm` (#42); a `has_body` accessor and one flags module for the duplicated FLIES/DIGS, AQUATIC and FRIENDLY constants; the replay Snapshot hiding unshown effects like `bouldering`; rd-checks' Quirk check seeing only `pub` items while Quirks are `pub(crate)`; and whether merge commits name both roles.

| kind of work         | human hours | agent wall clock          | tokens (harness)      | what                                                                                                                                         |
| -------------------- | ----------- | ------------------------- | --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           | about 76.5 min            | 1,521,995             | translator, nine sessions: hard ground, Port growth, findings, dropped guards, the merge's context side, fish roll, bodytype, COVERAGE twice |
| Monsters harness     | 0           | about 258 min, incomplete | 1,627,063, incomplete | test-writer, five rounds: `bn-monsters/8` then `/9`, 120 layouts, trap legs, routes, the merge, gates, carp, tied snakes and blobs           |
| review               | 0           | about 10 min              | 201,346               | reviewer, two sessions: changes, then approve                                                                                                |
| conducting           | 0           | about 507 min, incomplete | 864,516, incomplete   | briefs, six escalations posted, the ADR 0007 and vocabulary commits, the roles.md note, the mutation runs, notes                             |
| merging              | 0           | about 5 min               | 109,905               | this entry, merging into the integration branch and re-running the checks                                                                    |

The relay ran from 13:47 CET on 2026-11-30 to about 13:50 CET on 2026-12-01, with pauses while the person decided and overnight. The agent times are the harness's per-session durations; a conductor leg's time includes its wait on the roles it ran. Two stopped test-writer round 2 sessions aren't counted (the first, whose work was discarded, and the one whose draft the next session finished), nor are the conductor's legs 3 and 4 on 2026-11-30's evening, so those rows are incomplete. The full Monsters mutation run took 5438 s (10:23 to 11:53) and the partial run about 16 min, both as background jobs, and aren't in any row. The person's time is the six decisions; their timestamps are on the issue's comments and aren't measured here.

## Code review and its fixer pass

Result: a code review of `stage-2/monsters` (9f501ed...4ed6b72) along two axes, the coding standards and spec [#34](https://github.com/adamico/Cataclysm-RD/issues/34), and a fixer pass on `stage-2/code-review-fixes` for its code-side findings. The standards axis found no hard violation; the fixes are its smells: a monster with no identity this turn is missing rather than on tile (0,0), Planning plans against the turn's one Scene, a character on a tile is looked up through it once, damage types and the FLIES, DIGS and AQUATIC flags are named once, two Quirks' names say what they do, and `check-oracle` fails when the gate's exclusions can't be read. No harness file changed: the replay tests pass as before (170 passed, 10 ignored), the in-diff gates that ran found no new survivor, and the refreshed [COVERAGE.md](../../crates/monsters/COVERAGE.md) still lists 691 survivors.

The person decided:

1. Only the code-side findings are fixed here; the spec findings below are left.
2. The hand-built context tests that replay already covers are deleted: 2,334 lines, 78 tests in `crates/monsters/tests` down to 25, then 27 with the restored body-type check and the faction-loop test. The kept ones test Content loading, the Hordes boundaries and what replay can't cover, and a copied type's body type gets its check back. `translator.md` now says a context test written red to green is deleted once a replay test covers its behaviour.
3. Context crates may log through `log` ([ADR 0006](../adr/0006-consumer-owned-ports.md)); the faction fallback where two factions share no relation logs BN's words.
4. BN's load-time fix for a loop of base factions (monfaction.cpp:229-239) is ported: the loop is re-parented to the root, and its survivors are known gaps, since invalid Content can't be recorded. That the root is the first by id, not by load order, is a divergence recorded in [ADR 0007](../adr/0007-monsters-design.md).
5. A doc says what its item means to its caller, not how the code decides it; rationale goes in an ADR (CODING_STANDARDS.md). The Attitude docs say so, and `attitude.rs` names each step that decides one: tamed, afraid, pacified, the faction's attitude, then the mood.

Spec findings left for [#47](https://github.com/adamico/Cataclysm-RD/issues/47) or triage: the person's hours are logged as 0 and ADR 0009's review floor isn't measured; SnippetPick's death messages are still deferred from #41; reordering a keyed replay is proven only on `idle_zombies`; and the token cells marked incomplete hold partial sums where empty cells were asked.

| kind of work         | human hours | agent wall clock           | tokens (harness)    | what                                                                                                                    |
| -------------------- | ----------- | -------------------------- | ------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           | about 91.5 min, incomplete | 780,529, incomplete | translator, eight sessions: the fixes, test deletions, `log`, doc fixes, the faction loop, the attitude steps, COVERAGE |
| review               | 0           | about 6.5 min              | 108,164             | reviewer, two sessions: changes, then changes                                                                           |
| conducting           | 0           |                            |                     | the code review, the tests review, briefs, notes and this entry                                                         |
| merging              | 0           | about 3 min                | 99,746              |                                                                                                                         |

The pass ran from about 13:10 to 16:40 CET on 2026-12-01. Translator round 7, the attitude refactor, was stopped mid-round and has no count, so the translation row is incomplete; the conductor's sessions have no count. The translator's first session includes a 37 min partial mutation run.

## #56 Let the recorder place NPCs

Result: the Monsters recorder places NPCs, and replay checks the rules where a monster meets one. A layout's NPC is a bare `npc` with its fields set directly, so placing it draws nothing; it never acts (only `sounds::process_sounds_npc` runs for NPCs) and has hit points enough not to die while a case records. The case records each NPC's tile, faction, guaranteed hostility, hallucination and power rating in its own `placed_npc` unit, and a layout may mark a monster friendly by setting BN's `friendly` field. The NPC branch of BN's `monster::attitude` is ported: a tamed monster is friendly to an NPC that isn't guaranteed hostile, unless it is a zombie, and ignores a hallucinated NPC; with it, BN's rule that no monster sees a hallucination (creature.cpp:377-382). NPC society answers `guaranteed_hostile` and Characters `is_hallucination`, both new Port methods, and `faction_of` per character. The recorder now writes `bn-monsters/10`; all 133 layouts were recorded with one rebuilt recorder, and recording twice gives identical files. 13 layouts place NPCs, each over three seeds: the ticket's seven, and six more for mutants the gate found, among them a zombie biting an NPC that replays `npc::on_attacked`. All 27 `sense_npcs` survivors are caught. ADR 0007's NPC known gaps are down to `monster::generic_npc_attitude_to`. 108 replay tests pass and 8 are ignored, all for other tickets.

The person decided the scope in grilling before the relay (2026-12-02): the seven layouts, bare NPCs that never act or die, a friendly monster set directly, the two Port methods, and `generic_npc_attitude_to`, taming and pets left as known gaps. No role escalated. On the reviewer's first round the translator ported the hallucination clause of `Creature::sees` and made `is_hallucination` a required Port method; the second round approved. The recorder also updates BN's creature tracker for a friendly monster (`update_faction`, as `monster::make_pet` does), which draws nothing and isn't taming.

A code review after the relay found that the harness skipped a recorded `npc::on_attacked` call it couldn't read, and the person decided to fix it before merging, in a fix pass outside the two rounds per role. The test-writer made `Case::npcs_attacked_in_turn` return a `CaseError` for such a call, read a recorded character's `player` and `npc` keys in one helper, and kept the player's id in one place; replay checks the same things, and a fresh reviewer approved. The full mutation run planned to refresh COVERAGE.md was stopped by the person part way.

[COVERAGE.md](../../crates/monsters/COVERAGE.md) is left stale on purpose: it still lists the 27 `sense_npcs` survivors, which the in-diff gate shows caught, and the next full mutation run clears them.

| kind of work         | human hours | agent wall clock         | tokens (harness) | what                                                                                                                               |
| -------------------- | ----------- | ------------------------ | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Monsters translation | 0           | about 10 min             |                  | translator, two sessions: the attitude branch and Ports, then the sight of a hallucination                                         |
| Monsters harness     | 0           | about 40 min, incomplete |                  | test-writer, two rounds and the fix: `bn-monsters/10`, 133 layouts recorded, 13 NPC layouts, the gates, un-ignores, the case error |
| review               | 0           | about 9 min              |                  | reviewer, three sessions: changes, approve, then approve on the fix                                                                |
| conducting           | 0           | about 275 min            |                  | briefs, notes, this entry, the format line, the stopped full run and the checks                                                    |

The relay ran from 13:48 CET on 2026-12-02 to about 17:00 CET the same day, and the fix pass from about 17:00 to 18:25, with a pause the person asked for after the first translator round. The agent times are the harness's per-session durations; the conductor's time is its wall clock and includes that pause, its waits on the roles, and 77 min of the stopped full mutation run. A first test-writer round 1 was stopped mid-run with its recording jobs; its sources were reviewed and kept by the next session, which re-recorded every case, and it has no count, so the harness row is incomplete.
