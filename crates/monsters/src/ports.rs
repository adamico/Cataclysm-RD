//! The **Ports** of Monsters: what Monsters needs from its neighbouring
//! contexts, stated in Monsters' own terms (ADR 0006, ADR 0007).
//!
//! Each is fulfilled by an **Adapter** in a crate of its own; Monsters never
//! names another context's crate. Where the other side may draw, the call
//! takes the dice, and a replay stub answers it as a recorded foreign call.
//!
//! - [`RealityBubble`]: the facts of terrain and furniture (flags, move
//!   costs, doors, bashing), traps, and the tiles a submap offers to spawn on.
//!   Whether a monster takes a step is its own judgement, in Monsters' rules.
//! - [`Vehicles`]: the vehicle parts on a tile, to step over or bash.
//! - [`Characters`]: which character is the player, and every character in
//!   the Reality bubble with its tile.
//! - [`Items`]: what a death leaves behind, its corpse and its death drops.
//! - [`Perception`]: what a monster senses. Sounds reach Monsters through its
//!   interface instead.
//! - [`Combat`]: attacks a monster makes, and **Harm** it receives.
//! - [`NpcSociety`]: factions, aggro, pets, bonding, riding and leashing.
//! - [`Fields`]: the fields on a monster's tile, and the fields it emits.
//! - [`WorldGeneration`]: the cities Hordes wander toward.
//! - [`Scripting`]: the per-turn hooks of Content's scripts.
//! - [`HandWrittenSpecials`]: the special attacks, death effects and
//!   defences Monsters has not ported yet.
//!
//! [`Neighbours`] lends a turn every Port it needs at once.

use dice::Dice;

use crate::content::{FactionId, ItemGroupId, ItemTypeId, MonsterTypeId};
use crate::creature::{CharacterId, Creature};
use crate::monster::Effect;
use crate::position::{SubmapPosition, Tile, Turns};

/// The terrain and furniture flags Monsters reads.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MapFlag {
    /// Cuts what walks onto it.
    Sharp,
    /// Scrapes what walks onto it.
    Rough,
    /// Has no floor: what stands on it falls a level.
    NoFloor,
    /// Deep water to swim in.
    Swimmable,
    /// A door, open or shut.
    Door,
}

/// What a trap did to the monster that sprang it, for Monsters to apply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrapOutcome {
    /// The **Harm** it deals the monster, which lands through [`Combat`].
    pub harm: Harm,
    /// The effects it gives the monster.
    pub effects: Vec<Effect>,
    /// Whether it holds the monster where it is.
    pub held: bool,
    /// The tile it moves the monster to, if it moves it.
    pub moved_to: Option<Tile>,
}

/// The loaded local world around the player, as far as monsters walk in it:
/// its terrain, furniture and traps. The facts it gives are the same for
/// every monster; what a monster makes of them is Monsters' own.
pub trait RealityBubble {
    /// Whether the tile is inside the Reality bubble.
    fn is_inside(&self, tile: Tile) -> bool;
    /// Whether the terrain or furniture on the tile has `flag`.
    fn has_flag(&self, tile: Tile, flag: MapFlag) -> bool;
    /// What the terrain and furniture cost to step from `from` to `to`, in
    /// moves: 0 when `to` is impassable.
    fn move_cost(&self, from: Tile, to: Tile) -> i32;
    /// Whether the door on `tile` can be opened, from inside a building or out.
    fn can_open_door(&self, tile: Tile, from_inside: bool) -> bool;
    /// Opens the door on `tile`. True when it opened.
    fn open_door(&mut self, tile: Tile, from_inside: bool) -> bool;
    /// How hard the terrain or furniture on `tile` is to bash, for a basher
    /// of `strength`: 0 when it can't be bashed.
    fn bash_rating(&self, tile: Tile, strength: i32) -> i32;
    /// Bashes the terrain or furniture on `tile` with `strength`. True when it broke.
    fn bash(&mut self, tile: Tile, strength: i32, dice: &mut dyn Dice) -> bool;
    /// Springs the trap on `tile`, if any, on the monster of `monster_type`
    /// that just stepped onto it. What it did, for Monsters to apply.
    fn spring_trap(
        &mut self,
        tile: Tile,
        monster_type: &MonsterTypeId,
        dice: &mut dyn Dice,
    ) -> TrapOutcome;
    /// The tiles of a submap whose terrain a monster may spawn on: passable
    /// and outdoors. Whether a creature stands there, or the player sees it,
    /// Monsters checks itself.
    fn spawn_tiles(&self, submap: SubmapPosition) -> Vec<Tile>;
}

