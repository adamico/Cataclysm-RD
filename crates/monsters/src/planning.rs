use std::collections::BTreeSet;

use dice::Dice;

use crate::attitude::{
    Disposition, Toward, attitude, disposition_to_character, disposition_to_monster,
    faction_attitude,
};
use crate::content::FactionId;
use crate::creature::{CharacterId, Creature};
use crate::distance::{distance, quick_distance};
use crate::faction::{FactionAttitude, player_faction};
use crate::monster::{Attitude, Monster};
use crate::position::Tile;
use crate::quirks::{DeadListedUntilCleanup, DoubledCubThreat, PetsRegroupedOnReplan};
use crate::sight::{Seen, Senses};

const PRIORITIZE_TARGETS: &str = "PRIORITIZE_TARGETS";
const GROUP_MORALE: &str = "GROUP_MORALE";
const SWARMS: &str = "SWARMS";
const SWARM_SPREAD_RATING: f32 = 5.0;
const SWARM_SPREAD_LEAST: i32 = 1;
const SWARM_SPREAD_MOST: i32 = 3;
const SWARM_WANDER_FORCE: i32 = 2;
const ELECTRONIC: &str = "ELECTRONIC";
const PET_WONT_FOLLOW: &str = "PET_WONT_FOLLOW";
const FLIES: &str = "FLIES";
const DOCILE: &str = "docile";
const AI_WAITING: &str = "ai_waiting";
const PLAYER_WEAK: &str = "PLAYER_WEAK";
const PLAYER_CLOSE: &str = "PLAYER_CLOSE";
const PLAYER_NEAR_BABY: &str = "PLAYER_NEAR_BABY";
const SMART_FIRST_DISTANCE: f32 = 8.6;
const PLAYER_CLOSE_ANGER: i32 = 5;
const PLAYER_CLOSE_FEAR: i32 = 5;
const CUB_THREAT_ANGER: i32 = 8;
const CUB_THREAT_MORALE_DIVISOR: i32 = 2;
const CLOSE_RATING: f32 = 5.0;
const CUB_CLOSE_RATING: f32 = 3.0;
const GROUP_MORALE_RATING: f32 = 10.0;
const GROUP_MORALE_MOST: i32 = 10;
const AGGRO_CHANCE_OUT_OF: f64 = 100.0;
const WEAK_HEALTH_PERCENT: i32 = 70;
const WEAK_ANGER_MOST: i32 = 10;
const WEAK_ANGER_PERCENT_STEP: i32 = 10;
const WEAK_AGGRO_ANGER_MOST: i32 = 40;
const FULL_HEALTH_PERCENT: i32 = 100;
const FRIENDLINESS_FADE_CHANCE: i32 = 3;
const PET_FOLLOW_DISTANCE: i32 = 2;
const PET_RALLY_DISTANCE: i32 = 12;
const RALLY_CHANCE_PER_TILE: i32 = 2;
const HOSTILE_POWER_BONUS: f32 = 2.0;
const ELECTRONIC_POWER_BONUS: f32 = 2.0;
const FLEEING_FOLLOW_DISTANCE: i32 = 4;
const FEARLESS_MOOD: i32 = 100;
const PLAN_FACTIONS: &str = "plan_factions";
const LIVE_FACTIONS: &str = "live_factions";

#[derive(Clone, Debug)]
pub(crate) struct CharacterFacts {
    pub(crate) id: CharacterId,
    pub(crate) tile: Tile,
    pub(crate) faction: FactionId,
    pub(crate) power: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum FactionTable {
    Snapshot,
    Live,
}

pub(crate) struct Planning<'turn> {
    pub(crate) monsters: &'turn [Monster],
    pub(crate) identities: &'turn [Tile],
    pub(crate) player: Option<&'turn CharacterFacts>,
    pub(crate) npcs: &'turn [CharacterFacts],
    pub(crate) table: FactionTable,
    pub(crate) senses: Senses<'turn>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum GoalKind {
    #[default]
    Plain,
    TargetLastKnown,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    pub(crate) goal: Tile,
    pub(crate) goal_kind: GoalKind,
    pub(crate) anger: i32,
    pub(crate) morale: i32,
    pub(crate) friendly: i32,
    pub(crate) character_aggro: bool,
    pub(crate) wander: Option<Wander>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wander {
    pub(crate) to: Tile,
    pub(crate) force: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Target {
    Player,
    Npc(usize),
    Monster(usize),
}

pub(crate) fn tile_text(tile: Tile) -> String {
    format!("({},{},{})", tile.x, tile.y, tile.z)
}

fn served_order(dice: &mut dyn Dice, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
    if own.len() < 2 {
        return own;
    }
    dice.arbitrary_order(what, subject, own)
}

fn not_seen() -> f32 {
    f32::MAX
}

#[expect(
    clippy::cast_precision_loss,
    reason = "BN rates a target by its whole-tile distance as a float"
)]
fn as_rating(tiles: i32) -> f32 {
    tiles as f32
}

