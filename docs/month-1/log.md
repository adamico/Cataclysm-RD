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

| kind of work    | human hours    | agent wall clock | tokens (approx.) | what                                                                         |
| --------------- | -------------- | ---------------- | ---------------- | ---------------------------------------------------------------------------- |
| Monsters design | not yet logged | about 7 min      | about 200k       | fact-finding in BN's monster turn, RNG, hordes and neighbours                |
| Monsters design | not yet logged | about 20 min     | not measured     | grilling in three rounds (17 decisions), drafting the ADR and glossary terms |

The person's hours for the grilling are still to be filled in.
