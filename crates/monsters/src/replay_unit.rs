use std::fmt;

use crate::position::{OvermapPosition, SubmapPosition, Tile, Turns};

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
/// Spawning into a submap as the Reality bubble loads it
/// ([`crate::Monsters::spawn_into_submap`]) is a unit too, keyed by the turn
/// and the submap, in absolute submaps: `turn <turn> spawn submap (x,y,z)`.
/// It holds the draws of every monster that comes in there: those taken
/// back out of it, and those of its groups.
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
    /// Which phase of the turn draws in this unit.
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

/// A Horde's replay unit (ADR 0007): one Horde's move, or one Horde
/// answering a loud sound. Several groups can stand at one position, so it
/// is keyed by its index among every group there when its overmap's pass
/// began.
///
/// Its text is the key, with the overmap and the submap on that overmap
/// worked out from the position:
/// `turn <turn> horde move overmap (x,y) submap (x,y,z) index <index>`, or
/// `turn <turn> horde signal sound <sound> overmap (x,y) submap (x,y,z) index <index>`.
///
/// Monsters taken back out of the Reality bubble joining the Hordes of an
/// overmap, after its Hordes moved, are one unit for the overmap:
/// `turn <turn> horde join overmap (x,y)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HordeUnit {
    /// The turn, counted from the start of the game.
    pub turn: Turns,
    /// For a Horde answering a loud sound, the sound's index among the
    /// turn's sounds; none for a Horde's move.
    pub sound: Option<usize>,
    /// The Horde's position, in absolute submaps.
    pub position: SubmapPosition,
    /// Its index among the groups at that position.
    pub index: usize,
}

impl fmt::Display for HordeUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "turn {} horde ", self.turn)?;
        match self.sound {
            None => formatter.write_str("move")?,
            Some(sound) => write!(formatter, "signal sound {sound}")?,
        }
        let overmap = self.position.overmap();
        let on_overmap = self.position.on_overmap();
        write!(
            formatter,
            " overmap ({},{}) submap ({},{},{}) index {}",
            overmap.x, overmap.y, on_overmap.x, on_overmap.y, on_overmap.z, self.index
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

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SpawnUnit {
    pub(crate) turn: Turns,
    pub(crate) submap: SubmapPosition,
}

impl fmt::Display for SpawnUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} spawn submap ({},{},{})",
            self.turn, self.submap.x, self.submap.y, self.submap.z
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct JoiningUnit {
    pub(crate) turn: Turns,
    pub(crate) overmap: OvermapPosition,
}

impl fmt::Display for JoiningUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} horde join overmap ({},{})",
            self.turn, self.overmap.x, self.overmap.y
        )
    }
}
