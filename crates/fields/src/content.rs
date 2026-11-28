use std::borrow::Cow;

use content::IntIds;
use serde::Deserialize;

/// A duration of **Time**, in turns (one turn is one second).
pub type Turns = i32;
/// One second, in turns.
pub const SECONDS: Turns = 1;
/// One minute, in turns.
pub const MINUTES: Turns = 60;
/// One hour, in turns.
pub const HOURS: Turns = 3600;
/// One day, in turns.
pub const DAYS: Turns = 86400;

/// A field type's int id: its place in load order. A tile's entries are kept
/// in this order, which is the order rules run (and draw) in. Id 0 is the
/// null type, which means "no field".
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FieldTypeId(pub u16);

impl FieldTypeId {
    /// The null type: no field.
    pub const NULL: FieldTypeId = FieldTypeId(0);
    /// Whether this is a real field type, anything but the null type.
    pub fn is_some(self) -> bool {
        self.0 != 0
    }
}

/// The phase of matter a field type is in.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// No phase given.
    Null,
    /// A solid, such as ash or webs.
    Solid,
    /// A liquid, such as blood or acid.
    Liquid,
    /// A gas, which spreads.
    Gas,
    /// A plasma.
    Plasma,
}

/// What adding a field to a tile that already has one of the same type does.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StackingType {
    /// The intensities add up.
    Intensity,
    /// The existing entry gets younger.
    Duration,
}

/// A body part, by its **Content** id, such as the torso or the eyes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BodyPartId(pub Cow<'static, str>);

/// A character's trait or mutation, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraitId(pub Cow<'static, str>);

/// A bionic, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BionicId(pub Cow<'static, str>);

/// A monster group, by its **Content** id.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonsterGroupId(pub String);

/// How a message to the player reads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MessageType {
    /// Good news.
    Good,
    /// Bad news.
    Bad,
    /// Both.
    Mixed,
    /// A warning.
    Warning,
    /// Information.
    Info,
    /// Neither good nor bad.
    Neutral,
}

/// How a creature's place in or around a vehicle shields it from a
/// [`FieldEffect`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct VehicleShelter {
    /// Whether a creature there is immune to the effect.
    pub immune: bool,
    /// The one-in chance of applying the effect to a creature there.
    pub chance: i32,
}

/// An effect a field puts on a **Creature** standing in it.
#[derive(Clone, Debug)]
pub struct FieldEffect {
    /// The effect's id.
    pub id: String,
    /// The shortest duration it is applied for.
    pub min_duration: Turns,
    /// The longest duration it is applied for.
    pub max_duration: Turns,
    /// Its intensity.
    pub intensity: i32,
    /// The body part it is applied to, if one is named.
    pub body_part: Option<BodyPartId>,
    /// Whether the creature's environmental protection may resist it.
    pub is_environmental: bool,
    /// For a creature in a vehicle.
    pub in_vehicle: VehicleShelter,
    /// For a creature inside a vehicle.
    pub inside_vehicle: VehicleShelter,
    /// For a creature outside a vehicle.
    pub outside_vehicle: VehicleShelter,
    /// The kind of message shown when it is applied.
    pub message_type: MessageType,
    /// The message shown to the player.
    pub message: String,
    /// The message shown about an NPC.
    pub message_npc: String,
}

/// What a field type does at one intensity. Only what **Simulation** uses is
/// loaded: colours and symbols are not.
#[derive(Clone, Debug)]
pub struct IntensityLevel {
    /// Its name.
    pub name: String,
    /// Whether it harms creatures.
    pub dangerous: bool,
    /// Whether it can be seen through.
    pub transparent: bool,
    /// The move cost it adds to its tile.
    pub move_cost: i32,
    /// The least radiation it adds to its tile.
    pub extra_radiation_min: i32,
    /// The most radiation it adds to its tile.
    pub extra_radiation_max: i32,
    /// The least radiation **Harm** it deals.
    pub radiation_hurt_damage_min: i32,
    /// The most radiation **Harm** it deals.
    pub radiation_hurt_damage_max: i32,
    /// The message shown when its radiation hurts.
    pub radiation_hurt_message: String,
    /// The chance that an entry grows one level.
    pub intensity_upgrade_chance: i32,
    /// How old an entry must be before it may grow.
    pub intensity_upgrade_duration: Turns,
    /// The chance that it spawns monsters.
    pub monster_spawn_chance: i32,
    /// How many monsters it spawns.
    pub monster_spawn_count: i32,
    /// How far from it monsters spawn.
    pub monster_spawn_radius: i32,
    /// The monster group it spawns from.
    pub monster_spawn_group: MonsterGroupId,
    /// The light it gives off.
    pub light_emitted: f32,
    /// The light level it forces on its tile, or a negative value for none.
    pub local_light_override: f32,
    /// How much it blocks sight.
    pub translucency: f32,
    /// How much it changes the temperature around it.
    pub convection_temperature_mod: i32,
    /// How much scent it removes.
    pub scent_neutralization: i32,
    /// The effects it puts on creatures standing in it.
    pub field_effects: Vec<FieldEffect>,
}

