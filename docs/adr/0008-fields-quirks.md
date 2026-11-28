# Fields keeps the Quirks the spike found

The Fields rewrite reproduces every **Quirk** the Fields spike found in the Baseline, so that **Gameplay equivalence** holds against the Reference build. The one that needs code of its own is `LibstdcxxPriorityQueue`: spreading a field outward pops points of equal distance from libstdc++'s `std::priority_queue` and then picks among them at random, so the heap's tie order is observable, and Rust's `BinaryHeap` sifts differently. It lives in `fields::quirks` and copies libstdc++'s push and adjust steps.

Decided in the [Fields spike](https://github.com/adamico/Cataclysm-RD/issues/14), and recorded when Fields was carried onto `main` in [Carry Fields onto main](https://github.com/adamico/Cataclysm-RD/issues/19).

## Considered options

- **Use `BinaryHeap` and accept a different tie order.** The rule would then draw the same numbers but spread to different tiles, a divergence no replay test could tell apart from a translation bug.
- **Treat the tie order as an Approximation.** It was never a design choice in BN, so it is a Quirk by the glossary's definition, not an Approximation.

## Consequences

- **The Quirks kept in Fields**, each reproduced inside the rule it belongs to (the ones in a pass over a submap are also listed in the rustdoc of `process_fields_in_submap`):
  - bees spread to every free neighbour, not just one, and later copies get intensity 1;
  - a character standing in bees re-rolls the sting count on every loop test;
  - the acid vent never refills, because a stored intensity is never 0;
  - terrain and furniture are read once, before the fire rule, so later checks on the same entry see the old terrain;
  - the gas remover removes entries without decrementing the submap's field count;
  - a Creature's environmental effect rolls its duration twice;
  - `one_in` with a chance of 1 or less is still a helper call, so it shows in the recorded draws;
  - hot air reads its two offsets left to right, which is clang's order.
- **One divergence from BN, not a Quirk:** the gas remover erases from a map while iterating it, which is undefined behaviour and crashes the Reference build. Rust removes every dangerous gas on the tile, which is what the code means. It has no replay case.
- **The refactor pass** ([issue 24](https://github.com/adamico/Cataclysm-RD/issues/24)) may move the other Quirks behind names in `fields::quirks`. Each new public name there must be added to this ADR, which `tools/rd-checks` enforces.
