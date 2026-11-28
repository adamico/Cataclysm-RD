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