impl Default for IntensityLevel {
    fn default() -> Self {
        Self {
            name: String::new(),
            dangerous: false,
            transparent: true,
            move_cost: 0,
            extra_radiation_min: 0,
            extra_radiation_max: 0,
            radiation_hurt_damage_min: 0,
            radiation_hurt_damage_max: 0,
            radiation_hurt_message: String::new(),
            intensity_upgrade_chance: 0,
            intensity_upgrade_duration: 0,
            monster_spawn_chance: 0,
            monster_spawn_count: 0,
            monster_spawn_radius: 0,
            monster_spawn_group: MonsterGroupId::default(),
            light_emitted: 0.0,
            local_light_override: -1.0,
            translucency: 0.0,
            convection_temperature_mod: 0,
            scent_neutralization: 0,
            field_effects: Vec::new(),
        }
    }
}

/// A field type, as loaded from **Content**.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the Content flags of a field type, one per flag"
)]
pub struct FieldType {
    /// Its string id.
    pub id: String,
    /// Its id in old saves.
    pub legacy_enum_id: i32,
    /// What it does at each intensity, from intensity 1 up; never empty.
    pub intensity_levels: Vec<IntensityLevel>,
    /// How much faster it ages under water.
    pub underwater_age_speedup: Turns,
    /// How much faster it ages outdoors.
    pub outdoor_age_speedup: Turns,
    /// How much of its intensity it loses as it decays.
    pub decay_amount_factor: i32,
    /// The chance, in percent, that it spreads.
    pub percent_spread: i32,
    /// How much slime it leaves.
    pub apply_slime_factor: i32,
    /// How strongly a gas mask absorbs it.
    pub gas_absorption_factor: i32,
    /// Whether it splatters.
    pub is_splattering: bool,
    /// Whether changing it makes the tile's transparency need recomputing.
    pub dirty_transparency_cache: bool,
    /// Whether it is fire.
    pub has_fire: bool,
    /// Whether it is acid.
    pub has_acid: bool,
    /// Whether it is electricity.
    pub has_electricity: bool,
    /// Whether it is a fume.
    pub has_fume: bool,
    /// Which type a tile displays: the highest priority wins.
    pub priority: i32,
    /// Its half-life; 0 means it never decays.
    pub half_life: Turns,
    /// Its phase of matter.
    pub phase: Phase,
    /// Whether it decays faster.
    pub accelerated_decay: bool,
    /// Whether items under it are shown.
    pub display_items: bool,
    /// Whether it is shown.
    pub display_field: bool,
    /// The type it leaves behind as it wanders, or the null type.
    pub wandering_field: FieldTypeId,
    /// What adding more of it to a tile does.
    pub stacking_type: StackingType,
    /// Traits that make a character immune to it.
    pub immunity_traits: Vec<TraitId>,
    /// Body parts, with the environmental resistance each needs for immunity.
    pub immunity_body_part_env_resistance: Vec<(BodyPartId, i32)>,
    /// Monster types immune to it.
    pub immune_monster_types: Vec<String>,
}

