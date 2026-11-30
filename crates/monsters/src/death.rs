use std::collections::BTreeMap;

use dice::Dice;

use crate::content::ItemTypeId;
use crate::creature::Creature;
use crate::monster::Monster;
use crate::observables::Death;
use crate::ports::{Neighbours, Perception};
use crate::position::{Tile, Turns};
use crate::replay_unit::{Cleanup, DeathUnit};
use crate::rules::distance;

const DISARMED: &str = "monster_disarmed";
const LIGHT_SNARE: &str = "lightsnare";
const HEAVY_SNARE: &str = "heavysnare";
const BEAR_TRAP: &str = "beartrap";
const LIGHT_SNARE_ITEMS: [&str; 2] = ["string_36", "snare_trigger"];
const HEAVY_SNARE_ITEMS: [&str; 2] = ["rope_6", "snare_trigger"];
const BEAR_TRAP_ITEMS: [&str; 1] = ["beartrap"];
const FRIEND_DIED: &str = "FRIEND_DIED";
const FRIEND_DIED_MOOD_CHANGE: i32 = 15;
const ALWAYS_SEEN_WITHIN: i32 = 1;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct MoodChange {
    anger: i32,
    morale: i32,
}

impl MoodChange {
    fn of_a_friend_dying(monster: &Monster) -> Self {
        let triggers = &monster.facts.triggers;
        let mut change = Self::default();
        if triggers.anger.contains(FRIEND_DIED) {
            change.anger += FRIEND_DIED_MOOD_CHANGE;
        }
        if triggers.fear.contains(FRIEND_DIED) {
            change.morale -= FRIEND_DIED_MOOD_CHANGE;
        }
        if triggers.placate.contains(FRIEND_DIED) {
            change.anger -= FRIEND_DIED_MOOD_CHANGE;
        }
        change
    }
}

pub(crate) fn cleanup(
    monsters: &mut Vec<Monster>,
    turn: Turns,
    cleanup: Cleanup,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    let mut deaths_at: BTreeMap<Tile, usize> = BTreeMap::new();
    for index in 0..monsters.len() {
        let Some(monster) = monsters.get(index).filter(|monster| monster.is_dead()) else {
            continue;
        };
        let count = deaths_at.entry(monster.tile).or_default();
        dice.begin_unit(&DeathUnit {
            turn,
            cleanup,
            tile: monster.tile,
            index: *count,
        });
        *count += 1;
        check_dead_state(monsters, index, neighbours, deaths, dice);
    }
    monsters.retain(|monster| !monster.is_dead());
}

pub(crate) fn check_dead_state(
    monsters: &mut [Monster],
    index: usize,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    if monsters.get(index).is_some_and(Monster::is_dead_state) {
        die(monsters, index, neighbours, deaths, dice);
    }
}

fn die(
    monsters: &mut [Monster],
    index: usize,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) {
    let Some(monster) = monsters.get_mut(index) else {
        return;
    };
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
    let monster_type = monster.kind.clone();
    friend_died(monsters, index, neighbours.perception);
    neighbours.scripting.monster_died(tile);
    deaths.push(Death { monster_type, tile });
}

fn friend_died(monsters: &mut [Monster], dying: usize, perception: &dyn Perception) {
    let Some(friend) = monsters.get(dying) else {
        return;
    };
    let change = MoodChange::of_a_friend_dying(friend);
    if change == MoodChange::default() {
        return;
    }
    let faction = friend.facts.faction.clone();
    let tile = friend.tile;
    for witness in monsters
        .iter_mut()
        .filter(|witness| !witness.is_dead() && witness.facts.faction == faction)
    {
        if sees_monster_on(witness, tile, perception) {
            witness.morale += change.morale;
            witness.anger += change.anger;
        }
    }
}

fn sees_monster_on(viewer: &Monster, target: Tile, perception: &dyn Perception) -> bool {
    let wanted = distance(viewer.tile, target);
    if wanted <= ALWAYS_SEEN_WITHIN && viewer.tile.z == target.z {
        return true;
    }
    let range = viewer.facts.max_sight_range();
    wanted <= range && perception.sees(viewer.tile, range, Creature::Monster(target))
}
