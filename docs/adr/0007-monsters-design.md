# Monsters design for the month 2 gate

The Baseline already splits a monster's turn into plan and apply. It runs a lifecycle pass over every monster, plans every monster from a snapshot taken before anyone acts (on the thread pool by default), and then lets each monster apply its plan and act, one at a time. It also thins out distant monsters with level-of-detail tiers and an action budget. Monsters in Rusted Dawn keeps the phase structure and drops the thinning from the gate.

Decided in [Monsters design](https://github.com/adamico/Cataclysm-RD/issues/25). The facts behind it, with references into the Baseline's source, were gathered from BN v0.13.0 at the Baseline commit. Its riskiest parts (the target tie-breaks, the draw key, and the Horde store) were checked again against the source and changed in [Re-review the Monsters design's riskiest parts](https://github.com/adamico/Cataclysm-RD/issues/35).

## Reference build settings

The Reference build runs with multithreading off and monster level of detail off. With multithreading on, planning draws come from per-thread engines seeded from the thread id and the clock, which cannot be reproduced. With level of detail off, every monster gets full planning and the action budget never cuts a monster's moves. Recorded cases pass time without the activity-skip window.

These Baseline behaviours are **Approximations**, outside the gate, each to go behind its own option later: the level-of-detail tiers (throttled scent, the distant-monster macro step, skipped group morale), the action budget, and the activity-skip window. The catch-up a monster gets when it comes back into the **Reality bubble** (`monster::on_load`, `monster.cpp:3380-3466`) is a rule, not an Approximation: the Reference build always runs it, and its draws are in every spawn unit ([#44](https://github.com/adamico/Cataclysm-RD/issues/44)).

One more **Approximation** is in the gate's rules, since no recorded case can reach it: a monster type with more than one group of death drops. The Baseline rolls every group's items first and then filters them all by the spawn rate (`monster.cpp:3748-3772`); Rusted Dawn rolls and filters one group at a time, through one Items call per group, so which items drop differs under the same draws. Only a mod reaches it: in the Baseline, only the test data's `mon_test_death_drops_append` has two groups ([#41](https://github.com/adamico/Cataclysm-RD/issues/41)).

## Plan and apply

A monster's turn has three phases, as in the Baseline:

1. **Lifecycle**, for every monster: effects, regeneration, fields on its tile, timers.
2. **Plan**, for every monster: each monster's **Plan** is a pure function of a snapshot taken when the phase starts. This is where the thread pool goes. Because no plan reads another monster's apply, planning in parallel matches the single-threaded Reference build by construction. The Baseline does run every plan before the first act (`game.cpp:6448-6463`), even single-threaded, and every plan reads the snapshot context.
3. **Act**, one monster at a time, in **Arrival order**: apply the plan, decide, act. A monster with moves left after acting plans again from live state, as in the Baseline.

The snapshot is two moments in the Baseline: the set of monsters is fixed before lifecycle (`game.cpp:6124`), but their state is read after it. Before the turn, Monsters hears the turn's sounds; after the act pass, monsters that died outside an attack die for good (`cleanup_dead`, `game.cpp:6703`; a death left over from the turn before dies at `game.cpp:6052`). Both draw, so both have units below.

Breeding in lifecycle (`try_reproduce`) places no monster: the Baseline only leaves the litter as spawn points on the mother's submap (`monster.cpp:775`), and the newborns arrive at the next spawn into that submap, in its spawn unit, through the spawn filter (`map/map.cpp:7969-8016`) ([#45](https://github.com/adamico/Cataclysm-RD/issues/45)). A monster spawned during the act pass first acts next turn.

## Observables

Monsters' **Observables** are the kinds of monster state that a player can see, dumped for every monster in the area each turn and not filtered by what the player's **Perception** reveals that turn. Filtering by Perception would make Monsters' equivalence depend on Perception, which is stubbed for the gate.

- position, facing and monster type (so upgrades show)
- hit points, exactly: the health bar and its bands reveal them closely, and the exact value makes the oracle stronger
- effects shown in the monster's description, with their intensity
- attitude to the player (friendly, passive, fleeing, tracking, ignoring, zombie slave, hostile), worked out as it is read, from the monster's friendliness, anger, morale, hit points and effects and its faction's attitude to the player's, as the Baseline's `monster::attitude` does. A stored attitude would go stale when an input changes outside the turn. A monster asked for its own mood, with no creature named (`monster::attitude(nullptr)`), skips the faction's attitude and the check on attacking characters.
- death, its corpse and its drops
- messages and sounds the monster causes, by kind and source; for a death message, its category and its text
- **Harm** dealt and effects applied to other creatures, recorded as foreign calls on Monsters' Ports

For a **Horde**: its overmap position and its population.

Not Observables: anger and morale values, goals, paths, moves, cooldowns, wander targets and plan contents.

## Replay unit and draw key

The replay unit is one monster's phase in one turn. Monsters have no identity of their own in the Baseline, but a live monster holds its tile alone (`creature_tracker.cpp:77-89`, `157-167`), so a monster is identified for the turn by its position when the snapshot is taken, before lifecycle can push it off an impassable tile.

The monster unit's key is (turn, identity, phase, sub-key):

| phase       | sub-key                                        | what draws                                                                                                                                                                      |
| ----------- | ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `hear`      | the sound's index in the turn                  | where the monster thinks the sound came from (`monster.cpp:4417`), pushed in before the turn                                                                                    |
| `lifecycle` | none                                           | effects, fields on its tile, hallucinations expiring, the daily step                                                                                                            |
| `plan`      | none                                           | the plan from the snapshot                                                                                                                                                      |
| `act`       | pre-loop, or move-loop iteration k from 0      | pre-loop: Lua's turn-start hooks (`game.cpp:6589`). Iteration 0 applies the plan; k ≥ 1 plans again from live state. Then decide, act, triggers, fields                         |
| `death`     | (cleanup point, position where it died, index) | `die()` run by `cleanup_dead`, before acting (a death left from last turn) or after it; the index counts deaths at that position, a dead monster keeping its tile until cleanup |

A monster placed into the Reality bubble draws its special attacks' starting cooldowns, one `rng(0, cooldown)` each (`monster.cpp:387`), and which of them are ready decides the special-attack pick of its first acts. A recorded case places its layout's monsters before its first turn, so the recorder files those draws under a `placed` unit keyed by the monster's tile, and replay serves them to the rule that places a monster, as it serves any other unit ([#38](https://github.com/adamico/Cataclysm-RD/issues/38)). A monster placed by spawning draws them inside the spawning unit.

A death from an attack happens inside the attacker's `act` unit (`monster.cpp:2541`), and so do the target's dodge and block and anything the death spawns. A monster run by a scripted or controlled AI plans from live state on every iteration (`monmove.cpp:1854`), so it has no `plan` unit.

A Horde's unit is (turn, `move` or `signal` with the sound's index, overmap, overmap-local submap position, index at that position). The index is counted on a snapshot of the overmap's groups taken when its pass starts, and counts every group at the position: non-hordes, nemesis hordes and empty groups too. Overmap-local positions repeat across overmaps, so the overmap is part of the key.

Hordes move in the Baseline's order, since the order decides which draws go to which Horde: only the Hordes on overmaps near the player (`overmapbuffer.cpp:630-645`), overmap by overmap in order of distance, with ties in the x-then-y order they are collected in (`overmapbuffer.cpp:1649-1681`); within an overmap, by overmap-local position (x, then y, then z: `point.h:241-250`), and at one position in insertion order. A Horde that moves is re-inserted at the end of its new position's groups after the whole overmap has moved (`overmap.cpp:3923-3930`), so it is never visited twice in a pass; one moving onto another existing overmap is handed over once every overmap has moved (`overmapbuffer.cpp:194-219`). Nemesis Hordes and groups that are not hordes are skipped; empty Hordes are not. A loud sound signals the Hordes in range in the same order (`overmap.cpp:4080-4120`), drawing for each. A Horde stands on level 0, but a sound, and so the target it gives, may not: the distance to a sound and the midpoint toward it count the level, as the Baseline's do (`line.h:184-192`, `coordinates.h:823-827`), while the distance to a city does not (`overmap.cpp:3798-3799`) ([#43](https://github.com/adamico/Cataclysm-RD/issues/43)).

## Arbitrary orders

Where a rule's outcome depends on an **Arbitrary order**, the recorder records the order and replay serves it to the rule through the dice source, tagged with the unit that consumes it, as it serves draws. In play the dice source returns the order Rust's own store yields, fixed, not shuffled. A wrong recorded order shows as a failing replay, not a silent pass.

- **Candidate targets.** A monster's plan walks the factions hostile to it in libstdc++ hash order (`game.cpp:6234-6244`, `monmove.cpp:763-778`); a plan again from live state walks the live faction map in hash order, and each faction's monsters in heap-address order (`creature_tracker.h:23-33`, `monmove.cpp:781-793`). The order decides more than ties: a monster that does not prioritise targets rates any candidate no closer than its best so far as unreachable (`monmove.cpp:414`), so the order decides the target, how many draws the tie-break makes, and how much anger and morale nearby hostiles add (`monmove.cpp:753`), which attitude shows. The recorder rebuilds the plan pass's faction table from the same insertions, and reads the live faction map when it wraps `monster::plan` at link time.
- **A monster type's species.** A type keeps its species in a `std::set` ordered by interned string id (`mtype.h`, `string_id.h`), which follows the order strings were first interned, not their text. That order decides which footstep sound a monster's step picks (`mtype.cpp:261`), and anything else that walks the species. The recorder records each type's species order, and replay serves it through the dice source; in play it is the order Rust's own store yields ([#38](https://github.com/adamico/Cataclysm-RD/issues/38)).
- **A monster's effects and a type's regeneration modifiers.** A monster keeps its effects, and a type its regeneration modifiers, in `std::map`s keyed by interned string id, so they are walked in the order the ids were first interned, as species are. The order decides which effect's draws come first in lifecycle and which modifiers scale regeneration. The recorder records both orders, and replay serves them through the dice source; in play it is the order Rust's own store yields ([#41](https://github.com/adamico/Cataclysm-RD/issues/41)).
- **Monsters joining a Horde.** Monsters that left the Reality bubble join Hordes in hash order (`overmap.cpp:3932-4001`, `overmap.h:504`). It draws nothing, but it orders each Horde's monsters, and so decides which monster spawns where.

## Statistical-only rules

None. Choosing among equally rated targets is an **Arbitrary order**, above. The text of a death message is a Quirk, below.

## Quirks

- **`DoubledCubThreat`.** The Baseline runs the threat-to-young block of planning twice, so the anger and morale it adds are doubled (`monmove.cpp:586-623`). Attitude is an Observable, so Rusted Dawn reproduces it.
- **`LatePlanOverwrite`.** Applying a plan at a monster's first act assigns the anger, morale and friendliness worked out from the snapshot (`monmove.cpp:1027-1029`), throwing away whatever happened to the monster earlier in the act pass, such as a hurt trigger from another monster's attack.
- **`PetsRegroupedOnReplan`.** The plan pass groups monsters by their own faction (`game.cpp:6216`); a plan again from live state reads the live faction map, which files every friendly monster under the player's faction (`creature_tracker.cpp:107-112`).
- **`DeadListedUntilCleanup`.** The live faction map keeps a monster that died earlier in the turn until cleanup (`creature_tracker.cpp:220`), and a plan again from live state walks it without the snapshot's dead check (`monmove.cpp:770`, `781-790`), so a monster killed in a fight can still be another monster's target that turn, and its killer may step onto its tile ([#39](https://github.com/adamico/Cataclysm-RD/issues/39)).
- **`EmptyHordeLingers`.** A Horde emptied by spawning stays (`map/map.cpp:7948`), takes an index and draws on the next pass, until that pass's cleanup removes it (`overmapbuffer.cpp:200`).
- **`RerollReinserts`.** A Horde whose move roll passes is re-inserted at the end of its position's groups even when it did not move (`overmap.cpp:3907-3924`).
- **`WanderArgumentOrder`.** A wandering Horde's two target draws are two arguments of one constructor (`overmap.cpp:3813-3814`, `3819-3820`), so their order is the compiler's. Rust reproduces the Reference build's order, read from a recorded case, not assumed.
- **`TrapAvoidanceOperandOrder`.** A monster avoids a trap when its dodge roll is at least the trap's avoidance roll, two `dice` calls on either side of one comparison (`monster.cpp:1438`), so which is drawn first is the compiler's. Rust reproduces the Reference build's order, the dodge roll first, read from a recorded case, not assumed ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)).
- **`CopyForgetsLastUpdate`.** Copying a monster leaves out when it was last updated (`monster.cpp:406-470`), and the Baseline copies a monster when it is taken back (`game.cpp:15699-15709`) and again when it loads (`overmapbuffer.cpp:1928`). So a monster that comes back into the Reality bubble catches up on all the time since the cataclysm, not since it left: its regeneration and upgrade time show it ([#44](https://github.com/adamico/Cataclysm-RD/issues/44)).
- **`SnippetPick`.** A death message's text, and every other snippet the game picks, comes from a `std::mt19937` seeded with a recorded `rng_bits` draw, through libstdc++'s `uniform_int_distribution` (`text_snippets.cpp:162-191`). It lives in the randomness part of **Machinery**, shared by every context. It is the one deliberate tie to libstdc++: a single small distribution, checked by replay.

## Divergences from the Baseline

- **Spawn terrain check.** The Baseline's check for which terrain a group may spawn on keeps the map from its first call, so spawning into any other map checks the wrong terrain. Rusted Dawn checks the map it spawns into. The recorder asserts that recorded cases spawn only into the main map, where both agree.
- **Stranded Hordes.** A Horde that moves onto an overmap that does not exist yet stays in the source overmap's groups under its local position on the destination (`overmapbuffer.cpp:208-212`), and from then on reads the source's terrain and cities at the wrong tile. Rusted Dawn keeps it where it really is. Reproducing it would make World generation's Port answer for the wrong overmap. The recorder asserts that no Horde is stranded in a recorded case.
- **The action budget.** Even with level of detail off, the budget is the larger of 128 and the monsters at full detail (`game.cpp:6108`), so newborns can push the monsters able to act past it, and the cut then picks by heap address (`game.cpp:6404-6419`). Rusted Dawn has no budget in the gate. The recorder asserts that the budget never cuts in a recorded case.
- **The sight-range cache.** The Baseline keeps one sight range per thread, filled by a creature's first look in a turn (`creature.cpp:463-479`). A look while sounds are processed (`sounds.cpp:2267`) comes before the monster's turn clears last turn's blindness, so a monster whose sight came back can stay at a sight range of 1 for its plan that turn. Rusted Dawn works the range out from the monster's state at each look: reproducing the cache would tie a monster's plan to whichever creature looked last, against plans that are pure functions of the snapshot. The effect is one monster's sight for one turn. The recorded case that shows it, `zombie_walks_off_poor_sight` seed 3, is left out of replay ([#39](https://github.com/adamico/Cataclysm-RD/issues/39)).
- **Root faction order.** Where a monster faction has no declared base, or its bases loop, the Baseline re-parents it to the first root faction in load order and names a loop's factions in that order in its warning (`monfaction.cpp:173-239`). Rusted Dawn takes both in faction id order. They differ only when Content has two or more root factions; the Baseline and its bundled mods have one (`""`).

## Hordes

Monsters owns Hordes, both their state and their movement, in its own store keyed by overmap submap position. This resolves the Tangle of hordes stored on the overmap ([ADR 0002](0002-contexts-by-language.md)). **World generation** hands newly generated groups to Monsters, and the Reality bubble asks Monsters to spawn monsters into a submap as it loads and to take back monsters that leave it. Monsters reaches World generation only through a Port, for the city locations hordes wander toward and the overmap terrain that slows them.

## Scope of the month 2 gate

All of **Monsters** is designed now, so that its Ports and Observables are declared once. Month 2's gate covers:

- the whole turn: lifecycle, plan, decide and act, movement, escaping grabs and traps, triggers, melee through the Combat Port, and death through a Port
- the special attacks defined in Content by the shared actors: melee, gun and leap
- Hordes: movement, spawning into the Reality bubble and despawning out of it

The hand-written special attacks, death effects and defences come in a later Monsters piece, and so does the pathfinder. Until then each sits behind a temporary seam, a Port onto Monsters' own unported code, whose stub records each use as a foreign call. The Baseline makes a monster's corpse, and picks its death message's text and category, inside its death effect (`mdeath::normal`), so all three stay behind the seam until that is ported: the corpse shows as the Items call nested in the death effect's foreign call, and Items' corpse call is unused until then ([#41](https://github.com/adamico/Cataclysm-RD/issues/41)). The pathfinder is the Baseline's default `Pathfinding::route`, which only monsters call, with settings from the monster type; it draws when it picks among equally good tiles, so a case records each route. When it is ported, check whether its cached distance maps can change a route, since that would matter for equivalence.

## Ports

Monsters declares twelve Ports in its own language ([ADR 0006](0006-consumer-owned-ports.md)). Each is fulfilled by an Adapter in a crate of its own, a stub for the gate unless stated.

- **Reality bubble**, stubbed: the tiles of the Reality bubble as the Baseline's map answers for them, terrain, furniture and vehicles together, the layers combined in the Adapter: flags, move costs, valid moves, floors, being outdoors, climbing, doors, bashing, vehicle parts to board, blocking parts and player-owned vehicles, uniform submaps, and traps. It also answers the bubble's north-west tile, which the Baseline's map counts its own coordinates from, since spawning draws a newborn's tile near its spawn point in those coordinates (`map_selector.cpp:42`) ([#45](https://github.com/adamico/Cataclysm-RD/issues/45)). A trap's facts (whether it is benign, how hard it is to avoid) are read before a step; springing it returns its outcome (the Harm it deals, one for each foot or leg it hurts, effects, being moved, the moves it costs) for Monsters to apply, each Harm through Combat in turn, on the monster named by its identity for the turn. The Reality bubble also names a tile's dangers (lava, an open pit, fire and its intensity, electricity, dangerous fields); whether a danger harms this monster, and so whether it steps there or panics, is a Monsters rule ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)). The Reality bubble also says how loud one of the turn's sounds is when it reaches a tile, and the ambient noise there: the map carries a sound over its terrain, walls and floors, so that is the map's answer, while which sounds a monster heeds and what it does about the one it hears is a Monsters rule ([#39](https://github.com/adamico/Cataclysm-RD/issues/39)). For the Content special attacks the map also answers the clearest straight line between two tiles (`map::find_clear_path`), whether a rotated vehicle's frame blocks a diagonal step, and which tile of a moving vehicle a monster in range would aim its gun at ([#42](https://github.com/adamico/Cataclysm-RD/issues/42)).
- **Characters**: which character is the player, every character in the Reality bubble with its tile, whether the player sees a tile for spawning, how dangerous a character looks to a monster weighing its targets (its power rating), and whether a character has an effect, such as being grabbed ([#39](https://github.com/adamico/Cataclysm-RD/issues/39)), and whether it has a trait, such as toxic flesh that poisons a monster biting it ([#42](https://github.com/adamico/Cataclysm-RD/issues/42)), and whether a character is a hallucination, which no monster sees and a monster friendly to the player may ignore ([#56](https://github.com/adamico/Cataclysm-RD/issues/56)). The spawning check is the Baseline's: a line of sight on the map within the player's sight range at the ambient light, not what the player sees. What a character perceives belongs to Characters, not to the Perception Port, which is only what a monster perceives.
- **Items**: leaving a corpse, dropping a death's item groups, leaving a single item, such as the bear trap a monster breaks free of (making it may draw, so the call takes the dice: `map::spawn_item` rolls whether a variable-sized item fits), dropping an item already made, such as the bear trap or snare a monster dies held in, which the Baseline puts in the monster's inventory and drops with the rest of it, drawing nothing, so that call takes no dice ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)), and laying a stack of eggs, dated the day they were due and friendly for a pet's. Monsters decides the corpse (whether there is one, its damage from overkill, burns, and the marks a pacified zombie or a monster out of ammunition leaves) and Items makes the item. Rolling the bionics inside a corpse and a death's item groups are Items rules, so both calls take the dice.
- **Perception**: what a monster perceives: line of sight from a tile to a creature within a range, or to a tile whatever stands there, as a monster looks where it might leap ([#42](https://github.com/adamico/Cataclysm-RD/issues/42)), and the scent it smells on a tile (its strength and kind). How far a monster sees (its day and night vision blended by light, being blinded or underwater, clairvoyance) is a Monsters rule, so Perception gets a range, not the monster. Hearing is the one sense outside this Port: a sound is an event, not a fact about a tile, so the caller pushes each sound into Monsters through its interface before the turn, with what the sound says of who made it, as the Baseline's does: the faction of the monster that made it, if one did, and whether it is movement noise. A monster ignores its own faction's movement noise, so Monsters can't tell it from a door's swish on the same tile by source and volume alone ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)). Whether a monster hears a sound is a Monsters rule.
- **Light**: the light level on a tile, which sets how far a monster sees, and whether a tile is in sunlight, which some gun attacks need ([#42](https://github.com/adamico/Cataclysm-RD/issues/42)) and which a monster that dies in sunlight won't step into and burns standing in ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)). Planning reads it, so it only reads.
- **Combat**: a melee attack on a creature (answering what the hit dealt, by damage type, and the part hit), **Harm** received by a monster (answering the hit points it took off and the effects Combat put on the monster as it landed, such as bleeding from a deep cut, which Monsters keeps as they are) ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)), and an effect put on a creature a monster hit, such as bleeding or venom. When to put one on is a Monsters rule ([#39](https://github.com/adamico/Cataclysm-RD/issues/39)). Combat also takes an effect off a character, such as the grab a monster breaks free of ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)): writes to a character's effects go through Combat, reads through Characters. A special attack's Harm answers what it dealt and the body part it landed on. A gun attack is fired by Combat through a stand-in shooter, answering what came of it and the Harm each shot landed on a monster, which Monsters applies in order. A monster friendly to the player picks its gun's target through Combat too, as the Baseline aims a friendly turret (`Creature::auto_find_hostile_target`): that target choice is Combat's answer, not a Monsters rule ([#42](https://github.com/adamico/Cataclysm-RD/issues/42)).
- **NPC society**: attitude between a monster faction and an NPC or the player's faction, whether an NPC is surely hostile to the player, which stops a monster friendly to the player from being friendly to it ([#56](https://github.com/adamico/Cataclysm-RD/issues/56)), aggro triggers, pets, bonding, riding and leashing.
- **Fields**: the fields on a monster's tile acting on it, and emitting a field.
- **World generation**: city locations, for hordes to wander toward, and overmap terrain, which slows them.
- **Scripting**: the Baseline's Lua hooks on monsters and Hordes: a monster's turn starting, a scripted AI taking the turn, allowing a move, a scripted attitude, a Horde's behaviour choosing its target, and notifications of death, effects added, applied and removed, melee attacks, taming, loading and spawning. Mods' Lua hooks are inside the Baseline, so their calls are part of equivalence. The stub runs no script.
- **Hand-written specials**, a temporary seam: the special attacks, death effects and defences not yet ported. A stub records each use as a foreign call. It goes away once they are ported.
- **Pathfinding**, a temporary seam: the routes monsters walk, asked where the Baseline re-plans a path. A route starts with the monster's own tile, as the Baseline's monster keeps it. A stub records each route as a foreign call. It goes away once the pathfinder is ported.

The monster's own movement judgement stays in Monsters: whether it steps onto a tile, avoiding fire, traps and sharp tiles, swimming, flying or bashing, its move and climb costs, and whether it avoids a trap it steps on, is a Monsters rule over the facts the Reality bubble gives. So is where it spawns: the Baseline's whole spawn filter (a uniform submap checked by one tile; free, passable tiles with a floor, outdoors and out of the player's spawning sight; no player-owned vehicle for a Horde) is a Monsters rule.

## Public interface

What the **Turn loop** calls, and what replay tests drive in month 2:

- take a turn over an area: lifecycle, plan and act for every monster
- move the Hordes (every 2.5 minutes of game time)
- spawn into a submap, and take back a monster that leaves the Reality bubble
- hear a sound (before the turn), and signal Hordes with a loud one
- the daily step: refilling, reproduction, shrinking dying groups
- read the Observables

A replay test drives one turn over an area, as Fields' tests drive one pass.

## Code that bypasses the dice helpers

| Baseline code                                                                      | How it is handled                                                    |
| ---------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| planning draws on worker-thread engines                                            | the Reference build runs single-threaded                             |
| target candidates in hash or heap-address order                                    | an Arbitrary order, recorded                                         |
| a monster type's species in interned-id order                                      | an Arbitrary order, recorded                                         |
| monsters joining a Horde in hash order                                             | an Arbitrary order, recorded                                         |
| snippet pick (a local Mersenne Twister)                                            | the `SnippetPick` Quirk, from a recorded seed                        |
| Lua `math.random` in a Horde behaviour hook                                        | no Content registers one; the Scripting stub runs no script          |
| `weighted_list::pick` through `rng_bits`                                           | an ordinary recorded draw; the mapping is translated exactly         |
| the budget's `nth_element` order                                                   | asserted never to cut in a recorded case; an Approximation           |
| the activity-skip sort by pointer                                                  | off without the activity-skip window; an Approximation               |
| `std::shuffle`, `rand()` and Poisson draws in `overmap.cpp` and `distribution.cpp` | World generation, not Monsters: listed when that context is designed |
| the `static` lambda in group spawning                                              | a divergence, above                                                  |

## Considered options

- **Restructure the turn into a pure plan for every phase,** so even acting is planned in parallel and applied in a batch. It would be faster, but every act draws against live occupancy, so the exact oracle would stop at planning. Kept for later, as an option measured against the Reference build statistically.
- **Reproduce hash and heap-address order as Quirks.** It would keep target choice exact, but it would tie Rust to libstdc++'s hashing and the allocator's layout, and heap-address order can't be reproduced at all.
- **Keep target choice statistical-only,** with replay checking the number of draws, as first decided. The number of draws depends on the order too, and so do anger and morale, so attitude would go unchecked wherever hostile factions meet.
- **Leave the death message text out of the Observables.** The pick is exactly reproducible from a recorded seed, and every context that shows a snippet needs it, so it is cheaper to port once.
- **Assert that no monster dies outside an attack in a recorded case,** instead of a `death` unit. It would leave bleeding and effect deaths, and their corpses and drops, unchecked.
- **Filter Observables through Perception.** It matches what the player sees, but would make Monsters' equivalence depend on a stubbed neighbour.
- **Leave hordes on the overmap,** with World generation owning their storage. It follows the code, and moves the Tangle into the Deep Model instead of resolving it.

## Consequences

- The recorder for Monsters runs the Reference build single-threaded with level of detail off, tags each draw and each Arbitrary order with the keys above (a layout's placement draws under `placed` units, its hit points and effects among them, each monster type's species order, and the order of each monster's effects and each type's regeneration modifiers), and asserts that the budget never cuts, no Horde is stranded, and cases spawn only into the main map.
- The dice source serves Arbitrary orders as well as draws ([ADR 0004](0004-replay-recorded-draws.md)): recorded in tests, Rust's own in play.
- Stage 2's replay tests drive one turn over an area and compare Observables. Target choice is checked exactly, like every other rule, and so are death message text and category once `mdeath::normal` is ported.
- Level-of-detail tiers, the action budget and activity skip are not in the gate: each becomes an option, flagged as an Approximation, when it is ported. The catch-up on coming back into the Reality bubble is in the gate.
- The recorder records a death's corpse and drops as foreign calls on the Items Port, and a sprung trap's outcome as the Reality bubble's answer, which Monsters then applies.
- The recorder's layouts stand on one level, so four rules of a monster's movement are known gaps until the harness models the levels above and below ([#48](https://github.com/adamico/Cataclysm-RD/issues/48)): drowning in deep water, climbing over an obstacle, an enemy on the level above making a wall worth bashing, and a stumble down to the level below ([#40](https://github.com/adamico/Cataclysm-RD/issues/40)).
- The recorder's layouts place NPCs that never act ([#56](https://github.com/adamico/Cataclysm-RD/issues/56)), so one rule where a monster meets an NPC stays a known gap: `monster::generic_npc_attitude_to`, the attitude NPC society asks a monster for (monster.cpp:2055), which nothing calls until NPC society is ported.
