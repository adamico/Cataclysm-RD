use dice::Dice;

use crate::actors::{Actor, GunAttack};
use crate::attitude::Disposition;
use crate::content::{EffectId, ItemTypeId};
use crate::death::check_dead_state;
use crate::distance::distance;
use crate::melee::{Assailant, Fight, add_effect, apply_damage, disposition_to};
use crate::monster::Monster;
use crate::observables::{Death, Sound};
use crate::ports::{AttackFacts, AttackOutcome, MonsterHarm, Neighbours};
use crate::position::Tile;
use crate::scene::Occupant;

const DISARMED: &str = "monster_disarmed";
const TARGETED: &str = "targeted";
const LASER_LOCKED: &str = "laserlocked";
const WAS_LASER_LOCKED: &str = "was_laserlocked";
const GUN_ATTACK: &str = "gun";
const LASER_LOCK_TURNS: i32 = 5;
const FAILURE_MESSAGE_CHANCE: i32 = 3;
const NO_AMMUNITION_VOLUME: i32 = 60;

struct Shot<'gun> {
    gun: &'gun GunAttack,
    aim: Tile,
    target: Option<Occupant>,
}

impl Fight<'_, '_> {
    pub(crate) fn gun(
        &self,
        monsters: &mut [Monster],
        index: usize,
        gun: &GunAttack,
        neighbours: &mut Neighbours<'_>,
        aftermath: (&mut Vec<Sound>, &mut Vec<Death>),
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(me) = monsters.get(index) else {
            return false;
        };
        if me.facts.weapon_drops.is_some() && me.has_effect(DISARMED) {
            return false;
        }
        if me.friendly != 0 {
            let Some(identity) = self.scene.identity(index) else {
                return false;
            };
            let aimed =
                neighbours
                    .combat
                    .hostile_target_for_ally(identity, gun.most_range(), &gun.gun);
            let Some((_, aim)) = aimed else {
                return false;
            };
            let shot = Shot {
                gun,
                aim,
                target: self.scene.occupant_at(monsters, aim),
            };
            return attempt_shot(self, monsters, index, &shot, neighbours, aftermath, dice);
        }
        let aggro_character = me.aggro_character;
        if let Some(target) = self.attack_target(monsters, index)
            && (matches!(target, Occupant::Monster(_)) || aggro_character)
            && self.sees(monsters, index, target)
            && let Some(aim) = self.occupant_tile(monsters, target)
        {
            let shot = Shot {
                gun,
                aim,
                target: Some(target),
            };
            return attempt_shot(self, monsters, index, &shot, neighbours, aftermath, dice);
        }
        if gun.targets_moving_vehicles
            && let Some(me) = monsters.get(index)
            && let Some(aim) = neighbours
                .reality_bubble
                .moving_vehicle_aim(me.tile, gun.most_range())
        {
            let shot = Shot {
                gun,
                aim,
                target: None,
            };
            return attempt_shot(self, monsters, index, &shot, neighbours, aftermath, dice);
        }
        false
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "a gun attack taking aim from its monster at one of the turn's creatures"
    )]
    fn try_target(
        &self,
        monsters: &mut [Monster],
        index: usize,
        gun: &GunAttack,
        target: Occupant,
        neighbours: &mut Neighbours<'_>,
        sounds: &mut Vec<Sound>,
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(me) = monsters.get(index) else {
            return false;
        };
        if gun.needs_sunlight && !neighbours.light.in_sunlight(me.tile) {
            dice.one_in(FAILURE_MESSAGE_CHANCE);
            return false;
        }
        let needs_targeting = match target {
            Occupant::Player => gun.targets_player_first,
            Occupant::Npc(_) => gun.targets_npcs_first,
            Occupant::Monster(_) => gun.targets_monsters_first,
        };
        let not_targeted = needs_targeting && !me.has_effect(TARGETED);
        let not_laser_locked = needs_targeting
            && gun.laser_lock
            && !self.target_has_effect(monsters, target, WAS_LASER_LOCKED, neighbours);
        let laser_lock = EffectId(LASER_LOCKED.to_owned());
        let was_laser_locked = EffectId(WAS_LASER_LOCKED.to_owned());
        if not_targeted || not_laser_locked {
            if let Some(me) = monsters.get_mut(index) {
                if gun.targeting_volume > 0 && !gun.targeting_sound.is_empty() {
                    sounds.push(Sound {
                        kind: gun.targeting_sound.clone(),
                        source: me.tile,
                        volume: gun.targeting_volume,
                    });
                }
                if not_targeted {
                    add_effect(me, TARGETED, gun.targeting_timeout, dice);
                }
            }
            if not_laser_locked {
                for effect in [&laser_lock, &was_laser_locked] {
                    self.give_effect(
                        monsters,
                        target,
                        effect,
                        LASER_LOCK_TURNS,
                        None,
                        neighbours,
                        dice,
                    );
                }
            }
            if let Some(me) = monsters.get_mut(index) {
                me.moves -= gun.targeting_cost;
            }
            return false;
        }
        if needs_targeting && let Some(me) = monsters.get_mut(index) {
            add_effect(me, TARGETED, gun.targeting_timeout_extend, dice);
        }
        if gun.laser_lock {
            self.give_effect(
                monsters,
                target,
                &was_laser_locked,
                LASER_LOCK_TURNS,
                None,
                neighbours,
                dice,
            );
        }
        true
    }

    fn target_has_effect(
        &self,
        monsters: &[Monster],
        target: Occupant,
        effect: &str,
        neighbours: &Neighbours<'_>,
    ) -> bool {
        match target {
            Occupant::Monster(other) => monsters
                .get(other)
                .is_some_and(|monster| monster.has_effect(effect)),
            Occupant::Player | Occupant::Npc(_) => {
                self.scene.character(target).is_some_and(|character| {
                    neighbours
                        .characters
                        .has_effect(character.id, &EffectId(effect.to_owned()))
                })
            }
        }
    }
}

