use std::sync::Arc;

use dice::Dice;

use crate::content::EffectId;
use crate::effect_type::{EffectType, ModValue, Mods};
use crate::monster::{Effect, EffectsThisTurn, Monster};
use crate::monster_type::{MonsterType, RegenerationModifier};
use crate::ports::{Light, RealityBubble};
use crate::position::{Tile, Turns};
use crate::replay_unit::PlacedUnit;

const EFFECTS_ORDER: &str = "effects";
const REGENERATION_MODIFIERS_ORDER: &str = "regeneration_modifiers";

const ON_FIRE: &str = "onfire";
const BLEEDING: &str = "bleed";
const CORRODING: &str = "corroding";
const POISONS: [&str; 3] = ["paralyzepoison", "badpoison", "poison"];
const POLLEN: &str = "tpollen";
const BLIND: &str = "blind";
const NO_SIGHT: &str = "no_sight";
const RUN: &str = "run";
const DEAF: &str = "deaf";
const STUNS: [&str; 2] = ["stunned", "dazed"];
const CHOKING: [&str; 3] = ["smoke", "teargas", "migo_atmosphere"];
const IMPAIRING_MOVEMENT: [&str; 9] = [
    "beartrap",
    "crushed",
    "downed",
    "grabbed",
    "heavysnare",
    "in_pit",
    "lightsnare",
    "tied",
    "webbed",
];

const FLESH: &str = "flesh";
const INSECT_FLESH: &str = "iflesh";
const VEGETABLE: &str = "veggy";
const PLANT: &str = "PLANT";

const FIREPROOF: &str = "FIREPROOF";
const FIERY: &str = "FIREY";
const ACIDPROOF: &str = "ACIDPROOF";
const DIES_IN_SUNLIGHT: &str = "SUNDEATH";
const SUNLIGHT_BURN: i32 = 100;
const WARM: &str = "WARM";
const SEES: &str = "SEES";
const HEARS: &str = "HEARS";
const STUN_IMMUNE: &str = "STUN_IMMUNE";
const NO_BREATHE: &str = "NO_BREATHE";

const VEGETABLE_BURN_LEAST: i32 = 10;
const VEGETABLE_BURN_MOST: i32 = 20;
const FLESH_BURN_LEAST: i32 = 5;
const FLESH_BURN_MOST: i32 = 10;
const BLEEDING_CHANCE_TOP: i32 = 9;
const BLEEDING_HARM: i32 = 3;

const DARK_LIGHT_LEVEL: f32 = 11.0;
const DARK_REGENERATION_CHANCE: i32 = 2;
const DARK_REGENERATION_TOP: f32 = 110.0;
const DARK_REGENERATION_PER_LIGHT: f32 = 10.0;
const DARK_REGENERATION_MOST: i32 = 50;

const SPEED_FLOOR: f64 = 0.25;

impl Monster {
    /// A wild monster placed as [`Monster::of_type`] places one, then given
    /// `hit_points` and each of `effects` in order, as a recorded layout
    /// sets them. Each effect is added as any effect is: an effect the
    /// monster is immune to, or one another of its effects blocks, is not
    /// added; one it already has lasts longer instead. A new effect takes
    /// hold at once, which may draw and may harm it (a burning monster
    /// burns), but leaves the effect as added: a fire that cannot burn the
    /// monster still shows at its intensity until its next turn puts it
    /// out. A monster left at 0 hit points or fewer is dead and dies at
    /// the next cleanup of a turn (ADR 0007).
    ///
    /// The draws belong to the placing unit `placed tile (x,y,z)` of `tile`,
    /// after its type's cooldowns.
    pub fn of_type_with(
        monster_type: &MonsterType,
        tile: Tile,
        hit_points: i32,
        effects: &[Effect],
        dice: &mut dyn Dice,
    ) -> Self {
        dice.begin_unit(&PlacedUnit { tile });
        let mut monster = Self::placed(monster_type, tile, dice);
        monster.hit_points = hit_points;
        for effect in effects {
            monster.add_effect(&effect.effect, effect.duration, effect.intensity, dice);
        }
        monster
    }

    pub(crate) fn add_effect(
        &mut self,
        effect: &EffectId,
        duration: Turns,
        intensity: i32,
        dice: &mut dyn Dice,
    ) {
        if self.is_immune_to(effect) {
            return;
        }
        let types = Arc::clone(&self.facts.effect_types);
        let Some(kind) = types.get(effect) else {
            return;
        };
        if let Some(index) = self.effects.iter().position(|on| &on.effect == effect) {
            if let Some(on) = self.effects.get_mut(index) {
                lengthen(on, kind, duration, intensity);
            }
            return;
        }
        let blocked = self.effects.iter().any(|on| {
            types
                .get(&on.effect)
                .is_some_and(|other| other.blocks.contains(effect))
        });
        if blocked {
            return;
        }
        let mut added = Effect {
            effect: effect.clone(),
            intensity,
            duration,
        };
        set_duration(&mut added, kind, duration);
        added.intensity = bounded_intensity(added.intensity, kind);
        self.removed_effects.retain(|on| &on.effect != effect);
        self.effects.push(added.clone());
        self.process_one_effect(&mut added, None, dice);
    }

