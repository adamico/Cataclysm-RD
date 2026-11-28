use crate::content::{EffectId, MonsterTypeId};
use crate::position::{Tile, Turns};

/// Which way a monster faces: tiles draw it flipped when it faces left.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Facing {
    /// Neither way.
    None,
    /// Left.
    Left,
    /// Right, the way every monster starts.
    #[default]
    Right,
}

/// What a monster means to do about the player, as its description shows it.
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
    pub(crate) attitude: Attitude,
}

impl Monster {
    /// A monster of `monster_type` on `tile`, facing right, with no effects.
    /// It keeps `attitude` until the rules of its turn change it.
    pub fn new(
        monster_type: MonsterTypeId,
        tile: Tile,
        hit_points: i32,
        attitude: Attitude,
    ) -> Self {
        Self {
            kind: monster_type,
            tile,
            facing: Facing::default(),
            hit_points,
            effects: Vec::new(),
            attitude,
        }
    }
}