fn attempt_shot(
    fight: &Fight<'_, '_>,
    monsters: &mut [Monster],
    index: usize,
    shot: &Shot<'_>,
    neighbours: &mut Neighbours<'_>,
    (sounds, deaths): (&mut Vec<Sound>, &mut Vec<Death>),
    dice: &mut dyn Dice,
) -> bool {
    if let Some(target) = shot.target
        && disposition_to(monsters, fight.scene, index, target) == Disposition::Friendly
    {
        return false;
    }
    let Some(me) = monsters.get(index) else {
        return false;
    };
    let range_to_aim = distance(me.tile, shot.aim);
    let Some(range) = shot
        .gun
        .ranges
        .iter()
        .find(|range| range_to_aim >= range.least && range_to_aim <= range.most)
    else {
        return false;
    };
    let ready = match shot.target {
        Some(target) => {
            fight.try_target(monsters, index, shot.gun, target, neighbours, sounds, dice)
        }
        None => true,
    };
    if ready {
        shoot(
            fight,
            monsters,
            index,
            shot,
            &range.mode,
            neighbours,
            (sounds, deaths),
            dice,
        );
    }
    true
}

#[expect(
    clippy::too_many_arguments,
    reason = "a gun attack's shot from its monster, in the mode its range picked"
)]
fn shoot(
    fight: &Fight<'_, '_>,
    monsters: &mut [Monster],
    index: usize,
    shot: &Shot<'_>,
    mode: &str,
    neighbours: &mut Neighbours<'_>,
    (sounds, deaths): (&mut Vec<Sound>, &mut Vec<Death>),
    dice: &mut dyn Dice,
) {
    let Some(identity) = fight.scene.identity(index) else {
        return;
    };
    let Some(me) = monsters.get_mut(index) else {
        return;
    };
    let gun = shot.gun;
    me.moves -= gun.move_cost;
    let attack = AttackFacts {
        attacker: identity,
        aim: shot.aim,
        gun: gun.gun.clone(),
        mode: mode.to_owned(),
        ammunition_slot: gun.ammunition_types.first().cloned(),
        ammunition: me.ammunition.clone(),
        guns: guns_of(me),
        skills: gun.skills.clone(),
        strength: gun.strength,
        dexterity: gun.dexterity,
        intelligence: gun.intelligence,
        perception: gun.perception,
        no_critical_hits: gun.no_critical_hits,
        friendly: me.friendly != 0,
    };
    let fired = neighbours.combat.fire_gun_attack(&attack, dice);
    match fired.outcome {
        AttackOutcome::OutOfAmmunition => {
            if !gun.no_ammunition_sound.is_empty() {
                sounds.push(Sound {
                    kind: gun.no_ammunition_sound.clone(),
                    source: me.tile,
                    volume: NO_AMMUNITION_VOLUME,
                });
            }
        }
        AttackOutcome::Fired {
            ammunition: Some(ammunition),
            rounds,
        } => spend(me, &ammunition, rounds),
        AttackOutcome::Fired {
            ammunition: None, ..
        } => {}
    }
    for landed in &fired.monsters_harmed {
        shot_landed(fight, monsters, landed, neighbours, deaths, dice);
    }
}

fn shot_landed(
    fight: &Fight<'_, '_>,
    monsters: &mut [Monster],
    landed: &MonsterHarm,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    let Some(victim) = fight.scene.index_of(landed.monster) else {
        return;
    };
    if let Some(hit) = monsters.get_mut(victim) {
        for effect in &landed.effects {
            hit.add_effect(&effect.effect, effect.duration, effect.intensity, dice);
        }
    }
    apply_damage(monsters, victim, landed.hit_points_lost, false);
    check_dead_state(monsters, victim, neighbours, deaths, dice);
    fight.on_hit(monsters, victim, Assailant::Projectile, neighbours, dice);
}

fn guns_of(monster: &Monster) -> Vec<(ItemTypeId, Vec<ItemTypeId>)> {
    monster
        .facts
        .special_attacks
        .iter()
        .filter(|attack| attack.id.0 == GUN_ATTACK)
        .filter_map(|attack| match &attack.actor {
            Some(Actor::Gun(gun)) => Some((gun.gun.clone(), gun.ammunition_types.clone())),
            _ => None,
        })
        .collect()
}

fn spend(monster: &mut Monster, ammunition: &ItemTypeId, rounds: i32) {
    if let Some((_, count)) = monster
        .ammunition
        .iter_mut()
        .find(|(carried, _)| carried == ammunition)
    {
        *count -= rounds;
        return;
    }
    monster.ammunition.push((ammunition.clone(), -rounds));
}
