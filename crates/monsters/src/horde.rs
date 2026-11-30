use crate::content::{HordeBehaviourId, MonsterGroupId};
use crate::monster::Monster;
use crate::position::SubmapPosition;

const NEMESIS: &str = "nemesis";

/// A **Horde**: a group of monsters moving across the overmap, outside the
/// Reality bubble. It heads for a target, as keen as its interest, out of
/// 100, and its behaviour says where it heads next once it gets there or
/// loses interest. It holds a population still to be drawn from its group,
/// and the monsters that joined it.
///
/// A group that is not a Horde stands where it is: it never moves or
/// answers a sound, but it spawns into the Reality bubble as a Horde does,
/// and takes its place among the groups at its position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Horde {
    pub(crate) group: MonsterGroupId,
    pub(crate) position: SubmapPosition,
    pub(crate) population: u32,
    pub(crate) behaviour: Option<HordeBehaviourId>,
    pub(crate) interest: i32,
    pub(crate) target: SubmapPosition,
    pub(crate) roams: bool,
    pub(crate) dying: bool,
    pub(crate) members: Vec<Monster>,
}

impl Horde {
    /// A Horde of `population` monsters from `group`, standing at `position`,
    /// as World generation hands it over: with no behaviour yet, no
    /// interest, no monsters joined, and its target where it stands.
    pub fn new(group: MonsterGroupId, position: SubmapPosition, population: u32) -> Self {
        Self {
            group,
            position,
            population,
            behaviour: None,
            interest: 0,
            target: position,
            roams: true,
            dying: false,
            members: Vec::new(),
        }
    }

    /// The same group, standing where it is: not a Horde.
    #[must_use]
    pub fn standing(mut self) -> Self {
        self.roams = false;
        self
    }

    /// The same group, dying out, as BN's groups do once a queen of their
    /// kind dies: each day it keeps four fifths of its population.
    #[must_use]
    pub fn dying(mut self) -> Self {
        self.dying = true;
        self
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

    /// The same Horde, with `monster` joined last.
    #[must_use]
    pub fn joined_by(mut self, monster: Monster) -> Self {
        self.members.push(monster);
        self
    }

    pub(crate) fn is_nemesis(&self) -> bool {
        self.behaviour
            .as_ref()
            .is_some_and(|behaviour| behaviour.0 == NEMESIS)
    }

    pub(crate) fn moves(&self) -> bool {
        self.roams && !self.is_nemesis()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.population == 0 && self.members.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.population = 0;
        self.members.clear();
    }
}
