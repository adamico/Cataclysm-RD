use std::collections::BTreeMap;

use dice::Dice;

use crate::content::ItemTypeId;
use crate::monster::Monster;
use crate::observables::Death;
use crate::ports::Neighbours;
use crate::position::{Tile, Turns};
use crate::replay_unit::{Cleanup, DeathUnit};

const DISARMED: &str = "monster_disarmed";
const LIGHT_SNARE: &str = "lightsnare";
const HEAVY_SNARE: &str = "heavysnare";
const BEAR_TRAP: &str = "beartrap";
const LIGHT_SNARE_ITEMS: [&str; 2] = ["string_36", "snare_trigger"];
const HEAVY_SNARE_ITEMS: [&str; 2] = ["rope_6", "snare_trigger"];
const BEAR_TRAP_ITEMS: [&str; 1] = ["beartrap"];

pub(crate) fn cleanup(
    monsters: &mut Vec<Monster>,
    turn: Turns,
    cleanup: Cleanup,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    let mut deaths_at: BTreeMap<Tile, usize> = BTreeMap::new();
    for monster in monsters.iter_mut().filter(|monster| monster.is_dead()) {
        let count = deaths_at.entry(monster.tile).or_default();
        dice.begin_unit(&DeathUnit {
            turn,
            cleanup,
            tile: monster.tile,
            index: *count,
        });
        *count += 1;
        check_dead_state(monster, neighbours, deaths, dice);
    }
    monsters.retain(|monster| !monster.is_dead());
}

pub(crate) fn check_dead_state(
    monster: &mut Monster,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    if monster.is_dead_state() {
        die(monster, neighbours, deaths, dice);
    }
}

fn die(
    monster: &mut Monster,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    if monster.dead {
        return;
    }
    monster.dead = true;
    let tile = monster.tile;
    for group in &monster.facts.death_drops {
        neighbours.items.drop_death_drops(tile, group, dice);
    }
    if let Some(weapon) = &monster.facts.weapon_drops
        && !monster.has_effect(DISARMED)
    {
        neighbours.items.drop_death_drops(tile, weapon, dice);
    }
    for (effect, items) in [
        (LIGHT_SNARE, LIGHT_SNARE_ITEMS.as_slice()),
        (HEAVY_SNARE, HEAVY_SNARE_ITEMS.as_slice()),
        (BEAR_TRAP, BEAR_TRAP_ITEMS.as_slice()),
    ] {
        if monster.has_effect(effect) {
            for item in items {
                neighbours
                    .items
                    .spawn_item(tile, &ItemTypeId((*item).to_owned()));
            }
        }
    }
    for effect in &monster.facts.death_effects {
        neighbours.specials.death_effect(effect, tile, dice);
    }
    neighbours.scripting.monster_died(tile);
    deaths.push(Death {
        monster_type: monster.kind.clone(),
        tile,
    });
}
