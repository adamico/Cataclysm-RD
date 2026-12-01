use dice::Dice;

use crate::actors::{DamageUnit, MeleeAttack, add_damage};
use crate::attitude::{Disposition, Toward, disposition_to_character, disposition_to_monster};
use crate::content::EffectId;
use crate::creature::Creature;
use crate::death::check_dead_state;
use crate::distance::distance;
use crate::monster::Monster;
use crate::observables::Death;
use crate::ports::{Harm, HarmOutcome, HarmUnit, Neighbours};
use crate::position::Tile;
use crate::scene::{Occupant, Scene};
use crate::sight::{Seen, Senses};

const STUNNED: &str = "stunned";
const DOWNED: &str = "downed";
const WEBBED: &str = "webbed";
const GRABBED: &str = "grabbed";
const PACIFIST: &str = "PACIFIST";
const ATTACKS_MONSTERS: &str = "ATTACKMON";
const HIT_AND_RUN: &str = "HIT_AND_RUN";
const HIT_BY_PLAYER: &str = "hit_by_player";
const RUN: &str = "run";
const BITE: &str = "bite";
const INFECTED: &str = "infected";
const TOXIC_FLESH: &str = "TOXICFLESH";
const HURT: &str = "HURT";
const FRIEND_ATTACKED: &str = "FRIEND_ATTACKED";
const BASH_DAMAGE: &str = "bash";
const CUT_DAMAGE: &str = "cut";
const STAB_DAMAGE: &str = "stab";
const VENOM: &str = "VENOM";
const BAD_VENOM: &str = "BADVENOM";
const PARALYZING_VENOM: &str = "PARALYZEVENOM";
const BLEED: &str = "BLEED";
const POISON: &str = "poison";
const BAD_POISON: &str = "badpoison";
const PARALYZING_POISON: &str = "paralyzepoison";
const BLEEDING: &str = "bleed";
const POISON_TURNS: i32 = 180;
const BAD_POISON_TURNS: i32 = 240;
const PARALYZING_POISON_TURNS: i32 = 600;
const BLEEDING_TURNS: i32 = 360;
const BLEEDING_LEAST_DEALT: i32 = 6;
const EFFECT_CHANCE_OUT_OF: f64 = 100.0;
const HIT_BY_PLAYER_TURNS: i32 = 600;
const RUN_TURNS: i32 = 4;
const FIRST_BITE_TURNS: i32 = 1;
const RENEWED_BITE_TURNS: i32 = 2400;
const RENEWED_INFECTION_TURNS: i32 = 1500;
const TOXIC_FLESH_POISON_TURNS: i32 = 300;
const DEFAULT_MELEE_SCALE: f64 = 1.0;
const ACCURACY_DICE_SIDES: i32 = 10;
const DEFENCE_ROLL_MOST: i32 = 100;
const HURT_ANGER_BASE: i32 = 1;
const HURT_ANGER_DIVISOR: i32 = 3;
const FRIEND_ATTACKED_MOOD: i32 = 15;
const NO_INTENSITY_GIVEN: i32 = 0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Assailant {
    Monster(usize),
    Projectile,
}

pub(crate) struct Fight<'scene, 'turn> {
    pub(crate) scene: &'scene Scene<'turn>,
    pub(crate) senses: Senses<'turn>,
}

pub(crate) fn creature_of(scene: &Scene<'_>, occupant: Occupant) -> Option<Creature> {
    match occupant {
        Occupant::Monster(index) => scene.identity(index).map(Creature::Monster),
        Occupant::Player | Occupant::Npc(_) => scene
            .character(occupant)
            .map(|character| Creature::Character(character.id)),
    }
}

pub(crate) fn disposition_to(
    monsters: &[Monster],
    scene: &Scene<'_>,
    index: usize,
    occupant: Occupant,
) -> Disposition {
    let Some(me) = monsters.get(index) else {
        return Disposition::Neutral;
    };
    match occupant {
        Occupant::Player => disposition_to_character(me, Toward::Player),
        Occupant::Npc(_) => scene
            .character(occupant)
            .map_or(Disposition::Neutral, |npc| {
                disposition_to_character(me, Toward::Npc(&npc.faction))
            }),
        Occupant::Monster(other) if other == index => Disposition::Friendly,
        Occupant::Monster(other) => monsters.get(other).map_or(Disposition::Neutral, |other| {
            disposition_to_monster(me, other)
        }),
    }
}