/// The vehicle parts on the tiles monsters walk, as far as they step over
/// or bash them.
pub trait Vehicles {
    /// Whether a vehicle part stands on `tile`.
    fn has_part(&self, tile: Tile) -> bool;
    /// What stepping onto the vehicle part on `tile` costs, in moves, in place
    /// of its terrain and furniture: 0 when the part is an obstacle. Only
    /// asked where [`Vehicles::has_part`] holds.
    fn move_cost(&self, tile: Tile) -> i32;
    /// Bashes the vehicle part on `tile` with `strength`. True when it broke.
    fn bash(&mut self, tile: Tile, strength: i32, dice: &mut dyn Dice) -> bool;
}

/// The characters, the player and NPCs, as far as monsters find them.
pub trait Characters {
    /// The player's character.
    fn player(&self) -> CharacterId;
    /// Every character in the Reality bubble, and the tile it stands on.
    fn characters(&self) -> Vec<(CharacterId, Tile)>;
}

/// A dead monster's corpse, as Monsters decides it: Items makes the item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corpse {
    /// Whose corpse it is.
    pub monster_type: MonsterTypeId,
    /// The turn the monster died.
    pub died: Turns,
    /// The monster's own name, if it had one.
    pub name: Option<String>,
    /// When the corpse would have upgraded, had the monster lived.
    pub upgrade_time: Option<Turns>,
    /// How damaged the corpse is, from the overkill that killed the monster.
    pub damage: i32,
    /// How badly burnt the corpse is: 0 unless the monster died on fire.
    pub burnt: i32,
    /// What the corpse is marked with.
    pub marks: Vec<CorpseMark>,
}

/// A mark a corpse carries from how its monster died.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CorpseMark {
    /// A pacified zombie's: it may rise pacified.
    Pacified,
    /// A pacified zombie's that won't: it rises hostile.
    Mutilated,
    /// The monster had run out of ammunition.
    OutOfAmmunition,
}

/// What a monster's death leaves among the items on the ground.
pub trait Items {
    /// Leaves `corpse` on `tile`. Rolling the bionics inside it, from its
    /// monster type's harvest, is an Items rule, so the call takes the dice.
    fn leave_corpse(&mut self, tile: Tile, corpse: &Corpse, dice: &mut dyn Dice);
    /// Drops a dead monster's death drops on `tile`, rolled from `group`.
    fn drop_death_drops(&mut self, tile: Tile, group: &ItemGroupId, dice: &mut dyn Dice);
}

/// How far a monster sees, by day and by night, in tiles.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Vision {
    /// By daylight.
    pub day: i32,
    /// In the dark.
    pub night: i32,
}

/// A kind of scent, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScentTypeId(pub String);

/// What a monster can sense. Planning asks it from many monsters at once, so
/// it only reads.
pub trait Perception: Sync {
    /// Whether the monster on `viewer`, with `vision`, sees `target`.
    fn sees(&self, viewer: Tile, vision: Vision, target: Creature) -> bool;
    /// How strong the scent on `tile` is: 0 for none.
    fn scent(&self, tile: Tile) -> i32;
    /// What kind of scent is on `tile`.
    fn scent_type(&self, tile: Tile) -> Option<ScentTypeId>;
    /// The light level on `tile`.
    fn light(&self, tile: Tile) -> f32;
}

/// A damage type, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DamageTypeId(pub String);

/// **Harm** of one damage type.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmUnit {
    /// The damage type.
    pub damage_type: DamageTypeId,
    /// How much.
    pub amount: f32,
    /// How much armour it ignores.
    pub armour_penetration: f32,
}

/// **Harm**: damage of one or more types landing on a creature.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Harm {
    /// One unit per damage type.
    pub units: Vec<HarmUnit>,
}

/// A monster's armour against each damage type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Armour {
    /// The armour per damage type; a type not listed has none.
    pub per_damage_type: Vec<(DamageTypeId, f32)>,
}

