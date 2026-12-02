use crate::content::FactionId;
use crate::creature::CharacterId;
use crate::monster::Monster;
use crate::position::Tile;

#[derive(Clone, Debug)]
pub(crate) struct CharacterFacts {
    pub(crate) id: CharacterId,
    pub(crate) tile: Tile,
    pub(crate) faction: FactionId,
    pub(crate) power: f32,
    pub(crate) guaranteed_hostile: bool,
    pub(crate) hallucination: bool,
}

pub(crate) struct Scene<'turn> {
    pub(crate) identities: &'turn [Tile],
    pub(crate) player: Option<&'turn CharacterFacts>,
    pub(crate) npcs: &'turn [CharacterFacts],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Occupant {
    Player,
    Npc(usize),
    Monster(usize),
}

impl Scene<'_> {
    pub(crate) fn identity(&self, index: usize) -> Option<Tile> {
        self.identities.get(index).copied()
    }

    pub(crate) fn character(&self, occupant: Occupant) -> Option<&CharacterFacts> {
        match occupant {
            Occupant::Player => self.player,
            Occupant::Npc(index) => self.npcs.get(index),
            Occupant::Monster(_) => None,
        }
    }

    pub(crate) fn index_of(&self, identity: Tile) -> Option<usize> {
        self.identities.iter().position(|tile| *tile == identity)
    }

    pub(crate) fn occupant_at(&self, monsters: &[Monster], tile: Tile) -> Option<Occupant> {
        if let Some(index) = monsters
            .iter()
            .position(|monster| !monster.is_dead() && monster.tile == tile)
        {
            return Some(Occupant::Monster(index));
        }
        if self.player.is_some_and(|player| player.tile == tile) {
            return Some(Occupant::Player);
        }
        self.npcs
            .iter()
            .position(|npc| npc.tile == tile)
            .map(Occupant::Npc)
    }
}