pub(crate) fn add_effect(monster: &mut Monster, effect: &str, turns: i32, dice: &mut dyn Dice) {
    monster.add_effect(
        &EffectId(effect.to_owned()),
        turns,
        NO_INTENSITY_GIVEN,
        dice,
    );
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps a damage unit's multiplier as a float, scaled by a double"
)]
fn harm_of(units: &[DamageUnit], scale: f64) -> Harm {
    Harm {
        units: units
            .iter()
            .map(|unit| HarmUnit {
                damage_type: unit.damage_type.clone(),
                amount: unit.amount,
                armour_penetration: unit.armour_penetration,
                armour_multiplier: unit.armour_multiplier,
                scale: (f64::from(unit.damage_multiplier) * scale) as f32,
            })
            .collect(),
    }
}

impl Fight<'_, '_> {
    pub(crate) fn sees(&self, monsters: &[Monster], viewer: usize, occupant: Occupant) -> bool {
        let Some(me) = monsters.get(viewer) else {
            return false;
        };
        let seen = match occupant {
            Occupant::Monster(other) if other == viewer => return true,
            Occupant::Monster(other) => match monsters.get(other) {
                Some(monster) => Seen::monster(monster),
                None => return false,
            },
            Occupant::Player | Occupant::Npc(_) => match self.scene.character(occupant) {
                Some(character) => {
                    Seen::character(Creature::Character(character.id), character.tile)
                }
                None => return false,
            },
        };
        self.senses.sees(me, &seen)
    }

    pub(crate) fn occupant_tile(&self, monsters: &[Monster], occupant: Occupant) -> Option<Tile> {
        match occupant {
            Occupant::Monster(other) => monsters.get(other).map(|monster| monster.tile),
            Occupant::Player | Occupant::Npc(_) => self
                .scene
                .character(occupant)
                .map(|character| character.tile),
        }
    }

    pub(crate) fn attack_target(&self, monsters: &[Monster], index: usize) -> Option<Occupant> {
        let me = monsters.get(index)?;
        if me.is_wandering() {
            return None;
        }
        let occupant = self.scene.occupant_at(monsters, me.goal)?;
        if occupant == Occupant::Monster(index)
            || disposition_to(monsters, self.scene, index, occupant) == Disposition::Friendly
            || !self.sees(monsters, index, occupant)
        {
            return None;
        }
        Some(occupant)
    }