impl FieldType {
    /// What it does at `level`, counted from 0. Out of range, the last level.
    ///
    /// # Panics
    ///
    /// Never for a loaded type: loading refuses a type without levels.
    #[expect(
        clippy::expect_used,
        reason = "loading refuses a field type with no intensity levels"
    )]
    pub fn level(&self, level: i32) -> &IntensityLevel {
        usize::try_from(level)
            .ok()
            .and_then(|index| self.intensity_levels.get(index))
            .or_else(|| self.intensity_levels.last())
            .expect("no intensity levels")
    }
    /// Whether it harms creatures at any intensity.
    pub fn is_dangerous(&self) -> bool {
        self.intensity_levels.iter().any(|level| level.dangerous)
    }
    /// Whether it can be seen through at every intensity.
    pub fn is_transparent(&self) -> bool {
        self.intensity_levels.iter().all(|level| level.transparent)
    }
    /// Whether it can be seen through at `level`, counted from 0.
    pub fn transparent_at(&self, level: i32) -> bool {
        self.level(level).transparent
    }
    /// Its highest intensity.
    pub fn max_intensity(&self) -> i32 {
        i32::try_from(self.intensity_levels.len()).unwrap_or(i32::MAX)
    }
}

/// The ids of the field types that rules name, resolved once at load.
#[derive(Clone, Debug, Default)]
pub struct KnownFieldTypes {
    /// No field.
    pub null: FieldTypeId,
    /// Spider webs.
    pub web: FieldTypeId,
    /// Acid.
    pub acid: FieldTypeId,
    /// Sap.
    pub sap: FieldTypeId,
    /// Sludge.
    pub sludge: FieldTypeId,
    /// Fire.
    pub fire: FieldTypeId,
    /// Smoke.
    pub smoke: FieldTypeId,
    /// Toxic gas.
    pub toxic_gas: FieldTypeId,
    /// Tear gas.
    pub tear_gas: FieldTypeId,
    /// Radioactive gas.
    pub nuke_gas: FieldTypeId,
    /// A vent that emits toxic gas.
    pub gas_vent: FieldTypeId,
    /// A vent that bursts into flame.
    pub fire_vent: FieldTypeId,
    /// A burst of flame from a fire vent.
    pub flame_burst: FieldTypeId,
    /// Electricity.
    pub electricity: FieldTypeId,
    /// A fatigue field, which teleports.
    pub fatigue: FieldTypeId,
    /// A field that pushes items.
    pub push_items: FieldTypeId,
    /// A vent that shoots bolts of electricity.
    pub shock_vent: FieldTypeId,
    /// A vent that emits acid.
    pub acid_vent: FieldTypeId,
    /// Plasma.
    pub plasma: FieldTypeId,
    /// A laser beam.
    pub laser: FieldTypeId,
    /// Dazzling light.
    pub dazzling: FieldTypeId,
    /// Bees.
    pub bees: FieldTypeId,
    /// Incendiary burning.
    pub incendiary: FieldTypeId,
    /// Relaxation gas.
    pub relax_gas: FieldTypeId,
    /// Fungal haze.
    pub fungal_haze: FieldTypeId,
    /// Hot air, the weakest.
    pub hot_air1: FieldTypeId,
    /// Hot air.
    pub hot_air2: FieldTypeId,
    /// Hot air.
    pub hot_air3: FieldTypeId,
    /// Hot air, the strongest.
    pub hot_air4: FieldTypeId,
    /// Fungicidal gas.
    pub fungicidal_gas: FieldTypeId,
    /// Insecticidal gas.
    pub insecticidal_gas: FieldTypeId,
    /// A vent that emits smoke.
    pub smoke_vent: FieldTypeId,
    /// A field that removes dangerous gases.
    pub gas_remover: FieldTypeId,
}

/// Every loaded field type, indexed by [`FieldTypeId`].
#[derive(Clone, Debug)]
pub struct FieldTypes {
    /// The types, in load order.
    pub types: Vec<FieldType>,
    int_ids: IntIds,
    /// The types rules name.
    pub known: KnownFieldTypes,
}

/// Why field types could not be loaded from **Content**.
#[derive(Debug)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for LoadError {}

const FIELD_TYPE: &str = "field_type";
const FIELD_TYPE_FILE: &str = "json/field_type.json";
const NULL_FIELD_TYPE: &str = "fd_null";

