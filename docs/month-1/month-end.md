# Month 1: month-end note

The go or no-go on month 2 ([ADR 0005](../adr/0005-gated-go-on-monsters.md)), for [spec #15](https://github.com/adamico/Cataclysm-RD/issues/15). Sources: the [month log](log.md), [fields-speed.md](fields-speed.md), [bench/README.md](../../bench/README.md) and [ADR 0007](../adr/0007-monsters-design.md). Every ticket ran on the integration branch `month-1` on 2026-11-28. When the note was written nothing was on `main` or pushed. Since then `month-1` has been merged into `main` and pushed. [ADR 0009](../adr/0009-gate-by-stage.md) later replaced months with **Stages**, so this month is Stage 1.

## Hours and tokens against the budget

| kind of work         | budget (person) | person, actual  | agent wall clock, summed | tokens (approx.)      | tickets                 |
| -------------------- | --------------- | --------------- | ------------------------ | --------------------- | ----------------------- |
| profiling            | ≈ 12 h          | 0               | about 1.2 h              | about 0.4M            | #16, #18                |
| comparison           | ≈ 6 h           | 0               | about 0.6 h              | about 0.2M            | #17, #18                |
| harness and recorder | ≈ 13 h          | 0               | about 3.0 h              | about 2.8M            | #18 to #23              |
| Monsters design      | ≈ 29 h          | about 0.3 h     | about 0.9 h              | about 0.45M, and more | #25, #26                |
| refactor             | not budgeted    | 0               | about 1.2 h              | about 1.0M            | #24                     |
| **total**            | **≈ 60 h**      | **about 0.3 h** | **about 6.8 h**          | **about 4.8M**        | #27 not counted (below) |

How to read the figures:

- **The person's hours** come from message timestamps, not a timer: about 17 minutes of reading and deciding in the #25 grilling, and nothing else.
- **Agent wall clock** is summed over tickets. The tickets overlapped, so the month's agent work took about 3.3 hours of the calendar, from about 15:00 to 18:15 CET.
- **Tokens** are mostly estimates, because an agent can't read its own meter. About 2.4M of the 4.8M are the harness's own counts: #19's lint agents (1.36M), #23's dry run (228k) and #24's role sessions (861k). The rest is estimated. The #25 grilling's tokens weren't measured, so the Monsters design figure is a floor.
- **The refactor line** is the estimate's first measured figure for it: 0 person hours, about 70 minutes and about 960k tokens for one pass over Fields.

The person spent 0.3 h of 60. That is not 59.7 h saved. The budget was for the person to read interfaces and decide, and most of that work is waiting on the open decisions below. The Monsters design took about 0.3 h against about 29 h budgeted, with all 17 recommendations accepted as drafted: read that as lightly scrutinised, not as a speed-up.

## What is visible at month's end

- **A proposed Benchmark save and its profile** ([bench/](../../bench/README.md)), awaiting the person's approval. Perception takes about 65 % of the turn loop's cycles, the Reality bubble 13 %, Monsters 3 % and Fields 2 %. Turn throughput was 12.2 turns/s (stdev 29 %), measured on a loaded machine (load about 20 on 24 threads), so it isn't a baseline yet. Runs of one seed don't repeat exactly. Under `perf`, the re-run of seed 1 diverged (#16).
- **Two speed comparisons, both gated by the soak run** ([fields-speed.md](fields-speed.md)). The spike's Rust Fields took about 1.45x as long as BN on #17's busy layout. On #18's cut of the save's busiest field spots, the two were level within noise (BN / Rust 0.87x to 1.21x, at about 6 to 8 µs per turn).
- **The Rust workspace with Fields** (#19), keyed replay and its recorder (#20), the 17 creature cases driven through `creatures_in_fields` (#21), the three agent roles (#23), and the refactor pass, approved by the reviewer in its second round (#24).
- **The gates.** The layering checks pass. The mutation gate is red: 510 of 1357 Fields mutants survive, mostly in rules no recorded case reaches. Those gaps include several turns per tick (#23's dry run), the player's and the Map rules' entry points, and the 13 survivors from #24's diff that need new recorded layouts. Recording those layouts is [#29](https://github.com/adamico/Cataclysm-RD/issues/29). Batch decay, an Approximation, is the only rule excluded from the gate.
- **The Monsters design.** [ADR 0007](../adr/0007-monsters-design.md) and its Game glossary terms (#25), and the `monsters` crate with eight Ports, a stub crate per Port and the thread-pool seam, all compiling with no rule bodies (#26).
- **One correction.** The spec and #17's ticket say BN draws from mt19937. At the Baseline it draws from `std::minstd_rand0`.

## Decisions taken by the person

Settled on 2026-11-28, all as recommended.

1. Monsters' [INTERFACE.md](../../crates/monsters/INTERFACE.md), after the review's changes: Vehicles folded into the Reality bubble, new Light and Pathfinding Ports, BN's Lua hooks on Scripting, the spawn filter and trap avoidance as Monsters rules. #26's four choices: the vocabulary words are approved (_vision_ dropped as unused); attitude is worked out from BN's inputs, not stored; one stub crate per Port; Hordes move in BN's order, with its Horde behaviour hook on Scripting.
2. Clippy's `absolute_paths` is turned on as `deny`, with a cleanup sweep in [#31](https://github.com/adamico/Cataclysm-RD/issues/31).
3. Role trailers are required on every commit of a relay branch. The in-diff mutation gate blocks only on new survivors, matched to the last full run by rule and mutated expression; old ones are listed as known gaps. The tooling for both is [#32](https://github.com/adamico/Cataclysm-RD/issues/32) and [#33](https://github.com/adamico/Cataclysm-RD/issues/33).
4. Batch decay is classed as an **Approximation**, a coverage class of its own. **Statistical-only** keeps its narrower meaning: Baseline order the Reference build can't reproduce.
5. "Reaching past another context's Ports" means what the layering checks already check, crate by crate: contexts never depend on each other, and only Adapters join two contexts.
6. `creatures_in_fields`, `CreatureUnit` and the 17 creature cases are approved.
7. The speed question is closed for Fields. The speed premise stays open until Perception is ported and profiled.
8. The Benchmark save is approved, on condition that its throughput is re-measured on an idle machine and its non-repeating runs are tracked in [#30](https://github.com/adamico/Cataclysm-RD/issues/30).

## Risks for month 2

- **The oracle may not reach enough.** Fields, the easy context, ends the month with a red gate, and its gaps need cases nobody has recorded yet. Monsters adds statistical-only tie-breaks, draws that plan/apply restructures, and a Horde store with no recorder yet. If month 2 starts with the gate still red, every relay that touches an uncovered line stops at an escalation, and ADR 0005's "the oracle doesn't hold" trigger gets hard to read.
- **The calibration may be too weak to trust.** Month 2's gate measures the person's rates, but this month measured almost none of them. The person's review of the Monsters interface against BN changed 19 things in it, so the design had gone through with too little challenge; more may surface. If its decisions are wrong, the cost shows up during month 2's rewrite and makes the gate's figures look worse than the work.
- **The speed premise is still unproven.** Straight-translated Rust was slower or level, on a context worth 2 % of a lab's turn. The 65 % is Perception, which isn't scheduled. The save's throughput was measured on a loaded machine, and its runs don't repeat. Monsters is 3 %, so month 2 won't settle the speed question either.
- **Repeatable recording.** #16 suspects address-ordered containers or uninitialised reads behind the save's divergence. ADR 0007 already finds target choice in hash and heap-address order. Recording Monsters cases may hit the same nondeterminism.
- **The full mutation gate hasn't finished on GitHub.** CI now runs on every push to `main`, and every job except the full mutation gate passes there. The first push ran the full gate, which was cancelled after 30 minutes. It now runs only nightly and by hand, and hasn't completed on GitHub yet.
- **Token cost is mostly estimated.** ADR 0005 has a trigger on token cost against the subscription tier, and month 2 needs measured counts to apply it.

## Go or no-go

_For the person to record. Not wanting month 2 is a recorded no-go._

- Decision: go to month 2.
- Date: 2026-11-28
- Reason: the harness, the oracle and the Monsters design are in place, and every month-end decision is settled. The red Fields gate and the unproven speed premise are tracked as risks and follow-up tickets; neither trips a trigger of ADR 0005.
