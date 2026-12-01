use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Deserialize;

use crate::content::FactionId;

const MONSTER_FACTION: &str = "MONSTER_FACTION";
const PLAYER_FACTION: &str = "player";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum FactionAttitude {
    ByMood,
    Neutral,
    Friendly,
    Hate,
}

impl FactionAttitude {
    pub(crate) fn is_hostile(self) -> bool {
        matches!(self, Self::ByMood | Self::Hate)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Faction {
    base: Option<FactionId>,
    attitudes: BTreeMap<FactionId, FactionAttitude>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MonsterFactions {
    by_id: BTreeMap<FactionId, Faction>,
    root: Option<FactionId>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Tags {
    One(String),
    Many(Vec<String>),
}

impl Tags {
    fn names(&self) -> Vec<String> {
        match self {
            Self::One(name) => vec![name.clone()],
            Self::Many(names) => names.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct FactionJson {
    name: String,
    base_faction: Option<String>,
    by_mood: Option<Tags>,
    neutral: Option<Tags>,
    friendly: Option<Tags>,
    hate: Option<Tags>,
}

pub(crate) fn player_faction() -> FactionId {
    FactionId(PLAYER_FACTION.to_owned())
}

impl MonsterFactions {
    pub(crate) fn type_name() -> &'static str {
        MONSTER_FACTION
    }

    pub(crate) fn of_json(entries: &[FactionJson]) -> Self {
        let mut factions = Self::default();
        for entry in entries {
            for tags in [&entry.by_mood, &entry.neutral, &entry.friendly, &entry.hate] {
                for name in tags.iter().flat_map(Tags::names) {
                    factions.by_id.entry(FactionId(name)).or_default();
                }
            }
            let base = FactionId(entry.base_faction.clone().unwrap_or_default());
            factions.by_id.entry(base.clone()).or_default();
            let faction = factions
                .by_id
                .entry(FactionId(entry.name.clone()))
                .or_default();
            faction.base = Some(base);
            for (tags, attitude) in [
                (&entry.by_mood, FactionAttitude::ByMood),
                (&entry.neutral, FactionAttitude::Neutral),
                (&entry.friendly, FactionAttitude::Friendly),
                (&entry.hate, FactionAttitude::Hate),
            ] {
                for name in tags.iter().flat_map(Tags::names) {
                    faction.attitudes.insert(FactionId(name), attitude);
                }
            }
        }
        factions.root = factions.find_root();
        factions.inherit_from_bases();
        factions
    }

    fn find_root(&self) -> Option<FactionId> {
        self.by_id
            .iter()
            .find(|(id, faction)| faction.base.as_ref() == Some(*id))
            .map(|(id, _)| id.clone())
    }

    fn inherit_from_bases(&mut self) {
        for (id, faction) in &mut self.by_id {
            faction
                .attitudes
                .entry(id.clone())
                .or_insert(FactionAttitude::Friendly);
        }
        let Some(root) = self.root.clone() else {
            return;
        };
        for faction in self.by_id.values_mut() {
            if faction.base.is_none() {
                faction.base = Some(root.clone());
            }
        }
        let mut queue: VecDeque<FactionId> = self
            .by_id
            .iter()
            .filter(|(id, faction)| faction.base.as_ref() == Some(*id))
            .map(|(id, _)| id.clone())
            .collect();
        let mut done = BTreeSet::new();
        while let Some(current) = queue.pop_front() {
            if !done.insert(current.clone()) {
                continue;
            }
            let inherited = self
                .by_id
                .get(&current)
                .map_or_else(BTreeMap::new, |faction| faction.attitudes.clone());
            let children: Vec<FactionId> = self
                .by_id
                .iter()
                .filter(|(id, faction)| faction.base.as_ref() == Some(&current) && **id != current)
                .map(|(id, _)| id.clone())
                .collect();
            for child in children {
                if let Some(faction) = self.by_id.get_mut(&child) {
                    for (other, attitude) in &inherited {
                        faction.attitudes.entry(other.clone()).or_insert(*attitude);
                    }
                }
                queue.push_back(child);
            }
        }
        self.looping_factions_fallback(&done, &root);
    }

    fn looping_factions_fallback(&mut self, reached: &BTreeSet<FactionId>, root: &FactionId) {
        let mut names = String::new();
        for (id, faction) in &mut self.by_id {
            if !reached.contains(id) {
                names.push_str(&id.0);
                names.push(' ');
                faction.base = Some(root.clone());
            }
        }
        if !names.is_empty() {
            log::warn!(
                "Cycle encountered when processing monster factions.  Bad factions:\n {names}"
            );
        }
    }

    fn base_of(&self, faction: &FactionId) -> FactionId {
        self.by_id
            .get(faction)
            .and_then(|known| known.base.clone())
            .or_else(|| self.root.clone())
            .unwrap_or_else(|| faction.clone())
    }

    pub(crate) fn attitude(&self, of: &FactionId, toward: &FactionId) -> FactionAttitude {
        if of == toward {
            if let Some(attitude) = self.own_attitudes(of).get(toward) {
                return *attitude;
            }
            return FactionAttitude::Friendly;
        }
        let attitudes = self.own_attitudes(of);
        let mut other = toward.clone();
        let mut visited = BTreeSet::new();
        loop {
            if let Some(attitude) = attitudes.get(&other) {
                return *attitude;
            }
            let base = self.base_of(&other);
            if base == other || !visited.insert(other.clone()) {
                return unrelated_factions_fallback(of, &other);
            }
            other = base;
        }
    }

    fn own_attitudes(&self, of: &FactionId) -> &BTreeMap<FactionId, FactionAttitude> {
        static NONE: BTreeMap<FactionId, FactionAttitude> = BTreeMap::new();
        self.by_id
            .get(of)
            .or_else(|| self.root.as_ref().and_then(|root| self.by_id.get(root)))
            .map_or(&NONE, |faction| &faction.attitudes)
    }
}

fn unrelated_factions_fallback(of: &FactionId, toward: &FactionId) -> FactionAttitude {
    log::warn!(
        "Invalid faction relations (no relation found): {} -> {}",
        of.0,
        toward.0
    );
    FactionAttitude::Friendly
}