    pub(crate) fn melee_special(
        &self,
        monsters: &mut [Monster],
        index: usize,
        melee: &MeleeAttack,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(me) = monsters.get(index) else {
            return false;
        };
        if !can_act(me) {
            return false;
        }
        let Some(target) = self.attack_target(monsters, index) else {
            return false;
        };
        let Some(target_tile) = self.occupant_tile(monsters, target) else {
            return false;
        };
        let Some(me) = monsters.get(index) else {
            return false;
        };
        if distance(me.tile, target_tile) != 1
            || neighbours
                .reality_bubble
                .vehicle_rotation_obstructs(me.tile, target_tile)
            || me.tile.z != target_tile.z
        {
            return false;
        }
        let Some(creature) = creature_of(self.scene, target) else {
            return false;
        };
        let accuracy = melee.accuracy.unwrap_or(me.facts.melee.skill);
        if let Some(me) = monsters.get_mut(index) {
            me.moves -= melee.move_cost;
        }
        let Some(identity) = self.scene.identity(index) else {
            return false;
        };
        let hit_roll = dice.dice(accuracy, ACCURACY_DICE_SIDES);
        let hit_spread = neighbours
            .combat
            .melee_attack(identity, creature, hit_roll, dice);
        if hit_spread < 0 {
            return true;
        }
        let mut damage = melee.damage.clone();
        add_damage(&mut damage, BASH_DAMAGE, 0.0);
        add_damage(&mut damage, CUT_DAMAGE, 0.0);
        let scale = dice.rng_float(f64::from(melee.least_scale), f64::from(melee.most_scale));
        if scale <= 0.0 {
            damage.clear();
        }
        let harm = harm_of(&damage, scale);
        let picked = picked_body_part(&melee.body_parts, dice);
        let outcome = neighbours.combat.special_harm(
            identity,
            creature,
            hit_spread,
            picked.as_slice(),
            &harm,
            dice,
        );
        if let Occupant::Monster(victim) = target {
            apply_damage(monsters, victim, outcome.total, false);
        }
        if outcome.total > 0 {
            self.special_hit_effects(monsters, index, target, melee, &outcome, neighbours, dice);
        }
        self.hit_reaction(monsters, index, target, neighbours, dice);
        true
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "a special attack's hit, from its attacker on its target, and what it dealt"
    )]
    fn special_hit_effects(
        &self,
        monsters: &mut [Monster],
        attacker: usize,
        target: Occupant,
        melee: &MeleeAttack,
        outcome: &HarmOutcome,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        for effect in &melee.effects {
            if !dice.x_in_y(f64::from(effect.chance), EFFECT_CHANCE_OUT_OF) {
                continue;
            }
            let body_part = if effect.on_the_part_hit {
                outcome.body_part.as_deref()
            } else {
                effect.body_part.as_deref()
            };
            self.give_effect(
                monsters,
                target,
                &effect.effect,
                effect.duration,
                body_part,
                neighbours,
                dice,
            );
        }
        let Some(no_infection) = melee.no_infection_chance else {
            return;
        };
        if let Occupant::Monster(victim) = target {
            bite_infects(monsters, victim, no_infection, outcome.total, dice);
        }
        let toxic_flesh = match creature_of(self.scene, target) {
            Some(Creature::Character(character)) => {
                neighbours.characters.has_trait(character, TOXIC_FLESH)
            }
            _ => false,
        };
        if toxic_flesh && let Some(me) = monsters.get_mut(attacker) {
            add_effect(me, POISON, TOXIC_FLESH_POISON_TURNS, dice);
            add_effect(me, BAD_POISON, TOXIC_FLESH_POISON_TURNS, dice);
        }
    }

    fn hit_reaction(
        &self,
        monsters: &mut [Monster],
        attacker: usize,
        target: Occupant,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        match target {
            Occupant::Player | Occupant::Npc(_) => {
                if let Some(identity) = self.scene.identity(attacker)
                    && let Some(Creature::Character(character)) = creature_of(self.scene, target)
                {
                    neighbours.combat.hit_landed(identity, character, dice);
                }
            }
            Occupant::Monster(victim) => {
                self.on_hit(
                    monsters,
                    victim,
                    Assailant::Monster(attacker),
                    neighbours,
                    dice,
                );
            }
        }
    }

    pub(crate) fn on_hit(
        &self,
        monsters: &mut [Monster],
        victim: usize,
        assailant: Assailant,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        let Some(hit) = monsters.get(victim) else {
            return;
        };
        let defence = hit.facts.defence.clone();
        let chance = defence.as_ref().map_or(0, |(_, chance)| *chance);
        if dice.rng(0, DEFENCE_ROLL_MOST) <= chance
            && let Assailant::Monster(attacker) = assailant
            && let Some((defence, _)) = defence
            && let Some(defender) = self.scene.identity(victim)
        {
            let by = self.scene.identity(attacker).map(Creature::Monster);
            neighbours.specials.defence(&defence, defender, by, dice);
        }
        let Some(hit) = monsters.get(victim) else {
            return;
        };
        let mut anger = 0;
        let mut morale = 0;
        if hit.facts.has_anger_trigger(FRIEND_ATTACKED) {
            anger += FRIEND_ATTACKED_MOOD;
        }
        if hit.facts.has_fear_trigger(FRIEND_ATTACKED) {
            morale -= FRIEND_ATTACKED_MOOD;
        }
        if hit.facts.has_placate_trigger(FRIEND_ATTACKED) {
            anger -= FRIEND_ATTACKED_MOOD;
        }
        if anger == 0 && morale == 0 {
            return;
        }
        let faction = hit.facts.faction.clone();
        for friend in 0..monsters.len() {
            let same_faction = monsters
                .get(friend)
                .is_some_and(|monster| !monster.is_dead() && monster.facts.faction == faction);
            if !same_faction || !self.sees(monsters, friend, Occupant::Monster(victim)) {
                continue;
            }
            if let Some(friend) = monsters.get_mut(friend) {
                friend.morale += morale;
                friend.anger += anger;
            }
        }
    }

    pub(crate) fn attack_at(
        &self,
        monsters: &mut [Monster],
        index: usize,
        tile: Tile,
        neighbours: &mut Neighbours<'_>,
        deaths: &mut Vec<Death>,
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(me) = monsters.get(index) else {
            return false;
        };
        if me.has_flag(PACIFIST) || tile.z != me.tile.z {
            return false;
        }
        match self.scene.occupant_at(monsters, tile) {
            Some(Occupant::Player) => {
                self.melee_attack(monsters, index, Occupant::Player, neighbours, deaths, dice);
                true
            }
            Some(Occupant::Monster(other)) => {
                if other == index || me.facts.melee.dice <= 0 {
                    return false;
                }
                let hostile = disposition_to(monsters, self.scene, index, Occupant::Monster(other))
                    == Disposition::Hostile;
                if hostile || me.has_flag(ATTACKS_MONSTERS) {
                    self.melee_attack(
                        monsters,
                        index,
                        Occupant::Monster(other),
                        neighbours,
                        deaths,
                        dice,
                    );
                    return true;
                }
                false
            }
            Some(Occupant::Npc(npc)) if me.facts.melee.dice > 0 => {
                if let Some(npc) = self.scene.npcs.get(npc)
                    && let Some(identity) = self.scene.identity(index)
                {
                    neighbours.npc_society.attacked_by_monster(npc.id, identity);
                }
                self.melee_attack(
                    monsters,
                    index,
                    Occupant::Npc(npc),
                    neighbours,
                    deaths,
                    dice,
                );
                true
            }
            Some(Occupant::Npc(_)) | None => false,
        }
    }

    fn melee_attack(
        &self,
        monsters: &mut [Monster],
        index: usize,
        target: Occupant,
        neighbours: &mut Neighbours<'_>,
        deaths: &mut Vec<Death>,
        dice: &mut dyn Dice,
    ) {
        let Some(me) = monsters.get_mut(index) else {
            return;
        };
        me.moves -= me.facts.melee.attack_cost;
        if me.facts.melee.dice == 0 || target == Occupant::Monster(index) {
            return;
        }
        let Some(creature) = creature_of(self.scene, target) else {
            return;
        };
        let Some(identity) = self.scene.identity(index) else {
            return;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "BN's accuracy is the float of the melee skill"
        )]
        let accuracy = me.facts.melee.skill as f32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "BN passes the float hit roll to an int parameter"
        )]
        let hit_roll = neighbours.combat.hit_roll(accuracy, dice) as i32;
        let hit_spread = neighbours
            .combat
            .melee_attack(identity, creature, hit_roll, dice);
        let hit = hit_spread >= 0;
        let Some(me) = monsters.get_mut(index) else {
            return;
        };
        if target == Occupant::Player {
            add_effect(me, HIT_BY_PLAYER, HIT_BY_PLAYER_TURNS, dice);
        }
        if me.has_flag(HIT_AND_RUN) {
            add_effect(me, RUN, RUN_TURNS, dice);
        }
        let mut damage = me.facts.melee.damage.clone();
        let rolled = dice.dice(me.facts.melee.dice, me.facts.melee.sides);
        #[expect(
            clippy::cast_precision_loss,
            reason = "BN adds the int roll to a float amount"
        )]
        add_damage(&mut damage, BASH_DAMAGE, rolled as f32);
        add_damage(&mut damage, BASH_DAMAGE, 0.0);
        add_damage(&mut damage, CUT_DAMAGE, 0.0);
        let mut outcome = HarmOutcome::default();
        if hit {
            outcome = neighbours.combat.melee_hit_outcome(
                identity,
                creature,
                hit_spread,
                &harm_of(&damage, DEFAULT_MELEE_SCALE),
                dice,
            );
            if let Occupant::Monster(victim) = target {
                apply_damage(monsters, victim, outcome.total, false);
                self.on_hit(
                    monsters,
                    victim,
                    Assailant::Monster(index),
                    neighbours,
                    dice,
                );
            }
        }
        if let Occupant::Monster(victim) = target {
            check_dead_state(monsters, victim, neighbours, deaths, dice);
        }
        neighbours.scripting.melee_attacked(identity, creature, hit);
        if outcome.total > 0 {
            self.hit_effects(monsters, index, target, &outcome, neighbours, dice);
        }
    }

    fn hit_effects(
        &self,
        monsters: &mut [Monster],
        attacker: usize,
        target: Occupant,
        outcome: &HarmOutcome,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        let Some(me) = monsters.get(attacker) else {
            return;
        };
        let mut given: Vec<(EffectId, i32, Option<String>)> = Vec::new();
        for effect in &me.facts.attack_effects {
            if dice.x_in_y(f64::from(effect.chance), EFFECT_CHANCE_OUT_OF) {
                let body_part = if effect.on_the_part_hit {
                    outcome.body_part.clone()
                } else {
                    effect.body_part.clone()
                };
                given.push((effect.effect.clone(), effect.duration, body_part));
            }
        }
        let stab_cut = dealt_of(outcome, CUT_DAMAGE) + dealt_of(outcome, STAB_DAMAGE);
        if stab_cut > 0 {
            for (flag, effect, turns) in [
                (VENOM, POISON, POISON_TURNS),
                (BAD_VENOM, BAD_POISON, BAD_POISON_TURNS),
                (PARALYZING_VENOM, PARALYZING_POISON, PARALYZING_POISON_TURNS),
            ] {
                if me.has_flag(flag) {
                    given.push((EffectId(effect.to_owned()), turns, None));
                }
            }
            if outcome.total > BLEEDING_LEAST_DEALT && me.has_flag(BLEED) {
                given.push((
                    EffectId(BLEEDING.to_owned()),
                    BLEEDING_TURNS,
                    outcome.body_part.clone(),
                ));
            }
        }
        for (effect, turns, body_part) in given {
            self.give_effect(
                monsters,
                target,
                &effect,
                turns,
                body_part.as_deref(),
                neighbours,
                dice,
            );
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "an effect, its duration and part, given to one of the turn's creatures"
    )]
    pub(crate) fn give_effect(
        &self,
        monsters: &mut [Monster],
        target: Occupant,
        effect: &EffectId,
        turns: i32,
        body_part: Option<&str>,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        match target {
            Occupant::Monster(victim) => {
                if let Some(victim) = monsters.get_mut(victim) {
                    add_effect(victim, &effect.0, turns, dice);
                }
            }
            Occupant::Player | Occupant::Npc(_) => {
                if let Some(Creature::Character(character)) = creature_of(self.scene, target) {
                    neighbours
                        .combat
                        .add_effect(character, effect, turns, body_part, dice);
                }
            }
        }
    }
}

