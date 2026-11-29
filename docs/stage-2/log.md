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

## #33 Block the in-diff mutation gate only on new survivors

Result: `cargo xtask new-survivors mutants.out` matches an in-diff run's survivors to the last full run, the survivor list in each context's committed `COVERAGE.md`, by file and mutant description (rule and mutated expression) instead of line. A match is a known gap and is listed; a survivor without one fails. Tested on a rename that moves an old survivor to a new line and column. CI's pull request step, the test-writer, the reviewer, `roles.md` and `crates/README.md` use it.

| kind of work | human hours | agent wall clock | tokens (harness) | what                                                             |
| ------------ | ----------- | ---------------- | ---------------- | ---------------------------------------------------------------- |
| harness      | 0           | about 20 min     |                  | the `new-survivors` task test-first, CI step, role and gate docs |

The session ran from about 13:30 to about 13:50 CET on 2026-11-29, agent-only.
