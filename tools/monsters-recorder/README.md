# Monsters recorder (C++ oracle)

`monsters_recorder` records Monsters' replay cases from the Reference build ([ADR 0004](../../docs/adr/0004-replay-recorded-draws.md), [ADR 0007](../../docs/adr/0007-monsters-design.md)). Like the [Fields recorder](../fields-recorder/README.md) it is built from the **untouched** Baseline sources: it links every BN object except `rng.cpp.o` and `main.cpp.o`, and in their place the Fields recorder's `rng_recording.cpp` (the recording copy of BN's `rng.cpp`) and `monsters_recorder.cpp`, a `main` that loads the core Content headlessly, lays a case out in the main map around the player, and runs the monster parts of BN's own `game::do_turn` turn by turn:

1. once a day, `overmapbuffer::process_mongroups` (the daily step of groups);
2. every 2.5 minutes, `overmapbuffer::move_hordes`, then `map::spawn_monsters`;
3. the player's block: the layout's `player` move of the turn (`game::update_map`, which shifts the bubble and spawns into the submaps it keeps), the layout's sounds of the turn, then the player hearing;
4. the monsters' block: `map::build_map_cache`, `sounds::process_sounds`, `game::monmove`;
5. the NPCs' block: the batch flood fill of the monsters' sounds and `sounds::process_sounds_npc`.

Single-threaded, with monster level of detail off (ADR 0007, "Reference build settings"). The main map is the bubble's size (`map( g_mapsize )`, 11 submaps, as `game::setup` makes it). Before the seeds, at the layout's clock, the recorder makes the ground six submaps around the bubble (the layout's default terrain, uniform submaps, nothing on them), so a `player` move shifts the bubble onto it with nothing generated while the case records; and before each seed's first turn it builds the map's caches, as the game's earlier turns would have (the first spawn pass reads the light and the outdoors). The player doesn't act. The layout's NPCs are placed once the case is open, before its monsters, each in a `placed_npc` unit: a bare NPC with its fields set directly (no `npc::randomize`), so placing one draws nothing, with hit points enough not to die; NPCs never act, so the NPCs' block runs only `sounds::process_sounds_npc` ([#56](https://github.com/adamico/Cataclysm-RD/issues/56)). The layout's monsters are placed once the case is open, each in a `placed` unit, so the draws BN makes placing a monster (its special attacks' starting cooldowns) are in the case, and each monster type's species order is recorded before its monsters first move ([#38](https://github.com/adamico/Cataclysm-RD/issues/38)). A layout's own hit points and effects for a monster are set in its `placed` unit too, and a monster's lifecycle records the orders it walks over its effects and its type's regeneration modifiers ([#41](https://github.com/adamico/Cataclysm-RD/issues/41)).

Each draw is filed under its replay unit, each Arbitrary order is recorded in the unit that walks it, and each call out of Monsters is a foreign call on one of its twelve Ports: [CASE_FORMAT.md](CASE_FORMAT.md) (`bn-monsters/10`). The Observables after every turn go to the dump: [DUMP_FORMAT.md](DUMP_FORMAT.md).

The recorder asserts ADR 0007's three conditions for a recordable case, and aborts (exit 3) with the reason otherwise: the action budget can't cut (no more monsters than the budget, newborns included), no Horde is stranded on an overmap it isn't on, and monsters spawn only into the main map. It also aborts when Lua's turn-start hooks are registered, when a Horde pass draws from a source line it doesn't know, and when a monster hears a sound that isn't in the turn's sounds.

## Build

Needs a Reference build (`~/.cache/cataclysm-rd/notes/reference-build.md` on this machine).

```bash
tools/monsters-recorder/build.sh "$BN" "$BUILD" "$OUT"     # about 1 minute
```

The script compiles `rng_recording.cpp` with BN's compile command for `src/rng.cpp` and `monsters_recorder.cpp` with the one for `src/main.cpp`, replays BN's link command for `cataclysm-bn` with those two objects swapped in, and adds one `-Wl,--wrap=<symbol>` per wrapped call. It generates `monsters_specials.inc` (every hand-written special attack, death effect and defence in the Reference build's objects) next to the binary, and checks that the source lines it tells Horde units apart by still hold at the Baseline.

## Run

```bash
tools/monsters-recorder/record_cases.sh "$OUT/monsters_recorder" "$BN" [layout ...]
```

records every layout in `crates/monsters-harness/cases/layouts` (or the named ones) into `crates/monsters-harness/cases/recorded/<layout>/seed-<s>.{case,dump}.jsonl`, seeds `$SEEDS` (default `1,2,3`), the layout's `turns` (or `$TURNS`), and resolves the call sites (`src`). The whole set takes about a minute.

### Repeatable runs

Run the recorder through `record_cases.sh`, not by hand. BN walks each faction's monsters in heap-address order when a monster plans from live state, so the recorded order (and, where factions meet, the target and its draws) follows the heap's layout, which follows ([#30](https://github.com/adamico/Cataclysm-RD/issues/30)) the wall clock (Lua seeds its string hashes from `time()` and allocates from BN's heap), address space randomisation, the environment's size, and the length of every path string, the working directory's included. The recorder freezes `time()` itself; `record_cases.sh` runs it under `setarch -R`, with `env -i` and a fixed environment, from a fresh work directory whose path always has the same length (`/tmp/rd-monsters.XXXXXXXX`), with the same short relative arguments. A rebuilt recorder can lay its heap out differently: its cases still repeat, but may differ from the last binary's in the live faction orders.

```bash
tools/monsters-recorder/repeat_check.sh "$OUT/monsters_recorder" "$BN" [layout ...]
```

records the cases twice, two seconds apart and with different `$TMPDIR`s, and compares them byte for byte.

### Stopping a recording

```bash
tools/monsters-recorder/stop.sh
```

stops every recording that this checkout's `record_cases.sh` or `repeat_check.sh` is running, with the recorder runs and the call-site annotation under it, since each script leads a process group of its own. Recordings started from another worktree go on. The cases a stopped recording was writing are incomplete: record them again.

## Layout file

Tiles are relative to the player, who stands where the bubble is centred on them (layout tile `0 0`). Horde and overmap terrain positions are submaps relative to the player's submap. `#` starts a comment.

```
turns <n>                                   # turns to record (default 10; --turns overrides)
clock <turns>                               # the first turn = turn_zero + turns (default 3600)
ter all <ter_id>                            # default terrain (default t_dirt)
ter <x> <y> [z=<n>] <ter_id>                # on level z (default 0): a floor at z=1 roofs the tiles under it
furn <x> <y> <furn_id>
trap <x> <y> <trap_id>
field <x> <y> <field_id> [intensity]        # a field laid on the tile (default intensity 1); the
                                            # recorder runs no field processing, so it stays
monster <x> <y> <mon_id> [hp=<n>] [friendly=<n>] [moves=<n>] [effect=<id>:<turns>[:<intensity>]]...
                                            # friendly=-1: friendly to the player for good (BN's
                                            # `friendly` field, as a pet's; no taming, no pet effect)
npc <x> <y> [faction=<id>] [hostile] [hallucination] [hp=<n>]
                                            # a bare NPC that never acts: faction (an NPC faction id;
                                            # default none, which counts as the `human` monster
                                            # faction), hostile (attitude kill: surely hostile to the
                                            # player), a hallucination, hp on every body part
                                            # (default 10000)
sound <turn> <x> <y> [z=<n>] <volume> <category> <description...>   # made in the player's block of that turn,
                                            # on level z (default 0)
horde <dx> <dy> <group_id> <population> [behaviour=<city|roam|...>] [interest=<n>] [target=<dx>,<dy>] [member=<mon_id>]... [dying]
group <dx> <dy> <group_id> <population> [...]  # as horde, a group that is not a Horde (it never moves)
omt <dx> <dy> <oter_id>                     # the overmap terrain of the overmap tile holding that submap
origin <x> <y>                              # the bubble's north-west submap (default 175 175: the player
                                            # stands at submap 180 180, mid-overmap)
wander_spawns                               # turn the WANDER_SPAWNS option on (monsters rejoin Hordes)
player_effect <id> <turns> [intensity]      # an effect on the player as the case starts (`grabbing`)
player <turn> <x> <y>                       # from that turn the player stands on layout tile x y: BN's
                                            # game::update_map shifts the bubble (at most 6 submaps)
uniform <dx> <dy> <ter_id>                  # the submap (from the player's) all that terrain, flagged
                                            # uniform; the layout's `ter` tiles in it are set after
clock_jump <turn> <to>                      # after that turn the clock jumps to <to>, the next turn
                                            # recorded (a day boundary, or time away)
```

`sound` categories are BN's `sounds::sound_t` names (`movement`, `alert`, `combat`, ...); a sound of 110 dB or more signals Hordes. Hordes move every 150 turns from turn 3600 (the first recorded turn with the default clock), so a Horde case needs `turns` past 150 per extra move. BN takes back a monster the shifted bubble leaves behind at the end of the monsters' turn (`game::monmove`), and the shift spawns only into submaps that were in the bubble before it, so a monster taken back comes back at the next spawn pass after the Hordes move.