impl Planning<'_> {
    fn monster(&self, index: usize) -> Option<&Monster> {
        self.monsters.get(index)
    }

    fn identity(&self, index: usize) -> Tile {
        self.identities.get(index).copied().unwrap_or_default()
    }

    fn seen_character(character: &CharacterFacts) -> Seen {
        Seen::character(Creature::Character(character.id), character.tile)
    }

    fn rate_target(
        &self,
        viewer: &Monster,
        target: Target,
        best: f32,
        smart: bool,
        known_distance: Option<i32>,
    ) -> f32 {
        let Some((seen, power)) = self.seen_and_power(viewer, target) else {
            return not_seen();
        };
        let tiles = known_distance.unwrap_or_else(|| quick_distance(viewer.tile, seen.tile));
        if tiles <= 0 {
            return not_seen();
        }
        if !smart && as_rating(tiles) >= best {
            return not_seen();
        }
        if self.senses.terrain_blocks_sight(viewer.tile, &seen) {
            return not_seen();
        }
        if !self.senses.sees(viewer, &seen) {
            return not_seen();
        }
        if !smart {
            return as_rating(tiles);
        }
        if power > 0.0 {
            return as_rating(tiles) / power;
        }
        not_seen()
    }

    fn seen_and_power(&self, viewer: &Monster, target: Target) -> Option<(Seen, f32)> {
        match target {
            Target::Player => self
                .player
                .map(|player| (Self::seen_character(player), player.power)),
            Target::Npc(index) => self
                .npcs
                .get(index)
                .map(|npc| (Self::seen_character(npc), npc.power)),
            Target::Monster(index) => self.monster(index).map(|monster| {
                let mut power = monster.facts.size.power_rating();
                if monster.has_flag(ELECTRONIC) {
                    power += ELECTRONIC_POWER_BONUS;
                }
                if disposition_to_monster(monster, viewer) == Disposition::Hostile {
                    power += HOSTILE_POWER_BONUS;
                }
                (Seen::monster(monster), power)
            }),
        }
    }

    fn target_tile(&self, target: Target) -> Option<Tile> {
        match target {
            Target::Player => self.player.map(|player| player.tile),
            Target::Npc(index) => self.npcs.get(index).map(|npc| npc.tile),
            Target::Monster(index) => self.monster(index).map(|monster| monster.tile),
        }
    }

    fn members_of(&self, faction: &FactionId, dice: &mut dyn Dice) -> Vec<usize> {
        let own: Vec<usize> = (0..self.monsters.len())
            .filter(|&index| {
                self.monster(index).is_some_and(|monster| {
                    self.lists(monster) && self.faction_key(monster) == *faction
                })
            })
            .collect();
        let texts: Vec<String> = own
            .iter()
            .map(|&index| tile_text(self.identity(index)))
            .collect();
        let what = self.order_name();
        let order = served_order(dice, what, &format!("members {}", faction.0), texts);
        order
            .iter()
            .filter_map(|text| {
                own.iter()
                    .copied()
                    .find(|&index| tile_text(self.identity(index)) == *text)
            })
            .collect()
    }

    fn lists(&self, monster: &Monster) -> bool {
        match self.table {
            FactionTable::Snapshot => !monster.is_dead(),
            FactionTable::Live => DeadListedUntilCleanup::LISTS_DEAD || !monster.is_dead(),
        }
    }

    fn faction_key(&self, monster: &Monster) -> FactionId {
        match self.table {
            FactionTable::Snapshot => monster.facts.faction.clone(),
            FactionTable::Live => PetsRegroupedOnReplan::live_faction_of(monster),
        }
    }

    fn order_name(&self) -> &'static str {
        match self.table {
            FactionTable::Snapshot => PLAN_FACTIONS,
            FactionTable::Live => LIVE_FACTIONS,
        }
    }

    fn factions_present(&self) -> BTreeSet<FactionId> {
        self.monsters
            .iter()
            .filter(|monster| self.lists(monster))
            .map(|monster| self.faction_key(monster))
            .collect()
    }

    fn hostile_factions(&self, viewer: &Monster, dice: &mut dyn Dice) -> Vec<FactionId> {
        let present = self.factions_present();
        match self.table {
            FactionTable::Snapshot => {
                let own: Vec<String> = present
                    .iter()
                    .filter(|other| **other != viewer.facts.faction)
                    .filter(|other| faction_attitude(viewer, other).is_hostile())
                    .map(|other| other.0.clone())
                    .collect();
                served_order(
                    dice,
                    PLAN_FACTIONS,
                    &format!("hostile {}", viewer.facts.faction.0),
                    own,
                )
                .into_iter()
                .map(FactionId)
                .collect()
            }
            FactionTable::Live => {
                let own: Vec<String> = present.iter().map(|other| other.0.clone()).collect();
                served_order(dice, LIVE_FACTIONS, "factions", own)
                    .into_iter()
                    .map(FactionId)
                    .filter(|other| faction_attitude(viewer, other).is_hostile())
                    .collect()
            }
        }
    }
}

