//! Monsters' harness: the Rust side of the oracle that replays recorded BN
//! cases through Monsters' public interface and compares its
//! **Observables** (ADR 0004, ADR 0007), and the stubs the skeleton wires.
//!
//! A replay test of a recorded case (`cases/recorded/<layout>/seed-<s>`):
//!
//! 1. [`Case::load`] the case (`bn-monsters/3` only) and
//!    [`Snapshot::load_all`] its dump; [`monster_types`] loads the types
//!    from BN's Content.
//! 2. A [`ReplayDice`] over the case is the dice for everything: it serves
//!    each replay unit's draws by its key, whatever order Rust begins the
//!    units in, the species orders, and the recorded foreign calls.
//! 3. Place the layout's monsters: for each of [`Case::placed`],
//!    `Monster::of_type` with the replay dice (the `placed` unit), then
//!    `Monsters::arrive`; [`ReplayDice::end_placing`].
//! 4. A [`CaseNeighbours`] answers every Port from the case. Per recorded
//!    turn: [`CaseNeighbours::begin_turn`], `Monsters::take_turn` with
//!    [`CaseNeighbours::neighbours`], [`ReplayDice::end_turn`] and
//!    [`CaseNeighbours::end_turn`], then compare [`Snapshot::of`] the
//!    Observables with the dump's snapshot. [`ReplayDice::finish`] at the end.
//!    Before each `take_turn`, push [`Case::sounds_in_turn`] into
//!    `Monsters::hear_sound`, in order: the `hear` units, keyed
//!    `turn T tile (x,y,z) hear sound N`, are served like any other.
//!
//! Monster types load from [`RECORDED_MONSTER_CONTENT`]; a layout with a
//! type from another file adds the file there.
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
mod replay;
mod stubs;
mod unit_log;

pub use answers::{
    CaseCombat, CaseFields, CaseLight, CaseNeighbours, CasePerception, CaseRealityBubble,
    CaseSpecials,
};
pub use case::{
    Area, CASE_FORMAT, Case, CaseError, Definition, Draw, Event, Placed, RecordedCall,
    RecordedHearing, RecordedHeeding, RecordedSound, RecordedTile, RecordedTrap, RecordedTurn,
    RecordedUnit,
};
pub use content::{RECORDED_MONSTER_CONTENT, content_dir, harness_dir, monster_types};
pub use dump::{DUMP_FORMAT, HeardSound, SeenDeath, SeenHorde, SeenMonster, Snapshot};
pub use replay::{ReplayDice, answered_with_the_dice, foreign_call};
pub use stubs::StubbedNeighbours;
pub use unit_log::UnitLog;
