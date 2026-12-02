//! Monsters' harness: the Rust side of the oracle that replays recorded BN
//! cases through Monsters' public interface and compares its
//! **Observables** (ADR 0004, ADR 0007), and the stubs the skeleton wires.
//!
//! A replay test of a recorded case (`cases/recorded/<layout>/seed-<s>`):
//!
//! 1. [`Case::load`] the case (`bn-monsters/10` only) and
//!    [`Snapshot::load_all`] its dump; [`monster_types`] loads the types
//!    from BN's Content.
//! 2. A [`ReplayDice`] over the case is the dice for everything: it serves
//!    each replay unit's draws by its key, whatever order Rust begins the
//!    units in, the species orders, and the recorded foreign calls.
//! 3. Place the layout's monsters: for each of [`Case::placed`],
//!    [`Placed::monster`] with the replay dice (the `placed` unit:
//!    `Monster::of_type`, or `Monster::of_type_with` when the layout sets
//!    its hit points or effects, `with_friendliness` when it sets its
//!    friendliness), then `Monsters::arrive` with
//!    [`CaseNeighbours::scripting`]; [`ReplayDice::end_placing`] and
//!    [`CaseNeighbours::end_placing`].
//! 4. A [`CaseNeighbours`] answers every Port from the case, the layout's
//!    NPCs ([`Case::npcs`]) standing where they were placed. Per recorded
//!    turn: [`CaseNeighbours::begin_turn`], `Monsters::take_turn` with
//!    [`CaseNeighbours::neighbours`], [`ReplayDice::end_turn`] and
//!    [`CaseNeighbours::end_turn`], then compare [`Snapshot::of`] the
//!    Observables with the dump's snapshot. [`ReplayDice::finish`] at the end.
//!    Before each `take_turn`, push [`Case::sounds_in_turn`] into
//!    `Monsters::hear_sound_from`, in order, each with the monster faction
//!    that made it (none when empty) and whether it is movement noise: the
//!    `hear` units, keyed
//!    `turn T tile (x,y,z) hear sound N`, are served like any other.
//!
//! Monster types load from [`RECORDED_MONSTER_CONTENT`]; a layout with a
//! type from another file adds the file there.
//!
//! A replay test of a Horde case drives the Hordes alone, from the case's
//! Horde units (the case's monsters, if any, are left out):
//!
//! 1. [`layout_hordes`] are the layout's Hordes, each added with
//!    `Monsters::add_horde` in order; [`monster_groups`] of
//!    [`RECORDED_HORDE_CONTENT`] gives their groups' average speeds, and
//!    [`CaseWorldGeneration`] the case's cities.
//! 2. Per recorded turn (the case's `recorded_turns`: a layout's clock jump
//!    skips turns), each of the turn's [`Case::steps`] in BN's order:
//!    `Monsters::daily_step` on a day start ([`TurnStep::DailyStep`]),
//!    `Monsters::move_hordes` for a move, `Monsters::signal_hordes` for a
//!    loud sound, `Monsters::spawn_into_submap` for a spawn unit; then
//!    [`ReplayDice::end_turn`] and compare the Hordes of [`Snapshot::of`]
//!    with the dump's.
//!
//! A replay of monsters entering and leaving the Reality bubble follows
//! every step of [`Case::steps`]: [`TurnStep::TakeBack`] is
//! `Monsters::take_back`, [`TurnStep::BubbleShift`] is
//! [`CaseRealityBubble::shift`], [`TurnStep::MonsterTurn`] is
//! `Monsters::take_turn`; it places the layout's monsters with
//! [`CaseNeighbours::scripting`] and calls [`CaseNeighbours::end_placing`],
//! so [`CaseScripting`] checks the spawn and loading hooks. Monster types
//! and groups load from [`RECORDED_SPAWN_CONTENT`].
//!
//! A mismatch panics, naming the unit's key, the draw's index and BN's call
//! site: that is how a replay test fails.
//!
//! A Port method that takes the dice answers its BN call through
//! [`dice::Dice::foreign`], which consumes what BN drew inside it
//! ([`answered_with_the_dice`] says which calls). A new answer goes in the
//! Port's adapter in `answers.rs`: ask the dice for BN's function by name
//! and read the [`dice::ForeignCall`] ([`foreign_call`] says how its
//! members are named). A method without the dice answers from the turn's
//! recorded reads or the case's static facts.
//!
//! The skeleton's pieces: [`StubbedNeighbours`] owns one plain stub per
//! Port and lends them to a turn; [`UnitLog`] keeps the key of every replay
//! unit Monsters starts, and passes every call to the dice it wraps.

#![expect(
    clippy::panic,
    reason = "a harness: a mismatch against the recorded case is a test failure"
)]

mod answers;
mod case;
mod content;
mod dump;
mod layout;
mod replay;
mod stubs;
mod unit_log;

pub use answers::{
    CaseCharacters, CaseCombat, CaseFields, CaseItems, CaseLight, CaseNeighbours, CasePathfinding,
    CasePerception, CaseRealityBubble, CaseScripting, CaseSpecials, CaseWorldGeneration,
};
pub use case::{
    Area, CASE_FORMAT, Case, CaseError, CharacterEffect, Definition, Draw, Event, HordePass,
    LayoutSettings, NpcAttacked, Placed, PlacedNpc, RecordedCall, RecordedField, RecordedHearing,
    RecordedHeeding, RecordedHook, RecordedOrder, RecordedSignal, RecordedSound, RecordedTile,
    RecordedTrap, RecordedTurn, RecordedUnit, SpawnSight, TurnStep,
};
pub use content::{
    RECORDED_HORDE_CONTENT, RECORDED_MONSTER_CONTENT, RECORDED_SPAWN_CONTENT, content_dir,
    harness_dir, monster_groups, monster_types,
};
pub use dump::{DUMP_FORMAT, HeardSound, SeenDeath, SeenHorde, SeenMonster, Snapshot};
pub use layout::layout_hordes;
pub use replay::{ReplayDice, answered_with_the_dice, foreign_call};
pub use stubs::StubbedNeighbours;
pub use unit_log::UnitLog;
