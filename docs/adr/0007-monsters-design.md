# Monsters design for the month 2 gate

The Baseline already splits a monster's turn into plan and apply. It runs a lifecycle pass over every monster, plans every monster from a snapshot taken before anyone acts (on the thread pool by default), and then lets each monster apply its plan and act, one at a time. It also thins out distant monsters with level-of-detail tiers and an action budget. Monsters in Rusted Dawn keeps the phase structure and drops the thinning from the gate.

Decided in [Monsters design](https://github.com/adamico/Cataclysm-RD/issues/25). The facts behind it, with references into the Baseline's source, were gathered from BN v0.13.0 at the Baseline commit.

## Reference build settings

The Reference build runs with multithreading off and monster level of detail off. With multithreading on, planning draws come from per-thread engines seeded from the thread id and the clock, which cannot be reproduced. With level of detail off, every monster gets full planning and the action budget never cuts a monster's moves. Recorded cases pass time without the activity-skip window.

These Baseline behaviours are **Approximations**, outside the gate, each to go behind its own option later: the level-of-detail tiers (throttled scent, the distant-monster macro step, skipped group morale), the action budget, the activity-skip window, and the analytic catch-up a monster gets when it comes back into the **Reality bubble**.

## Plan and apply

A monster's turn has three phases, as in the Baseline:

1. **Lifecycle**, for every monster: effects, regeneration, fields on its tile, timers.
2. **Plan**, for every monster: each monster's **Plan** is a pure function of a snapshot taken when the phase starts. This is where the thread pool goes. Because no plan reads another monster's apply, planning in parallel matches the single-threaded Reference build by construction.
3. **Act**, one monster at a time, in **Arrival order**: apply the plan, decide, act. A monster with moves left after acting plans again from live state, as in the Baseline.

## Observables

Monsters' **Observables** are the kinds of monster state that a player can see, dumped for every monster in the area each turn and not filtered by what the player's **Perception** reveals that turn. Filtering by Perception would make Monsters' equivalence depend on Perception, which is stubbed for the gate.

- position, facing and monster type (so upgrades show)
- hit points, exactly: the health bar and its bands reveal them closely, and the exact value makes the oracle stronger
- effects shown in the monster's description, with their intensity
- attitude to the player (friendly, passive, fleeing, tracking, ignoring, zombie slave, hostile), worked out as it is read, from the monster's friendliness, anger, morale and effects and from the player, as the Baseline's `monster::attitude` does. A stored attitude would go stale when an input changes outside the turn.
- death, its corpse and its drops
- messages and sounds the monster causes, by kind and source; for a death message, its category, not its text
- **Harm** dealt and effects applied to other creatures, recorded as foreign calls on Monsters' Ports

For a **Horde**: its overmap position and its population.

Not Observables: anger and morale values, goals, paths, moves, cooldowns, wander targets and plan contents.

## Replay unit and draw key

The replay unit is one monster's phase in one turn. Monsters have no identity of their own in the Baseline, but a tile holds at most one monster, so a monster is keyed by its position at the start of the turn. The key is (turn, start-of-turn position, phase, move-loop iteration), with phases lifecycle, plan and act. A Horde's unit is one horde's move, keyed by (turn, overmap submap position, index among the groups at that position).

Hordes move in the Baseline's order, since the order decides which draws go to which Horde: only the Hordes on overmaps near the player, overmap by overmap in order of distance; within an overmap, by overmap-local position (x, then y, then z), and at one position in insertion order, a moved Horde being re-inserted so that the next turn's order changes. Nemesis Hordes are skipped. The skeleton still walks every Horde by absolute position; month 2 ports the order.

## Statistical-only rules

- **Choosing among equally rated targets.** The Baseline walks the candidates in hash order or in heap-address order, so which target wins can't be reproduced. Replay checks the number of draws, and soak runs check the choice.
- **The text of a death message.** Only the seed comes from the game's engine. The pick itself uses a local Mersenne Twister through the standard library's distribution. The message category is an Observable; its text is not.

## Quirks

- **`DoubledCubThreat`.** The Baseline runs the threat-to-young block of planning twice, so the anger and morale it adds are doubled. Attitude is an Observable, so Rusted Dawn reproduces it.

## Divergences from the Baseline

- **Spawn terrain check.** The Baseline's check for which terrain a group may spawn on keeps the map from its first call, so spawning into any other map checks the wrong terrain. Rusted Dawn checks the map it spawns into. The recorder asserts that recorded cases spawn only into the main map, where both agree.

## Hordes

Monsters owns Hordes, both their state and their movement, in its own store keyed by overmap submap position. This resolves the Tangle of hordes stored on the overmap ([ADR 0002](0002-contexts-by-language.md)). **World generation** hands newly generated groups to Monsters, and the Reality bubble asks Monsters to spawn monsters into a submap as it loads and to take back monsters that leave it. Monsters reaches World generation only through a Port, for the city locations hordes wander toward.

## Scope of the month 2 gate

All of **Monsters** is designed now, so that its Ports and Observables are declared once. Month 2's gate covers:

- the whole turn: lifecycle, plan, decide and act, movement, escaping grabs and traps, triggers, melee through the Combat Port, and death through a Port
- the special attacks defined in Content by the shared actors: melee, gun and leap
- Hordes: movement, spawning into the Reality bubble and despawning out of it

The hand-written special attacks, death effects and defences come in a later Monsters piece, and so does the pathfinder. Until then each sits behind a temporary seam, a Port onto Monsters' own unported code, whose stub records each use as a foreign call. The pathfinder is the Baseline's default `Pathfinding::route`, which only monsters call, with settings from the monster type; it draws when it picks among equally good tiles, so a case records each route. When it is ported, check whether its cached distance maps can change a route, since that would matter for equivalence.

## Ports

Monsters declares twelve Ports in its own language ([ADR 0006](0006-consumer-owned-ports.md)). Each is fulfilled by an Adapter in a crate of its own, a stub for the gate unless stated.

- **Reality bubble**, stubbed: the tiles of the Reality bubble as the Baseline's map answers for them, terrain, furniture and vehicles together, the layers combined in the Adapter: flags, move costs, valid moves, floors, being outdoors, climbing, doors, bashing, vehicle parts to board, blocking parts and player-owned vehicles, uniform submaps, and traps. A trap's facts (whether it is benign, how hard it is to avoid) are read before a step; springing it returns its outcome (Harm, effects, being held, being moved) for Monsters to apply, the Harm through Combat.
- **Characters**: which character is the player, every character in the Reality bubble with its tile, and whether the player sees a tile for spawning. That is the Baseline's spawn check, a line of sight on the map within the player's sight range at the ambient light, not what the player sees. What a character perceives belongs to Characters, not to the Perception Port, which is only what a monster perceives.
- **Items**: leaving a corpse, dropping a death's item groups, and leaving a single item, such as the bear trap a monster breaks free of. Monsters decides the corpse (whether there is one, its damage from overkill, burns, and the marks a pacified zombie or a monster out of ammunition leaves) and Items makes the item. Rolling the bionics inside a corpse and a death's item groups are Items rules, so both calls take the dice.
- **Perception**: what a monster perceives: line of sight from a tile to a creature within a range, and the scent it smells on a tile (its strength and kind). How far a monster sees (its day and night vision blended by light, being blinded or underwater, clairvoyance) is a Monsters rule, so Perception gets a range, not the monster. Hearing is the one sense outside this Port: a sound is an event, not a fact about a tile, so the caller pushes each sound into Monsters through its interface before the turn, and whether a monster hears it is a Monsters rule.
- **Light**: the light level on a tile, which sets how far a monster sees. Planning reads it, so it only reads.
- **Combat**: a melee attack on a creature, a ranged attack for the gun actor, and **Harm** received.
- **NPC society**: attitude between a monster faction and an NPC or the player's faction, aggro triggers, pets, bonding, riding and leashing.
- **Fields**: the fields on a monster's tile acting on it, and emitting a field.
- **World generation**: city locations, for hordes to wander toward.
- **Scripting**: the Baseline's Lua hooks on monsters and Hordes: a monster's turn starting, a scripted AI taking the turn, allowing a move, a scripted attitude, a Horde's behaviour choosing its target, and notifications of death, effects added, applied and removed, melee attacks, taming, loading and spawning. Mods' Lua hooks are inside the Baseline, so their calls are part of equivalence. The stub runs no script.
- **Hand-written specials**, a temporary seam: the special attacks, death effects and defences not yet ported. A stub records each use as a foreign call. It goes away once they are ported.
- **Pathfinding**, a temporary seam: the routes monsters walk, asked where the Baseline re-plans a path. A stub records each route as a foreign call. It goes away once the pathfinder is ported.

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
| target tie-break in hash or heap-address order                                     | statistical-only                                                     |
| death message snippet (a local Mersenne Twister)                                   | its text is statistical-only                                         |
| `weighted_list::pick` through `rng_bits`                                           | an ordinary recorded draw; the mapping is translated exactly         |
| the budget's `nth_element` order, the activity-skip sort by pointer                | off with level of detail off; Approximations                         |
| `std::shuffle`, `rand()` and Poisson draws in `overmap.cpp` and `distribution.cpp` | World generation, not Monsters: listed when that context is designed |
| the `static` lambda in group spawning                                              | a divergence, above                                                  |

## Considered options

- **Restructure the turn into a pure plan for every phase,** so even acting is planned in parallel and applied in a batch. It would be faster, but every act draws against live occupancy, so the exact oracle would stop at planning. Kept for later, as an option measured against the Reference build statistically.
- **Reproduce hash and heap-address order as Quirks.** It would keep target choice exact, but it would tie Rust to libstdc++'s hashing and the allocator's layout.
- **Filter Observables through Perception.** It matches what the player sees, but would make Monsters' equivalence depend on a stubbed neighbour.
- **Leave hordes on the overmap,** with World generation owning their storage. It follows the code, and moves the Tangle into the Deep Model instead of resolving it.

## Consequences

- The recorder for Monsters runs the Reference build single-threaded with level of detail off, and tags each draw with the key above.
- Month 2's replay tests drive one turn over an area and compare Observables. Tie-breaks among equal targets and death message text are checked only by soak runs.
- Level-of-detail tiers, the action budget, activity skip and catch-up are not in the gate. Each becomes an option, flagged as an Approximation, when it is ported.
- The recorder records a death's corpse and drops as foreign calls on the Items Port, and a sprung trap's outcome as the Reality bubble's answer, which Monsters then applies.
