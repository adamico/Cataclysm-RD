# Case file format `bn-monsters/1`

A Monsters case is the record of every helper-level draw BN made while the Monsters recorder ran its monster turns, each filed under its replay unit ([ADR 0007](../../docs/adr/0007-monsters-design.md), "Replay unit and draw key"), with the Arbitrary orders the units walked and every call out of Monsters as a foreign call on one of its Ports. It is written by `monsters_recorder` through the Fields recorder's recording copy of BN's `rng.cpp`, so the line kinds are those of [`bn-draws/2`](../fields-recorder/CASE_FORMAT.md) (`header`, `seed`, `mark`, `unit`, `draw`, `bypass`, `footer`), with Monsters' own unit keys and marks. The format version is Monsters' own: a reader of `bn-draws/2` must refuse it, and a Monsters reader must refuse anything but `bn-monsters/1`.

JSON lines, one object per line, each with a `k`. Readers ignore unknown kinds and fields. Positions are absolute map squares `[x, y, z]` (Rust's `monsters::Tile`); Horde positions are submaps local to their overmap.

## Header

`{"k":"header","format":"bn-monsters/1","baseline":"e7b4976","case":…,"seed":…,"turns":…,"layout":…,"start_turn":…}`. `start_turn` is the first turn recorded, in turns since `calendar::turn_zero`; every `turn` below counts the same way.

## Draws

As in `bn-draws/2`: `i` (index at entry, all depths), `d` (depth), `fn`, `args`, `r`, `pc` (depth 0), and `"u"` while a unit is open. **Replay reads only `d == 0` lines.** `record_cases.sh` adds `src` (BN's source line of the call) to every depth-0 draw and every mark with a `pc`; a `pc` is valid only for the binary that recorded it. Every draw of a recorded case is in a unit (`tests/recorded_cases.rs` checks it), and a case with a `bypass` line is not replayable.

## Replay units

`{"k":"unit","before":…,"u":<n>,<key>,"visit":<v>}` opens unit `n`; every draw and mark that follows carries `"u":n` until the next `unit` line or the end of the pass. `visit` counts earlier units with the same key in the turn (from 0).

| key fields                                                        | unit                                                                                                                                                                                                                                                                                                                                                           |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `turn`, identity, `"phase":"hear"`, `sound`                       | a monster hearing one of the turn's sounds (`monster::hear_sound` from `sounds::process_sounds`). `sound` is the sound's index in the map's sound cache that turn                                                                                                                                                                                              |
| `turn`, identity, `"phase":"lifecycle"`                           | the monster's pass of `game::monmove`'s lifecycle loop                                                                                                                                                                                                                                                                                                         |
| `turn`, identity, `"phase":"plan"`                                | `monster::compute_plan` in the plan pass                                                                                                                                                                                                                                                                                                                       |
| `turn`, identity, `"phase":"act"`, `iteration`, `how`             | one pass `iteration` (from 0) of the monster's move loop. `how` says how it started: `apply_plan` (iteration 0, the plan from the snapshot), `plan` (a plan from live state: iteration ≥ 1, or 0 for a monster with no snapshot plan), `move` (a scripted or controlled AI). Deciding, acting, triggers and the fields on its tile all belong to the iteration |
| `turn`, `"death":"before"` or `"after"`, `at`, `index`            | `monster::die` run by `cleanup_dead` (`Creature_tracker::kill_marked_for_death`): `before` the turn's lifecycle (a death left from the turn before) or `after` it. `at` is where it died, `index` counts deaths at `at` this turn                                                                                                                              |
| `turn`, `"horde":"move"`, `overmap`, `submap`, `index`            | one Horde's move (`overmap::move_hordes`). `overmap` is `[x, y]`, `submap` the overmap-local submap `[x, y, z]`, `index` the Horde's place among **all** groups at that submap when the overmap's pass starts                                                                                                                                                  |
| `turn`, `"horde":"signal"`, `sound`, `overmap`, `submap`, `index` | one Horde answering a loud sound (`overmap::signal_hordes`); `sound` is the sound's index as for `hear`, or `"other"` for a signal from outside the turn's sounds                                                                                                                                                                                              |
| `turn`, `"outside":"player_hears"`                                | not Monsters': the player hearing the turn's sounds (`sounds::process_sound_markers`, Characters' draws). A Monsters replay serves none of it                                                                                                                                                                                                                  |
| `turn`, `"spawn":true`                                            | `map::spawn_monsters` after the Horde moves: everything spawning into the bubble that turn (ADR 0007 gives spawning no finer key yet; #44 may split it)                                                                                                                                                                                                        |

The **identity** is `"monster":[x,y,z]`, the monster's tile when the turn's snapshot is taken (before lifecycle can push it), or `"born":[x,y,z]`, the spawn tile of a monster born in lifecycle. In `hear` units (heard before the snapshot) it is the monster's tile then, which is the same tile. A monster spawned during the act pass is not in the snapshot; until its next turn it is named by its current tile.

There is no `pre-loop` act unit: the recorder refuses to run when Lua's `on_creature_do_turn` or `on_monster_do_turn` hooks are registered, so the pre-loop draws nothing (no Content registers them).

How the recorder tells where a unit starts: monster units open in link-time wrappers (`-Wl,--wrap`) of the calls `game::monmove` makes for each monster (`monster::process_items`, `monster_hallucination::needs_lifecycle_expiry`, `map::creature_in_field` and `monster::die` in lifecycle; `monster::compute_plan`; `monster::apply_plan`, `monster::plan`, `monster::move`), checked by their return address (resolved with addr2line) to come from `game::monmove`, and `monster::die` from `Creature_tracker::kill_marked_for_death` (a virtual call: the recorder patches the vtables). BN makes no call per Horde that crosses object files before the Horde's first draw, so the Horde wrappers list the Hordes the pass visits, in BN's order, when it starts, and the next Horde's unit opens at the draw that starts a Horde's turn, told by its source line (`horde_draw_hook`; `build.sh` checks the lines still hold). A Horde pass that draws from any other line, or for fewer or more Hordes than it visits, aborts the recording.

## Arbitrary orders

`{"k":"mark","label":"order","what":…}`, in the unit that consumes the order (ADR 0007, "Arbitrary orders"):

- `"what":"plan_factions"`, in each `plan` unit: `hostile`, the plan pass's table of factions hostile to each faction, in its hash-iteration order (`[[faction, [hostile faction, …]], …]`), and `members`, each faction's monsters in snapshot order (`[[faction, [identity, …]], …]`).
- `"what":"live_factions"`, in each act unit that plans from live state (`how` `plan`): the live faction map in hash order, each faction's monsters in heap-address order (`[[faction, [identity, …]], …]`).
- `"what":"joining"`, before a Horde move pass with despawned monsters on the overmap: `overmap`, and `monsters`, the despawned monsters in hash order (`submap`, `type`, `at`), the order in which they join Hordes. No unit (joining draws nothing).

## Foreign calls

`{"k":"mark","label":"call","port":<Port>,"fn":<BN function>,…inputs,"pc":…}` and its `ret` (`label` `ret`, the same `port` and `fn`, the outputs). Draws made inside the call sit between them. Reads that can't change anything (`map::sees`, `scent_map::get`, `map::ambient_light_at`, `monfaction::attitude`) are a single `call` mark with the result `r` and no `ret`.

| `port`                | BN functions (`fn`)                                                                                                                                                                           |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `RealityBubble`       | `map::bash`, `map::open_door`, `map::creature_on_trap` (the trap's outcome is what changed: tile, hit points, death). Static tile facts are the `ter_def`, `furn_def` and `tile` marks        |
| `Characters`          | the `character` mark each turn (the player's tile)                                                                                                                                            |
| `Items`               | `item::make_corpse`, `item_group::items_from` (both overloads)                                                                                                                                |
| `Perception`          | `map::sees` (both overloads), `scent_map::get`                                                                                                                                                |
| `Light`               | `map::ambient_light_at`                                                                                                                                                                       |
| `Combat`              | `Creature::deal_melee_attack`, `Creature::deal_melee_hit`, `Creature::deal_damage` (Creature's and Character's, vtable-patched), `Creature::add_effect` (both overloads), `projectile_attack` |
| `NpcSociety`          | `monfaction::attitude`, `npc::on_attacked`                                                                                                                                                    |
| `Fields`              | `map::creature_in_field`, `map::emit_field`                                                                                                                                                   |
| `WorldGeneration`     | the `city` marks at the start (the cities of the overmaps near the player)                                                                                                                    |
| `Scripting`           | `cata::run_hooks` (`hook` is the hook's name)                                                                                                                                                 |
| `HandWrittenSpecials` | every `mattack::*`, `mdeath::*` and `mdefense::*` function, as Content's tables call them (`monsters_specials.inc`, generated by `build.sh`)                                                  |
| `Pathfinding`         | `Pathfinding::route` (both overloads), `map::route`                                                                                                                                           |

A creature in a call is `{"player":true,"at":…}`, a monster's identity object, or `{"character":<name>,"at":…}`. The `pc` of a call is its caller, so a replay can tell Monsters' own calls from calls made inside another foreign call.

## Other marks

| `label`                                                  | what                                                                                                             |
| -------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `ter_def`, `furn_def`                                    | start: `id`, `movecost`, `flags` (every flag BN's map has for it) of every terrain and furniture the layout uses |
| `area`                                                   | start: `origin` (the layout's tile 0,0, where the player stands), `default_ter`, `bubble` (its corners, z 0)     |
| `tile`                                                   | start: a layout tile that isn't the default: `at` and `ter`, `furn`, or `trap` with `benign` and `avoidance`     |
| `city`                                                   | start: `overmap`, `omt` (overmap terrain, local), `size`                                                         |
| `turn`, `end_turn`                                       | `turn` (absolute) and `n` (1 for the first recorded turn)                                                        |
| `character`                                              | each turn: the player's tile                                                                                     |
| `daily_step`, `move_hordes`, `spawn_monsters`, `monmove` | where the recorder starts each part of the turn                                                                  |
| `signal`                                                 | a loud sound signalling an overmap's Hordes: `at` (absolute submap), `power`, `sound`                            |
| `death`, `spawned`, `take_back`, `message`, `sound`      | events, also in the dump (DUMP_FORMAT.md)                                                                        |