fn is_fleeing_from(monster: &Monster, toward: Toward<'_>, from: Tile) -> bool {
    if monster.effects_this_turn.fleeing {
        return true;
    }
    if monster.anger >= FEARLESS_MOOD || monster.morale >= FEARLESS_MOOD {
        return false;
    }
    let attitude = attitude(monster, toward);
    attitude == Attitude::Fleeing
        || (attitude == Attitude::Tracking
            && distance(monster.tile, from) <= FLEEING_FOLLOW_DISTANCE)
}

struct Choice {
    target: Option<Target>,
    best: f32,
    valid_targets: i32,
    fleeing: bool,
    anger: i32,
    morale: i32,
    character_aggro: bool,
    wander: Option<Wander>,
}

struct Moods {
    hostile_near: i32,
    fears_hostile_near: i32,
}

impl Choice {
    fn hostile_near(&mut self, moods: &Moods) {
        self.anger += moods.hostile_near;
        self.morale -= moods.fears_hostile_near;
    }

    #[expect(
        clippy::float_cmp,
        reason = "BN counts a tie only when the ratings are the very same float"
    )]
    fn consider(&mut self, target: Target, rating: f32, dice: &mut dyn Dice) {
        if rating == self.best {
            self.valid_targets += 1;
            if dice.one_in(self.valid_targets) {
                self.target = Some(target);
            }
        }
        if rating < self.best {
            self.target = Some(target);
            self.best = rating;
            self.valid_targets = 1;
        }
    }
}

fn moods_of(me: &Monster) -> Moods {
    Moods {
        hostile_near: if me.facts.has_anger_trigger(PLAYER_CLOSE) {
            PLAYER_CLOSE_ANGER
        } else {
            0
        },
        fears_hostile_near: if me.facts.has_fear_trigger(PLAYER_CLOSE) {
            PLAYER_CLOSE_FEAR
        } else {
            0
        },
    }
}

