use dice::Dice;

use crate::content::DamageTypeId;
use crate::death::check_dead_state;
use crate::monster::Monster;
use crate::observables::Death;
use crate::ports::{Armour, Neighbours, TrapFacts, TrapOutcome};

const FLIES: &str = "FLIES";
const DIGS: &str = "DIGS";
const AVOIDANCE_DICE: i32 = 3;

fn avoids_trap(monster: &Monster, trap: TrapFacts, dice: &mut dyn Dice) -> bool {
    if monster.has_flag(DIGS) || monster.has_flag(FLIES) {
        return true;
    }
    let dodge = dice.dice(AVOIDANCE_DICE, monster.facts.dodge + 1);
    dodge >= dice.dice(AVOIDANCE_DICE, trap.avoidance)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Combat takes armour as a float; BN keeps a monster's as an int"
)]
fn armour_of(monster: &Monster) -> Armour {
    let innate = monster.facts.armour;
    let per_damage_type = [
        ("bash", innate.bash),
        ("cut", innate.cut),
        ("stab", innate.stab),
        ("bullet", innate.bullet),
        ("acid", innate.acid),
        ("heat", monster.facts.fire_armour),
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
    suffer(monsters, index, &outcome, neighbours, dice);
    check_dead_state(monsters, index, neighbours, deaths, dice);
}

fn suffer(
    monsters: &mut [Monster],
    index: usize,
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
    if !outcome.harm.units.is_empty() {
        let lost = neighbours
            .combat
            .harm_received(me.tile, &armour_of(me), &outcome.harm, dice);
        me.apply_damage(lost);
    }
    if let Some(to) = outcome.moved_to {
        me.move_to(to);
    }
}
