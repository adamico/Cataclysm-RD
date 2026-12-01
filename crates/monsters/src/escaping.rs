use dice::Dice;

use crate::content::{EffectId, ItemTypeId};
use crate::creature::CharacterId;
use crate::monster::Monster;
use crate::ports::Neighbours;
use crate::position::Tile;
use crate::scene::{Occupant, Scene};

const TIED: &str = "tied";
const DOWNED: &str = "downed";
const WEBBED: &str = "webbed";
const LIGHT_SNARE: &str = "lightsnare";
const HEAVY_SNARE: &str = "heavysnare";
const BEAR_TRAP: &str = "beartrap";
const CRUSHED: &str = "crushed";
const IN_PIT: &str = "in_pit";
const GRABBED: &str = "grabbed";
const GRABBING: &str = "grabbing";
const SPECIES_SLIPPING_ANY_BONDS: [&str; 3] = ["FISH", "MOLLUSK", "ROBOT"];
const BODIES_SLIPPING_ANY_BONDS: [&str; 2] = ["snake", "blob"];
const LIGHT_SNARE_ITEMS: [&str; 2] = ["string_36", "snare_trigger"];
const HEAVY_SNARE_ITEMS: [&str; 2] = ["rope_6", "snare_trigger"];
const BEAR_TRAP_ITEMS: [&str; 1] = ["beartrap"];
const PET_FRIENDLINESS: i32 = -1;
const STRUGGLE_ROLL_MOST: i32 = 900;
const STRUGGLE_STRENGTH: f64 = 1.5;
const STANDING_UP_ROLL_MOST: i32 = 40;
const WEB_STRENGTH_PER_INTENSITY: i32 = 6;
const LIGHT_SNARE_HOLD: i32 = 12;
const HEAVY_SNARE_STRENGTH_LEAST: i32 = 7;
const HEAVY_SNARE_HOLD: i32 = 32;
const BEAR_TRAP_STRENGTH_LEAST: i32 = 18;
const BEAR_TRAP_HOLD: i32 = 200;
const RUBBLE_HOLD: i32 = 100;
const PIT_ROLL_MOST: i32 = 40;
const GRAB_BREAK_SIDES: i32 = 3;
const GRAB_SLIPS_ONE_IN: i32 = 4;

enum Grabber {
    Monster(usize),
    Character(CharacterId),
}

fn strength(monster: &Monster) -> i32 {
    monster.facts.melee.dice * monster.facts.melee.sides
}

fn breaks_free(
    monster: &mut Monster,
    effect: &str,
    escaped: bool,
    items: &[&str],
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    if !escaped {
        return;
    }
    monster.remove_effect(effect);
    for item in items {
        neighbours
            .items
            .spawn_item(monster.tile, &ItemTypeId((*item).to_owned()), dice);
    }
}

fn struggles_with_bonds(monster: &mut Monster, dice: &mut dyn Dice) {
    if monster.friendly == PET_FRIENDLINESS {
        return;
    }
    let slips_out = SPECIES_SLIPPING_ANY_BONDS
        .iter()
        .any(|species| monster.facts.in_species(species))
        || BODIES_SLIPPING_ANY_BONDS.contains(&monster.facts.body_type.as_str());
    let threshold = f64::from(strength(monster)) * STRUGGLE_STRENGTH;
    if !slips_out && f64::from(dice.rng(0, STRUGGLE_ROLL_MOST)) > threshold {
        return;
    }
    monster.remove_effect(TIED);
}

