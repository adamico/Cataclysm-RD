use crate::content::FactionId;
use crate::faction::player_faction;
use crate::monster::Monster;

pub(crate) struct DoubledCubThreat;

impl DoubledCubThreat {
    pub(crate) const PASSES: usize = 2;
}

pub(crate) struct PetsRegroupedOnReplan;

impl PetsRegroupedOnReplan {
    pub(crate) fn live_faction_of(monster: &Monster) -> FactionId {
        if monster.friendly == 0 {
            monster.facts.faction.clone()
        } else {
            player_faction()
        }
    }
}