fn sense_hostile_monsters(
    planning: &Planning<'_>,
    me: &Monster,
    smart: bool,
    moods: &Moods,
    choice: &mut Choice,
    dice: &mut dyn Dice,
) {
    let max_sight_range = me.facts.max_sight_range();
    for hostile in planning.hostile_factions(me, dice) {
        for other in planning.members_of(&hostile, dice) {
            let Some(monster) = planning.monster(other) else {
                continue;
            };
            let tiles = distance(me.tile, monster.tile);
            if tiles > max_sight_range {
                continue;
            }
            let rating =
                planning.rate_target(me, Target::Monster(other), choice.best, smart, Some(tiles));
            choice.consider(Target::Monster(other), rating, dice);
            if rating <= CLOSE_RATING {
                choice.hostile_near(moods);
            }
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct Grouping {
    group_morale: bool,
    swarms: bool,
}

fn rally_with_the_group(
    planning: &Planning<'_>,
    me: &Monster,
    smart: bool,
    grouping: Grouping,
    choice: &mut Choice,
    dice: &mut dyn Dice,
) {
    let actual_faction = if me.friendly == 0 {
        me.facts.faction.clone()
    } else {
        player_faction()
    };
    if !planning.factions_present().contains(&actual_faction) {
        return;
    }
    let max_sight_range = me.facts.max_sight_range();
    for other in planning.members_of(&actual_faction, dice) {
        let Some(monster) = planning.monster(other) else {
            continue;
        };
        let tiles = distance(me.tile, monster.tile);
        if tiles > max_sight_range {
            continue;
        }
        let rating =
            planning.rate_target(me, Target::Monster(other), choice.best, smart, Some(tiles));
        if grouping.group_morale && rating <= GROUP_MORALE_RATING {
            choice.morale += GROUP_MORALE_MOST - whole_rating(rating);
        }
        if grouping.swarms {
            swarm_about(me, monster, Target::Monster(other), rating, choice, dice);
        }
    }
}

fn swarm_about(
    me: &Monster,
    member: &Monster,
    target: Target,
    rating: f32,
    choice: &mut Choice,
    dice: &mut dyn Dice,
) {
    if rating < SWARM_SPREAD_RATING {
        let x = me.tile.x * dice.rng(SWARM_SPREAD_LEAST, SWARM_SPREAD_MOST) - member.tile.x;
        let y = me.tile.y * dice.rng(SWARM_SPREAD_LEAST, SWARM_SPREAD_MOST) - member.tile.y;
        choice.wander = Some(Wander {
            to: Tile {
                x,
                y,
                z: me.wander_to.z,
            },
            force: SWARM_WANDER_FORCE,
        });
        choice.target = None;
    } else if rating < not_seen() && rating > choice.best && me.wander_force <= 0 {
        choice.target = Some(target);
        choice.best = rating;
    }
}

pub(crate) fn compute_plan(planning: &Planning<'_>, index: usize, dice: &mut dyn Dice) -> Plan {
    let Some(me) = planning.monster(index) else {
        return Plan::default();
    };
    let mut plan = Plan {
        goal: me.goal,
        goal_kind: GoalKind::Plain,
        anger: me.anger,
        morale: me.morale,
        friendly: me.friendly,
        character_aggro: false,
        wander: None,
    };
    let smart = me.has_flag(PRIORITIZE_TARGETS);
    let max_sight_range = me.facts.max_sight_range();
    let mut choice = Choice {
        target: None,
        best: if smart {
            SMART_FIRST_DISTANCE
        } else {
            as_rating(max_sight_range)
        },
        valid_targets: 0,
        fleeing: false,
        anger: me.anger,
        morale: me.morale,
        character_aggro: false,
        wander: None,
    };
    let docile = me.friendly != 0 && me.has_effect(DOCILE);
    let waiting = me.has_effect(AI_WAITING);
    let moods = moods_of(me);
    let group_morale = me.has_flag(GROUP_MORALE) && me.morale < me.facts.morale;
    let mood = attitude(me, Toward::Nobody);
    if me.friendly == 0 && !waiting {
        sense_player(planning, me, smart, &moods, &mut choice, dice);
    } else if me.friendly != 0 && !docile && !waiting {
        sense_wild_monsters(planning, me, smart, max_sight_range, &mut choice);
    }
    if waiting {
        plan.goal = me.tile;
        plan.anger = choice.anger;
        plan.morale = choice.morale;
        return plan;
    }
    choice.valid_targets = i32::from(choice.target.is_none());
    sense_npcs(planning, me, smart, &moods, &mut choice, dice);
    choice.fleeing = choice.fleeing || mood == Attitude::Fleeing;
    if me.friendly == 0 {
        sense_hostile_monsters(planning, me, smart, &moods, &mut choice, dice);
    }
    let grouping = Grouping {
        group_morale,
        swarms: me.has_flag(SWARMS) && choice.target.is_none(),
    };
    if grouping.group_morale || grouping.swarms {
        rally_with_the_group(planning, me, smart, grouping, &mut choice, dice);
    }
    if docile {
        choice.target = None;
    }
    pursue(planning, me, &mut choice, &mut plan, dice);
    plan.anger = choice.anger;
    plan.morale = choice.morale;
    plan.character_aggro = choice.character_aggro;
    plan.wander = choice.wander;
    plan
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps the int part of the rating"
)]
fn whole_rating(rating: f32) -> i32 {
    rating as i32
}

fn sense_player(
    planning: &Planning<'_>,
    me: &Monster,
    smart: bool,
    moods: &Moods,
    choice: &mut Choice,
    dice: &mut dyn Dice,
) {
    let Some(player) = planning.player else {
        return;
    };
    let rating = planning.rate_target(me, Target::Player, choice.best, smart, None);
    if rating >= not_seen() {
        return;
    }
    choice.best = rating;
    choice.fleeing = choice.fleeing || is_fleeing_from(me, Toward::Player, player.tile);
    choice.target = Some(Target::Player);
    if choice.best <= CLOSE_RATING {
        choice.anger += moods.hostile_near;
        if moods.hostile_near != 0 && dice.x_in_y(f64::from(choice.anger), AGGRO_CHANCE_OUT_OF) {
            choice.character_aggro = true;
        }
        choice.morale -= moods.fears_hostile_near;
    }
    if me.facts.has_anger_trigger(PLAYER_NEAR_BABY) {
        for _ in 0..DoubledCubThreat::PASSES {
            sense_threatened_cubs(planning, me, smart, choice);
        }
    }
}

fn sense_threatened_cubs(planning: &Planning<'_>, me: &Monster, smart: bool, choice: &mut Choice) {
    let Some(baby) = me.facts.baby_monster.as_ref() else {
        return;
    };
    for cub in planning
        .monsters
        .iter()
        .filter(|monster| !monster.is_dead() && monster.kind == *baby)
    {
        choice.best = planning.rate_target(cub, Target::Player, choice.best, smart, None);
        if choice.best <= CUB_CLOSE_RATING {
            choice.anger += CUB_THREAT_ANGER;
            choice.morale += CUB_THREAT_ANGER / CUB_THREAT_MORALE_DIVISOR;
            choice.character_aggro = true;
        }
    }
}

fn sense_wild_monsters(
    planning: &Planning<'_>,
    me: &Monster,
    smart: bool,
    max_sight_range: i32,
    choice: &mut Choice,
) {
    for (index, monster) in planning.monsters.iter().enumerate() {
        if monster.is_dead() || monster.friendly != 0 {
            continue;
        }
        let tiles = distance(me.tile, monster.tile);
        if tiles > max_sight_range {
            continue;
        }
        let rating =
            planning.rate_target(me, Target::Monster(index), choice.best, smart, Some(tiles));
        if rating < choice.best {
            choice.target = Some(Target::Monster(index));
            choice.best = rating;
        }
    }
}

#[expect(
    clippy::float_cmp,
    reason = "BN counts a tie only when the ratings are the very same float"
)]
fn sense_npcs(
    planning: &Planning<'_>,
    me: &Monster,
    smart: bool,
    moods: &Moods,
    choice: &mut Choice,
    dice: &mut dyn Dice,
) {
    let max_sight_range = me.facts.max_sight_range();
    for (index, npc) in planning.npcs.iter().enumerate() {
        let faction = faction_attitude(me, &npc.faction);
        if !faction.is_hostile() {
            continue;
        }
        let tiles = distance(me.tile, npc.tile);
        if tiles > max_sight_range {
            continue;
        }
        let target = Target::Npc(index);
        let rating = planning.rate_target(me, target, choice.best, smart, Some(tiles));
        let toward = Toward::Npc(&npc.faction);
        let fleeing_from = is_fleeing_from(me, toward, npc.tile);
        let attacks = attitude(me, toward) == Attitude::Hostile;
        if rating == choice.best && (choice.fleeing || attacks) {
            choice.valid_targets += 1;
            if dice.one_in(choice.valid_targets) {
                choice.target = Some(target);
            }
        }
        if (rating < choice.best && choice.fleeing)
            || faction == FactionAttitude::Hate
            || (rating < choice.best && attacks)
            || (!choice.fleeing && fleeing_from)
        {
            choice.target = Some(target);
            choice.best = rating;
            choice.valid_targets = 1;
        }
        choice.fleeing = choice.fleeing || fleeing_from;
        if rating <= CLOSE_RATING {
            choice.hostile_near(moods);
        }
    }
}