fn held_fast(monster: &mut Monster, neighbours: &mut Neighbours<'_>, dice: &mut dyn Dice) -> bool {
    let strength = strength(monster);
    if monster.has_effect(TIED) {
        struggles_with_bonds(monster, dice);
    } else if monster.has_effect(DOWNED) {
        let standing = f64::from(strength) * STRUGGLE_STRENGTH;
        if f64::from(dice.rng(0, STANDING_UP_ROLL_MOST)) <= standing {
            monster.remove_effect(DOWNED);
        }
    } else if monster.has_effect(WEBBED) {
        let hold = WEB_STRENGTH_PER_INTENSITY * monster.effect_intensity(WEBBED);
        let escaped = dice.x_in_y(f64::from(strength), f64::from(hold));
        breaks_free(monster, WEBBED, escaped, &[], neighbours, dice);
    } else if monster.has_effect(LIGHT_SNARE) {
        let escaped = dice.x_in_y(f64::from(strength), f64::from(LIGHT_SNARE_HOLD));
        breaks_free(
            monster,
            LIGHT_SNARE,
            escaped,
            &LIGHT_SNARE_ITEMS,
            neighbours,
            dice,
        );
    } else if monster.has_effect(HEAVY_SNARE) {
        let escaped = strength >= HEAVY_SNARE_STRENGTH_LEAST
            && dice.x_in_y(f64::from(strength), f64::from(HEAVY_SNARE_HOLD));
        breaks_free(
            monster,
            HEAVY_SNARE,
            escaped,
            &HEAVY_SNARE_ITEMS,
            neighbours,
            dice,
        );
    } else if monster.has_effect(BEAR_TRAP) {
        let escaped = strength >= BEAR_TRAP_STRENGTH_LEAST
            && dice.x_in_y(f64::from(strength), f64::from(BEAR_TRAP_HOLD));
        breaks_free(
            monster,
            BEAR_TRAP,
            escaped,
            &BEAR_TRAP_ITEMS,
            neighbours,
            dice,
        );
    } else if monster.has_effect(CRUSHED) {
        let escaped = dice.x_in_y(f64::from(strength), f64::from(RUBBLE_HOLD));
        breaks_free(monster, CRUSHED, escaped, &[], neighbours, dice);
    } else {
        return false;
    }
    true
}

fn grabber_at(
    monsters: &[Monster],
    index: usize,
    tile: Tile,
    scene: &Scene<'_>,
    neighbours: &Neighbours<'_>,
) -> Option<Grabber> {
    let grabbing = EffectId(GRABBING.to_owned());
    let character_grabs = |id: CharacterId| {
        neighbours
            .characters
            .has_effect(id, &grabbing)
            .then_some(Grabber::Character(id))
    };
    let occupant = scene.occupant_at(monsters, tile)?;
    match occupant {
        Occupant::Monster(other) => monsters
            .get(other)
            .filter(|monster| other != index && monster.has_effect(GRABBING))
            .map(|_| Grabber::Monster(other)),
        Occupant::Player | Occupant::Npc(_) => scene
            .character(occupant)
            .and_then(|character| character_grabs(character.id)),
    }
}

fn adjacent_grabber(
    monsters: &[Monster],
    index: usize,
    scene: &Scene<'_>,
    neighbours: &Neighbours<'_>,
) -> Option<Grabber> {
    let held = monsters.get(index)?.tile;
    (-1..=1)
        .flat_map(|offset_y| {
            (-1..=1).map(move |offset_x| Tile {
                x: held.x + offset_x,
                y: held.y + offset_y,
                z: held.z,
            })
        })
        .find_map(|tile| grabber_at(monsters, index, tile, scene, neighbours))
}

fn breaks_the_grab(
    monsters: &mut [Monster],
    index: usize,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) -> bool {
    let grabber = adjacent_grabber(monsters, index, scene, neighbours);
    let Some(me) = monsters.get_mut(index) else {
        return false;
    };
    let Some(grabber) = grabber else {
        me.remove_effect(GRABBED);
        return true;
    };
    let melee = &me.facts.melee;
    let pull = dice.dice(melee.dice + melee.sides, GRAB_BREAK_SIDES);
    if pull < me.effect_intensity(GRABBED) || !dice.one_in(GRAB_SLIPS_ONE_IN) {
        return false;
    }
    me.remove_effect(GRABBED);
    match grabber {
        Grabber::Monster(other) => {
            if let Some(other) = monsters.get_mut(other) {
                other.remove_effect(GRABBING);
            }
        }
        Grabber::Character(character) => {
            let grabbing = EffectId(GRABBING.to_owned());
            neighbours.combat.remove_effect(character, &grabbing, dice);
        }
    }
    true
}

pub(crate) fn escapes(
    monsters: &mut [Monster],
    index: usize,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(me) = monsters.get_mut(index) else {
        return false;
    };
    if !me.movement_impaired() {
        return true;
    }
    if held_fast(me, neighbours, dice) {
        return false;
    }
    if me.has_effect(IN_PIT) {
        if dice.rng(0, PIT_ROLL_MOST) > strength(me) {
            return false;
        }
        me.remove_effect(IN_PIT);
    }
    if me.has_effect(GRABBED) {
        return breaks_the_grab(monsters, index, scene, neighbours, dice);
    }
    true
}