/// Where **Harm** crosses between Monsters and **Combat**: the attacks a
/// monster makes, and the Harm that lands on one.
pub trait Combat {
    /// The monster on `attacker` attacks `target` in melee with `accuracy`,
    /// dealing `harm` if it hits. The hit points the target lost, or `None`
    /// for a miss.
    fn melee_attack(
        &mut self,
        attacker: Tile,
        target: Creature,
        accuracy: i32,
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> Option<i32>;
    /// The monster on `attacker` fires `gun` at `aim`.
    fn ranged_attack(&mut self, attacker: Tile, aim: Tile, gun: &ItemTypeId, dice: &mut dyn Dice);
    /// `harm` lands on the monster on `victim`, through `armour`. The hit
    /// points it takes off.
    fn harm_received(
        &mut self,
        victim: Tile,
        armour: &Armour,
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> i32;
}

/// What NPC society says about characters and the monsters they keep.
pub trait NpcSociety {
    /// The monster faction a character counts as.
    fn faction_of(&self, character: CharacterId) -> FactionId;
    /// The monster on `attacker` attacked `character`, who may turn on it.
    fn attacked_by_monster(&mut self, character: CharacterId, attacker: Tile);
    /// The monster on `monster` becomes `owner`'s pet.
    fn make_pet(&mut self, monster: Tile, owner: CharacterId);
    /// The character the monster on `monster` is bonded to, if any.
    fn bonded_character(&self, monster: Tile) -> Option<CharacterId>;
    /// The character riding the monster on `monster`, if any.
    fn rider(&self, monster: Tile) -> Option<CharacterId>;
    /// The character holding the monster on `monster` on a leash, if any.
    fn leash_holder(&self, monster: Tile) -> Option<CharacterId>;
}

/// A field emission, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EmitId(pub String);

/// What the fields on a tile did to the monster standing in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldOutcome {
    /// The hit points they took off, after armour.
    pub hit_points_lost: i32,
    /// The effects they gave it.
    pub effects: Vec<Effect>,
}

/// The fields on a monster's tile, and the fields a monster gives off.
pub trait Fields {
    /// The fields on `tile` act on the monster of `monster_type` standing in it.
    fn act_on_monster(
        &mut self,
        tile: Tile,
        monster_type: &MonsterTypeId,
        dice: &mut dyn Dice,
    ) -> FieldOutcome;
    /// Emits `emission` on `tile`.
    fn emit(&mut self, tile: Tile, emission: &EmitId, dice: &mut dyn Dice);
}

/// A city, as far as a Horde wanders toward it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct City {
    /// Its centre, on the overmap.
    pub centre: SubmapPosition,
    /// Its size, in overmap tiles.
    pub size: i32,
}

/// What World generation made of the world beyond the Reality bubble.
pub trait WorldGeneration {
    /// The city nearest to `from`, if there is one.
    fn nearest_city(&self, from: SubmapPosition) -> Option<City>;
}

/// The hooks Content's scripts set on a monster's turn.
pub trait Scripting {
    /// The monster on `monster` starts to act.
    fn monster_turn_starts(&mut self, monster: Tile);
}

/// A hand-written special attack, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SpecialAttackId(pub String);

/// A hand-written death effect, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeathEffectId(pub String);

/// A hand-written defence, by its **Content** id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DefenceId(pub String);

/// The special attacks, death effects and defences that are code, not
/// **Content**, and that Monsters has not ported yet (ADR 0007).
pub trait HandWrittenSpecials {
    /// The monster on `monster` tries `attack`. True when it was used.
    fn special_attack(
        &mut self,
        attack: &SpecialAttackId,
        monster: Tile,
        dice: &mut dyn Dice,
    ) -> bool;
    /// The monster that died on `monster` sets off `effect`.
    fn death_effect(&mut self, effect: &DeathEffectId, monster: Tile, dice: &mut dyn Dice);
    /// The monster on `monster`, just hit by `attacker`, defends itself with `defence`.
    fn defence(
        &mut self,
        defence: &DefenceId,
        monster: Tile,
        attacker: Option<Creature>,
        dice: &mut dyn Dice,
    );
}

/// Every Port a monster's turn reaches, lent for the turn.
pub struct Neighbours<'world> {
    /// The Reality bubble.
    pub reality_bubble: &'world mut dyn RealityBubble,
    /// Vehicles.
    pub vehicles: &'world mut dyn Vehicles,
    /// Characters.
    pub characters: &'world dyn Characters,
    /// Items.
    pub items: &'world mut dyn Items,
    /// Perception.
    pub perception: &'world dyn Perception,
    /// Combat.
    pub combat: &'world mut dyn Combat,
    /// NPC society.
    pub npc_society: &'world mut dyn NpcSociety,
    /// Fields.
    pub fields: &'world mut dyn Fields,
    /// Scripting.
    pub scripting: &'world mut dyn Scripting,
    /// The specials not yet ported.
    pub specials: &'world mut dyn HandWrittenSpecials,
}