fn disposition_to(planning: &Planning<'_>, me: &Monster, target: Target) -> Disposition {
    match target {
        Target::Player => disposition_to_character(me, Toward::Player),
        Target::Npc(index) => planning
            .npcs
            .get(index)
            .map_or(Disposition::Neutral, |npc| {
                disposition_to_character(me, Toward::Npc(&npc.faction))
            }),
        Target::Monster(index) => planning
            .monster(index)
            .map_or(Disposition::Neutral, |other| {
                disposition_to_monster(me, other)
            }),
    }
}

fn health_percent(planning: &Planning<'_>, target: Target) -> i32 {
    match target {
        Target::Monster(index) => planning
            .monster(index)
            .map_or(FULL_HEALTH_PERCENT, |monster| {
                monster.hit_points * FULL_HEALTH_PERCENT / monster.hit_points_most().max(1)
            }),
        Target::Player | Target::Npc(_) => FULL_HEALTH_PERCENT,
    }
}

fn pursue(
    planning: &Planning<'_>,
    me: &Monster,
    choice: &mut Choice,
    plan: &mut Plan,
    dice: &mut dyn Dice,
) {
    if let Some(target) = choice.target {
        let Some(destination) = planning.target_tile(target) else {
            return;
        };
        let disposition = disposition_to(planning, me, target);
        if disposition == Disposition::Hostile && !choice.fleeing {
            plan.goal = destination;
            plan.goal_kind = GoalKind::TargetLastKnown;
        } else if choice.fleeing {
            plan.goal = flee_goal(me, destination);
            plan.goal_kind = GoalKind::Plain;
        }
        if me.facts.has_anger_trigger(PLAYER_WEAK) && disposition != Disposition::Friendly {
            let percent = health_percent(planning, target);
            if percent <= WEAK_HEALTH_PERCENT {
                choice.anger += WEAK_ANGER_MOST - percent / WEAK_ANGER_PERCENT_STEP;
                if choice.anger <= WEAK_AGGRO_ANGER_MOST
                    && dice.x_in_y(f64::from(choice.anger), AGGRO_CHANCE_OUT_OF)
                {
                    choice.character_aggro = true;
                }
            }
        }
    } else if plan.friendly > 0 && dice.one_in(FRIENDLINESS_FADE_CHANCE) {
        plan.friendly -= 1;
    } else if plan.friendly < 0 {
        follow_the_player(planning, me, choice, plan, dice);
    }
}

