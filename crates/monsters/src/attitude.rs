use crate::content::FactionId;
use crate::distance::distance;
use crate::faction::{FactionAttitude, player_faction};
use crate::monster::{Attitude, Monster};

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
pub(crate) enum Toward<'faction> {
    Nobody,
    Player,
    Npc(&'faction FactionId),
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
    if monster.friendly != 0 {
        if monster.has_effect(DOCILE) {
            return Attitude::Passive;
        }
        match toward {
            Toward::Player => return Attitude::Friendly,
            Toward::Npc(_) if !monster.facts.in_species(ZOMBIE) => return Attitude::Friendly,
            Toward::Npc(_) | Toward::Nobody => {}
        }
    }
    if monster.effects_this_turn.fleeing {
        return Attitude::Fleeing;
    }
    if monster.has_effect(PACIFIED) {
        return Attitude::ZombieSlave;
    }
    let anger = monster.anger;
    let morale = monster.morale;
    let faction = match toward {
        Toward::Nobody => None,
        Toward::Player => Some(player_faction()),
        Toward::Npc(faction) => Some(faction.clone()),
    };
    if let Some(faction) = faction {
        match faction_attitude(monster, &faction) {
            FactionAttitude::Hate => return Attitude::Hostile,
            FactionAttitude::Friendly if anger < ATTACKING_ANGER => return Attitude::Friendly,
            FactionAttitude::Neutral if anger < ATTACKING_ANGER => return Attitude::Ignoring,
            FactionAttitude::ByMood | FactionAttitude::Friendly | FactionAttitude::Neutral => {}
        }
    }
    if morale < 0 {
        if morale + anger > 0
            && monster.hit_points > monster.hit_points_most() / FOLLOWING_HEALTH_DIVISOR
        {
            return Attitude::Tracking;
        }
        return Attitude::Fleeing;
    }
    if anger <= 0 {
        if f64::from(monster.hit_points) <= FLEEING_HEALTH * f64::from(monster.hit_points_most()) {
            return Attitude::Fleeing;
        }
        return Attitude::Ignoring;
    }
    if anger < ATTACKING_ANGER {
        return Attitude::Tracking;
    }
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
