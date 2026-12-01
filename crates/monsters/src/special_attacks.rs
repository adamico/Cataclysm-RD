use dice::{Dice, random_index};

use crate::actors::Actor;
use crate::melee::{Fight, add_effect};
use crate::monster::Monster;
use crate::monster_type::SpecialAttack;
use crate::observables::{Death, Sound};
use crate::ports::Neighbours;

const PACIFIED: &str = "pacified";

impl Fight<'_, '_> {
    pub(crate) fn use_special_attacks(
        &self,
        monsters: &mut [Monster],
        index: usize,
        neighbours: &mut Neighbours<'_>,
        (sounds, deaths): (&mut Vec<Sound>, &mut Vec<Death>),
        dice: &mut dyn Dice,
    ) {
        let Some(me) = monsters.get(index) else {
            return;
        };
        if me.has_effect(PACIFIED) {
            return;
        }
        let mut ready: Vec<SpecialAttack> = me
            .facts
            .special_attacks
            .iter()
            .filter(|attack| {
                me.cooldowns
                    .iter()
                    .any(|cooldown| cooldown.attack == attack.id && cooldown.turns_left == 0)
            })
            .cloned()
            .collect();
        while !ready.is_empty() {
            let pick = if ready.len() == 1 {
                0
            } else {
                random_index(dice, ready.len())
            };
            let attack = ready.remove(pick);
            if self.special_attack_used(
                monsters,
                index,
                &attack,
                neighbours,
                (&mut *sounds, &mut *deaths),
                dice,
            ) {
                if let Some(me) = monsters.get_mut(index) {
                    reset_cooldown(me, &attack);
                }
                return;
            }
        }
    }

    fn special_attack_used(
        &self,
        monsters: &mut [Monster],
        index: usize,
        attack: &SpecialAttack,
        neighbours: &mut Neighbours<'_>,
        aftermath: (&mut Vec<Sound>, &mut Vec<Death>),
        dice: &mut dyn Dice,
    ) -> bool {
        match &attack.actor {
            Some(Actor::Melee(melee)) => {
                return self.melee_special(monsters, index, melee, neighbours, dice);
            }
            Some(Actor::Leap(leap)) => return self.leap(monsters, index, leap, neighbours, dice),
            Some(Actor::Gun(gun)) => {
                return self.gun(monsters, index, gun, neighbours, aftermath, dice);
            }
            None => {}
        }
        if attack.written_in_content {
            return false;
        }
        let Some(identity) = self.scene.identity(index) else {
            return false;
        };
        let Some(me) = monsters.get_mut(index) else {
            return false;
        };
        let mut effects = Vec::new();
        let used = neighbours.specials.special_attack_spending(
            &attack.id,
            identity,
            &mut me.moves,
            &mut effects,
            dice,
        );
        for effect in effects {
            add_effect(me, &effect.effect.0, effect.duration, dice);
        }
        used
    }
}

fn reset_cooldown(monster: &mut Monster, attack: &SpecialAttack) {
    for cooldown in &mut monster.cooldowns {
        if cooldown.attack == attack.id {
            cooldown.turns_left = attack.cooldown;
        }
    }
}
