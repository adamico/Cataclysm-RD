use crate::content::FactionId;
use crate::distance::distance;
use crate::faction::{FactionAttitude, player_faction};
use crate::monster::{Attitude, Monster};
use crate::scene::CharacterFacts;

const DOCILE: &str = "docile";
const PACIFIED: &str = "pacified";
const ZOMBIE: &str = "ZOMBIE";
const KEEP_DISTANCE: &str = "KEEP_DISTANCE";
const RIDEABLE_MECH: &str = "RIDEABLE_MECH";
const RIDDEN: &str = "ridden";
const ATTACKING_ANGER: i32 = 10;
const FLEEING_HEALTH: f64 = 0.6;
const FOLLOWING_HEALTH_DIVISOR: i32 = 3;

#[derive(Copy, Clone, Debug)]
pub(crate) enum Toward<'npc> {
    Nobody,
    Player,
    Npc(&'npc CharacterFacts),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Disposition {
    Friendly,
    Neutral,
    Hostile,
}

pub(crate) fn faction_attitude(monster: &Monster, toward: &FactionId) -> FactionAttitude {
    monster
        .facts
        .factions
        .attitude(&monster.facts.faction, toward)
}

pub(crate) fn attitude(monster: &Monster, toward: Toward<'_>) -> Attitude {
    as_tamed(monster, toward)
        .or_else(|| as_afraid(monster))
        .or_else(|| as_pacified(monster))
        .or_else(|| by_faction(monster, toward))
        .unwrap_or_else(|| by_mood(monster, toward))
}

fn as_tamed(monster: &Monster, toward: Toward<'_>) -> Option<Attitude> {
    if monster.friendly == 0 {
        return None;
    }
    if monster.has_effect(DOCILE) {
        return Some(Attitude::Passive);
    }
    match toward {
        Toward::Player => Some(Attitude::Friendly),
        Toward::Npc(npc) if !npc.guaranteed_hostile && !monster.facts.in_species(ZOMBIE) => {
            Some(Attitude::Friendly)
        }
        Toward::Npc(npc) if npc.hallucination => Some(Attitude::Ignoring),
        Toward::Npc(_) | Toward::Nobody => None,
    }
}

fn as_afraid(monster: &Monster) -> Option<Attitude> {
    monster
        .effects_this_turn
        .fleeing
        .then_some(Attitude::Fleeing)
}

fn as_pacified(monster: &Monster) -> Option<Attitude> {
    monster
        .has_effect(PACIFIED)
        .then_some(Attitude::ZombieSlave)
}

fn by_faction(monster: &Monster, toward: Toward<'_>) -> Option<Attitude> {
    let faction = match toward {
        Toward::Nobody => return None,
        Toward::Player => player_faction(),
        Toward::Npc(npc) => npc.faction.clone(),
    };
    let below_attacking = monster.anger < ATTACKING_ANGER;
    match faction_attitude(monster, &faction) {
        FactionAttitude::Hate => Some(Attitude::Hostile),
        FactionAttitude::Friendly if below_attacking => Some(Attitude::Friendly),
        FactionAttitude::Neutral if below_attacking => Some(Attitude::Ignoring),
        FactionAttitude::ByMood | FactionAttitude::Friendly | FactionAttitude::Neutral => None,
    }
}

fn by_mood(monster: &Monster, toward: Toward<'_>) -> Attitude {
    if monster.morale < 0 {
        return with_morale_lost(monster);
    }
    if monster.anger <= 0 {
        return without_anger(monster);
    }
    if monster.anger < ATTACKING_ANGER {
        return Attitude::Tracking;
    }
    angry_enough_to_attack(monster, toward)
}

fn with_morale_lost(monster: &Monster) -> Attitude {
    if monster.morale + monster.anger > 0
        && monster.hit_points > monster.hit_points_most() / FOLLOWING_HEALTH_DIVISOR
    {
        return Attitude::Tracking;
    }
    Attitude::Fleeing
}

fn without_anger(monster: &Monster) -> Attitude {
    if f64::from(monster.hit_points) <= FLEEING_HEALTH * f64::from(monster.hit_points_most()) {
        return Attitude::Fleeing;
    }
    Attitude::Ignoring
}

fn angry_enough_to_attack(monster: &Monster, toward: Toward<'_>) -> Attitude {
    if !matches!(toward, Toward::Nobody) && !monster.aggro_character {
        return Attitude::Ignoring;
    }
    if monster.has_flag(KEEP_DISTANCE)
        && distance(monster.tile, monster.goal) < monster.facts.tracking_distance
    {
        return Attitude::Fleeing;
    }
    Attitude::Hostile
}

pub(crate) fn disposition_to_character(monster: &Monster, toward: Toward<'_>) -> Disposition {
    match attitude(monster, toward) {
        Attitude::Friendly | Attitude::ZombieSlave | Attitude::Passive => Disposition::Friendly,
        Attitude::Fleeing | Attitude::Ignoring | Attitude::Tracking => Disposition::Neutral,
        Attitude::Hostile => Disposition::Hostile,
    }
}

pub(crate) fn disposition_to_monster(monster: &Monster, other: &Monster) -> Disposition {
    if other.has_flag(RIDEABLE_MECH) && !other.has_effect(RIDDEN) {
        return Disposition::Neutral;
    }
    let faction = faction_attitude(monster, &other.facts.faction);
    let both_wild = monster.friendly == 0 && other.friendly == 0;
    if (monster.friendly != 0 && other.friendly != 0)
        || (both_wild && faction == FactionAttitude::Friendly)
    {
        return Disposition::Friendly;
    }
    if both_wild && faction == FactionAttitude::Hate {
        return Disposition::Hostile;
    }
    if (both_wild && faction == FactionAttitude::Neutral)
        || monster.morale < 0
        || monster.anger < ATTACKING_ANGER
    {
        return Disposition::Neutral;
    }
    Disposition::Hostile
}
