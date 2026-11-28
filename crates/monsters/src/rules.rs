use std::collections::BTreeMap;

use dice::Dice;

use crate::horde::Horde;
use crate::monster::{Monster, Vision};
use crate::observables::Sound;
use crate::ports::{Neighbours, Perception, RealityBubble, WorldGeneration};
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

pub(crate) fn plan(_task: &PlanTask, _perception: &dyn Perception, _dice: &mut dyn Dice) -> Plan {
    Plan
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
    reason = "the monster's own movement judgement (fire, traps, sharp tiles, swimming, flying, bashing), ported in month 2"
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
    reason = "spawn candidates without occupied tiles or tiles the player sees, ported in month 2"
)]
pub(crate) fn free_spawn_tiles(
    _in_bubble: &[Monster],
    _submap: SubmapPosition,
    _neighbours: &Neighbours<'_>,
) -> Vec<Tile> {
    Vec::new()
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
