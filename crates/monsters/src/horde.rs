use crate::content::{HordeBehaviourId, MonsterGroupId};
use crate::position::SubmapPosition;

const NEMESIS: &str = "nemesis";

/// A **Horde**: a group of monsters moving across the overmap, outside the
/// Reality bubble. It heads for a target, as keen as its interest, out of
/// 100, and its behaviour says where it heads next once it gets there or
/// loses interest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Horde {
    pub(crate) group: MonsterGroupId,
    pub(crate) position: SubmapPosition,
    pub(crate) population: u32,
    pub(crate) behaviour: Option<HordeBehaviourId>,
    pub(crate) interest: i32,
    pub(crate) target: SubmapPosition,
}

impl Horde {
    /// A Horde of `population` monsters from `group`, standing at `position`,
    /// as World generation hands it over: with no behaviour yet, no
    /// interest, and its target where it stands.
    pub fn new(group: MonsterGroupId, position: SubmapPosition, population: u32) -> Self {
        Self {
            group,
            position,
            population,
            behaviour: None,
            interest: 0,
            target: position,
        }
    }

    /// The same Horde with `behaviour`, such as `city` or `roam`.
    #[must_use]
    pub fn with_behaviour(mut self, behaviour: HordeBehaviourId) -> Self {
        self.behaviour = Some(behaviour);
        self
    }

    /// The same Horde, heading for `target` with `interest`.
    #[must_use]
    pub fn heading_for(mut self, target: SubmapPosition, interest: i32) -> Self {
        self.target = target;
        self.interest = interest;
        self
    }

    pub(crate) fn is_nemesis(&self) -> bool {
        self.behaviour
            .as_ref()
            .is_some_and(|behaviour| behaviour.0 == NEMESIS)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.population == 0
    }
}
