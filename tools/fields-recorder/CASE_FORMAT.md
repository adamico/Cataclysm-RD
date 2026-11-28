# Case file format `bn-draws/2`

A case file is the record of every helper-level random draw made by untouched BN
code while the recorder ran. It is written by `rng_recording.cpp` (the recording
copy of BN's `src/rng.cpp`) and read by the Rust replay tests (`crates/fields-harness`).

The file is **JSON lines**: one JSON object per line, UTF-8, `\n` separated. Every
object has a `k` (kind) field. Readers must ignore unknown kinds and unknown
fields, so later versions can add them.

## Kinds

| `k`      | when                                         | fields                                                                                                                              |
| -------- | -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `header` | first line                                   | `format` (`"bn-draws/2"`), `baseline` (BN commit), plus whatever the recorder program adds (`case`, `seed`, `turns`, `layout`, ...) |
| `seed`   | `rng_set_engine_seed()` was called           | `before` (draw index the seeding precedes), `seed`                                                                                  |
| `mark`   | the recorder program segments the case       | `before` (index of the next draw), `label`, extra fields (e.g. `turn`, `index`)                                                     |
| `draw`   | a helper returned                            | see below                                                                                                                           |
| `bypass` | the engine moved outside any helper          | `before` (index of the next draw), `steps` (raw engine steps; `-1` = not found within 10M steps, e.g. reseeded by hand)             |
| `footer` | last line, written by `draw_recorder::end()` | `draws` (all depths), `top` (depth 0), `bypass_steps`, `unrecorded`                                                                 |

### `draw`

```json
{"k":"draw","i":17,"d":0,"fn":"one_in","args":[4],"r":false,"pc":"0x2a1f3c0"}
{"k":"draw","i":18,"d":1,"fn":"rng","args":[0,3],"r":2}
```

- `i`: index assigned when the helper was **entered**, counting every recorded
  helper call at every depth, from 0.
- `d`: nesting depth. `0` is a call from game code; `1+` is a helper calling
  another helper inside `rng.cpp` (for example `one_in` → `rng`, `dice` → `rng`,
  `roll_remainder` → `x_in_y` → `rng_float`).
- `fn`: the helper's name, as in `rng.h`.
- `args`: the arguments **as passed by the caller** (before any `lo > hi` swap).
- `r`: the result.
- `pc` (depth 0 only): the return address, as an offset from the start of the
  recorder image. Resolve it to a BN source line with
  `addr2line -Cfie <recorder binary> <pc>` (the Reference build has debug info).

A line is written when the helper **returns**, so nested lines (`d >= 1`) come
before their parent in the file. **Replay tests read only `d == 0` lines, in
file order**: that is the exact sequence of draws the game code saw. Nested lines
are for debugging.

### Helpers and their `args` / `r`

| `fn`               | `args`                        | `r`                                              |
| ------------------ | ----------------------------- | ------------------------------------------------ |
| `rng`              | `lo, hi` (int)                | int                                              |
| `rng_float`        | `lo, hi` (double)             | double                                           |
| `rng_bits`         | —                             | unsigned int (also behind `weighted_list` picks) |
| `one_in`           | `chance`                      | bool                                             |
| `one_turn_in`      | `turns` (int)                 | bool                                             |
| `x_in_y`           | `x, y` (double)               | bool                                             |
| `check`            | `p` in one-in-a-million (int) | bool                                             |
| `dice`             | `number, sides`               | int                                              |
| `roll_remainder`   | `value` (double)              | int                                              |
| `rng_normal`       | `lo, hi`                      | double                                           |
| `normal_roll`      | `mean, stddev`                | double                                           |
| `rng_exponential`  | `min, mean`                   | double                                           |
| `exponential_roll` | `lambda`                      | double                                           |
| `random_direction` | —                             | double, radians                                  |

`random_entry`, `random_entry_ref`, `random_entry_removed`, `random_entry_opt`
and `random_entry_detached` are header templates: they appear as the `rng(0,
size-1)` draw they make.

Doubles are printed with `%.17g`, so they round-trip exactly to an `f64`.
Non-finite values are written as the strings `"inf"`, `"-inf"`, `"nan"`.

## What is not recorded

- **Bypasses.** Code that takes `rng_get_engine()` and draws from it directly
  (`std::shuffle(..., rng_get_engine())`, `distribution.cpp`, weather wind) or
  uses `rand()` is invisible at helper level. The recorder cannot see the values,
  but it does detect that the main engine moved between two helper calls and
  writes a `bypass` line with the number of raw steps. A case with any `bypass`
  line cannot be replayed helper by helper. `rand()` does not touch the engine
  and is not detected at all.
- **Worker threads.** Draws on threads that called `rng_set_worker_seed()` use a
  per-thread engine and are not recorded (counted in `unrecorded`). Fields
  processing is single-threaded.
- `std::normal_distribution` caches its second value, so the raw engine stream
  cannot be reproduced from a case; helper-level replay is unaffected.

## Session 3 additions

All are `mark` lines (readers that ignore unknown labels still work).

| `label`               | where                                                            | fields                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ter_def`, `furn_def` | start of a case                                                  | `id`, `movecost`, `flags` (the Fields-relevant flags as BN reports them). The Rust replay builds its terrain catalogue from these, not from the hand-made stub.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `item_def`            | start                                                            | `x`, `y`, `z`, `index`, `itype`, `weight_g`, `flammable`, `rock` for each layout item                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `tile`                | after the layout (`turn` 0) and after each turn                  | `x`, `y`, `z`, `ter`, `furn`, `rad`, `items` for every tile that differs from a default tile                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `end_turn`            | after each turn                                                  | `turn`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `call` / `ret`        | around a call out of Fields, wrapped at link time (`-Wl,--wrap`) | `fn` plus its inputs on `call`, its outputs on `ret`. Draws made inside the real call sit between the two. Wrapped: `item::burn` (`ret` also lists the `products` that `create_burnproducts` will push, computed the same way), `Creature::add_effect` (both overloads Fields reaches), `Creature::check_dead_state`, `Creature::add_env_effect` (4-argument form), `teleport::teleport` (`ret` has the landing tile), `monster::make_fungus`. Creature-side `call` marks carry the caller's `pc` (resolved to `src` like draws), so a replay can tell Fields' own calls from calls made inside a virtual call it cannot bracket (`deal_damage`). |
| `creature_def`        | start of a creature case                                         | `id`, `monster`, `flies`, `digs`, `digging`, `armor_heat_torso`, `tags` (monster flags, materials, species and immunities the Rust Combat port asks about)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `creature`            | after placing and after each turn                                | `turn`, `hp`, `moves`, `dead`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |

The header of a creature case has `"rule":"creature_in_field"`. `src` on a draw is the innermost game-code frame (rng.h's inline helpers and libstdc++ frames are skipped; `random_entry*` templates stay `src/rng.h:<line>` because the template's caller is a real stack frame, not an inline one).

## Replay units (`bn-draws/2`, issues 20 and 21)

Format `bn-draws/2` files every draw under its replay unit ([ADR 0004](../../docs/adr/0004-replay-recorded-draws.md)), so a replay can serve each unit's draws whatever order the units run in. A `bn-draws/1` case (the Fields spike's) has no units, and the Rust harness refuses it.

Fields' replay unit is one field entry on one tile in one turn. BN's per-entry loop in `process_fields_in_submap()` starts each entry with `cur.get_field_type()` (`src/map/map_field.cpp:1045` at the Baseline). On a **Creature**'s tile, the per-entry loops of `player_in_field()`, `creature_in_field()` and `monster_in_field()` (lines 202, 556 and 605) start each live entry the same way; there the unit is what that entry does to the creature in that turn. The recorder wraps `field_entry::get_field_type()` at link time, and opens a unit whenever the wrapper returns to one of these call sites. `build.sh` finds each call's return address with gdb after linking, checks that the line ends right after the wrapped call, and writes `<address> <kind>` lines (`area` for line 1045, `creature` for the others) to `fields_recorder.unit-site` next to the binary; the recorder refuses to record without it.

| `k`    | when                                        | fields                                                                                                                                                                                                                                                                              |
| ------ | ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `unit` | BN starts an entry                          | `u` (the unit's number in the file, from 0), `submap` (`[x, y, z]`, absolute), `tile` (`[x, y]` in the submap), `field` (the field type's id), `turn` (turns since `turn_zero`), `visit` (which occurrence of this key in the turn, from 0: BN's field cache can list a tile twice) |
| `unit` | BN starts a live entry on a creature's tile | the same, plus `"creature":true`. `submap` and `tile` place the entry as the harness lays the area out (from submap `[200, 200, 0]`). `visit` counts too: the monster or character rules and the Content effects each visit the entry once                                          |

Every `draw` (all depths) and every `mark` (in practice `call` and `ret`) written while a unit is open carries `"u":<n>`. A unit stays open until the next `unit` line or the end of the submap's pass (in a creature case, the end of `map::creature_in_field`), so the monster's summed damage after the loop belongs to the last entry's unit. Draws without `u` were made outside any unit.

The Rust key of a unit is the text of `fields::ReplayUnit`: `submap (x,y,z) tile (x,y) <field> turn <turn>`, or of `fields::CreatureUnit` on a creature's tile: `creature in submap (x,y,z) tile (x,y) <field> turn <turn>`. Fields calls `Dice::begin_unit` with it before each entry; `ReplayDice` counts visits the same way the recorder does.
