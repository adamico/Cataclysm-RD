use crate::content::MonsterGroupId;
use crate::position::SubmapPosition;

/// A **Horde**: a group of monsters moving across the overmap, outside the
/// Reality bubble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Horde {
    pub(crate) group: MonsterGroupId,
    pub(crate) position: SubmapPosition,
    pub(crate) population: u32,
}

impl Horde {
    /// A Horde of `population` monsters from `group`, standing at `position`,
    /// as World generation hands it over.
    pub fn new(group: MonsterGroupId, position: SubmapPosition, population: u32) -> Self {
        Self {
            group,
            position,
            population,
        }
    }

    /// The monster group it is made of.
    pub fn group(&self) -> &MonsterGroupId {
        &self.group
    }
}
