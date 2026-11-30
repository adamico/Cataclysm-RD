use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Deserialize;

use crate::content::{MonsterGroupId, MonsterTypeId, SpecialAttackId};

const MONSTER: &str = "MONSTER";
const SPECIES: &str = "SPECIES";
const MONSTER_ATTACK: &str = "monster_attack";
const DEFAULT_VISION_DAY: i32 = 40;
const DEFAULT_VISION_NIGHT: i32 = 1;
const LEAST_HIT_POINTS: i32 = 1;
const INDISTINCT_FOOTSTEPS: &str = "indistinct footsteps.";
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpecialAttack {
    pub(crate) id: SpecialAttackId,
    pub(crate) cooldown: i32,
    pub(crate) written_in_content: bool,
}

/// A monster type's facts, from **Content**: what every monster of the type
/// starts with and how it behaves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    pub(crate) upgrade: Option<Upgrade>,
    pub(crate) regenerates: i32,
    pub(crate) materials: Vec<String>,
    pub(crate) reproduction: Option<Reproduction>,
    pub(crate) mating_seasons: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reproduction {
    pub(crate) baby_days: i32,
    pub(crate) baby_count: i32,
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

    pub(crate) fn is_made_of(&self, material: &str) -> bool {
        self.materials.iter().any(|made_of| made_of == material)
    }

    pub(crate) fn has_species(&self, species: &str) -> bool {
        self.species.iter().any(|facts| facts.id == species)
    }
}

/// Every monster type **Content** defines, by id.
#[derive(Clone, Debug, Default)]
pub struct MonsterTypes {
    by_id: HashMap<MonsterTypeId, MonsterType>,
}

impl MonsterTypes {
    /// Loads the monster types from BN's JSON `documents`: their `MONSTER`
    /// objects, with the `SPECIES` and `monster_attack` objects they name.
    /// Pass every document a monster type copies from.
    ///
    /// # Errors
    ///
    /// When a document is not JSON, an object does not match its type, or a
    /// monster type copies from one no document defines, or from itself.
    pub fn load_json(documents: &[&str]) -> Result<Self, LoadError> {
        let monsters: Vec<MonsterJson> = objects(documents, MONSTER)?;
        let species: Vec<SpeciesJson> = objects(documents, SPECIES)?;
        let attacks: Vec<AttackJson> = objects(documents, MONSTER_ATTACK)?;
        let catalogue = Catalogue {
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
            let monster_type = catalogue.finish(id, &catalogue.resolve(id)?);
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
struct ReproductionJson {
    baby_timer: Option<i32>,
    baby_count: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
struct AttackJson {
    id: String,
    cooldown: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
struct SpeciesJson {
    id: String,
    footsteps: Option<Vec<String>>,
    flags: Option<OneOrMany>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct NumbersJson {
    hp: Option<f64>,
    speed: Option<f64>,
    aggression: Option<f64>,
    morale: Option<f64>,
    vision_day: Option<f64>,
    vision_night: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ListsJson {
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<Vec<SpecialAttackJson>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct DeletedListsJson {
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<OneOrMany>,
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
    volume: Option<String>,
    flags: Option<OneOrMany>,
    species: Option<OneOrMany>,
    special_attacks: Option<Vec<SpecialAttackJson>>,
    upgrades: Option<UpgradesJson>,
    regenerates: Option<i32>,
    material: Option<OneOrMany>,
    reproduction: Option<ReproductionJson>,
    baby_flags: Option<Vec<String>>,
    relative: Option<NumbersJson>,
    proportional: Option<NumbersJson>,
    extend: Option<ListsJson>,
    delete: Option<DeletedListsJson>,
}

#[derive(Clone, Debug)]
struct Resolved {
    hit_points: i32,
    speed: i32,
    aggression: i32,
    morale: i32,
    vision_day: i32,
    vision_night: i32,
    volume_millilitres: i64,
    flags: BTreeSet<String>,
    species: BTreeSet<String>,
    special_attacks: BTreeMap<String, SpecialAttack>,
    upgrade: Option<Upgrade>,
    regenerates: i32,
    materials: Vec<String>,
    baby_days: Option<i32>,
    baby_count: i32,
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
            volume_millilitres: 0,
            flags: BTreeSet::new(),
            species: BTreeSet::new(),
            special_attacks: BTreeMap::new(),
            upgrade: None,
            regenerates: 0,
            materials: Vec::new(),
            baby_days: None,
            baby_count: NO_BABY_COUNT,
            baby_flags: Vec::new(),
        }
    }
}

struct Catalogue<'json> {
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
        ];
        for (value, assigned, added, scaled) in numbers {
            *value = assign(*value, assigned, added, scaled);
        }
        if let Some(flags) = &object.flags {
            resolved.flags = flags.names().into_iter().collect();
        }
        if let Some(species) = &object.species {
            resolved.species = species.names().into_iter().collect();
        }
        apply_upgrades(object.upgrades.as_ref(), &mut resolved.upgrade);
        if let Some(regenerates) = object.regenerates {
            resolved.regenerates = regenerates;
        }
        if let Some(materials) = &object.material {
            resolved.materials = materials.names();
        }
        if let Some(reproduction) = &object.reproduction {
            if let Some(days) = reproduction.baby_timer {
                resolved.baby_days = Some(days);
            }
            if let Some(count) = reproduction.baby_count {
                resolved.baby_count = count;
            }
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
        if let Some(delete) = &object.delete {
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
                })
            }
        }
    }

    fn finish(&self, id: &str, resolved: &Resolved) -> MonsterType {
        let mut flags = resolved.flags.clone();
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
        }
        MonsterType {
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
            upgrade: resolved.upgrade.clone(),
            regenerates: resolved.regenerates,
            materials: resolved.materials.clone(),
            reproduction: resolved
                .baby_days
                .filter(|days| *days > 0)
                .map(|baby_days| Reproduction {
                    baby_days,
                    baby_count: resolved.baby_count,
                }),
            mating_seasons: resolved.baby_flags.clone(),
        }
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
