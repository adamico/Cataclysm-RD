use serde::Deserialize;

use crate::content::{DamageTypeId, EffectId, ItemTypeId};

const MELEE: &str = "melee";
const BITE: &str = "bite";
const LEAP: &str = "leap";
const GUN: &str = "gun";
const BASH_DAMAGE: &str = "bash";
const CUT_DAMAGE: &str = "cut";
const STAB_DAMAGE: &str = "stab";
const DEFAULT_MELEE_BASH: f32 = 9.0;
const DEFAULT_MELEE_MOST_SCALE: f32 = 1.0;
const DEFAULT_MELEE_MOVE_COST: i32 = 100;
const DEFAULT_NO_INFECTION_CHANCE: i32 = 14;
const NO_BODY_PART: &str = "NUM_BP";
const DEFAULT_EFFECT_CHANCE: i32 = 100;
const DEFAULT_LEAP_LEAST_RANGE: f32 = 1.0;
const DEFAULT_LEAP_MOVE_COST: i32 = 150;
const DEFAULT_LEAP_LEAST_CONSIDERED: f32 = 0.0;
const DEFAULT_LEAP_MOST_CONSIDERED: f32 = 200.0;
const DEFAULT_GUN_MOVE_COST: i32 = 150;
const DEFAULT_FAKE_STRENGTH: i32 = 16;
const DEFAULT_FAKE_DEXTERITY: i32 = 8;
const DEFAULT_FAKE_INTELLIGENCE: i32 = 8;
const DEFAULT_FAKE_PERCEPTION: i32 = 12;
const DEFAULT_TARGETING_COST: i32 = 100;
const DEFAULT_TARGETING_TIMEOUT: i32 = 8;
const DEFAULT_TARGETING_TIMEOUT_EXTEND: i32 = 3;
const DEFAULT_TARGETING_VOLUME: i32 = 6;
const DEFAULT_TARGETING_SOUND: &str = "Beep.";
const DEFAULT_NO_AMMUNITION_SOUND: &str = "Click.";
const DECIBELS: &str = "dB";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DamageUnit {
    pub(crate) damage_type: DamageTypeId,
    pub(crate) amount: f32,
    pub(crate) armour_penetration: f32,
    pub(crate) armour_multiplier: f32,
    pub(crate) damage_multiplier: f32,
}

impl DamageUnit {
    fn of_amount(damage_type: &str, amount: f32) -> Self {
        Self {
            damage_type: DamageTypeId(damage_type.to_owned()),
            amount,
            armour_penetration: 0.0,
            armour_multiplier: 1.0,
            damage_multiplier: 1.0,
        }
    }
}

