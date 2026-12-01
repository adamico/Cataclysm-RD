use dice::Dice;

use crate::content::{EffectId, ItemTypeId, MonsterTypeId, SpecialAttackId};
use crate::flags::AQUATIC;
use crate::monster_type::MonsterType;
use crate::position::{Tile, Turns};
use crate::replay_unit::PlacedUnit;

pub(crate) const START_OF_CATACLYSM: Turns = 0;
pub(crate) const NO_UPGRADE_TIME: i32 = -1;
const NO_BREED: &str = "NO_BREED";
const FISH_POPULATION_DICE: (i32, i32) = (1, 20);
const HURT: &str = "HURT";
const HURT_PER_ANGER: i32 = 3;
pub(crate) const FRIENDLY: i32 = -1;
const PET: &str = "pet";

/// Which way a monster faces: tiles draw it flipped when it faces left.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Facing {
    /// Facing left: the last of its steps that went east or west went west.
    /// Tiles draw it flipped.
    Left,
    /// Facing right: the way every monster starts, and after a step east.
    #[default]
    Right,
}

/// What a monster means to do about a creature, as its description shows it
/// to the player ("Hostile!", "Tracking.", ...). It is never stored: Monsters
/// works it out each time it is asked, from the monster's friendliness, anger,
/// morale, hit points and effects, and its faction's attitude to the
/// creature's. A monster asked for its own mood faces no creature.
///
/// The first of these steps that applies decides:
/// 1. A tamed monster made docile is `Passive`. A tamed monster facing the
///    player, or facing an NPC when it isn't a zombie, is `Friendly`.
/// 2. A monster afraid this turn is `Fleeing`.
/// 3. A pacified monster is a `ZombieSlave`.
/// 4. Facing a creature, its faction's attitude to the creature's: hate makes
///    it `Hostile`; while its anger is below attacking, friendly makes it
///    `Friendly` and neutral makes it `Ignoring`.
/// 5. Its mood. With its morale lost, it is `Tracking` when morale plus anger
///    is above zero and it has more than a third of its most hit points, and
///    `Fleeing` otherwise. Not angry at all, it is `Fleeing` at 60% of its most
///    hit points or fewer, and `Ignoring` otherwise. Angry but below
///    attacking, it is `Tracking`. Angry enough but facing a creature while it
///    doesn't attack characters, it is `Ignoring`. Keeping its distance and
///    closer to its goal than its tracking distance, it is `Fleeing`. Else it
///    is `Hostile`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Attitude {
    /// On the creature's side. A tamed monster that isn't docile is Friendly
    /// toward the player, and toward an NPC unless it is a zombie. Past steps
    /// 1 to 3 (not afraid this turn, not pacified), a monster is Friendly
    /// toward a creature whose faction its faction is friendly to, while its
    /// anger is below attacking.
    Friendly,
    /// A tamed monster made docile, whatever the creature and whatever else
    /// holds: it counts as on the creature's side.
    Passive,
    /// Runs from the creature. A monster that isn't tamed and docile, and
    /// isn't tamed facing the player or a non-zombie NPC, flees when it is
    /// afraid this turn. If it is also not pacified and its faction's attitude
    /// didn't decide (step 4), it flees when its morale is lost and either
    /// morale plus anger is zero or below or it has a third of its most hit
    /// points or fewer; when its morale holds, it is not angry at all and it
    /// has 60% of its most hit points or fewer; or when its morale holds, it
    /// is angry enough to attack, it attacks characters or faces no creature,
    /// and it keeps its distance and is closer to its goal than its tracking
    /// distance.
    Fleeing,
    /// Follows the creature but doesn't attack it. Past steps 1 to 4, a
    /// monster tracks when its morale is lost but morale plus anger is above
    /// zero and it has more than a third of its most hit points, or when its
    /// morale holds and it is angry but below attacking.
    Tracking,
    /// Leaves the creature alone. Past steps 1 to 3, a monster ignores a
    /// creature whose faction its faction is neutral to, while its anger is
    /// below attacking. Past step 4, it ignores when its morale holds and
    /// either it is not angry at all and has more than 60% of its most hit
    /// points, or it is angry enough to attack but faces a creature and
    /// doesn't attack characters.
    Ignoring,
    /// A pacified monster, not afraid this turn, that isn't already Passive or
    /// Friendly from being tamed (step 1): it counts as on the creature's
    /// side, like a tamed one.
    ZombieSlave,
    /// Attacks the creature. Past steps 1 to 3 (so wild, or tamed but not
    /// docile and either a zombie facing an NPC or facing no creature; not
    /// afraid this turn; not pacified), a monster is Hostile when its faction
    /// hates the creature's, whatever its anger; or, its faction's attitude
    /// not deciding, when its morale holds, its anger is at attacking or
    /// above, it attacks characters or faces no creature, and it isn't keeping
    /// its distance closer to its goal than its tracking distance.
    Hostile,
}

