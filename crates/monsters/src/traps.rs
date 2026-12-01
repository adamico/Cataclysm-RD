use dice::Dice;

use crate::content::DamageTypeId;
use crate::damage_types::{
    ACID_DAMAGE, BASH_DAMAGE, BULLET_DAMAGE, CUT_DAMAGE, HEAT_DAMAGE, STAB_DAMAGE,
};
use crate::death::check_dead_state;
use crate::flags::{DIGS, FLIES};
use crate::monster::Monster;
use crate::observables::Death;
use crate::ports::{Armour, Neighbours, TrapFacts, TrapOutcome};
use crate::position::Tile;
use crate::quirks;
use crate::scene::Scene;

const AVOIDANCE_DICE: i32 = 3;

fn avoids_trap(monster: &Monster, trap: TrapFacts, dice: &mut dyn Dice) -> bool {
    if monster.has_flag(DIGS) || monster.has_flag(FLIES) {
        return true;
    }
    let (dodge, avoidance) = quirks::trap_avoidance_operand_order(
        dice,
        AVOIDANCE_DICE,
        monster.facts.dodge + 1,
        trap.avoidance,
    );
    dodge >= avoidance
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Combat takes armour as a float; BN keeps a monster's as an int"
)]
fn armour_of(monster: &Monster) -> Armour {
    let innate = monster.facts.armour;
    let per_damage_type = [
        (BASH_DAMAGE, innate.bash),
        (CUT_DAMAGE, innate.cut),
        (STAB_DAMAGE, innate.stab),
        (BULLET_DAMAGE, innate.bullet),
        (ACID_DAMAGE, innate.acid),
        (HEAT_DAMAGE, monster.facts.fire_armour),
    ]
    .into_iter()
    .map(|(damage_type, armour)| (DamageTypeId(damage_type.to_owned()), armour as f32))
    .collect();
    Armour { per_damage_type }
}

pub(crate) fn creature_on_trap(
    monsters: &mut [Monster],
    index: usize,
    may_avoid: bool,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    let Some(me) = monsters.get(index) else {
        return;
    };
    let tile = me.tile;
    let Some(trap) = neighbours.reality_bubble.trap(tile) else {
        return;
    };
    if may_avoid && avoids_trap(me, trap, dice) {
        return;
    }
    let outcome = neighbours.reality_bubble.spring_trap(tile, &me.kind, dice);
    let Some(victim) = scene.identity(index) else {
        return;
    };
    suffer(monsters, index, victim, &outcome, neighbours, dice);
    check_dead_state(monsters, index, neighbours, deaths, dice);
}

fn suffer(
    monsters: &mut [Monster],
    index: usize,
    victim: Tile,
    outcome: &TrapOutcome,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let Some(me) = monsters.get_mut(index) else {
        return;
    };
    me.moves -= outcome.moves_lost;
    for effect in &outcome.effects {
        me.add_effect(&effect.effect, effect.duration, effect.intensity, dice);
    }
    for harm in outcome.harms.iter().filter(|harm| !harm.units.is_empty()) {
        let landed = neighbours
            .combat
            .harm_received(victim, &armour_of(me), harm, dice);
        me.apply_damage(landed.hit_points_lost);
        for effect in &landed.effects {
            me.keep_effect(effect);
        }
    }
    if let Some(to) = outcome.moved_to {
        me.move_to(to);
    }
}
