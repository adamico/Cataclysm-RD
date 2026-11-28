//! Monsters' harness: wires Monsters to a stub **Adapter** for every Port,
//! the way the Fields spike stubbed Fields' neighbours.
//!
//! - [`StubbedNeighbours`] owns one stub per Port and lends them to a turn.
//! - [`UnitLog`] is a dice source that keeps the key of every replay unit
//!   Monsters starts, and passes every draw to the dice it wraps.

mod stubs;
mod unit_log;

pub use stubs::StubbedNeighbours;
pub use unit_log::UnitLog;