fn dealt_of(outcome: &HarmOutcome, damage_type: &str) -> i32 {
    outcome
        .per_damage_type
        .iter()
        .filter(|(dealt_type, _)| dealt_type.0 == damage_type)
        .map(|(_, amount)| *amount)
        .sum()
}

fn picked_body_part(parts: &[(String, f32)], dice: &mut dyn Dice) -> Option<(String, f32)> {
    if parts.is_empty() {
        return None;
    }
    let bits = dice.rng_bits();
    let total: f64 = parts.iter().map(|(_, weight)| f64::from(*weight)).sum();
    let picked = f64::from(bits) / f64::from(u32::MAX) * total;
    let mut accumulated = 0.0;
    for part in parts {
        accumulated += f64::from(part.1);
        if accumulated >= picked {
            return Some(part.clone());
        }
    }
    parts.last().cloned()
}

fn bite_infects(
    monsters: &mut [Monster],
    victim: usize,
    no_infection: i32,
    dealt: i32,
    dice: &mut dyn Dice,
) {
    let Some(victim) = monsters.get_mut(victim) else {
        return;
    };
    if !victim.has_effect(GRABBED) || !dice.one_in(no_infection - dealt) {
        return;
    }
    if victim.has_effect(BITE) {
        add_effect(victim, BITE, RENEWED_BITE_TURNS, dice);
    } else if victim.has_effect(INFECTED) {
        add_effect(victim, INFECTED, RENEWED_INFECTION_TURNS, dice);
    } else {
        add_effect(victim, BITE, FIRST_BITE_TURNS, dice);
    }
}

pub(crate) fn can_act(monster: &Monster) -> bool {
    monster.moves > 0
        && !monster.has_effect(STUNNED)
        && !monster.has_effect(DOWNED)
        && !monster.has_effect(WEBBED)
}

pub(crate) fn apply_damage(
    monsters: &mut [Monster],
    victim: usize,
    dealt: i32,
    by_a_character: bool,
) {
    let Some(hit) = monsters.get_mut(victim) else {
        return;
    };
    if hit.is_dead() {
        return;
    }
    hit.hit_points -= dealt;
    if hit.hit_points < 1 || dealt <= 0 {
        return;
    }
    let amount = HURT_ANGER_BASE + dealt / HURT_ANGER_DIVISOR;
    if hit.facts.has_anger_trigger(HURT) {
        hit.anger += amount;
    }
    if hit.facts.has_fear_trigger(HURT) {
        hit.morale -= amount;
    }
    if hit.facts.has_placate_trigger(HURT) {
        hit.anger -= amount;
    }
    if by_a_character {
        hit.aggro_character = true;
    }
}