    pub(crate) fn keep_effect(&mut self, effect: &Effect) {
        if IMPAIRING_MOVEMENT.contains(&effect.effect.0.as_str()) {
            self.effects_this_turn.movement_impaired = true;
        }
        self.removed_effects.retain(|on| on.effect != effect.effect);
        match self
            .effects
            .iter_mut()
            .find(|on| on.effect == effect.effect)
        {
            Some(on) => on.clone_from(effect),
            None => self.effects.push(effect.clone()),
        }
    }

    pub(crate) fn remove_effect(&mut self, effect: &str) {
        let (removed, kept) = std::mem::take(&mut self.effects)
            .into_iter()
            .partition(|on| on.effect.0 == effect);
        self.effects = kept;
        self.removed_effects.extend::<Vec<Effect>>(removed);
    }

    pub(crate) const fn movement_impaired(&self) -> bool {
        self.effects_this_turn.movement_impaired
    }

    pub(crate) fn shows(&self, effect: &Effect) -> bool {
        self.facts
            .effect_types
            .get(&effect.effect)
            .is_some_and(|kind| kind.shown)
    }

    fn is_immune_to(&self, effect: &EffectId) -> bool {
        let effect = effect.0.as_str();
        let facts = &self.facts;
        if effect == ON_FIRE {
            return self.has_flag(FIREPROOF) || facts.liquid || self.has_flag(FIERY);
        }
        if effect == CORRODING {
            return self.has_flag(ACIDPROOF);
        }
        if effect == BLEEDING {
            return !self.has_flag(WARM) || !facts.made_of(FLESH);
        }
        if POISONS.contains(&effect) {
            return !self.has_flag(WARM) || (!facts.made_of(FLESH) && !facts.made_of(INSECT_FLESH));
        }
        if effect == POLLEN {
            return facts.in_species(PLANT);
        }
        if effect == BLIND {
            return !self.has_flag(SEES);
        }
        if effect == DEAF {
            return !self.has_flag(HEARS);
        }
        if STUNS.contains(&effect) {
            return self.has_flag(STUN_IMMUNE);
        }
        if CHOKING.contains(&effect) {
            return self.has_flag(NO_BREATHE);
        }
        false
    }

    fn process_one_effect(
        &mut self,
        on: &mut Effect,
        turn: Option<Turns>,
        dice: &mut dyn Dice,
    ) -> i32 {
        let types = Arc::clone(&self.facts.effect_types);
        let Some(kind) = types.get(&on.effect) else {
            return 0;
        };
        let reduced = kind.resisted_by.iter().any(|by| self.has_effect(&by.0));
        let speed = match turn {
            None => 0,
            Some(_) => modifier(on, kind, |mods| mods.speed, only_least, reduced, dice),
        };
        let hurt = match turn {
            None => amount(on, kind, |mods| mods.hurt_amount, reduced),
            Some(_) => modifier(
                on,
                kind,
                |mods| mods.hurt_least,
                |mods| mods.hurt_most,
                reduced,
                dice,
            ),
        };
        if hurt > 0 && turn.is_none_or(|turn| hurts_now(on, kind, turn, reduced, dice)) {
            self.apply_damage(hurt);
        }
        let effect = on.effect.0.as_str();
        if IMPAIRING_MOVEMENT.contains(&effect) {
            self.effects_this_turn.movement_impaired = true;
            return speed;
        }
        if effect == ON_FIRE {
            self.burn(on, kind, dice);
        } else if effect == BLEEDING && dice.one_in(BLEEDING_CHANCE_TOP / on.intensity.max(1)) {
            self.apply_damage(BLEEDING_HARM);
        } else if effect == RUN {
            self.effects_this_turn.fleeing = true;
        } else if effect == NO_SIGHT || effect == BLIND {
            self.effects_this_turn.vision_impaired = true;
        }
        speed
    }

    fn burn(&mut self, on: &mut Effect, kind: &EffectType, dice: &mut dyn Dice) {
        let facts = &self.facts;
        let mut burnt = if facts.made_of(VEGETABLE) {
            dice.rng(VEGETABLE_BURN_LEAST, VEGETABLE_BURN_MOST)
        } else if facts.made_of(FLESH) || facts.made_of(INSECT_FLESH) {
            dice.rng(FLESH_BURN_LEAST, FLESH_BURN_MOST)
        } else {
            0
        };
        burnt -= facts.fire_armour;
        if burnt > 0 {
            self.apply_damage(burnt);
        } else {
            set_duration(on, kind, 0);
        }
    }

