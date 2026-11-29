use std::collections::HashMap;

use serde::Deserialize;

use crate::content::{MonsterGroupId, MonsterTypeId};
use crate::monster_type::{LoadError, MonsterTypes};

const MONSTER_GROUP: &str = "monstergroup";
const FREQUENCY_TOTAL: i32 = 1_000;
const UNKNOWN_TYPE_SPEED: i32 = 0;

/// A monster group's facts, from **Content**: the monster types a **Horde**
/// made of it holds, how often each comes, and how fast the Horde travels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonsterGroup {
    pub(crate) default_type: MonsterTypeId,
    pub(crate) entries: Vec<GroupEntry>,
    pub(crate) average_speed: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GroupEntry {
    pub(crate) monster_type: MonsterTypeId,
    pub(crate) frequency: i32,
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
            let id = MonsterGroupId(object.name);
            let extended = by_id
                .get(&id)
                .filter(|_| !object.overrides.unwrap_or(false));
            let mut group = extended.cloned().unwrap_or_default();
            if let Some(default_type) = object.default {
                group.default_type = MonsterTypeId(default_type);
            }
            group
                .entries
                .extend(object.monsters.into_iter().map(|entry| GroupEntry {
                    monster_type: MonsterTypeId(entry.monster),
                    frequency: entry.freq,
                }));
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
    if remaining > 0 {
        sum += (speed_of(&group.default_type) * remaining) as f32;
    }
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
}

#[derive(Clone, Debug, Deserialize)]
struct EntryJson {
    monster: String,
    freq: i32,
}
