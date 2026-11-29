use std::fmt;

use crate::position::{SubmapPosition, Tile, Turns};

/// The phases of a monster's turn (ADR 0007).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Effects, regeneration, fields on its tile, timers.
    Lifecycle,
    /// Its **Plan**, from the snapshot taken when the phase starts.
    Plan,
    /// Applying the plan, deciding and acting.
    Act,
}

impl fmt::Display for Phase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Lifecycle => "lifecycle",
            Self::Plan => "plan",
            Self::Act => "act",
        })
    }
}

/// Monsters' replay unit (ADR 0004, ADR 0007): one monster's phase in one
/// turn. A monster is known by its tile at the start of the turn. It acts
/// again from a fresh plan while it has moves left, so the act and plan
/// phases count each pass of the move loop as an iteration, from 0.
///
/// Its text is the key a recorded case files the unit's draws under:
/// `turn <turn> tile (x,y,z) <phase> iteration <iteration>`.
///
/// Placing a monster before the first turn ([`crate::Monster::of_type`],
/// [`crate::Monster::of_type_with`]) is a unit of its own, keyed by the tile
/// alone: `placed tile (x,y,z)`.
///
/// A monster that died outside an attack dies for good at one of the
/// turn's two cleanups, before its monsters act (a death left from the turn
/// before) or after: each death there is a unit of its own, keyed by the
/// cleanup, the tile it died on and how many deaths that cleanup counted on
/// the tile before it: `turn <turn> death <before|after> tile (x,y,z) index
/// <index>`. A death a **Harm** causes inside an attack is part of the
/// attacker's act unit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReplayUnit {
    /// The turn, counted from the start of the game.
    pub turn: Turns,
    /// The monster's tile when the turn began.
    pub tile: Tile,
    /// The phase.
    pub phase: Phase,
    /// The pass of the move loop.
    pub iteration: u32,
}

impl fmt::Display for ReplayUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} tile ({},{},{}) {} iteration {}",
            self.turn, self.tile.x, self.tile.y, self.tile.z, self.phase, self.iteration
        )
    }
}

/// A Horde's replay unit: one Horde's move. Several Hordes can stand at one
/// position, so it is keyed by its index among them too.
///
/// Its text is the key: `turn <turn> horde (x,y,z) index <index>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HordeUnit {
    /// The turn, counted from the start of the game.
    pub turn: Turns,
    /// The Horde's overmap position.
    pub position: SubmapPosition,
    /// Its index among the Hordes at that position.
    pub index: usize,
}

impl fmt::Display for HordeUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} horde ({},{},{}) index {}",
            self.turn, self.position.x, self.position.y, self.position.z, self.index
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Cleanup {
    BeforeActing,
    AfterActing,
}

impl fmt::Display for Cleanup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::BeforeActing => "before",
            Self::AfterActing => "after",
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DeathUnit {
    pub(crate) turn: Turns,
    pub(crate) cleanup: Cleanup,
    pub(crate) tile: Tile,
    pub(crate) index: usize,
}

impl fmt::Display for DeathUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} death {} tile ({},{},{}) index {}",
            self.turn, self.cleanup, self.tile.x, self.tile.y, self.tile.z, self.index
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PlacedUnit {
    pub(crate) tile: Tile,
}

impl fmt::Display for PlacedUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "placed tile ({},{},{})",
            self.tile.x, self.tile.y, self.tile.z
        )
    }
}
