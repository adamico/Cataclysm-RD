use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::content::{
    DamageTypeId, DeathEffectId, DefenceId, EffectId, FactionId, ItemGroupId, ItemTypeId,
    MonsterGroupId, MonsterTypeId, SpecialAttackId,
};
use crate::effect_type::{EffectTypeJson, EffectTypes};
use crate::faction::{FactionJson, MonsterFactions};

const MONSTER: &str = "MONSTER";
const SPECIES: &str = "SPECIES";
const MONSTER_ATTACK: &str = "monster_attack";
const EFFECT_TYPE: &str = "effect_type";
const LIQUID: &str = "LIQUID";
const NORMAL_DEATH: &str = "NORMAL";
const INLINE_DEATH_DROPS: &str = "death drops";
const INLINE_WEAPON_DROPS: &str = "weapon drops";
const DEFAULT_VISION_DAY: i32 = 40;
const DEFAULT_VISION_NIGHT: i32 = 1;
const LEAST_HIT_POINTS: i32 = 1;
const DEFAULT_ATTACK_COST: i32 = 100;
const UNSET_ARMOUR: i32 = -1;
const STAB_ARMOUR_SHARE_OF_CUT: f64 = 0.8;
const ACID_ARMOUR_SHARE_OF_CUT: f64 = 0.5;
const NO_DEFENCE: &str = "NONE";
const MELEE: &str = "melee";
const BITE: &str = "bite";
const DEFAULT_MELEE_BASH: f32 = 9.0;
const DEFAULT_MELEE_MOST_SCALE: f32 = 1.0;
const DEFAULT_MELEE_MOVE_COST: i32 = 100;
const DEFAULT_NO_INFECTION_CHANCE: i32 = 14;
const BASH_DAMAGE: &str = "bash";
const CUT_DAMAGE: &str = "cut";
const STAB_DAMAGE: &str = "stab";
const BASHES: &str = "BASHES";
const BORES: &str = "BORES";
const DESTROYS: &str = "DESTROYS";
const BORING_BASH_SCALE: f64 = 15.0;
const DESTROYING_BASH_SCALE: f64 = 2.5;
const INDISTINCT_FOOTSTEPS: &str = "indistinct footsteps.";
const NO_BODY_PART: &str = "NUM_BP";
const DEFAULT_EFFECT_CHANCE: i32 = 100;
const NO_UPGRADE_TIME: i32 = -1;
const NO_BABY_COUNT: i32 = -1;

