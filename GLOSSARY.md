# Rusted Dawn

The language of Cataclysm: Rusted Dawn, the effort to rewrite the Cataclysm engine in Rust, and, along the way, to make it simulate dense areas (labs above all) faster without changing how the game plays. The effort itself is called Rusted Dawn: "port" means a **Port**.

## Language

### Measuring

**Turn throughput**:
The number of game turns simulated per wall-clock second while game time passes without player input (waiting, sleeping, long activities). The one metric this effort optimizes.
_Avoid_: Speed, FPS, latency, processing time

**Benchmark save**:
A fixed saved game, with a fixed seed and a scripted time-passing action, against which every **Turn throughput** measurement is taken.
_Avoid_: Test save, fixture

**Stage**:
A scope of work that ends in a result the person can see and a recorded go or no-go on the next **Stage**. It is sized by its work, and budgeted in the person's hours and in tokens, never in calendar time.
_Avoid_: Month, sprint, phase, milestone

### What is being optimized

**Simulation**:
Everything the game computes to advance the world by one turn: creatures, fields, items, vehicles and the world-state caches they depend on. Rendering, UI and save/load are not **Simulation**.
_Avoid_: Backend, game logic, processing

**Dense area**:
A part of the map that makes **Simulation** costly because it is crowded with any of creatures, fields, items/furniture, or frequently changing light and visibility. Which kind dominates is decided by profiling, not assumed.
_Avoid_: Busy area, heavy area

### The codebase

**Engine**:
The part of the game that holds and advances the world: **Simulation**, loading game data, and save/load. The first target of the port.
_Avoid_: Backend, core

**Frontend**:
The part of the game the player sees and touches: rendering (terminal and tiles), menus and input. Ported last.
_Avoid_: UI layer, client

**Content**:
The game's data and mods, written as JSON. Migrated rather than frozen: the game's content carries over to the port, but its schema may change where the **Deep Model** calls for it.
_Avoid_: Assets, data files

**Baseline**:
The single upstream release the port starts from. Upstream changes enter only through a deliberate re-baseline, never by routine syncing.
_Avoid_: Upstream, master

**Reference build**:
The **Baseline** built from untouched sources, as a separate program, with its parallelism and its **Approximations** turned off. Test-only harness programs built from the same untouched sources count as part of it. It is what **Gameplay equivalence** is checked against, and it is never a host for ported code.
_Avoid_: Oracle (that is the check, not the program), old build, C++ side

### Judging the codebase

**Deep Model**:
In Evans' sense: a model of the game's domain that captures what its concepts really are, beyond surface nouns, and that is expressed as a ubiquitous language and bounded contexts. It decides _where_ the **Engine**'s seams belong. It is distilled from **Content** and code, not from separate prose docs.
_Avoid_: Domain model (too loose), deep module

**Deep module**:
After Ousterhout, with depth measured as leverage (behaviour reachable per unit of interface), not as a lines ratio: a module whose small interface hides a large implementation. It judges _how good_ each seam placed by the **Deep Model** is.
_Avoid_: Deep Model, component

**Machinery**:
The parts of the **Engine** with no game language of their own, and so outside the **Deep Model**: loading **Content**, save/load, options, geometry, units, randomness, threading.
_Avoid_: Infrastructure, utilities, core

**Tangle**:
A place where the **Baseline**'s code disagrees with the **Deep Model**, such as one context's state or rules living in another context's code. Recorded as a porting cost, never as a reason to redraw a context.
_Avoid_: Leak, coupling, tech debt

**Port**:
What a bounded context declares it needs from another bounded context, stated in its own language. A context reaches its neighbours only through its **Ports**.
_Avoid_: Interface, dependency, hook, the port (for the effort: say Rusted Dawn)

**Adapter**:
What fulfils one context's **Port** by calling another context or **Machinery**. It belongs to neither context. A stub is an **Adapter** that fakes the neighbour.
_Avoid_: Bridge, glue, shim

### Guarantees

**Rewrite fidelity**:
The requirement that a rewritten part of the **Engine** meets **Gameplay equivalence** with the C++ it replaces. Save and mod compatibility are not part of it.
_Avoid_: Port fidelity, parity, compatibility

**Gameplay equivalence**:
An optimization's promise that no player-visible behaviour changes, even if the order of random draws shifts. The default bar for every change.
_Avoid_: Identical behaviour, determinism

**Observable**:
A piece of a bounded context's state or output that the player can see, such as a field's type, intensity and age on a tile. Each context declares its **Observables** before it is ported, and **Gameplay equivalence** is judged on them alone: anything else may differ.
_Avoid_: Output, result, visible state

**Approximation**:
A change that deliberately alters **Simulation** results for speed, such as thinking less often for unseen creatures. Always flagged explicitly and kept behind an option; never passed off as **Gameplay equivalence**.
_Avoid_: Shortcut, LOD

**Arbitrary order**:
An order the **Baseline** leaves to how a container hashes or lays out memory, such as which hostile faction a monster considers first. Cases record it and replay serves it to the rule, as with draws; in play, Rust uses an order of its own. Unlike a **Quirk**, it is never reproduced.
_Avoid_: Hash order, random order, nondeterminism

**Statistical-only**:
A rule whose **Baseline** result depends on an order the **Reference build** can neither reproduce nor record, so its **Gameplay equivalence** is judged on the spread of its results rather than on replayed draws. An **Approximation** is never **Statistical-only**: it is an option, judged on its own.
_Avoid_: Fuzzy, untestable, nondeterministic

**Quirk**:
Accidental **Baseline** behaviour, such as a library's tie order, a compiler's evaluation order or an edge case, that Rusted Dawn reproduces on purpose so that **Gameplay equivalence** holds. Unlike an **Approximation**, it was never a design choice; unlike a **Tangle**, it is about behaviour, not where code lives.
_Avoid_: Bug-compat, hack, workaround

**Divergence**:
**Baseline** behaviour that Rusted Dawn deliberately does not reproduce, recorded with its reason, and kept out of every recorded case so that **Gameplay equivalence** is still checked where the two agree. Unlike a **Quirk**, it is not reproduced; unlike an **Approximation**, it is not an option.
_Avoid_: Deviation, bug fix, known difference

**Known gap**:
A **Baseline** rule that no recorded case can check yet, because the **Reference build**'s harness cannot set up the situation it needs, such as a creature on another level. It is recorded with what would close it. The rule may be ported meanwhile, but its **Gameplay equivalence** is unproven.
_Avoid_: TODO, missing feature, untested

**Listed survivor**:
A surviving mutant already named in a context's coverage report. The mutation gate reports it but does not block on it; only a survivor that is not listed blocks. Unlike a **Known gap**, the recorded cases could check its rule: a replay test is missing, not a harness capability.
_Avoid_: Known gap, old survivor, accepted survivor
