use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::EffectId;
use crate::position::Turns;

const TURNS_PER_MINUTE: Turns = 60;
const TURNS_PER_HOUR: Turns = 60 * TURNS_PER_MINUTE;
const TURNS_PER_DAY: Turns = 24 * TURNS_PER_HOUR;
const DEFAULT_MAX_INTENSITY: i32 = 1;
const DEFAULT_DURATION_ADDED_PERCENT: i32 = 100;
const DEFAULT_INTENSITY_DECAY_STEP: i32 = -1;

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct ModValue {
    normal: f64,
    reduced: f64,
}

impl ModValue {
    fn of(values: Option<&Vec<f64>>) -> Self {
        let Some(normal) = values.and_then(|values| values.first()).copied() else {
            return Self::default();
        };
        let reduced = values
            .and_then(|values| values.get(1))
            .copied()
            .unwrap_or(normal);
        Self { normal, reduced }
    }

    pub(crate) fn value(self, reduced: bool) -> f64 {
        if reduced { self.reduced } else { self.normal }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct Mods {
    pub(crate) speed: ModValue,
    pub(crate) hurt_amount: ModValue,
    pub(crate) hurt_least: ModValue,
    pub(crate) hurt_most: ModValue,
    pub(crate) hurt_chance: ModValue,
    pub(crate) hurt_chance_bottom: ModValue,
    pub(crate) hurt_tick: ModValue,
}

impl Mods {
    fn of(json: Option<&ModsJson>) -> Self {
        let Some(json) = json else {
            return Self::default();
        };
        Self {
            speed: ModValue::of(json.speed_mod.as_ref()),
            hurt_amount: ModValue::of(json.hurt_amount.as_ref()),
            hurt_least: ModValue::of(json.hurt_min.as_ref()),
            hurt_most: ModValue::of(json.hurt_max.as_ref()),
            hurt_chance: ModValue::of(json.hurt_chance.as_ref()),
            hurt_chance_bottom: ModValue::of(json.hurt_chance_bot.as_ref()),
            hurt_tick: ModValue::of(json.hurt_tick.as_ref()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EffectType {
    pub(crate) max_duration: Turns,
    pub(crate) intensity_duration_factor: Turns,
    pub(crate) max_intensity: i32,
    pub(crate) max_effective_intensity: i32,
    pub(crate) duration_added_percent: i32,
    pub(crate) intensity_added: i32,
    pub(crate) intensity_decay_step: i32,
    pub(crate) intensity_decay_tick: i32,
    pub(crate) shown: bool,
    pub(crate) permanent: bool,
    pub(crate) resisted_by: Vec<EffectId>,
    pub(crate) removes: Vec<EffectId>,
    pub(crate) blocks: Vec<EffectId>,
    pub(crate) base_mods: Mods,
    pub(crate) scaling_mods: Mods,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EffectTypes {
    by_id: BTreeMap<EffectId, EffectType>,
}

impl Eq for EffectTypes {}

impl EffectTypes {
    pub(crate) fn of_json(effects: Vec<EffectTypeJson>) -> Result<Self, String> {
        let mut by_id = BTreeMap::new();
        for effect in effects {
            let id = EffectId(effect.id.clone());
            by_id.insert(id, effect.finish()?);
        }
        Ok(Self { by_id })
    }

    pub(crate) fn get(&self, id: &EffectId) -> Option<&EffectType> {
        self.by_id.get(id)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum DurationJson {
    Turns(Turns),
    Text(String),
}

impl DurationJson {
    fn turns(&self) -> Result<Turns, String> {
        match self {
            Self::Turns(turns) => Ok(*turns),
            Self::Text(text) => duration_of(text),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ModsJson {
    speed_mod: Option<Vec<f64>>,
    hurt_amount: Option<Vec<f64>>,
    hurt_min: Option<Vec<f64>>,
    hurt_max: Option<Vec<f64>>,
    hurt_chance: Option<Vec<f64>>,
    hurt_chance_bot: Option<Vec<f64>>,
    hurt_tick: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct EffectTypeJson {
    id: String,
    max_duration: Option<DurationJson>,
    #[serde(rename = "int_dur_factor")]
    intensity_duration_factor: Option<DurationJson>,
    max_intensity: Option<i32>,
    max_effective_intensity: Option<i32>,
    #[serde(rename = "dur_add_perc")]
    duration_added_percent: Option<i32>,
    int_add_val: Option<i32>,
    int_decay_step: Option<i32>,
    int_decay_tick: Option<i32>,
    show_in_info: Option<bool>,
    permanent: Option<bool>,
    resist_effects: Option<Vec<String>>,
    removes_effects: Option<Vec<String>>,
    blocks_effects: Option<Vec<String>>,
    base_mods: Option<ModsJson>,
    scaling_mods: Option<ModsJson>,
}

impl EffectTypeJson {
    fn finish(self) -> Result<EffectType, String> {
        let duration = |json: Option<&DurationJson>| json.map_or(Ok(0), DurationJson::turns);
        let ids = |names: Option<Vec<String>>| {
            names
                .unwrap_or_default()
                .into_iter()
                .map(EffectId)
                .collect()
        };
        Ok(EffectType {
            max_duration: duration(self.max_duration.as_ref())?,
            intensity_duration_factor: duration(self.intensity_duration_factor.as_ref())?,
            max_intensity: self.max_intensity.unwrap_or(DEFAULT_MAX_INTENSITY),
            max_effective_intensity: self.max_effective_intensity.unwrap_or(0),
            duration_added_percent: self
                .duration_added_percent
                .unwrap_or(DEFAULT_DURATION_ADDED_PERCENT),
            intensity_added: self.int_add_val.unwrap_or(0),
            intensity_decay_step: self.int_decay_step.unwrap_or(DEFAULT_INTENSITY_DECAY_STEP),
            intensity_decay_tick: self.int_decay_tick.unwrap_or(0),
            shown: self.show_in_info.unwrap_or(false),
            permanent: self.permanent.unwrap_or(false),
            resisted_by: ids(self.resist_effects),
            removes: ids(self.removes_effects),
            blocks: ids(self.blocks_effects),
            base_mods: Mods::of(self.base_mods.as_ref()),
            scaling_mods: Mods::of(self.scaling_mods.as_ref()),
        })
    }
}

fn turns_per_unit(unit: &str) -> Option<Turns> {
    match unit {
        "turns" | "turn" | "t" | "seconds" | "second" | "s" => Some(1),
        "minutes" | "minute" | "m" => Some(TURNS_PER_MINUTE),
        "hours" | "hour" | "h" => Some(TURNS_PER_HOUR),
        "days" | "day" | "d" => Some(TURNS_PER_DAY),
        _ => None,
    }
}

fn duration_of(text: &str) -> Result<Turns, String> {
    let invalid = || format!("not a duration: {text}");
    let mut rest = text.trim();
    let mut total: Turns = 0;
    if rest.is_empty() {
        return Err(invalid());
    }
    while !rest.is_empty() {
        let number_end = rest
            .find(|character: char| !(character.is_ascii_digit() || character == '-'))
            .unwrap_or(rest.len());
        let (number, after) = rest.split_at(number_end);
        let amount: Turns = number.parse().map_err(|_| invalid())?;
        let after = after.trim_start();
        let unit_end = after
            .find(|character: char| !character.is_ascii_alphabetic())
            .unwrap_or(after.len());
        let (unit, after) = after.split_at(unit_end);
        let per_unit = turns_per_unit(unit).ok_or_else(invalid)?;
        total = total.saturating_add(amount.saturating_mul(per_unit));
        rest = after.trim_start();
    }
    Ok(total)
}