pub(crate) fn add_damage(units: &mut Vec<DamageUnit>, damage_type: &str, amount: f32) {
    if let Some(unit) = units
        .iter_mut()
        .find(|unit| unit.damage_type.0 == damage_type)
    {
        unit.amount += amount;
        return;
    }
    units.push(DamageUnit::of_amount(damage_type, amount));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AttackEffect {
    pub(crate) effect: EffectId,
    pub(crate) duration: i32,
    pub(crate) on_the_part_hit: bool,
    pub(crate) body_part: Option<String>,
    pub(crate) chance: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeleeAttack {
    pub(crate) damage: Vec<DamageUnit>,
    pub(crate) least_scale: f32,
    pub(crate) most_scale: f32,
    pub(crate) move_cost: i32,
    pub(crate) accuracy: Option<i32>,
    pub(crate) body_parts: Vec<(String, f32)>,
    pub(crate) effects: Vec<AttackEffect>,
    pub(crate) no_infection_chance: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LeapAttack {
    pub(crate) most_range: f32,
    pub(crate) least_range: f32,
    pub(crate) without_target: bool,
    pub(crate) move_cost: i32,
    pub(crate) least_considered: f32,
    pub(crate) most_considered: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GunRange {
    pub(crate) least: i32,
    pub(crate) most: i32,
    pub(crate) mode: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the switches of BN's gun actor, each its own setting"
)]
pub(crate) struct GunAttack {
    pub(crate) gun: ItemTypeId,
    pub(crate) ammunition_types: Vec<ItemTypeId>,
    pub(crate) skills: Vec<(String, i32)>,
    pub(crate) strength: i32,
    pub(crate) dexterity: i32,
    pub(crate) intelligence: i32,
    pub(crate) perception: i32,
    pub(crate) ranges: Vec<GunRange>,
    pub(crate) move_cost: i32,
    pub(crate) no_ammunition_sound: String,
    pub(crate) targeting_cost: i32,
    pub(crate) targets_player_first: bool,
    pub(crate) targets_npcs_first: bool,
    pub(crate) targets_monsters_first: bool,
    pub(crate) targeting_timeout: i32,
    pub(crate) targeting_timeout_extend: i32,
    pub(crate) targeting_sound: String,
    pub(crate) targeting_volume: i32,
    pub(crate) laser_lock: bool,
    pub(crate) targets_moving_vehicles: bool,
    pub(crate) needs_sunlight: bool,
    pub(crate) no_critical_hits: bool,
}

impl Default for GunAttack {
    fn default() -> Self {
        Self {
            gun: ItemTypeId(String::new()),
            ammunition_types: Vec::new(),
            skills: Vec::new(),
            strength: DEFAULT_FAKE_STRENGTH,
            dexterity: DEFAULT_FAKE_DEXTERITY,
            intelligence: DEFAULT_FAKE_INTELLIGENCE,
            perception: DEFAULT_FAKE_PERCEPTION,
            ranges: Vec::new(),
            move_cost: DEFAULT_GUN_MOVE_COST,
            no_ammunition_sound: DEFAULT_NO_AMMUNITION_SOUND.to_owned(),
            targeting_cost: DEFAULT_TARGETING_COST,
            targets_player_first: true,
            targets_npcs_first: false,
            targets_monsters_first: false,
            targeting_timeout: DEFAULT_TARGETING_TIMEOUT,
            targeting_timeout_extend: DEFAULT_TARGETING_TIMEOUT_EXTEND,
            targeting_sound: DEFAULT_TARGETING_SOUND.to_owned(),
            targeting_volume: DEFAULT_TARGETING_VOLUME,
            laser_lock: false,
            targets_moving_vehicles: false,
            needs_sunlight: false,
            no_critical_hits: false,
        }
    }
}

impl GunAttack {
    pub(crate) fn most_range(&self) -> i32 {
        self.ranges
            .iter()
            .fold(0, |most, range| most.max(range.least).max(range.most))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Actor {
    Melee(MeleeAttack),
    Leap(LeapAttack),
    Gun(GunAttack),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum DamageJson {
    Units(Vec<DamageUnitJson>),
    Unit(DamageUnitJson),
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct DamageUnitJson {
    damage_type: String,
    amount: Option<f32>,
    armor_penetration: Option<f32>,
    armor_multiplier: Option<f32>,
    damage_multiplier: Option<f32>,
    constant_armor_multiplier: Option<f32>,
    constant_damage_multiplier: Option<f32>,
}

impl DamageJson {
    pub(crate) fn units(&self) -> Vec<DamageUnit> {
        let units = match self {
            Self::Units(units) => units.as_slice(),
            Self::Unit(unit) => std::slice::from_ref(unit),
        };
        units
            .iter()
            .map(|unit| DamageUnit {
                damage_type: DamageTypeId(unit.damage_type.clone()),
                amount: unit.amount.unwrap_or(0.0),
                armour_penetration: unit.armor_penetration.unwrap_or(0.0),
                armour_multiplier: unit.armor_multiplier.unwrap_or(1.0)
                    * unit.constant_armor_multiplier.unwrap_or(1.0),
                damage_multiplier: unit.damage_multiplier.unwrap_or(1.0)
                    * unit.constant_damage_multiplier.unwrap_or(1.0),
            })
            .collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct AttackEffectJson {
    id: String,
    duration: Option<i32>,
    #[serde(rename = "affect_hit_bp")]
    on_the_part_hit: Option<bool>,
    #[serde(rename = "bp")]
    body_part: Option<String>,
    chance: Option<i32>,
}

impl AttackEffectJson {
    pub(crate) fn effect(&self) -> AttackEffect {
        AttackEffect {
            effect: EffectId(self.id.clone()),
            duration: self.duration.unwrap_or(0),
            on_the_part_hit: self.on_the_part_hit.unwrap_or(false),
            body_part: self.body_part.clone().filter(|part| part != NO_BODY_PART),
            chance: self.chance.unwrap_or(DEFAULT_EFFECT_CHANCE),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum NamesJson {
    One(String),
    Many(Vec<String>),
}

#[derive(Clone, Debug, Deserialize)]
struct GunRangeJson(i32, i32, #[serde(default)] Option<String>);

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum VolumeJson {
    Decibels(i32),
    Text(String),
}

impl VolumeJson {
    fn decibels(&self) -> Result<i32, String> {
        match self {
            Self::Decibels(decibels) => Ok(*decibels),
            Self::Text(text) => text
                .trim()
                .strip_suffix(DECIBELS)
                .and_then(|amount| amount.trim().parse().ok())
                .ok_or_else(|| format!("not a volume: {text}")),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ActorJson {
    damage_max_instance: Option<DamageJson>,
    min_mul: Option<f32>,
    max_mul: Option<f32>,
    move_cost: Option<i32>,
    accuracy: Option<i32>,
    body_parts: Option<Vec<(String, f32)>>,
    effects: Option<Vec<AttackEffectJson>>,
    no_infection_chance: Option<i32>,
    max_range: Option<f32>,
    min_range: Option<f32>,
    allow_no_target: Option<bool>,
    min_consider_range: Option<f32>,
    max_consider_range: Option<f32>,
    gun_type: Option<String>,
    ammo_type: Option<NamesJson>,
    fake_skills: Option<Vec<(String, i32)>>,
    #[serde(rename = "fake_str")]
    fake_strength: Option<i32>,
    #[serde(rename = "fake_dex")]
    fake_dexterity: Option<i32>,
    #[serde(rename = "fake_int")]
    fake_intelligence: Option<i32>,
    #[serde(rename = "fake_per")]
    fake_perception: Option<i32>,
    ranges: Option<Vec<GunRangeJson>>,
    no_ammo_sound: Option<String>,
    targeting_cost: Option<i32>,
    require_targeting_player: Option<bool>,
    require_targeting_npc: Option<bool>,
    require_targeting_monster: Option<bool>,
    targeting_timeout: Option<i32>,
    targeting_timeout_extend: Option<i32>,
    targeting_sound: Option<String>,
    targeting_volume: Option<VolumeJson>,
    #[serde(rename = "targeting_volume_dB")]
    targeting_volume_decibels: Option<i32>,
    laser_lock: Option<bool>,
    target_moving_vehicles: Option<bool>,
    require_sunlight: Option<bool>,
    no_crits: Option<bool>,
}

fn default_melee_damage() -> Vec<DamageUnit> {
    [
        (BASH_DAMAGE, DEFAULT_MELEE_BASH),
        (CUT_DAMAGE, 0.0),
        (STAB_DAMAGE, 0.0),
    ]
    .iter()
    .map(|(damage_type, amount)| DamageUnit::of_amount(damage_type, *amount))
    .collect()
}

fn fresh_melee(attack_type: &str) -> MeleeAttack {
    MeleeAttack {
        damage: default_melee_damage(),
        least_scale: 0.0,
        most_scale: DEFAULT_MELEE_MOST_SCALE,
        move_cost: DEFAULT_MELEE_MOVE_COST,
        accuracy: None,
        body_parts: Vec::new(),
        effects: Vec::new(),
        no_infection_chance: (attack_type == BITE).then_some(DEFAULT_NO_INFECTION_CHANCE),
    }
}

fn add_or_replace_body_part(parts: &mut Vec<(String, f32)>, part: &str, weight: f32) {
    if weight < 0.0 {
        return;
    }
    if let Some(known) = parts.iter_mut().find(|(known, _)| known == part) {
        known.1 = weight;
    } else {
        parts.push((part.to_owned(), weight));
    }
}

impl ActorJson {
    pub(crate) fn actor(
        &self,
        attack_type: &str,
        copied: Option<&Actor>,
    ) -> Result<Option<Actor>, String> {
        let actor = match (attack_type, copied) {
            (MELEE | BITE, _) => Actor::Melee(self.melee(fresh_melee(attack_type))),
            (_, Some(Actor::Melee(melee))) => Actor::Melee(self.melee(melee.clone())),
            (LEAP, _) | (_, Some(Actor::Leap(_))) => Actor::Leap(self.leap()?),
            (GUN, _) => Actor::Gun(self.gun(GunAttack::default())?),
            (_, Some(Actor::Gun(gun))) => Actor::Gun(self.gun(gun.clone())?),
            _ => return Ok(None),
        };
        Ok(Some(actor))
    }

    fn melee(&self, mut melee: MeleeAttack) -> MeleeAttack {
        if let Some(damage) = &self.damage_max_instance {
            melee.damage = damage.units();
        }
        melee.least_scale = self.min_mul.unwrap_or(0.0);
        melee.most_scale = self.max_mul.unwrap_or(DEFAULT_MELEE_MOST_SCALE);
        melee.move_cost = self.move_cost.unwrap_or(DEFAULT_MELEE_MOVE_COST);
        melee.accuracy = self.accuracy.filter(|accuracy| *accuracy >= 0);
        for (part, weight) in self.body_parts.iter().flatten() {
            add_or_replace_body_part(&mut melee.body_parts, part, *weight);
        }
        melee
            .effects
            .extend(self.effects.iter().flatten().map(AttackEffectJson::effect));
        if melee.no_infection_chance.is_some() {
            melee.no_infection_chance = Some(
                self.no_infection_chance
                    .unwrap_or(DEFAULT_NO_INFECTION_CHANCE),
            );
        }
        melee
    }

    fn leap(&self) -> Result<LeapAttack, String> {
        Ok(LeapAttack {
            most_range: self
                .max_range
                .ok_or_else(|| "a leap without max_range".to_owned())?,
            least_range: self.min_range.unwrap_or(DEFAULT_LEAP_LEAST_RANGE),
            without_target: self.allow_no_target.unwrap_or(false),
            move_cost: self.move_cost.unwrap_or(DEFAULT_LEAP_MOVE_COST),
            least_considered: self
                .min_consider_range
                .unwrap_or(DEFAULT_LEAP_LEAST_CONSIDERED),
            most_considered: self
                .max_consider_range
                .unwrap_or(DEFAULT_LEAP_MOST_CONSIDERED),
        })
    }

    fn gun(&self, mut gun: GunAttack) -> Result<GunAttack, String> {
        let replace = |into: &mut i32, value: Option<i32>| {
            if let Some(value) = value {
                *into = value;
            }
        };
        let switch = |into: &mut bool, value: Option<bool>| {
            if let Some(value) = value {
                *into = value;
            }
        };
        if let Some(gun_type) = &self.gun_type {
            gun.gun = ItemTypeId(gun_type.clone());
        }
        gun.ammunition_types.clear();
        let ammunition = match &self.ammo_type {
            Some(NamesJson::One(name)) => vec![name.clone()],
            Some(NamesJson::Many(names)) => names.clone(),
            None => Vec::new(),
        };
        for name in ammunition {
            let ammunition = ItemTypeId(name);
            if !gun.ammunition_types.contains(&ammunition) {
                gun.ammunition_types.push(ammunition);
            }
        }
        for (skill, level) in self.fake_skills.iter().flatten() {
            if let Some(known) = gun.skills.iter_mut().find(|(known, _)| known == skill) {
                known.1 = *level;
            } else {
                gun.skills.push((skill.clone(), *level));
            }
        }
        replace(&mut gun.strength, self.fake_strength);
        replace(&mut gun.dexterity, self.fake_dexterity);
        replace(&mut gun.intelligence, self.fake_intelligence);
        replace(&mut gun.perception, self.fake_perception);
        for GunRangeJson(least, most, mode) in self.ranges.iter().flatten() {
            if least > most {
                return Err("incomplete or invalid range specified".to_owned());
            }
            let known = gun
                .ranges
                .iter()
                .any(|range| range.least == *least && range.most == *most);
            if !known {
                gun.ranges.push(GunRange {
                    least: *least,
                    most: *most,
                    mode: mode.clone().unwrap_or_default(),
                });
            }
        }
        gun.ranges.sort_by_key(|range| (range.least, range.most));
        replace(&mut gun.move_cost, self.move_cost);
        gun.no_ammunition_sound = self
            .no_ammo_sound
            .clone()
            .unwrap_or_else(|| DEFAULT_NO_AMMUNITION_SOUND.to_owned());
        replace(&mut gun.targeting_cost, self.targeting_cost);
        switch(&mut gun.targets_player_first, self.require_targeting_player);
        switch(&mut gun.targets_npcs_first, self.require_targeting_npc);
        switch(
            &mut gun.targets_monsters_first,
            self.require_targeting_monster,
        );
        replace(&mut gun.targeting_timeout, self.targeting_timeout);
        replace(
            &mut gun.targeting_timeout_extend,
            self.targeting_timeout_extend,
        );
        gun.targeting_sound = self
            .targeting_sound
            .clone()
            .unwrap_or_else(|| DEFAULT_TARGETING_SOUND.to_owned());
        if let Some(volume) = &self.targeting_volume {
            gun.targeting_volume = volume.decibels()?;
        }
        replace(&mut gun.targeting_volume, self.targeting_volume_decibels);
        switch(&mut gun.laser_lock, self.laser_lock);
        switch(
            &mut gun.targets_moving_vehicles,
            self.target_moving_vehicles,
        );
        switch(&mut gun.needs_sunlight, self.require_sunlight);
        switch(&mut gun.no_critical_hits, self.no_crits);
        Ok(gun)
    }
}
