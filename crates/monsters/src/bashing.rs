use dice::Dice;

use crate::attitude::Disposition;
use crate::distance::distance;
use crate::line::{continue_line, line_to, squares_in_direction};
use crate::melee::disposition_to;
use crate::monster::Monster;
use crate::movement::{can_move_to, is_divable};
use crate::ports::{MapFlag, Neighbours};
use crate::position::Tile;
use crate::scene::{Occupant, Scene};

const GROUP_BASH: &str = "GROUP_BASH";
const AQUATIC: &str = "AQUATIC";
const HELPERS_DEEPEST: i32 = 5;
const NEEDLESS_BASH_CHANCE: i32 = 3;
const FLAT_GROUND_BASH_CHANCE: i32 = 50;
const BASH_COST: i32 = 100;
const BASH_IN_DEEP_WATER: f64 = 0.5;

fn bashing_zone(bashee: Tile, from: Tile) -> Vec<Tile> {
    let mut path = continue_line(bashee, from, HELPERS_DEEPEST);
    path.insert(0, from);
    let mut zone = Vec::new();
    let mut previous = bashee;
    for tile in path {
        zone.extend(
            squares_in_direction(previous, tile)
                .into_iter()
                .map(|square| Tile {
                    z: bashee.z,
                    ..square
                }),
        );
        previous = tile;
    }
    zone
}

fn group_basher_at(monsters: &[Monster], scene: &Scene<'_>, tile: Tile) -> Option<usize> {
    match scene.occupant_at(monsters, tile) {
        Some(Occupant::Monster(index))
            if monsters
                .get(index)
                .is_some_and(|monster| monster.has_flag(GROUP_BASH)) =>
        {
            Some(index)
        }
        _ => None,
    }
}

pub(crate) fn group_bash_skill(
    monsters: &[Monster],
    index: usize,
    target: Tile,
    scene: &Scene<'_>,
) -> i32 {
    let Some(me) = monsters.get(index) else {
        return 0;
    };
    if !me.has_flag(GROUP_BASH) {
        return me.facts.bash_skill;
    }
    let mut skill = 0;
    for candidate in bashing_zone(target, me.tile) {
        let mut helper = None;
        for on_the_way in line_to(target, candidate) {
            helper = group_basher_at(monsters, scene, on_the_way);
            if helper.is_none() {
                break;
            }
        }
        if let Some(helper) = helper.and_then(|helper| monsters.get(helper)) {
            skill += helper.facts.bash_skill / distance(candidate, target).max(1);
        }
    }
    skill
}

pub(crate) fn bash_at(
    monsters: &mut [Monster],
    index: usize,
    to: Tile,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(me) = monsters.get(index) else {
        return false;
    };
    if to.z != me.tile.z {
        return false;
    }
    if let Some(occupant @ Occupant::Monster(_)) = scene.occupant_at(monsters, to)
        && disposition_to(monsters, scene, index, occupant) == Disposition::Friendly
    {
        return false;
    }
    if can_move_to(me, to, neighbours) && !dice.one_in(NEEDLESS_BASH_CHANCE) {
        return false;
    }
    let reality_bubble = &*neighbours.reality_bubble;
    if !reality_bubble.is_bashable(to) || me.facts.bash_skill <= 0 || me.is_pet() {
        return false;
    }
    let obstructed = reality_bubble.move_cost(to) == 0 || reality_bubble.has_vehicle_obstacle(to);
    if !obstructed && reality_bubble.has_flag(to, MapFlag::FlatGround) {
        let terrain_bashes = reality_bubble.is_bashable_terrain(to);
        let tries = dice.one_in(FLAT_GROUND_BASH_CHANCE);
        if !(terrain_bashes && tries) {
            return false;
        }
    }
    let mut skill = group_bash_skill(monsters, index, to, scene);
    if is_divable(reality_bubble, me.tile) && !me.has_flag(AQUATIC) {
        skill = halved_in_deep_water(skill);
    }
    neighbours.reality_bubble.bash(to, skill, dice);
    if let Some(me) = monsters.get_mut(index) {
        me.moves -= BASH_COST;
    }
    true
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN scales the int bash skill by a double and keeps an int"
)]
fn halved_in_deep_water(skill: i32) -> i32 {
    (f64::from(skill) * BASH_IN_DEEP_WATER) as i32
}
