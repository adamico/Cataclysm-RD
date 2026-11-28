use crate::position::Tile;

/// A character, the player or an NPC, as its neighbours name it. Opaque to Monsters.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CharacterId(pub u32);

/// A **Creature** a monster can sense, attack or be attacked by.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Creature {
    /// A character: the player or an NPC.
    Character(CharacterId),
    /// A monster, known by its tile.
    Monster(Tile),
}