/// Why monster types could not be loaded from **Content**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SpecialAttack {
    pub(crate) id: SpecialAttackId,
    pub(crate) cooldown: i32,
    pub(crate) written_in_content: bool,
    pub(crate) melee: Option<MeleeAttack>,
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
pub(crate) struct DamageUnit {
    pub(crate) damage_type: DamageTypeId,
    pub(crate) amount: f32,
    pub(crate) armour_penetration: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeleeAttack {
    pub(crate) damage: Vec<DamageUnit>,
    pub(crate) least_scale: f32,
    pub(crate) most_scale: f32,
    pub(crate) move_cost: i32,
    pub(crate) accuracy: Option<i32>,
    pub(crate) body_parts: Vec<(String, f32)>,
    pub(crate) no_infection_chance: Option<i32>,
}

/// A monster type's facts, from **Content**: what every monster of the type
/// starts with and how it behaves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonsterType {
    pub(crate) id: MonsterTypeId,
    pub(crate) hit_points: i32,
    pub(crate) speed: i32,
    pub(crate) aggression: i32,
    pub(crate) morale: i32,
    pub(crate) vision_day: i32,
    pub(crate) vision_night: i32,
    pub(crate) flags: BTreeSet<String>,
    pub(crate) size: Size,
    pub(crate) species: Vec<SpeciesFacts>,
    pub(crate) special_attacks: Vec<SpecialAttack>,
    pub(crate) factions: Arc<MonsterFactions>,
    pub(crate) aggro_character: bool,
    pub(crate) melee: MeleeFacts,
    pub(crate) tracking_distance: i32,
    pub(crate) baby_monster: Option<MonsterTypeId>,
    pub(crate) bash_skill: i32,
    pub(crate) defence: Option<(DefenceId, i32)>,
    pub(crate) attack_effects: Vec<AttackEffect>,
    pub(crate) materials: Vec<String>,
    pub(crate) liquid: bool,
    pub(crate) fire_armour: i32,
    pub(crate) armour: InnateArmour,
    pub(crate) dodge: i32,
    pub(crate) regenerates: i32,
    pub(crate) regenerates_in_dark: bool,
    pub(crate) regeneration_modifiers: Vec<(EffectId, RegenerationModifier)>,
    pub(crate) triggers: Triggers,
    pub(crate) faction: FactionId,
    pub(crate) death_drops: Vec<ItemGroupId>,
    pub(crate) weapon_drops: Option<ItemGroupId>,
    pub(crate) death_effects: Vec<DeathEffectId>,
    pub(crate) effect_types: Arc<EffectTypes>,
    pub(crate) upgrade: Option<Upgrade>,
    pub(crate) reproduction: Option<Reproduction>,
    pub(crate) mating_seasons: Vec<String>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct InnateArmour {
    pub(crate) bash: i32,
    pub(crate) cut: i32,
    pub(crate) stab: i32,
    pub(crate) bullet: i32,
    pub(crate) acid: i32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct RegenerationModifier {
    pub(crate) base: f32,
    pub(crate) scaling: f32,
}

impl Eq for RegenerationModifier {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Triggers {
    pub(crate) anger: BTreeSet<String>,
    pub(crate) fear: BTreeSet<String>,
    pub(crate) placate: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MeleeFacts {
    pub(crate) skill: i32,
    pub(crate) dice: i32,
    pub(crate) sides: i32,
    pub(crate) attack_cost: i32,
    pub(crate) damage: Vec<DamageUnit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reproduction {
    pub(crate) baby_days: i32,
    pub(crate) baby_count: i32,
    pub(crate) baby: Baby,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Baby {
    Monster(MonsterTypeId),
    Egg(ItemTypeId),
}

impl Default for Baby {
    fn default() -> Self {
        Self::Egg(ItemTypeId(String::new()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Upgrade {
    pub(crate) half_life: i32,
    pub(crate) age_grow: i32,
    pub(crate) into: Option<MonsterTypeId>,
    pub(crate) into_group: Option<MonsterGroupId>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Size {
    #[default]
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
}

const TINY_MOST_MILLILITRES: i64 = 7_500;
const SMALL_MOST_MILLILITRES: i64 = 46_250;
const MEDIUM_MOST_MILLILITRES: i64 = 77_500;
const LARGE_MOST_MILLILITRES: i64 = 483_750;
const MILLILITRES_PER_LITRE: i64 = 1_000;

impl Size {
    fn of_volume(millilitres: i64) -> Self {
        if millilitres <= TINY_MOST_MILLILITRES {
            Self::Tiny
        } else if millilitres <= SMALL_MOST_MILLILITRES {
            Self::Small
        } else if millilitres <= MEDIUM_MOST_MILLILITRES {
            Self::Medium
        } else if millilitres <= LARGE_MOST_MILLILITRES {
            Self::Large
        } else {
            Self::Huge
        }
    }

    pub(crate) fn power_rating(self) -> f32 {
        match self {
            Self::Tiny => -1.0,
            Self::Small => 0.0,
            Self::Medium => 1.0,
            Self::Large => 2.0,
            Self::Huge => 3.0,
        }
    }

    pub(crate) fn footstep_volume_change(self) -> i32 {
        match self {
            Self::Tiny => -20,
            Self::Small => -10,
            Self::Medium => 0,
            Self::Large => 10,
            Self::Huge => 20,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpeciesFacts {
    pub(crate) id: String,
    pub(crate) footsteps: Vec<String>,
}

impl MonsterType {
    pub(crate) fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    pub(crate) fn in_species(&self, species: &str) -> bool {
        self.species.iter().any(|facts| facts.id == species)
    }

    pub(crate) fn has_anger_trigger(&self, trigger: &str) -> bool {
        self.triggers.anger.contains(trigger)
    }

    pub(crate) fn has_fear_trigger(&self, trigger: &str) -> bool {
        self.triggers.fear.contains(trigger)
    }

    pub(crate) fn has_placate_trigger(&self, trigger: &str) -> bool {
        self.triggers.placate.contains(trigger)
    }

    pub(crate) fn max_sight_range(&self) -> i32 {
        self.vision_day.max(self.vision_night)
    }

    pub(crate) fn species_in_own_order(&self) -> Vec<String> {
        self.species
            .iter()
            .map(|species| species.id.clone())
            .collect()
    }

    pub(crate) fn footsteps_in_species_order(&self, order: &[String]) -> Vec<&str> {
        order
            .iter()
            .filter_map(|id| self.species.iter().find(|species| &species.id == id))
            .flat_map(|species| species.footsteps.iter().map(String::as_str))
            .collect()
    }

    pub(crate) fn indistinct_footsteps() -> &'static str {
        INDISTINCT_FOOTSTEPS
    }

    pub(crate) fn made_of(&self, material: &str) -> bool {
        self.materials.iter().any(|made_of| made_of == material)
    }
}

/// Every monster type **Content** defines, by id.
#[derive(Clone, Debug, Default)]
pub struct MonsterTypes {
    by_id: HashMap<MonsterTypeId, MonsterType>,
}

impl MonsterTypes {
    /// Loads the monster types from BN's JSON `documents`: their `MONSTER`
    /// objects, with the `SPECIES` and `monster_attack` objects they name,
    /// the `MONSTER_FACTION` objects, and the `effect_type` objects of the
    /// effects a monster may have, which also say which effects a monster's
    /// description shows (`show_in_info`). Pass every document a monster
    /// type copies from, and the effects: a monster never gets an effect
    /// whose type no document defines, as BN refuses an unknown effect, and
    /// such an effect is not shown.
    ///
    /// # Errors
    ///
    /// When a document is not JSON, an object does not match its type, or a
    /// monster type copies from one no document defines, or from itself.
    pub fn load_json(documents: &[&str]) -> Result<Self, LoadError> {
        let monsters: Vec<MonsterJson> = objects(documents, MONSTER)?;
        let species: Vec<SpeciesJson> = objects(documents, SPECIES)?;
        let attacks: Vec<AttackJson> = objects(documents, MONSTER_ATTACK)?;
        let factions: Vec<FactionJson> = objects(documents, MonsterFactions::type_name())?;
        let effect_types = Arc::new(
            EffectTypes::of_json(objects::<EffectTypeJson>(documents, EFFECT_TYPE)?)
                .map_err(LoadError)?,
        );
        let catalogue = Catalogue {
            factions: Arc::new(MonsterFactions::of_json(&factions)),
            templates: monsters
                .iter()
                .filter_map(|monster| {
                    monster
                        .id
                        .as_ref()
                        .or(monster.abstract_id.as_ref())
                        .map(|key| (key.clone(), monster))
                })
                .collect(),
            species: species
                .into_iter()
                .map(|species| (species.id.clone(), species))
                .collect(),
            attacks: attacks
                .into_iter()
                .map(|attack| (attack.id.clone(), attack))
                .collect(),
        };
        let mut by_id = HashMap::new();
        for id in monsters.iter().filter_map(|monster| monster.id.as_ref()) {
            let mut monster_type = catalogue.finish(id, &catalogue.resolve(id)?);
            monster_type.effect_types = Arc::clone(&effect_types);
            by_id.insert(monster_type.id.clone(), monster_type);
        }
        Ok(Self { by_id })
    }

    /// The monster type `id`, if loaded.
    pub fn get(&self, id: &MonsterTypeId) -> Option<&MonsterType> {
        self.by_id.get(id)
    }
}

fn objects<T: serde::de::DeserializeOwned>(
    documents: &[&str],
    type_name: &str,
) -> Result<Vec<T>, LoadError> {
    content::objects_of_type(documents, type_name).map_err(|error| LoadError(error.to_string()))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    fn names(&self) -> Vec<String> {
        match self {
            Self::One(name) => vec![name.clone()],
            Self::Many(names) => names.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum SpecialAttackJson {
    Named(String, i32),
    Object(AttackObjectJson),
}

#[derive(Clone, Debug, Default, Deserialize)]
struct AttackObjectJson {
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    attack_type: Option<String>,
    cooldown: Option<i32>,
    #[serde(flatten)]
    melee: MeleeJson,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum UpgradesJson {
    Switch(bool),
    Object(UpgradeObjectJson),
}

#[derive(Clone, Debug, Default, Deserialize)]
struct UpgradeObjectJson {
    half_life: Option<i32>,
    age_grow: Option<i32>,
    into: Option<String>,
    into_group: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields are BN's JSON keys, which all start with baby"
)]
struct ReproductionJson {
    baby_timer: Option<i32>,
    baby_count: Option<i32>,
    baby_monster: Option<String>,
    baby_egg: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct AttackJson {
    id: String,
    attack_type: Option<String>,
    cooldown: Option<i32>,
    #[serde(flatten)]
    melee: MeleeJson,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct MeleeJson {
    damage_max_instance: Option<DamageJson>,
    min_mul: Option<f32>,
    max_mul: Option<f32>,
    move_cost: Option<i32>,
    accuracy: Option<i32>,
    body_parts: Option<Vec<(String, f32)>>,
    no_infection_chance: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum DamageJson {
    Units(Vec<DamageUnitJson>),
    Unit(DamageUnitJson),
}

#[derive(Clone, Debug, Deserialize)]
struct DamageUnitJson {
    damage_type: String,
    amount: Option<f32>,
    armor_penetration: Option<f32>,
}

impl DamageJson {
    fn units(&self) -> Vec<DamageUnit> {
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
            })
            .collect()
    }
}

fn default_melee_damage() -> Vec<DamageUnit> {
    [
        (BASH_DAMAGE, DEFAULT_MELEE_BASH),
        (CUT_DAMAGE, 0.0),
        (STAB_DAMAGE, 0.0),
    ]
    .iter()
    .map(|(damage_type, amount)| DamageUnit {
        damage_type: DamageTypeId((*damage_type).to_owned()),
        amount: *amount,
        armour_penetration: 0.0,
    })
    .collect()
}

impl MeleeJson {
    fn attack(&self, attack_type: &str) -> Option<MeleeAttack> {
        if attack_type != MELEE && attack_type != BITE {
            return None;
        }
        Some(MeleeAttack {
            damage: self
                .damage_max_instance
                .as_ref()
                .map_or_else(default_melee_damage, DamageJson::units),
            least_scale: self.min_mul.unwrap_or(0.0),
            most_scale: self.max_mul.unwrap_or(DEFAULT_MELEE_MOST_SCALE),
            move_cost: self.move_cost.unwrap_or(DEFAULT_MELEE_MOVE_COST),
            accuracy: self.accuracy.filter(|accuracy| *accuracy >= 0),
            body_parts: weighted_body_parts(self.body_parts.as_deref().unwrap_or_default()),
            no_infection_chance: (attack_type == BITE).then(|| {
                self.no_infection_chance
                    .unwrap_or(DEFAULT_NO_INFECTION_CHANCE)
            }),
        })
    }
}

fn weighted_body_parts(entries: &[(String, f32)]) -> Vec<(String, f32)> {
    let mut parts: Vec<(String, f32)> = Vec::new();
    for (part, weight) in entries.iter().filter(|(_, weight)| *weight >= 0.0) {
        if let Some(known) = parts.iter_mut().find(|(known, _)| known == part) {
            known.1 = *weight;
        } else {
            parts.push((part.clone(), *weight));
        }
    }
    parts
}

#[derive(Clone, Debug, Deserialize)]
struct AttackEffectJson {
    id: String,
    duration: Option<i32>,
    #[serde(rename = "affect_hit_bp")]
    on_the_part_hit: Option<bool>,
    #[serde(rename = "bp")]
    body_part: Option<String>,
    chance: Option<i32>,
}

impl AttackEffectJson {
    fn effect(&self) -> AttackEffect {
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
struct SpeciesJson {
    id: String,
    footsteps: Option<Vec<String>>,
    flags: Option<OneOrMany>,
    anger_triggers: Option<OneOrMany>,
    fear_triggers: Option<OneOrMany>,
    placate_triggers: Option<OneOrMany>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct NumbersJson {
    hp: Option<f64>,
    speed: Option<f64>,
    aggression: Option<f64>,
    morale: Option<f64>,
    vision_day: Option<f64>,
    vision_night: Option<f64>,
    melee_skill: Option<f64>,
    melee_dice: Option<f64>,
    melee_dice_sides: Option<f64>,
    dodge: Option<f64>,
    armor_bash: Option<f64>,
    armor_cut: Option<f64>,
    armor_stab: Option<f64>,
    armor_bullet: Option<f64>,
    armor_acid: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ListsJson {
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<Vec<SpecialAttackJson>>,
    regeneration_modifiers: Option<Vec<RegenerationModifierJson>>,
    death_drops: Option<DropsJson>,
    anger_triggers: Option<OneOrMany>,
    fear_triggers: Option<OneOrMany>,
    placate_triggers: Option<OneOrMany>,
    death_function: Option<OneOrMany>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct DeletedListsJson {
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<OneOrMany>,
    regeneration_modifiers: Option<OneOrMany>,
    anger_triggers: Option<OneOrMany>,
    fear_triggers: Option<OneOrMany>,
    placate_triggers: Option<OneOrMany>,
    death_function: Option<OneOrMany>,
}

#[derive(Clone, Debug, Deserialize)]
struct RegenerationModifierJson {
    effect: String,
    base_mod: Option<f32>,
    scaling_mod: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum DropsJson {
    Named(String),
    Inline(IgnoredAny),
}

impl DropsJson {
    fn group(&self, owner: &str, what: &str) -> ItemGroupId {
        match self {
            Self::Named(name) => ItemGroupId(name.clone()),
            Self::Inline(_) => ItemGroupId(format!("{owner} {what}")),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct OnDeathJson {
    death_function: Option<OneOrMany>,
    #[serde(rename = "spawn_mon")]
    spawned_monster: Option<String>,
    #[serde(rename = "spawn_mon_near")]
    spawned_monsters_near: Option<IgnoredAny>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct MonsterJson {
    id: Option<String>,
    #[serde(rename = "abstract")]
    abstract_id: Option<String>,
    #[serde(rename = "copy-from")]
    copy_from: Option<String>,
    hp: Option<i32>,
    speed: Option<i32>,
    aggression: Option<i32>,
    morale: Option<i32>,
    vision_day: Option<i32>,
    vision_night: Option<i32>,
    melee_skill: Option<i32>,
    melee_dice: Option<i32>,
    melee_dice_sides: Option<i32>,
    melee_cut: Option<i32>,
    melee_damage: Option<DamageJson>,
    attack_cost: Option<i32>,
    tracking_distance: Option<i32>,
    bash_skill: Option<i32>,
    aggro_character: Option<bool>,
    reproduction: Option<ReproductionJson>,
    special_when_hit: Option<(String, i32)>,
    attack_effs: Option<Vec<AttackEffectJson>>,
    volume: Option<String>,
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<Vec<SpecialAttackJson>>,
    material: Option<OneOrMany>,
    phase: Option<String>,
    armor_fire: Option<f64>,
    dodge: Option<i32>,
    armor_bash: Option<i32>,
    armor_cut: Option<i32>,
    armor_stab: Option<i32>,
    armor_bullet: Option<i32>,
    armor_acid: Option<i32>,
    regenerates: Option<i32>,
    regenerates_in_dark: Option<bool>,
    regeneration_modifiers: Option<Vec<RegenerationModifierJson>>,
    anger_triggers: Option<OneOrMany>,
    fear_triggers: Option<OneOrMany>,
    placate_triggers: Option<OneOrMany>,
    default_faction: Option<String>,
    death_drops: Option<DropsJson>,
    monster_weapon: Option<DropsJson>,
    death_function: Option<OneOrMany>,
    on_death: Option<OnDeathJson>,
    upgrades: Option<UpgradesJson>,
    baby_flags: Option<Vec<String>>,
    relative: Option<NumbersJson>,
    proportional: Option<NumbersJson>,
    extend: Option<ListsJson>,
    delete: Option<DeletedListsJson>,
}

#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags of a monster type's JSON, each its own setting"
)]
struct Resolved {
    hit_points: i32,
    speed: i32,
    aggression: i32,
    morale: i32,
    vision_day: i32,
    vision_night: i32,
    melee_skill: i32,
    melee_dice: i32,
    melee_sides: i32,
    melee_damage: Vec<DamageUnit>,
    attack_cost: i32,
    tracking_distance: i32,
    bash_skill: Option<i32>,
    faction: String,
    triggers: Triggers,
    aggro_character: bool,
    defence: Option<(DefenceId, i32)>,
    attack_effects: Vec<AttackEffect>,
    volume_millilitres: i64,
    flags: BTreeSet<String>,
    species: BTreeSet<String>,
    special_attacks: BTreeMap<String, SpecialAttack>,
    materials: Vec<String>,
    liquid: bool,
    fire_armour: f64,
    dodge: i32,
    armour: InnateArmour,
    regenerates: i32,
    regenerates_in_dark: bool,
    regeneration_modifiers: BTreeMap<String, RegenerationModifier>,
    death_drops: Vec<ItemGroupId>,
    weapon_drops: Option<ItemGroupId>,
    death_effects: Vec<String>,
    spawns_on_death: bool,
    upgrade: Option<Upgrade>,
    baby_days: Option<i32>,
    baby_count: i32,
    baby_monster: String,
    baby_egg: String,
    baby_flags: Vec<String>,
}

impl Default for Resolved {
    fn default() -> Self {
        Self {
            hit_points: 0,
            speed: 0,
            aggression: 0,
            morale: 0,
            vision_day: DEFAULT_VISION_DAY,
            vision_night: DEFAULT_VISION_NIGHT,
            melee_skill: 0,
            melee_dice: 0,
            melee_sides: 0,
            melee_damage: Vec::new(),
            attack_cost: DEFAULT_ATTACK_COST,
            tracking_distance: 0,
            bash_skill: None,
            faction: String::new(),
            triggers: Triggers::default(),
            aggro_character: true,
            defence: Some((DefenceId(NO_DEFENCE.to_owned()), 0)),
            attack_effects: Vec::new(),
            volume_millilitres: 0,
            flags: BTreeSet::new(),
            species: BTreeSet::new(),
            special_attacks: BTreeMap::new(),
            materials: Vec::new(),
            liquid: false,
            fire_armour: 0.0,
            dodge: 0,
            armour: InnateArmour {
                bash: UNSET_ARMOUR,
                cut: UNSET_ARMOUR,
                stab: UNSET_ARMOUR,
                bullet: UNSET_ARMOUR,
                acid: UNSET_ARMOUR,
            },
            regenerates: 0,
            regenerates_in_dark: false,
            regeneration_modifiers: BTreeMap::new(),
            death_drops: Vec::new(),
            weapon_drops: None,
            death_effects: Vec::new(),
            spawns_on_death: false,
            upgrade: None,
            baby_days: None,
            baby_count: NO_BABY_COUNT,
            baby_monster: String::new(),
            baby_egg: String::new(),
            baby_flags: Vec::new(),
        }
    }
}

impl Resolved {
    fn baby(&self) -> Baby {
        if self.baby_monster.is_empty() {
            Baby::Egg(ItemTypeId(self.baby_egg.clone()))
        } else {
            Baby::Monster(MonsterTypeId(self.baby_monster.clone()))
        }
    }
}

struct Catalogue<'json> {
    factions: Arc<MonsterFactions>,
    templates: HashMap<String, &'json MonsterJson>,
    species: HashMap<String, SpeciesJson>,
    attacks: HashMap<String, AttackJson>,
}

impl<'json> Catalogue<'json> {
    fn resolve(&self, key: &str) -> Result<Resolved, LoadError> {
        let mut resolved = Resolved::default();
        for object in self.copy_from_chain(key)?.iter().rev() {
            self.apply(object, &mut resolved)?;
        }
        Ok(resolved)
    }

    fn copy_from_chain(&self, key: &str) -> Result<Vec<&'json MonsterJson>, LoadError> {
        let mut keys: Vec<&str> = Vec::new();
        let mut chain = Vec::new();
        let mut next = Some(key);
        while let Some(current) = next {
            if keys.contains(&current) {
                return Err(LoadError(format!("{key}: copy-from loops")));
            }
            let object = *self
                .templates
                .get(current)
                .ok_or_else(|| LoadError(format!("unknown monster type {current}")))?;
            keys.push(current);
            chain.push(object);
            next = object.copy_from.as_deref();
        }
        Ok(chain)
    }

    fn apply(&self, object: &MonsterJson, resolved: &mut Resolved) -> Result<(), LoadError> {
        if let Some(volume) = &object.volume {
            resolved.volume_millilitres = millilitres(volume)?;
        }
        apply_numbers(object, resolved);
        apply_behaviour(object, resolved);
        if let Some(flags) = &object.flags {
            resolved.flags = flags.names().into_iter().collect();
        }
        if let Some(species) = &object.species {
            resolved.species = species.names().into_iter().collect();
        }
        apply_upgrades(object.upgrades.as_ref(), &mut resolved.upgrade);
        if let Some(reproduction) = &object.reproduction {
            apply_reproduction(reproduction, resolved);
        }
        if let Some(baby_flags) = &object.baby_flags {
            resolved.baby_flags.clone_from(baby_flags);
        }
        if let Some(attacks) = &object.special_attacks {
            resolved.special_attacks.clear();
            self.add_attacks(attacks, &mut resolved.special_attacks)?;
        }
        if let Some(extend) = &object.extend {
            if let Some(flags) = &extend.flags {
                resolved.flags.extend(flags.names());
            }
            if let Some(species) = &extend.species {
                resolved.species.extend(species.names());
            }
            if let Some(attacks) = &extend.special_attacks {
                self.add_attacks(attacks, &mut resolved.special_attacks)?;
            }
        }
        self.apply_dying(object, resolved);
        if let Some(delete) = &object.delete {
            for modifier in delete
                .regeneration_modifiers
                .iter()
                .flat_map(OneOrMany::names)
            {
                resolved.regeneration_modifiers.remove(&modifier);
            }
            for flag in delete.flags.iter().flat_map(OneOrMany::names) {
                resolved.flags.remove(&flag);
            }
            for species in delete.species.iter().flat_map(OneOrMany::names) {
                resolved.species.remove(&species);
            }
            for attack in delete.special_attacks.iter().flat_map(OneOrMany::names) {
                resolved.special_attacks.remove(&attack);
            }
        }
        Ok(())
    }

    #[expect(
        clippy::unused_self,
        reason = "applied with the other parts of an object, from the same catalogue"
    )]
    fn apply_dying(&self, object: &MonsterJson, resolved: &mut Resolved) {
        let owner = object
            .id
            .as_deref()
            .or(object.abstract_id.as_deref())
            .unwrap_or_default();
        if let Some(materials) = &object.material {
            resolved.materials = materials.names();
        }
        if let Some(phase) = &object.phase {
            resolved.liquid = phase == LIQUID;
        }
        if let Some(fire_armour) = object.armor_fire {
            resolved.fire_armour = fire_armour;
        }
        if let Some(faction) = &object.default_faction {
            resolved.faction.clone_from(faction);
        }
        if let Some(regenerates) = object.regenerates {
            resolved.regenerates = regenerates;
        }
        if let Some(in_dark) = object.regenerates_in_dark {
            resolved.regenerates_in_dark = in_dark;
        }
        let extend = object.extend.clone().unwrap_or_default();
        let delete = object.delete.clone().unwrap_or_default();
        let triggers = [
            (
                &object.anger_triggers,
                &extend.anger_triggers,
                &delete.anger_triggers,
                &mut resolved.triggers.anger,
            ),
            (
                &object.fear_triggers,
                &extend.fear_triggers,
                &delete.fear_triggers,
                &mut resolved.triggers.fear,
            ),
            (
                &object.placate_triggers,
                &extend.placate_triggers,
                &delete.placate_triggers,
                &mut resolved.triggers.placate,
            ),
        ];
        for (given, extended, deleted, triggers) in triggers {
            if let Some(given) = given {
                *triggers = given.names().into_iter().collect();
            }
            triggers.extend(extended.iter().flat_map(OneOrMany::names));
            for trigger in deleted.iter().flat_map(OneOrMany::names) {
                triggers.remove(&trigger);
            }
        }
        if let Some(modifiers) = &object.regeneration_modifiers {
            resolved.regeneration_modifiers.clear();
            add_regeneration_modifiers(modifiers, &mut resolved.regeneration_modifiers);
        } else if let Some(modifiers) = &extend.regeneration_modifiers {
            add_regeneration_modifiers(modifiers, &mut resolved.regeneration_modifiers);
        }
        if let Some(weapon) = &object.monster_weapon {
            resolved.weapon_drops = Some(weapon.group(owner, INLINE_WEAPON_DROPS));
        }
        if let Some(drops) = &object.death_drops {
            resolved.death_drops = vec![drops.group(owner, INLINE_DEATH_DROPS)];
        }
        if let Some(drops) = &extend.death_drops {
            resolved
                .death_drops
                .push(drops.group(owner, INLINE_DEATH_DROPS));
        }
        let death_functions = match &object.on_death {
            Some(on_death) => {
                if on_death.spawned_monster.is_some() || on_death.spawned_monsters_near.is_some() {
                    resolved.spawns_on_death = true;
                }
                on_death.death_function.as_ref()
            }
            None => object.death_function.as_ref(),
        };
        if let Some(death_functions) = death_functions {
            resolved.death_effects = death_functions.names();
        }
        resolved
            .death_effects
            .extend(extend.death_function.iter().flat_map(OneOrMany::names));
        for deleted in delete.death_function.iter().flat_map(OneOrMany::names) {
            resolved.death_effects.retain(|effect| *effect != deleted);
        }
        if resolved.death_effects.is_empty() && !resolved.spawns_on_death {
            resolved.death_effects = vec![NORMAL_DEATH.to_owned()];
        }
    }

    fn add_attacks(
        &self,
        attacks: &[SpecialAttackJson],
        into: &mut BTreeMap<String, SpecialAttack>,
    ) -> Result<(), LoadError> {
        for attack in attacks {
            let special = self.special_attack(attack)?;
            into.insert(special.id.0.clone(), special);
        }
        Ok(())
    }

    fn special_attack(&self, attack: &SpecialAttackJson) -> Result<SpecialAttack, LoadError> {
        match attack {
            SpecialAttackJson::Named(name, cooldown) => Ok(SpecialAttack {
                id: SpecialAttackId(name.clone()),
                cooldown: *cooldown,
                written_in_content: self.attacks.contains_key(name),
                melee: self.attacks.get(name).and_then(AttackJson::melee),
            }),
            SpecialAttackJson::Object(object) => {
                let kind = object.kind.as_deref().unwrap_or(MONSTER_ATTACK);
                let attack_type = object.attack_type.as_deref().unwrap_or(kind);
                if attack_type != MONSTER_ATTACK {
                    let id = object.id.as_deref().unwrap_or(kind);
                    return Ok(SpecialAttack {
                        id: SpecialAttackId(id.to_owned()),
                        cooldown: object.cooldown.unwrap_or(0),
                        written_in_content: true,
                        melee: object.melee.attack(attack_type),
                    });
                }
                let id = object
                    .id
                    .as_deref()
                    .ok_or_else(|| LoadError("a special attack without id".to_owned()))?;
                let defined = self.attacks.get(id);
                Ok(SpecialAttack {
                    id: SpecialAttackId(id.to_owned()),
                    cooldown: object
                        .cooldown
                        .or_else(|| defined.and_then(|attack| attack.cooldown))
                        .unwrap_or(0),
                    written_in_content: defined.is_some(),
                    melee: defined.and_then(AttackJson::melee),
                })
            }
        }
    }

    fn finish(&self, id: &str, resolved: &Resolved) -> MonsterType {
        let mut flags = resolved.flags.clone();
        let mut triggers = resolved.triggers.clone();
        let mut species_facts = Vec::new();
        for species in resolved
            .species
            .iter()
            .filter_map(|species_id| self.species.get(species_id))
        {
            species_facts.push(SpeciesFacts {
                id: species.id.clone(),
                footsteps: species.footsteps.clone().unwrap_or_default(),
            });
            flags.extend(species.flags.iter().flat_map(OneOrMany::names));
            for (species_triggers, into) in [
                (&species.anger_triggers, &mut triggers.anger),
                (&species.fear_triggers, &mut triggers.fear),
                (&species.placate_triggers, &mut triggers.placate),
            ] {
                into.extend(species_triggers.iter().flat_map(OneOrMany::names));
            }
        }
        MonsterType {
            faction: FactionId(resolved.faction.clone()),
            factions: Arc::clone(&self.factions),
            triggers,
            aggro_character: resolved.aggro_character,
            melee: MeleeFacts {
                skill: resolved.melee_skill,
                dice: resolved.melee_dice,
                sides: resolved.melee_sides,
                attack_cost: resolved.attack_cost,
                damage: resolved.melee_damage.clone(),
            },
            tracking_distance: resolved.tracking_distance,
            baby_monster: (!resolved.baby_monster.is_empty())
                .then(|| MonsterTypeId(resolved.baby_monster.clone())),
            bash_skill: resolved
                .bash_skill
                .unwrap_or_else(|| bash_skill_of(resolved, &flags)),
            defence: resolved.defence.clone(),
            attack_effects: resolved.attack_effects.clone(),
            id: MonsterTypeId(id.to_owned()),
            hit_points: resolved.hit_points.max(LEAST_HIT_POINTS),
            speed: resolved.speed,
            aggression: resolved.aggression,
            morale: resolved.morale,
            vision_day: resolved.vision_day,
            vision_night: resolved.vision_night,
            flags,
            size: Size::of_volume(resolved.volume_millilitres),
            species: species_facts,
            special_attacks: resolved.special_attacks.values().cloned().collect(),
            materials: resolved.materials.clone(),
            liquid: resolved.liquid,
            fire_armour: fire_armour(resolved.fire_armour),
            armour: innate_armour(resolved.armour),
            dodge: resolved.dodge,
            regenerates: resolved.regenerates,
            regenerates_in_dark: resolved.regenerates_in_dark,
            regeneration_modifiers: resolved
                .regeneration_modifiers
                .iter()
                .map(|(effect, modifier)| (EffectId(effect.clone()), *modifier))
                .collect(),
            death_drops: resolved.death_drops.clone(),
            weapon_drops: resolved.weapon_drops.clone(),
            death_effects: resolved
                .death_effects
                .iter()
                .map(|effect| DeathEffectId(effect.clone()))
                .collect(),
            effect_types: Arc::default(),
            upgrade: resolved.upgrade.clone(),
            reproduction: resolved
                .baby_days
                .filter(|days| *days > 0)
                .map(|baby_days| Reproduction {
                    baby_days,
                    baby_count: resolved.baby_count,
                    baby: resolved.baby(),
                }),
            mating_seasons: resolved.baby_flags.clone(),
        }
    }
}

fn apply_reproduction(reproduction: &ReproductionJson, resolved: &mut Resolved) {
    if let Some(days) = reproduction.baby_timer {
        resolved.baby_days = Some(days);
    }
    if let Some(count) = reproduction.baby_count {
        resolved.baby_count = count;
    }
    if let Some(baby) = &reproduction.baby_monster {
        resolved.baby_monster.clone_from(baby);
    }
    if let Some(egg) = &reproduction.baby_egg {
        resolved.baby_egg.clone_from(egg);
    }
}

fn apply_upgrades(upgrades: Option<&UpgradesJson>, upgrade: &mut Option<Upgrade>) {
    match upgrades {
        None | Some(UpgradesJson::Switch(true)) => {}
        Some(UpgradesJson::Switch(false)) => *upgrade = None,
        Some(UpgradesJson::Object(object)) => {
            let upgrade = upgrade.get_or_insert_with(Upgrade::never_timed);
            if let Some(half_life) = object.half_life {
                upgrade.half_life = half_life;
            }
            if let Some(age_grow) = object.age_grow {
                upgrade.age_grow = age_grow;
            }
            if let Some(into) = &object.into {
                upgrade.into = Some(MonsterTypeId(into.clone()));
            }
            if let Some(into_group) = &object.into_group {
                upgrade.into_group = Some(MonsterGroupId(into_group.clone()));
            }
        }
    }
}

impl Upgrade {
    fn never_timed() -> Self {
        Self {
            half_life: NO_UPGRADE_TIME,
            age_grow: NO_UPGRADE_TIME,
            into: None,
            into_group: None,
        }
    }
}

impl AttackJson {
    fn melee(&self) -> Option<MeleeAttack> {
        self.melee
            .attack(self.attack_type.as_deref().unwrap_or(MONSTER_ATTACK))
    }
}

fn apply_numbers(object: &MonsterJson, resolved: &mut Resolved) {
    let relative = object.relative.clone().unwrap_or_default();
    let proportional = object.proportional.clone().unwrap_or_default();
    let numbers = [
        (
            &mut resolved.hit_points,
            object.hp,
            relative.hp,
            proportional.hp,
        ),
        (
            &mut resolved.speed,
            object.speed,
            relative.speed,
            proportional.speed,
        ),
        (
            &mut resolved.aggression,
            object.aggression,
            relative.aggression,
            proportional.aggression,
        ),
        (
            &mut resolved.morale,
            object.morale,
            relative.morale,
            proportional.morale,
        ),
        (
            &mut resolved.vision_day,
            object.vision_day,
            relative.vision_day,
            proportional.vision_day,
        ),
        (
            &mut resolved.vision_night,
            object.vision_night,
            relative.vision_night,
            proportional.vision_night,
        ),
        (
            &mut resolved.melee_skill,
            object.melee_skill,
            relative.melee_skill,
            proportional.melee_skill,
        ),
        (
            &mut resolved.melee_dice,
            object.melee_dice,
            relative.melee_dice,
            proportional.melee_dice,
        ),
        (
            &mut resolved.melee_sides,
            object.melee_dice_sides,
            relative.melee_dice_sides,
            proportional.melee_dice_sides,
        ),
        (
            &mut resolved.dodge,
            object.dodge,
            relative.dodge,
            proportional.dodge,
        ),
        (
            &mut resolved.armour.bash,
            object.armor_bash,
            relative.armor_bash,
            proportional.armor_bash,
        ),
        (
            &mut resolved.armour.cut,
            object.armor_cut,
            relative.armor_cut,
            proportional.armor_cut,
        ),
        (
            &mut resolved.armour.stab,
            object.armor_stab,
            relative.armor_stab,
            proportional.armor_stab,
        ),
        (
            &mut resolved.armour.bullet,
            object.armor_bullet,
            relative.armor_bullet,
            proportional.armor_bullet,
        ),
        (
            &mut resolved.armour.acid,
            object.armor_acid,
            relative.armor_acid,
            proportional.armor_acid,
        ),
    ];
    for (value, assigned, added, scaled) in numbers {
        *value = assign(*value, assigned, added, scaled);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps a monster type's innate armour as an int"
)]
fn innate_armour(given: InnateArmour) -> InnateArmour {
    let cut = given.cut.max(0);
    let derived = |armour: i32, share: f64| {
        if armour < 0 {
            (f64::from(cut) * share) as i32
        } else {
            armour
        }
    };
    InnateArmour {
        bash: given.bash.max(0),
        cut,
        stab: derived(given.stab, STAB_ARMOUR_SHARE_OF_CUT),
        bullet: given.bullet.max(0),
        acid: derived(given.acid, ACID_ARMOUR_SHARE_OF_CUT),
    }
}

fn apply_behaviour(object: &MonsterJson, resolved: &mut Resolved) {
    let replace = |into: &mut i32, value: Option<i32>| {
        if let Some(value) = value {
            *into = value;
        }
    };
    replace(&mut resolved.attack_cost, object.attack_cost);
    replace(&mut resolved.tracking_distance, object.tracking_distance);
    if let Some(bash_skill) = object.bash_skill {
        resolved.bash_skill = Some(bash_skill);
    }
    if let Some(damage) = &object.melee_damage {
        resolved.melee_damage = damage.units();
    }
    if let Some(cut_bonus) = object.melee_cut {
        add_cut_bonus(&mut resolved.melee_damage, cut_bonus);
    }
    if let Some(aggro_character) = object.aggro_character {
        resolved.aggro_character = aggro_character;
    }
    if let Some((defence, chance)) = &object.special_when_hit {
        resolved.defence = Some((DefenceId(defence.clone()), *chance));
    }
    if let Some(effects) = &object.attack_effs {
        resolved.attack_effects = effects.iter().map(AttackEffectJson::effect).collect();
    }
}

fn add_cut_bonus(damage: &mut Vec<DamageUnit>, cut_bonus: i32) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "BN adds the int bonus to a float amount"
    )]
    let bonus = cut_bonus as f32;
    add_damage(damage, CUT_DAMAGE, bonus);
}

pub(crate) fn add_damage(units: &mut Vec<DamageUnit>, damage_type: &str, amount: f32) {
    if let Some(unit) = units
        .iter_mut()
        .find(|unit| unit.damage_type.0 == damage_type)
    {
        unit.amount += amount;
        return;
    }
    units.push(DamageUnit {
        damage_type: DamageTypeId(damage_type.to_owned()),
        amount,
        armour_penetration: 0.0,
    });
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN scales an int bash skill by a float and keeps the int"
)]
fn bash_skill_of(resolved: &Resolved, flags: &BTreeSet<String>) -> i32 {
    let most = resolved.melee_dice * resolved.melee_sides;
    if flags.contains(BORES) {
        (f64::from(most) * BORING_BASH_SCALE) as i32
    } else if flags.contains(DESTROYS) {
        (f64::from(most) * DESTROYING_BASH_SCALE) as i32
    } else if flags.contains(BASHES) {
        most
    } else {
        0
    }
}

fn add_regeneration_modifiers(
    modifiers: &[RegenerationModifierJson],
    into: &mut BTreeMap<String, RegenerationModifier>,
) {
    for modifier in modifiers {
        into.insert(
            modifier.effect.clone(),
            RegenerationModifier {
                base: modifier.base_mod.unwrap_or(0.0),
                scaling: modifier.scaling_mod.unwrap_or(0.0),
            },
        );
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN reads a monster's armour against heat as an int"
)]
fn fire_armour(armour: f64) -> i32 {
    (armour as i32).max(0)
}

fn millilitres(volume: &str) -> Result<i64, LoadError> {
    let invalid = || LoadError(format!("not a volume: {volume}"));
    let words: Vec<&str> = volume.split_whitespace().collect();
    if words.is_empty() {
        return Err(invalid());
    }
    let mut total = 0;
    for pair in words.chunks(2) {
        let (Some(amount), Some(unit)) = (pair.first(), pair.get(1)) else {
            return Err(invalid());
        };
        let amount: i64 = amount.parse().map_err(|_| invalid())?;
        total += match *unit {
            "ml" => amount,
            "L" => amount * MILLILITRES_PER_LITRE,
            _ => return Err(invalid()),
        };
    }
    Ok(total)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN assigns a scaled int back to an int, truncating"
)]
fn assign(value: i32, assigned: Option<i32>, added: Option<f64>, scaled: Option<f64>) -> i32 {
    if let Some(added) = added {
        return value + added as i32;
    }
    if let Some(scaled) = scaled {
        return (f64::from(value) * scaled) as i32;
    }
    assigned.unwrap_or(value)
}
