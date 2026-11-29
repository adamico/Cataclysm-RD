use dice::Dice;

use crate::content::{EffectId, MonsterTypeId, SpecialAttackId};
use crate::monster_type::MonsterType;
use crate::position::{Tile, Turns};
use crate::replay_unit::PlacedUnit;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpecialCooldown {
    pub(crate) attack: SpecialAttackId,
    pub(crate) turns_left: i32,
}

/// One monster in the Reality bubble.
#[derive(Clone, Debug, PartialEq)]
pub struct Monster {
    pub(crate) kind: MonsterTypeId,
    pub(crate) tile: Tile,
    pub(crate) facing: Facing,
    pub(crate) hit_points: i32,
    pub(crate) effects: Vec<Effect>,
    pub(crate) friendly: i32,
    pub(crate) anger: i32,
    pub(crate) morale: i32,
    pub(crate) facts: MonsterType,
    pub(crate) moves: i32,
    pub(crate) goal: Tile,
    pub(crate) cooldowns: Vec<SpecialCooldown>,
    pub(crate) wander_to: Tile,
    pub(crate) wander_force: i32,
    pub(crate) aggro_character: bool,
    pub(crate) path: Vec<Tile>,
    pub(crate) repath_requested: bool,
    pub(crate) turn_start: Option<Tile>,
}

impl Monster {
    /// A wild monster of `monster_type` on `tile`, facing right, with no
    /// effects, and the `anger` and `morale` given. Monsters knows none of
    /// its type's facts: it has no speed, so it never acts. A monster that
    /// acts comes from [`Monster::of_type`].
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
            facts: MonsterType::default(),
            moves: 0,
            goal: tile,
            cooldowns: Vec::new(),
            wander_to: tile,
            wander_force: 0,
            aggro_character: true,
            path: Vec::new(),
            repath_requested: false,
            turn_start: None,
        }
    }

    /// A wild monster of `monster_type` placed on `tile`, as BN makes one:
    /// with its type's hit points, anger and morale, a turn's worth of moves
    /// at its type's speed, wandering where it stands, and each special
    /// attack ready after a random part of its cooldown, drawn in the order
    /// of the attacks' names.
    ///
    /// Placing is a replay unit of its own (ADR 0007): this starts the unit
    /// `placed tile (x,y,z)` of `tile` before it draws.
    pub fn of_type(monster_type: &MonsterType, tile: Tile, dice: &mut dyn Dice) -> Self {
        dice.begin_unit(&PlacedUnit { tile });
        Self::placed(monster_type, tile, dice)
    }

    pub(crate) fn placed(monster_type: &MonsterType, tile: Tile, dice: &mut dyn Dice) -> Self {
        let cooldowns = monster_type
            .special_attacks
            .iter()
            .map(|attack| SpecialCooldown {
                attack: attack.id.clone(),
                turns_left: dice.rng(0, attack.cooldown),
            })
            .collect();
        Self {
            kind: monster_type.id.clone(),
            tile,
            facing: Facing::default(),
            hit_points: monster_type.hit_points,
            effects: Vec::new(),
            friendly: 0,
            anger: monster_type.aggression,
            morale: monster_type.morale,
            facts: monster_type.clone(),
            moves: monster_type.speed,
            goal: tile,
            cooldowns,
            wander_to: tile,
            wander_force: 0,
            aggro_character: monster_type.aggro_character,
            path: Vec::new(),
            repath_requested: false,
            turn_start: None,
        }
    }

    pub(crate) fn is_wandering(&self) -> bool {
        self.goal == self.tile
    }

    pub(crate) fn has_effect(&self, effect: &str) -> bool {
        self.effects.iter().any(|on| on.effect.0 == effect)
    }

    pub(crate) fn has_flag(&self, flag: &str) -> bool {
        self.facts.has_flag(flag)
    }

    pub(crate) fn is_dead(&self) -> bool {
        self.hit_points <= 0
    }

    pub(crate) fn hit_points_most(&self) -> i32 {
        self.facts.hit_points
    }

    pub(crate) fn move_to(&mut self, tile: Tile) {
        let wandering = self.is_wandering();
        self.tile = tile;
        if wandering {
            self.goal = tile;
        }
    }
}
