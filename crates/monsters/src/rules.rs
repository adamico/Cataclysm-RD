use std::collections::BTreeMap;

use dice::Dice;

use crate::horde::Horde;
use crate::monster::{Attitude, Monster, Vision};
use crate::observables::Sound;
use crate::ports::{Light, Neighbours, Perception, RealityBubble, WorldGeneration};
use crate::position::{SubmapPosition, Tile, Turns};

#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Plan;

#[derive(Copy, Clone, Debug)]
pub(crate) struct PlanTask {
    pub(crate) start_tile: Tile,
}

pub(crate) fn lifecycle(
    _monster: &mut Monster,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn plan(
    _task: &PlanTask,
    _perception: &dyn Perception,
    _light: &dyn Light,
    _dice: &mut dyn Dice,
) -> Plan {
    Plan
}

pub(crate) fn attitude(_monster: &Monster, _neighbours: &Neighbours<'_>) -> Attitude {
    Attitude::Hostile
}

pub(crate) fn act(
    _monster: &mut Monster,
    _plan: Plan,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

#[expect(
    dead_code,
    reason = "the monster's own movement judgement (fire, traps, sharp tiles, swimming, flying, bashing, move and climb costs), ported in month 2"
)]
pub(crate) fn chooses_to_step(
    _monster: &Monster,
    _from: Tile,
    _to: Tile,
    _neighbours: &Neighbours<'_>,
) -> bool {
    false
}

#[expect(
    dead_code,
    reason = "how far a monster sees: blinded or underwater, day and night vision blended by light, clairvoyance; ported in month 2"
)]
pub(crate) fn sight_range(_monster: &Monster, _vision: Vision, _light: f32) -> i32 {
    0
}

#[expect(
    dead_code,
    reason = "BN's spawn filter: a uniform submap checked by one tile, tiles free, passable, with a floor, outdoors, out of the player's spawning sight, and no player-owned vehicle for a Horde; ported in month 2"
)]
pub(crate) fn free_spawn_tiles(
    _in_bubble: &[Monster],
    _submap: SubmapPosition,
    _neighbours: &Neighbours<'_>,
) -> Vec<Tile> {
    Vec::new()
}

#[expect(
    dead_code,
    reason = "a monster on a trap: avoiding it by digging, flying or a dodge roll against its avoidance, else springing it; ported in month 2"
)]
pub(crate) fn creature_on_trap(
    _monster: &mut Monster,
    _may_avoid: bool,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn move_horde(
    _horde: &mut Horde,
    _world_generation: &dyn WorldGeneration,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn hear_sound(_monsters: &mut [Monster], _sound: &Sound, _dice: &mut dyn Dice) {}

pub(crate) fn signal_hordes(
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _sound: &Sound,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn spawn_into_submap(
    _in_bubble: &mut Vec<Monster>,
    _taken_back: &mut BTreeMap<SubmapPosition, Vec<Monster>>,
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _submap: SubmapPosition,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn daily_step(
    _in_bubble: &mut Vec<Monster>,
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _turn: Turns,
    _reality_bubble: &mut dyn RealityBubble,
    _dice: &mut dyn Dice,
) {
}
