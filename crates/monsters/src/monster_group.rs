use std::collections::HashMap;

use serde::Deserialize;

use crate::content::{MonsterGroupId, MonsterTypeId};
use crate::monster_type::{LoadError, MonsterTypes};

const MONSTER_GROUP: &str = "monstergroup";
const FREQUENCY_TOTAL: i32 = 1_000;
const UNKNOWN_TYPE_SPEED: i32 = 0;
const TURNS_PER_HOUR: i64 = 3_600;
const TURNS_PER_DAY: i64 = 86_400;
const SMALLEST_PACK: i32 = 1;

/// A monster group's facts, from **Content**: the monster types a **Horde**
/// made of it holds, how often each comes, and how fast the Horde travels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonsterGroup {
    pub(crate) default_type: MonsterTypeId,
    pub(crate) entries: Vec<GroupEntry>,
    pub(crate) average_speed: f32,
    pub(crate) frequency_total: i32,
    pub(crate) evolve_chance: i32,
    pub(crate) evolve_repeat: i32,
    pub(crate) replaced: Option<Replacement>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GroupEntry {
    pub(crate) monster_type: MonsterTypeId,
    pub(crate) frequency: i32,
    pub(crate) cost: i32,
    pub(crate) smallest_pack: i32,
    pub(crate) largest_pack: i32,
    pub(crate) starts_hours: i64,
    pub(crate) ends_hours: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replacement {
    pub(crate) by: MonsterGroupId,
    pub(crate) after_days: i64,
}

impl GroupEntry {
    pub(crate) fn starts_turns(&self, upgrade_factor: f64) -> i64 {
        scaled_turns(self.starts_hours * TURNS_PER_HOUR, upgrade_factor)
    }

    pub(crate) fn ends_turns(&self, upgrade_factor: f64) -> i64 {
        scaled_turns(self.ends_hours * TURNS_PER_HOUR, upgrade_factor)
    }

    pub(crate) const fn lasts_forever(&self) -> bool {
        self.ends_hours <= 0
    }
}

impl Replacement {
    pub(crate) fn after_turns(&self, upgrade_factor: f64) -> i64 {
        scaled_turns(self.after_days * TURNS_PER_DAY, upgrade_factor)
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "BN scales a duration in whole turns by a float factor, truncating"
)]
fn scaled_turns(turns: i64, upgrade_factor: f64) -> i64 {
    let factor = if upgrade_factor > 0.0 {
        upgrade_factor
    } else {
        1.0
    };
    (turns as f64 * factor) as i64
}

/// Every monster group **Content** defines, by id.
#[derive(Clone, Debug, Default)]
pub struct MonsterGroups {
    by_id: HashMap<MonsterGroupId, MonsterGroup>,
}

impl MonsterGroups {
    /// Loads the monster groups from BN's JSON `documents`, in order: a
    /// group loaded again adds its monsters to the first, unless it
    /// overrides it. A group's average speed comes from the speeds of its
    /// monster types in `types`, out of a thousand, the rest of the
    /// thousand going to its default type; a type `types` lacks counts
    /// with speed 0.
    ///
    /// # Errors
    ///
    /// When a document is not JSON, or a group object does not match its type.
    pub fn load_json(documents: &[&str], types: &MonsterTypes) -> Result<Self, LoadError> {
        let objects: Vec<GroupJson> = content::objects_of_type(documents, MONSTER_GROUP)
            .map_err(|error| LoadError(error.to_string()))?;
        let mut by_id: HashMap<MonsterGroupId, MonsterGroup> = HashMap::new();
        for object in objects {
            let id = MonsterGroupId(object.name.clone());
            let extended = by_id
                .get(&id)
                .filter(|_| !object.overrides.unwrap_or(false));
            let group = loaded(extended.cloned(), object);
            by_id.insert(id, group);
        }
        for group in by_id.values_mut() {
            group.average_speed = average_speed(group, types);
        }
        Ok(Self { by_id })
    }

    /// The monster group `id`, if loaded.
    pub fn get(&self, id: &MonsterGroupId) -> Option<&MonsterGroup> {
        self.by_id.get(id)
    }
}

fn loaded(extended: Option<MonsterGroup>, object: GroupJson) -> MonsterGroup {
    let extending = extended.is_some();
    let mut group = extended.unwrap_or(MonsterGroup {
        frequency_total: FREQUENCY_TOTAL,
        ..MonsterGroup::default()
    });
    if let Some(default_type) = object.default {
        group.default_type = MonsterTypeId(default_type);
    }
    group
        .entries
        .extend(object.monsters.into_iter().map(GroupEntry::of));
    group.evolve_chance = object.evolve_chance.unwrap_or(0);
    group.evolve_repeat = object.evolve_repeat.unwrap_or(0);
    group.replaced = object
        .replace_monster_group
        .unwrap_or(false)
        .then(|| Replacement {
            by: MonsterGroupId(object.new_monster_group_id.clone().unwrap_or_default()),
            after_days: object.replacement_time.unwrap_or(1),
        });
    if let Some(total) = object.freq_total {
        group.frequency_total = total;
    } else if !extending {
        group.frequency_total = FREQUENCY_TOTAL;
    }
    if object.auto_total.unwrap_or(false) {
        group.frequency_total = group.entries.iter().map(|entry| entry.frequency).sum();
    }
    group
}

#[expect(
    clippy::cast_precision_loss,
    reason = "BN sums the speeds in a single-precision float"
)]
fn average_speed(group: &MonsterGroup, types: &MonsterTypes) -> f32 {
    let speed_of = |id: &MonsterTypeId| {
        types
            .get(id)
            .map_or(UNKNOWN_TYPE_SPEED, |monster_type| monster_type.speed)
    };
    let mut sum = 0.0_f32;
    let mut remaining = FREQUENCY_TOTAL;
    for entry in &group.entries {
        sum += (entry.frequency * speed_of(&entry.monster_type)) as f32;
        remaining -= entry.frequency;
    }
    sum += (speed_of(&group.default_type) * remaining.max(0)) as f32;
    sum / FREQUENCY_TOTAL as f32
}

#[derive(Clone, Debug, Deserialize)]
struct GroupJson {
    name: String,
    default: Option<String>,
    #[serde(default)]
    monsters: Vec<EntryJson>,
    #[serde(rename = "override")]
    overrides: Option<bool>,
    freq_total: Option<i32>,
    auto_total: Option<bool>,
    evolve_chance: Option<i32>,
    evolve_repeat: Option<i32>,
    replace_monster_group: Option<bool>,
    new_monster_group_id: Option<String>,
    replacement_time: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
struct EntryJson {
    monster: String,
    freq: i32,
    #[serde(default)]
    cost_multiplier: i32,
    pack_size: Option<(i32, i32)>,
    starts: Option<i64>,
    ends: Option<i64>,
}

impl GroupEntry {
    fn of(entry: EntryJson) -> Self {
        let (smallest_pack, largest_pack) =
            entry.pack_size.unwrap_or((SMALLEST_PACK, SMALLEST_PACK));
        Self {
            monster_type: MonsterTypeId(entry.monster),
            frequency: entry.freq,
            cost: entry.cost_multiplier,
            smallest_pack,
            largest_pack,
            starts_hours: entry.starts.unwrap_or(0),
            ends_hours: entry.ends.unwrap_or(0),
        }
    }
}
