# Recorded Fields cases

Carried unchanged from the Fields spike ([issue 14](https://github.com/adamico/Cataclysm-RD/issues/14), branch `prototype/fields-spike`, which also holds the C++ recorder, its formats and the recording scripts). Format `bn-draws/1`: draws are served in the order BN made them. Keyed replay ([issue 20](https://github.com/adamico/Cataclysm-RD/issues/20)) re-records them in a new format.

- `layouts/*.layout`: one layout per Fields rule (or rule group). Each puts one field entry, or a few far enough apart, with the neighbours the rule reads (terrain, furniture, items, fields next door, z-levels, submap edges). Layouts with a `monster` line are **creature cases**: they replay what a tile's fields do to a monster standing in it, instead of a pass over the submap.
- `recorded/<layout>/seed-<s>.{case,dump}.jsonl`: seeds 1–8, 5 turns, recorded with every turn's dump and call sites resolved (`src`). The smoke layout is recorded at seed 42 for 20 turns. Replayed by `tests/replay.rs`, one test per layout. Three tests are named in full while their directories keep the spike's names: `fire_furniture` (`fire_furn`), `fire_ash_terrain` (`fire_ash_ter`), `creature_electricity` (`creature_elec`).
- `smoke-seed-42.dump.jsonl`: the recorder's dump of the smoke layout at turns 0 and 20, which `smoke_dump_is_byte_exact` matches byte for byte.
- `layouts-bn-crash/gas_remover_crash.layout`: the Reference build crashes on it (the gas remover's undefined behaviour, [ADR 0007](../../../docs/adr/0007-fields-quirks.md)). Not replayable.

`REPLAY_CASES=<dir>` points the replay tests at another recorded set, such as the spike's 64-seed wide set (not committed). The tests read BN's Content from `$RD_CONTENT_DIR`.