fn flee_goal(me: &Monster, from: Tile) -> Tile {
    let away_z = me.tile.z - from.z;
    let z = if me.has_flag(FLIES) {
        if away_z == 0 {
            me.tile.z + 1
        } else {
            me.tile.z + away_z
        }
    } else {
        me.tile.z
    };
    Tile {
        x: me.tile.x + (me.tile.x - from.x),
        y: me.tile.y + (me.tile.y - from.y),
        z,
    }
}

fn follow_the_player(
    planning: &Planning<'_>,
    me: &Monster,
    choice: &mut Choice,
    plan: &mut Plan,
    dice: &mut dyn Dice,
) {
    let Some(player) = planning.player else {
        return;
    };
    let seen = Planning::seen_character(player);
    if planning.senses.terrain_blocks_sight(me.tile, &seen) || !planning.senses.sees(me, &seen) {
        return;
    }
    if plan.goal == me.tile {
        plan.goal = if !me.has_flag(PET_WONT_FOLLOW)
            && distance(me.tile, player.tile) > PET_FOLLOW_DISTANCE
        {
            player.tile
        } else {
            me.tile
        };
        plan.goal_kind = GoalKind::Plain;
    }
    let from_friend = distance(me.tile, player.tile);
    if from_friend < PET_RALLY_DISTANCE && dice.one_in(from_friend * RALLY_CHANCE_PER_TILE) {
        if choice.morale != me.facts.morale {
            choice.morale += if choice.morale < me.facts.morale {
                1
            } else {
                -1
            };
        }
        if choice.anger != me.facts.aggression {
            choice.anger += if choice.anger < me.facts.aggression {
                1
            } else {
                -1
            };
        }
    }
}