    fn wear_off_effects(&mut self, turn: Turns) {
        let types = Arc::clone(&self.facts.effect_types);
        let mut worn_off: Vec<EffectId> = Vec::new();
        for index in 0..self.effects.len() {
            let Some(effect) = self.effects.get(index).map(|on| on.effect.clone()) else {
                continue;
            };
            let Some(kind) = types.get(&effect) else {
                continue;
            };
            worn_off.extend(
                kind.removes
                    .iter()
                    .filter(|removed| self.has_effect(&removed.0))
                    .cloned(),
            );
            if self
                .effects
                .get_mut(index)
                .is_some_and(|on| decays(on, kind, turn))
            {
                worn_off.push(effect);
            }
        }
        self.effects.retain(|on| !worn_off.contains(&on.effect));
    }
}

pub(crate) fn process_effects(
    monster: &mut Monster,
    turn: Turns,
    world: (&dyn Light, &dyn RealityBubble),
    dice: &mut dyn Dice,
) -> i32 {
    let (light, reality_bubble) = world;
    monster.effects_this_turn = EffectsThisTurn::default();
    let mut speed = 0;
    for index in effects_in_arbitrary_order(monster, dice) {
        let Some(mut on) = monster.effects.get(index).cloned() else {
            continue;
        };
        speed += monster.process_one_effect(&mut on, Some(turn), dice);
        if let Some(kept) = monster.effects.get_mut(index) {
            *kept = on;
        }
    }
    regenerate(monster, light, dice);
    burn_in_sunlight(monster, reality_bubble);
    monster.wear_off_effects(turn);
    monster.removed_effects.clear();
    speed
}

fn effects_in_arbitrary_order(monster: &Monster, dice: &mut dyn Dice) -> Vec<usize> {
    if monster.effects.len() < 2 {
        return (0..monster.effects.len()).collect();
    }
    let own = monster
        .effects
        .iter()
        .map(|on| on.effect.0.clone())
        .collect();
    let tile = monster.tile;
    let subject = format!("({},{},{})", tile.x, tile.y, tile.z);
    dice.arbitrary_order(EFFECTS_ORDER, &subject, own)
        .iter()
        .filter_map(|id| monster.effects.iter().position(|on| &on.effect.0 == id))
        .collect()
}