/// An effect on a monster, with its intensity and what is left of it, in
/// turns. An effect lasts while it has turns left, and wears off the turn
/// after they run out, unless its type is permanent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// Which effect it is, by its effect type.
    pub effect: EffectId,
    /// How strong it is, from 1 up to its effect type's most.
    pub intensity: i32,
    /// How long it still lasts.
    pub duration: Turns,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EffectsThisTurn {
    pub(crate) fleeing: bool,
    pub(crate) vision_impaired: bool,
    pub(crate) movement_impaired: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum HordeAttraction {
    Always,
    Large,
    Outdoors,
    OutdoorsAndLarge,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpecialCooldown {
    pub(crate) attack: SpecialAttackId,
    pub(crate) turns_left: i32,
}

/// One monster in the Reality bubble.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "BN's monster keeps each of these flags as its own field"
)]
pub struct Monster {
    pub(crate) kind: MonsterTypeId,
    pub(crate) tile: Tile,
    pub(crate) facing: Facing,
    pub(crate) hit_points: i32,
    pub(crate) effects: Vec<Effect>,
    pub(crate) removed_effects: Vec<Effect>,
    pub(crate) effects_this_turn: EffectsThisTurn,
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
    pub(crate) last_updated: Turns,
    pub(crate) upgrades: bool,
    pub(crate) upgrade_time: i32,
    pub(crate) reproduces: bool,
    pub(crate) baby_timer: Option<Turns>,
    pub(crate) horde_attraction: Option<HordeAttraction>,
    pub(crate) dead: bool,
    pub(crate) ammunition: Vec<(ItemTypeId, i32)>,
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
            removed_effects: Vec::new(),
            effects_this_turn: EffectsThisTurn::default(),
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
            last_updated: START_OF_CATACLYSM,
            upgrades: false,
            upgrade_time: NO_UPGRADE_TIME,
            reproduces: false,
            baby_timer: None,
            horde_attraction: None,
            dead: false,
            ammunition: Vec::new(),
        }
    }

    /// A wild monster of `monster_type` placed on `tile`, as BN makes one:
    /// with its type's hit points, anger and morale, a turn's worth of moves
    /// at its type's speed, wandering where it stands, and each special
    /// attack ready after a random part of its cooldown, drawn in the order
    /// of the attacks' names. An AQUATIC monster then rolls its fish
    /// population, as BN does, though nothing in Monsters reads it.
    ///
    /// Placing is a replay unit of its own (ADR 0007): this starts the unit
    /// `placed tile (x,y,z)` of `tile` before it draws. Scripting's spawn
    /// hooks run when it arrives ([`crate::Monsters::arrive`]).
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
        if monster_type.has_flag(AQUATIC) {
            let (number, sides) = FISH_POPULATION_DICE;
            dice.dice(number, sides);
        }
        Self {
            kind: monster_type.id.clone(),
            tile,
            facing: Facing::default(),
            hit_points: monster_type.hit_points,
            effects: Vec::new(),
            removed_effects: Vec::new(),
            effects_this_turn: EffectsThisTurn::default(),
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
            last_updated: START_OF_CATACLYSM,
            upgrades: monster_type
                .upgrade
                .as_ref()
                .is_some_and(|upgrade| upgrade.half_life != 0 || upgrade.age_grow != 0),
            upgrade_time: NO_UPGRADE_TIME,
            reproduces: monster_type.reproduction.is_some() && !monster_type.has_flag(NO_BREED),
            baby_timer: None,
            horde_attraction: None,
            dead: false,
            ammunition: monster_type.starting_ammunition.clone(),
        }
    }

    pub(crate) fn is_dead_state(&self) -> bool {
        self.hit_points <= 0
    }

    pub(crate) fn is_dead(&self) -> bool {
        self.dead || self.is_dead_state()
    }

    pub(crate) fn apply_damage(&mut self, damage: i32) {
        if self.is_dead_state() {
            return;
        }
        self.hit_points -= damage;
        if self.hit_points >= 1 && damage > 0 {
            self.process_trigger(HURT, 1 + damage / HURT_PER_ANGER);
        }
    }

    pub(crate) fn process_trigger(&mut self, trigger: &str, amount: i32) {
        let triggers = &self.facts.triggers;
        if triggers.anger.contains(trigger) {
            self.anger += amount;
        }
        if triggers.fear.contains(trigger) {
            self.morale -= amount;
        }
        if triggers.placate.contains(trigger) {
            self.anger -= amount;
        }
    }

    pub(crate) fn heal(&mut self, amount: i32) {
        let most = self.facts.hit_points;
        self.hit_points = self.hit_points.max((self.hit_points + amount).min(most));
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

    pub(crate) fn effect_intensity(&self, effect: &str) -> i32 {
        self.effects
            .iter()
            .find(|on| on.effect.0 == effect)
            .map_or(0, |on| on.intensity)
    }

    pub(crate) fn is_pet(&self) -> bool {
        self.friendly == FRIENDLY && self.has_effect(PET)
    }

    pub(crate) fn hit_points_most(&self) -> i32 {
        self.facts.hit_points
    }

    pub(crate) fn wander_to(&mut self, destination: Tile, force: i32) {
        if force > self.wander_force {
            self.wander_to = destination;
            self.wander_force = force;
        }
    }

    pub(crate) fn spawn(&mut self, tile: Tile) {
        self.tile = tile;
        self.goal = tile;
    }

    pub(crate) fn move_to(&mut self, tile: Tile) {
        let wandering = self.is_wandering();
        self.tile = tile;
        if wandering {
            self.goal = tile;
        }
    }
}
