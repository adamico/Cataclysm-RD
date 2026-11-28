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