fn regeneration_modifiers_in_arbitrary_order(
    monster_type: &MonsterType,
    dice: &mut dyn Dice,
) -> Vec<(EffectId, RegenerationModifier)> {
    let modifiers = &monster_type.regeneration_modifiers;
    if modifiers.len() < 2 {
        return modifiers.clone();
    }
    let own = modifiers
        .iter()
        .map(|(effect, _)| effect.0.clone())
        .collect();
    dice.arbitrary_order(REGENERATION_MODIFIERS_ORDER, &monster_type.id.0, own)
        .iter()
        .filter_map(|id| {
            modifiers
                .iter()
                .find(|(effect, _)| &effect.0 == id)
                .cloned()
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "BN scales regeneration in float and rounds it back to int"
)]
fn regenerate(monster: &mut Monster, light: &dyn Light, dice: &mut dyn Dice) {
    let mut regeneration = monster.facts.regenerates;
    let modifiers = regeneration_modifiers_in_arbitrary_order(&monster.facts, dice);
    for (effect, modifier) in &modifiers {
        let Some(on) = monster.effects.iter().find(|on| &on.effect == effect) else {
            continue;
        };
        let multiplier =
            (1.0 + f64::from(modifier.base)
                + f64::from((on.intensity - 1) as f32 * modifier.scaling)) as f32;
        regeneration = (regeneration as f32 * multiplier).round() as i32;
    }
    monster.heal(regeneration.max(0));
    if !monster.facts.regenerates_in_dark {
        return;
    }
    let level = light.level(monster.tile);
    if level < DARK_LIGHT_LEVEL
        && dice.one_in(DARK_REGENERATION_CHANCE)
        && monster.hit_points < monster.facts.hit_points
    {
        let in_dark = ((DARK_REGENERATION_TOP - level * DARK_REGENERATION_PER_LIGHT) as i32)
            .min(monster.facts.hit_points - monster.hit_points)
            .min(DARK_REGENERATION_MOST);
        monster.heal(in_dark);
    }
}

fn burn_in_sunlight(monster: &mut Monster, reality_bubble: &dyn RealityBubble) {
    if monster.has_flag(DIES_IN_SUNLIGHT) && reality_bubble.is_in_sunlight(monster.tile) {
        monster.apply_damage(SUNLIGHT_BURN);
        monster.hit_points = monster.hit_points.max(0);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN rounds a creature's speed to int"
)]
pub(crate) fn speed_with(base: i32, added: i32) -> i32 {
    let floor = (SPEED_FLOOR * f64::from(base)).round() as i32;
    (base + added).max(floor)
}

fn lengthen(on: &mut Effect, kind: &EffectType, duration: Turns, intensity: i32) {
    let added = i64::from(duration) * i64::from(kind.duration_added_percent) / 100;
    let added = Turns::try_from(added).unwrap_or(Turns::MAX);
    set_duration(on, kind, on.duration.saturating_add(added));
    if kind.intensity_duration_factor <= 0 {
        if intensity > 0 {
            set_intensity(on, kind, intensity);
        } else if kind.intensity_added != 0 {
            set_intensity(on, kind, on.intensity + kind.intensity_added);
        }
    }
    on.intensity = bounded_intensity(on.intensity, kind);
}

fn bounded_intensity(intensity: i32, kind: &EffectType) -> i32 {
    intensity.min(kind.max_intensity).max(1)
}

fn set_intensity(on: &mut Effect, kind: &EffectType, intensity: i32) {
    on.intensity = bounded_intensity(intensity, kind);
}

fn set_duration(on: &mut Effect, kind: &EffectType, duration: Turns) {
    on.duration = duration;
    if kind.max_duration > 0 && on.duration > kind.max_duration {
        on.duration = kind.max_duration;
    }
    if kind.intensity_duration_factor != 0 {
        let intensity = on.duration / kind.intensity_duration_factor + 1;
        set_intensity(on, kind, intensity);
    }
}

fn decays(on: &mut Effect, kind: &EffectType, turn: Turns) -> bool {
    if on.intensity > 1
        && kind.intensity_decay_tick != 0
        && ticks_crossed(turn, kind.intensity_decay_tick) > 0
        && kind.max_duration > on.duration
    {
        set_intensity(on, kind, on.intensity + kind.intensity_decay_step);
    }
    if on.duration <= 0 {
        return true;
    }
    if !kind.permanent {
        set_duration(on, kind, on.duration - 1);
    }
    false
}

fn ticks_crossed(turn: Turns, every: i32) -> i32 {
    if every <= 0 {
        return 0;
    }
    turn / every - (turn - 1) / every
}

fn scaled(on: &Effect, kind: &EffectType, value: fn(&Mods) -> ModValue, reduced: bool) -> f64 {
    value(&kind.base_mods).value(reduced)
        + value(&kind.scaling_mods).value(reduced) * f64::from(on.intensity - 1)
}

fn only_least(_: &Mods) -> ModValue {
    ModValue::default()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN reads an effect's modifier into an int"
)]
fn modifier(
    on: &Effect,
    kind: &EffectType,
    least: fn(&Mods) -> ModValue,
    most: fn(&Mods) -> ModValue,
    reduced: bool,
    dice: &mut dyn Dice,
) -> i32 {
    let least = scaled(on, kind, least, reduced);
    let most = scaled(on, kind, most, reduced);
    if most as i32 != 0 {
        return dice.rng(least as i32, most as i32);
    }
    least as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN reads an effect's amount into an int"
)]
fn amount(on: &Effect, kind: &EffectType, value: fn(&Mods) -> ModValue, reduced: bool) -> i32 {
    let intensity = if kind.max_effective_intensity > 0 {
        on.intensity.min(kind.max_effective_intensity)
    } else {
        on.intensity
    };
    (value(&kind.base_mods).value(reduced)
        + value(&kind.scaling_mods).value(reduced) * f64::from(intensity - 1)) as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps an effect's chances and tick as ints"
)]
fn hurts_now(
    on: &Effect,
    kind: &EffectType,
    turn: Turns,
    reduced: bool,
    dice: &mut dyn Dice,
) -> bool {
    let steps = f64::from(on.intensity - 1);
    let base = &kind.base_mods;
    let scaling = &kind.scaling_mods;
    let top = base.hurt_chance.value(reduced) as i32
        + (scaling.hurt_chance.value(reduced) * steps) as i32;
    let bottom_base = base.hurt_chance_bottom.value(reduced) as i32;
    let bottom_scaling = (scaling.hurt_chance_bottom.value(reduced) * steps) as i32;
    let mut tick = base.hurt_tick.value(reduced) as i32;
    tick = (f64::from(tick) + scaling.hurt_tick.value(reduced) * steps) as i32;
    if tick == 0 {
        tick = 1;
    }
    if tick <= 0 || turn % tick != 0 {
        return false;
    }
    if bottom_base != 0 && bottom_scaling != 0 {
        let bottom = bottom_base + bottom_scaling;
        return bottom != 0 && dice.x_in_y(f64::from(top), f64::from(bottom));
    }
    dice.x_in_y(1.0, f64::from(top))
}