fn load_error<T>(message: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError(message.into()))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum DurationJson {
    Turns(i64),
    Text(String),
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Content durations fit in turns"
)]
fn parse_duration(duration: &DurationJson) -> Result<Turns, LoadError> {
    let text = match duration {
        DurationJson::Turns(turns) => return Ok(*turns as Turns),
        DurationJson::Text(text) => text,
    };
    let bad_duration = || LoadError(format!("bad duration '{text}'"));
    let mut tokens = text.split_whitespace();
    let mut total: i64 = 0;
    while let Some(token) = tokens.next() {
        let (number, unit) = match token.find(char::is_alphabetic) {
            Some(split) if split > 0 => token.split_at(split),
            _ => (token, tokens.next().ok_or_else(bad_duration)?),
        };
        let count: i64 = number.parse().map_err(|_| bad_duration())?;
        let multiplier = match unit {
            "turns" | "turn" | "t" | "seconds" | "second" | "s" => 1,
            "minutes" | "minute" | "m" => i64::from(MINUTES),
            "hours" | "hour" | "h" => i64::from(HOURS),
            "days" | "day" | "d" => i64::from(DAYS),
            _ => return load_error(format!("bad duration unit '{unit}' in '{text}'")),
        };
        total += count * multiplier;
    }
    Ok(total as Turns)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum TranslationJson {
    Plain(String),
    Object {
        #[serde(rename = "str")]
        text: Option<String>,
    },
}

impl TranslationJson {
    fn text(&self) -> String {
        match self {
            TranslationJson::Plain(text) => text.clone(),
            TranslationJson::Object { text } => text.clone().unwrap_or_default(),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Content numbers are read as the Baseline reads them, truncated to int"
)]
fn int(value: Option<f64>, default: i32) -> i32 {
    value.map_or(default, |number| number as i32)
}
#[expect(
    clippy::cast_possible_truncation,
    reason = "Content numbers are read as the Baseline reads them, as float"
)]
fn float(value: Option<f64>, default: f32) -> f32 {
    value.map_or(default, |number| number as f32)
}
fn duration(value: Option<&DurationJson>, default: Turns) -> Result<Turns, LoadError> {
    match value {
        Some(value) => parse_duration(value),
        None => Ok(default),
    }
}

#[derive(Clone, Debug, Deserialize)]
struct FieldEffectJson {
    effect_id: Option<String>,
    min_duration: Option<DurationJson>,
    max_duration: Option<DurationJson>,
    intensity: Option<f64>,
    body_part: Option<String>,
    is_environmental: Option<bool>,
    immune_in_vehicle: Option<bool>,
    immune_inside_vehicle: Option<bool>,
    immune_outside_vehicle: Option<bool>,
    chance_in_vehicle: Option<f64>,
    chance_inside_vehicle: Option<f64>,
    chance_outside_vehicle: Option<f64>,
    message_type: Option<String>,
    message: Option<TranslationJson>,
    message_npc: Option<TranslationJson>,
}

