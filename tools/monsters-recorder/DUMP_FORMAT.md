# Observable dump format `bn-monsters-dump/1`

`seed-<s>.dump.jsonl` holds Monsters' **Observables** ([ADR 0007](../../docs/adr/0007-monsters-design.md), "Observables") after the layout is placed (turn `n` 0) and after every recorded turn, for every monster and every group on the overmaps near the player, not filtered by what the player perceives. Replay tests compare against it. JSON lines; positions as in [CASE_FORMAT.md](CASE_FORMAT.md).

Per snapshot, in this order:

1. `{"k":"dump","format":"bn-monsters-dump/1","turn":<n>,"monsters":<count>}` (`turn` here is the recorded turn's number `n`, 0 before the first).
2. One `{"k":"monster",…}` per monster, sorted by tile: `at`, `type`, `hp` (exact), `facing` (`left` or `right`), `attitude` to the player as `monster::attitude` works it out when read (`friendly`, `passive`, `fleeing`, `ignoring`, `tracking`, `hostile`, `zombie_slave`), `effects` (`[id, intensity, shown in the monster's description]`, sorted) and `dead`.
3. One `{"k":"horde",…}` per group, in each overmap's order: `overmap`, `submap` (local), `index` (among the groups at that submap), `at` (absolute submap), `group`, `horde` (whether it is a Horde), `population` and `monsters` (how many stored monsters it holds).
4. The turn's events, in the order they happened: `death` (`monster` identity, `at`, `type`, `killer`, `hp`), `spawned` (`at`, `type`), `take_back` (a monster leaving the bubble: `monster`, `at`, `type`), `message` (`text`, `type` when given, `pc`) and `sound` (`at`, `volume`, `category`, `description`, `id`, `from_monster`, `movement`, `pc`). Each event has `turn` (absolute); the events of the turn-0 snapshot are the layout's placing (a `spawned` per layout monster, `turn` the first recorded turn). A death's corpse and drops are the Items calls in the case's `death` unit.
