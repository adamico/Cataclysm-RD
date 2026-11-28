use crate::position::Tile;

/// A monster type, by its **Content** id.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonsterTypeId(pub String);

/// A monster group, by its **Content** id: what a Horde is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonsterGroupId(pub String);

/// A monster faction, by its **Content** id. Characters belong to one too,
/// as NPC society says.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FactionId(pub String);

/// An effect, such as being downed or grabbed, by its **Content** id.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectId(pub String);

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
