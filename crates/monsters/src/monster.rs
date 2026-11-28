use crate::content::{EffectId, MonsterTypeId};
use crate::position::{Tile, Turns};

/// Which way a monster faces: tiles draw it flipped when it faces left.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Facing {
    /// Left.
    Left,
    /// Right, the way every monster starts.
    #[default]
    Right,
}

/// What a monster means to do about a creature, as its description shows it
/// for the player. Monsters works it out each time it is asked, from the
/// monster's friendliness, anger, morale and effects, as BN does.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Attitude {
    /// Friendly.
    Friendly,
    /// Passive.
    Passive,
    /// Fleeing.
    Fleeing,
    /// Tracking the player.
    Tracking,
    /// Ignoring the player.
    Ignoring,
    /// A zombie slave.
    ZombieSlave,
    /// Hostile.
    Hostile,
}

/// An effect on a monster, with its intensity and what is left of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// The effect.
    pub effect: EffectId,
    /// Its intensity.
    pub intensity: i32,
    /// How long it still lasts.
    pub duration: Turns,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Vision {
    pub(crate) day: i32,
    pub(crate) night: i32,
}

/// One monster in the Reality bubble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monster {
    pub(crate) kind: MonsterTypeId,
    pub(crate) tile: Tile,
    pub(crate) facing: Facing,
    pub(crate) hit_points: i32,
    pub(crate) effects: Vec<Effect>,
    pub(crate) friendly: i32,
    pub(crate) anger: i32,
    pub(crate) morale: i32,
}

impl Monster {
    /// A wild monster of `monster_type` on `tile`, facing right, with no
    /// effects, and the `anger` and `morale` its type starts it with.
    pub fn new(
        monster_type: MonsterTypeId,
        tile: Tile,
        hit_points: i32,
        anger: i32,
        morale: i32,
    ) -> Self {
        Self {
            kind: monster_type,
            tile,
            facing: Facing::default(),
            hit_points,
            effects: Vec::new(),
            friendly: 0,
            anger,
            morale,
        }
    }
}
