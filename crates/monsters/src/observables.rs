use crate::content::{EffectId, MonsterTypeId};
use crate::monster::{Attitude, Facing};
use crate::position::{SubmapPosition, Tile};

/// Monsters' **Observables** (ADR 0007): what a player can see of every
/// monster in the Reality bubble and of every Horde, not filtered by what
/// the player perceives. **Harm** and effects a monster deals to others are
/// not here: they cross Monsters' Ports, where a case records them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observables {
    /// Every living monster in the Reality bubble, in **Arrival order**. A
    /// monster at 0 hit points or fewer is dead, though it is only taken
    /// out at the next cleanup of a turn.
    pub monsters: Vec<MonsterObservable>,
    /// Every Horde, by overmap position, then in the order they came.
    pub hordes: Vec<HordeObservable>,
    /// The monsters that died since the turn began.
    pub deaths: Vec<Death>,
    /// The messages monsters caused since the turn began.
    pub messages: Vec<MonsterMessage>,
    /// The sounds monsters made since the turn began.
    pub sounds: Vec<Sound>,
}

/// What a player can see of one monster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonsterObservable {
    /// Its type, which changes when it upgrades.
    pub monster_type: MonsterTypeId,
    /// Where it stands.
    pub tile: Tile,
    /// Which way it faces.
    pub facing: Facing,
    /// Its hit points, exactly.
    pub hit_points: i32,
    /// The effects its description shows, with their intensity: those whose
    /// type is shown in a description.
    pub effects: Vec<EffectIntensity>,
    /// Its attitude to the player.
    pub attitude: Attitude,
}

/// An effect and its intensity, as a monster's description shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectIntensity {
    /// Which effect it is, by its effect type.
    pub effect: EffectId,
    /// How strong it is, from 1 up to its effect type's most.
    pub intensity: i32,
}

/// What a player can see of a Horde: the `z` on the overmap and how many it is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HordeObservable {
    /// Where it stands on the overmap.
    pub position: SubmapPosition,
    /// How many monsters it holds.
    pub population: u32,
}

/// A monster's death. Its drops and the items it held reach Items through
/// its Port; its corpse and death message come from its death effects,
/// which are hand-written specials not ported yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Death {
    /// What died.
    pub monster_type: MonsterTypeId,
    /// Where it died.
    pub tile: Tile,
}

/// A message a monster caused, by kind, not by its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonsterMessage {
    /// What kind of message it is, such as an attack or a death message's category.
    pub kind: String,
    /// The monster's tile.
    pub source: Tile,
}

/// A sound: one a monster made, or one it hears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    /// What kind of sound it is, such as footsteps or a bash.
    pub kind: String,
    /// Where it comes from.
    pub source: Tile,
    /// How loud it is.
    pub volume: i32,
}