#[derive(Clone, Debug, Deserialize)]
struct IntensityLevelJson {
    name: Option<TranslationJson>,
    transparent: Option<bool>,
    dangerous: Option<bool>,
    move_cost: Option<f64>,
    extra_radiation_min: Option<f64>,
    extra_radiation_max: Option<f64>,
    radiation_hurt_damage_min: Option<f64>,
    radiation_hurt_damage_max: Option<f64>,
    radiation_hurt_message: Option<TranslationJson>,
    intensity_upgrade_chance: Option<f64>,
    intensity_upgrade_duration: Option<DurationJson>,
    monster_spawn_chance: Option<f64>,
    monster_spawn_count: Option<f64>,
    monster_spawn_radius: Option<f64>,
    monster_spawn_group: Option<String>,
    light_emitted: Option<f64>,
    light_override: Option<f64>,
    translucency: Option<f64>,
    convection_temperature_mod: Option<f64>,
    scent_neutralization: Option<f64>,
    effects: Option<Vec<FieldEffectJson>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ImmunityJson {
    traits: Option<Vec<String>>,
    body_part_env_resistance: Option<Vec<(String, i32)>>,
}

#[derive(Clone, Debug, Deserialize)]
struct FieldTypeJson {
    id: Option<String>,
    legacy_enum_id: Option<f64>,
    intensity_levels: Option<Vec<IntensityLevelJson>>,
    underwater_age_speedup: Option<DurationJson>,
    outdoor_age_speedup: Option<DurationJson>,
    decay_amount_factor: Option<f64>,
    percent_spread: Option<f64>,
    apply_slime_factor: Option<f64>,
    gas_absorption_factor: Option<f64>,
    is_splattering: Option<bool>,
    dirty_transparency_cache: Option<bool>,
    has_fire: Option<bool>,
    has_acid: Option<bool>,
    #[serde(rename = "has_elec")]
    has_electricity: Option<bool>,
    has_fume: Option<bool>,
    priority: Option<f64>,
    half_life: Option<DurationJson>,
    phase: Option<String>,
    accelerated_decay: Option<bool>,
    display_items: Option<bool>,
    display_field: Option<bool>,
    wandering_field: Option<String>,
    stacking_type: Option<String>,
    immunity_data: Option<ImmunityJson>,
    #[serde(rename = "immune_mtypes")]
    immune_monster_types: Option<Vec<String>>,
}

struct UnresolvedFieldType {
    field_type: FieldType,
    wandering_field_id: String,
}

fn message_type(name: Option<&str>) -> MessageType {
    match name {
        Some("good") => MessageType::Good,
        Some("bad") => MessageType::Bad,
        Some("mixed") => MessageType::Mixed,
        Some("warning") => MessageType::Warning,
        Some("info") => MessageType::Info,
        _ => MessageType::Neutral,
    }
}

fn load_effect(id: &str, effect_object: &FieldEffectJson) -> Result<FieldEffect, LoadError> {
    Ok(FieldEffect {
        id: effect_object
            .effect_id
            .clone()
            .ok_or(LoadError(format!("{id}: effect without effect_id")))?,
        min_duration: duration(effect_object.min_duration.as_ref(), 0)?,
        max_duration: duration(effect_object.max_duration.as_ref(), 0)?,
        intensity: int(effect_object.intensity, 0),
        body_part: effect_object
            .body_part
            .clone()
            .map(|body_part| BodyPartId(Cow::Owned(body_part))),
        is_environmental: effect_object.is_environmental.unwrap_or(false),
        in_vehicle: VehicleShelter {
            immune: effect_object.immune_in_vehicle.unwrap_or(false),
            chance: int(effect_object.chance_in_vehicle, 0),
        },
        inside_vehicle: VehicleShelter {
            immune: effect_object.immune_inside_vehicle.unwrap_or(false),
            chance: int(effect_object.chance_inside_vehicle, 0),
        },
        outside_vehicle: VehicleShelter {
            immune: effect_object.immune_outside_vehicle.unwrap_or(false),
            chance: int(effect_object.chance_outside_vehicle, 0),
        },
        message_type: message_type(effect_object.message_type.as_deref()),
        message: effect_object
            .message
            .as_ref()
            .map_or_else(String::new, TranslationJson::text),
        message_npc: effect_object
            .message_npc
            .as_ref()
            .map_or_else(String::new, TranslationJson::text),
    })
}

fn load_level(
    id: &str,
    level_object: &IntensityLevelJson,
    previous: IntensityLevel,
) -> Result<IntensityLevel, LoadError> {
    let field_effects = match &level_object.effects {
        Some(effects) => effects
            .iter()
            .map(|effect_object| load_effect(id, effect_object))
            .collect::<Result<Vec<_>, _>>()?,
        None => previous.field_effects.clone(),
    };
    Ok(IntensityLevel {
        name: level_object
            .name
            .as_ref()
            .map(TranslationJson::text)
            .unwrap_or(previous.name),
        transparent: level_object.transparent.unwrap_or(previous.transparent),
        dangerous: level_object.dangerous.unwrap_or(previous.dangerous),
        move_cost: int(level_object.move_cost, previous.move_cost),
        extra_radiation_min: int(
            level_object.extra_radiation_min,
            previous.extra_radiation_min,
        ),
        extra_radiation_max: int(
            level_object.extra_radiation_max,
            previous.extra_radiation_max,
        ),
        radiation_hurt_damage_min: int(
            level_object.radiation_hurt_damage_min,
            previous.radiation_hurt_damage_min,
        ),
        radiation_hurt_damage_max: int(
            level_object.radiation_hurt_damage_max,
            previous.radiation_hurt_damage_max,
        ),
        radiation_hurt_message: level_object
            .radiation_hurt_message
            .as_ref()
            .map(TranslationJson::text)
            .unwrap_or(previous.radiation_hurt_message),
        intensity_upgrade_chance: int(
            level_object.intensity_upgrade_chance,
            previous.intensity_upgrade_chance,
        ),
        intensity_upgrade_duration: duration(
            level_object.intensity_upgrade_duration.as_ref(),
            previous.intensity_upgrade_duration,
        )?,
        monster_spawn_chance: int(
            level_object.monster_spawn_chance,
            previous.monster_spawn_chance,
        ),
        monster_spawn_count: int(
            level_object.monster_spawn_count,
            previous.monster_spawn_count,
        ),
        monster_spawn_radius: int(
            level_object.monster_spawn_radius,
            previous.monster_spawn_radius,
        ),
        monster_spawn_group: level_object
            .monster_spawn_group
            .clone()
            .map_or(previous.monster_spawn_group, MonsterGroupId),
        light_emitted: float(level_object.light_emitted, previous.light_emitted),
        local_light_override: float(level_object.light_override, previous.local_light_override),
        translucency: float(level_object.translucency, previous.translucency),
        convection_temperature_mod: int(
            level_object.convection_temperature_mod,
            previous.convection_temperature_mod,
        ),
        scent_neutralization: int(
            level_object.scent_neutralization,
            previous.scent_neutralization,
        ),
        field_effects,
    })
}

fn load_one(object: &FieldTypeJson) -> Result<UnresolvedFieldType, LoadError> {
    let id = object
        .id
        .as_deref()
        .ok_or(LoadError("field_type without id".into()))?;
    let mut levels: Vec<IntensityLevel> = Vec::new();
    for level_object in object.intensity_levels.iter().flatten() {
        let previous = levels.last().cloned().unwrap_or_default();
        levels.push(load_level(id, level_object, previous)?);
    }
    if levels.is_empty() {
        return load_error(format!("{id}: No intensity levels defined for field type"));
    }
    let immunity = object.immunity_data.clone().unwrap_or_default();
    let phase = match object.phase.as_deref() {
        Some("solid") => Phase::Solid,
        Some("liquid") => Phase::Liquid,
        Some("gas") => Phase::Gas,
        Some("plasma") => Phase::Plasma,
        _ => Phase::Null,
    };
    let stacking_type = match object.stacking_type.as_deref() {
        None | Some("intensity") => StackingType::Intensity,
        Some("duration") => StackingType::Duration,
        Some(other) => return load_error(format!("{id}: bad stacking_type {other}")),
    };
    Ok(UnresolvedFieldType {
        field_type: FieldType {
            id: id.to_string(),
            legacy_enum_id: int(object.legacy_enum_id, -1),
            intensity_levels: levels,
            underwater_age_speedup: duration(object.underwater_age_speedup.as_ref(), 0)?,
            outdoor_age_speedup: duration(object.outdoor_age_speedup.as_ref(), 0)?,
            decay_amount_factor: int(object.decay_amount_factor, 0),
            percent_spread: int(object.percent_spread, 0),
            apply_slime_factor: int(object.apply_slime_factor, 0),
            gas_absorption_factor: int(object.gas_absorption_factor, 0),
            is_splattering: object.is_splattering.unwrap_or(false),
            dirty_transparency_cache: object.dirty_transparency_cache.unwrap_or(false),
            has_fire: object.has_fire.unwrap_or(false),
            has_acid: object.has_acid.unwrap_or(false),
            has_electricity: object.has_electricity.unwrap_or(false),
            has_fume: object.has_fume.unwrap_or(false),
            priority: int(object.priority, 0),
            half_life: duration(object.half_life.as_ref(), 0)?,
            phase,
            accelerated_decay: object.accelerated_decay.unwrap_or(false),
            display_items: object.display_items.unwrap_or(true),
            display_field: object.display_field.unwrap_or(false),
            wandering_field: FieldTypeId::NULL,
            stacking_type,
            immunity_traits: immunity
                .traits
                .unwrap_or_default()
                .into_iter()
                .map(|trait_id| TraitId(Cow::Owned(trait_id)))
                .collect(),
            immunity_body_part_env_resistance: immunity
                .body_part_env_resistance
                .unwrap_or_default()
                .into_iter()
                .map(|(body_part, resistance)| (BodyPartId(Cow::Owned(body_part)), resistance))
                .collect(),
            immune_monster_types: object.immune_monster_types.clone().unwrap_or_default(),
        },
        wandering_field_id: object
            .wandering_field
            .clone()
            .unwrap_or_else(|| NULL_FIELD_TYPE.to_string()),
    })
}

impl FieldTypes {
    /// Loads every field type in the given Content documents, in order, and
    /// resolves the ids rules name and each type's wandering field.
    ///
    /// # Errors
    ///
    /// When a document is not JSON, a field type is malformed or defined twice,
    /// the null type is not first, or a named type is missing.
    pub fn load_json(documents: &[&str]) -> Result<Self, LoadError> {
        let objects: Vec<FieldTypeJson> = content::objects_of_type(documents, FIELD_TYPE)
            .map_err(|error| LoadError(error.to_string()))?;
        Self::from_objects(&objects)
    }

