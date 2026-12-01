use dice::{Dice, random_entry};

use crate::actors::LeapAttack;
use crate::distance::{circular_distance, distance};
use crate::escaping::escapes;
use crate::melee::{Fight, can_act};
use crate::monster::Monster;
use crate::movement::flies;
use crate::ports::{MapFlag, Neighbours};
use crate::position::Tile;

const SWIMS: &str = "SWIMS";
const AQUATIC: &str = "AQUATIC";
const NO_BREATHE: &str = "NO_BREATHE";

impl Fight<'_, '_> {
    pub(crate) fn leap(
        &self,
        monsters: &mut [Monster],
        index: usize,
        leap: &LeapAttack,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) -> bool {
        if !monsters.get(index).is_some_and(can_act)
            || !escapes(monsters, index, self.scene, neighbours, dice)
        {
            return false;
        }
        let Some(me) = monsters.get(index) else {
            return false;
        };
        let from = me.tile;
        let target = me.goal;
        let to_target = circular_distance(from, target);
        if to_target < leap.least_considered || to_target > leap.most_considered {
            return false;
        }
        if !leap.without_target && self.attack_target(monsters, index).is_none() {
            return false;
        }
        let candidates = leap_candidates(from, target, to_target, leap, neighbours);
        let Some(me) = monsters.get(index) else {
            return false;
        };
        let mut best = i32::MAX;
        let mut options = Vec::new();
        for (to_target_after, landing) in candidates {
            if to_target_after > best {
                break;
            }
            if !self.senses.sees_tile(me, landing)
                || !self.is_empty(monsters, landing, neighbours)
                || path_blocked(from, landing, neighbours)
                || drowns_in(me, landing, neighbours)
            {
                continue;
            }
            options.push(landing);
            best = to_target_after;
        }
        if options.is_empty() {
            return false;
        }
        let landing = random_entry(dice, &options);
        let Some(me) = monsters.get_mut(index) else {
            return false;
        };
        me.moves -= leap.move_cost;
        me.move_to(landing);
        true
    }

    fn is_empty(&self, monsters: &[Monster], tile: Tile, neighbours: &Neighbours<'_>) -> bool {
        let reality_bubble = &neighbours.reality_bubble;
        (reality_bubble.move_cost(tile) != 0 || reality_bubble.has_flag(tile, MapFlag::Liquid))
            && self.scene.occupant_at(monsters, tile).is_none()
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN takes the float range as a whole radius of tiles"
)]
fn leap_candidates(
    from: Tile,
    target: Tile,
    to_target: f32,
    leap: &LeapAttack,
    neighbours: &Neighbours<'_>,
) -> Vec<(i32, Tile)> {
    let radius = leap.most_range as i32;
    let mut candidates = Vec::new();
    for y in from.y - radius..=from.y + radius {
        for x in from.x - radius..=from.x + radius {
            let landing = Tile { x, y, z: from.z };
            if landing == from || !neighbours.reality_bubble.is_inside(landing) {
                continue;
            }
            let length = circular_distance(from, landing);
            if length > leap.most_range || length < leap.least_range {
                continue;
            }
            let to_target_after = distance(landing, target);
            #[expect(
                clippy::cast_precision_loss,
                reason = "BN compares the whole distance with the float one"
            )]
            let no_closer = to_target_after as f32 >= to_target;
            if no_closer {
                continue;
            }
            candidates.push((to_target_after, landing));
        }
    }
    candidates.sort_by_key(|(to_target_after, _)| *to_target_after);
    candidates
}

fn path_blocked(from: Tile, to: Tile, neighbours: &Neighbours<'_>) -> bool {
    let reality_bubble = &neighbours.reality_bubble;
    let mut previous = from;
    for step in reality_bubble.clear_path(from, to) {
        if reality_bubble.move_cost(step) == 0
            || reality_bubble.vehicle_rotation_obstructs(previous, step)
        {
            return true;
        }
        previous = step;
    }
    false
}

fn can_drown(monster: &Monster) -> bool {
    !monster.has_flag(SWIMS)
        && !monster.has_flag(AQUATIC)
        && !monster.has_flag(NO_BREATHE)
        && !flies(monster)
}

fn drowns_in(monster: &Monster, tile: Tile, neighbours: &Neighbours<'_>) -> bool {
    let reality_bubble = &neighbours.reality_bubble;
    reality_bubble.has_flag(tile, MapFlag::DeepWater)
        && reality_bubble.has_flag(tile, MapFlag::Liquid)
        && can_drown(monster)
        && !reality_bubble.has_boardable_part(tile)
}
