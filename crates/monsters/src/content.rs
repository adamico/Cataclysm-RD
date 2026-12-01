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

/// An item group, by its **Content** id, such as what a monster drops when it dies.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ItemGroupId(pub String);

/// An item type, by its **Content** id, such as the gun a monster fires.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ItemTypeId(pub String);

/// A kind of scent, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScentTypeId(pub String);

/// A damage type, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DamageTypeId(pub String);

/// A field emission, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EmitId(pub String);

/// A hand-written special attack, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SpecialAttackId(pub String);

/// A hand-written death effect, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeathEffectId(pub String);

/// A hand-written defence, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DefenceId(pub String);

/// A Horde's behaviour script, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HordeBehaviourId(pub String);

/// A kind of overmap terrain, by its **Content** id, such as `forest`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TerrainId(pub String);

/// A kind of field, such as fire or a gas, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FieldTypeId(pub String);