    fn from_objects(objects: &[FieldTypeJson]) -> Result<Self, LoadError> {
        let unresolved = objects
            .iter()
            .map(load_one)
            .collect::<Result<Vec<_>, _>>()?;
        let int_ids = IntIds::assign(
            unresolved
                .iter()
                .map(|loaded| loaded.field_type.id.as_str()),
            NULL_FIELD_TYPE,
        )
        .map_err(|error| LoadError(format!("field types: {error}")))?;
        let resolve = |name: &str| -> Result<FieldTypeId, LoadError> {
            int_ids
                .resolve(name)
                .map(FieldTypeId)
                .map_err(|error| LoadError(format!("field types: {error}")))
        };
        let mut types = Vec::with_capacity(unresolved.len());
        for loaded in unresolved {
            let mut field_type = loaded.field_type;
            field_type.wandering_field = resolve(&loaded.wandering_field_id)?;
            types.push(field_type);
        }
        let known = KnownFieldTypes {
            null: resolve(NULL_FIELD_TYPE)?,
            web: resolve("fd_web")?,
            acid: resolve("fd_acid")?,
            sap: resolve("fd_sap")?,
            sludge: resolve("fd_sludge")?,
            fire: resolve("fd_fire")?,
            smoke: resolve("fd_smoke")?,
            toxic_gas: resolve("fd_toxic_gas")?,
            tear_gas: resolve("fd_tear_gas")?,
            nuke_gas: resolve("fd_nuke_gas")?,
            gas_vent: resolve("fd_gas_vent")?,
            fire_vent: resolve("fd_fire_vent")?,
            flame_burst: resolve("fd_flame_burst")?,
            electricity: resolve("fd_electricity")?,
            fatigue: resolve("fd_fatigue")?,
            push_items: resolve("fd_push_items")?,
            shock_vent: resolve("fd_shock_vent")?,
            acid_vent: resolve("fd_acid_vent")?,
            plasma: resolve("fd_plasma")?,
            laser: resolve("fd_laser")?,
            dazzling: resolve("fd_dazzling")?,
            bees: resolve("fd_bees")?,
            incendiary: resolve("fd_incendiary")?,
            relax_gas: resolve("fd_relax_gas")?,
            fungal_haze: resolve("fd_fungal_haze")?,
            hot_air1: resolve("fd_hot_air1")?,
            hot_air2: resolve("fd_hot_air2")?,
            hot_air3: resolve("fd_hot_air3")?,
            hot_air4: resolve("fd_hot_air4")?,
            fungicidal_gas: resolve("fd_fungicidal_gas")?,
            insecticidal_gas: resolve("fd_insecticidal_gas")?,
            smoke_vent: resolve("fd_smoke_vent")?,
            gas_remover: resolve("fd_gas_remover")?,
        };
        Ok(Self {
            types,
            int_ids,
            known,
        })
    }

    /// Loads the field types of a Content directory (the Baseline's `data/`).
    ///
    /// # Errors
    ///
    /// When the file can't be read, or as [`FieldTypes::load_json`].
    pub fn load_bn(content_dir: &std::path::Path) -> Result<Self, LoadError> {
        let objects: Vec<FieldTypeJson> = content::ContentDirectory::new(content_dir)
            .objects(FIELD_TYPE_FILE, FIELD_TYPE)
            .map_err(|error| LoadError(error.to_string()))?;
        Self::from_objects(&objects)
    }

    /// The field type of `id`.
    ///
    /// # Panics
    ///
    /// When `id` was not handed out by these field types.
    #[expect(
        clippy::indexing_slicing,
        reason = "a field type id is an index these field types handed out"
    )]
    pub fn get(&self, id: FieldTypeId) -> &FieldType {
        &self.types[usize::from(id.0)]
    }
    /// The id of the field type named `name`, if loaded.
    pub fn id(&self, name: &str) -> Option<FieldTypeId> {
        self.int_ids.get(name).map(FieldTypeId)
    }
    /// The string id of `id`.
    pub fn string_id(&self, id: FieldTypeId) -> &str {
        &self.get(id).id
    }
}
