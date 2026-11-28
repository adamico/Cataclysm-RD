//! The **Ports** of Fields: what Fields needs from its neighbouring contexts,
//! stated in Fields' own terms (ADR 0006).
//!
//! Each trait is as narrow as the Fields rules need. **Adapters**, stubs
//! included, implement them; Fields never names another context's crate.
//!
//! - [`SubmapStore`], [`BubbleCaches`], [`BubbleMap`] and [`MapData`] face the
//!   **Reality bubble**: the loaded submaps, their terrain and furniture, and the
//!   caches a field change invalidates.
//! - [`Items`] faces **Items**: what burns on a tile and what it leaves behind.
//! - [`Combat`] faces **Combat**: every question about a **Creature** standing
//!   in a field, and every **Harm** or effect a field gives it.
//! - [`Time`] is the shared kernel's **Time**, as far as Fields reads it.

use crate::content::{FieldTypeId, Turns};
use crate::field::Field;
use crate::storage::{LocalTile, SubmapFields, SubmapPosition, SubmapTile, Tripoint};
use dice::Dice;

/// A terrain, as the Reality bubble names it. Opaque to Fields.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TerrainId(pub u32);

/// A piece of furniture, as the Reality bubble names it. Opaque to Fields.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct FurnitureId(pub u32);

/// The loaded submaps the Reality bubble lends to Fields: each one's field
/// storage, plus the per-tile state the Fields rules read and change.
pub trait SubmapStore {
    /// The field storage of the submap at `submap`, or `None` when it isn't loaded.
    fn fields(&self, submap: SubmapPosition) -> Option<&SubmapFields>;
    /// The same storage, to change it.
    fn fields_mut(&mut self, submap: SubmapPosition) -> Option<&mut SubmapFields>;
    /// The field on a tile, or `None` when its submap isn't loaded.
    fn field(&self, tile: SubmapTile) -> Option<&Field> {
        self.fields(tile.submap)
            .map(|fields| fields.get(tile.local))
    }
    /// The same field, to change it.
    fn field_mut(&mut self, tile: SubmapTile) -> Option<&mut Field> {
        self.fields_mut(tile.submap)
            .map(|fields| fields.get_mut(tile.local))
    }
    /// The terrain on a tile.
    fn terrain(&self, submap: SubmapPosition, tile: LocalTile) -> TerrainId;
    /// The furniture on a tile.
    fn furniture(&self, submap: SubmapPosition, tile: LocalTile) -> FurnitureId;
    /// Replaces the terrain on a tile, as a fire burning it away does.
    fn set_terrain(&mut self, submap: SubmapPosition, tile: LocalTile, terrain: TerrainId);
    /// Replaces the furniture on a tile.
    fn set_furniture(&mut self, submap: SubmapPosition, tile: LocalTile, furniture: FurnitureId);
    /// The radiation on a tile.
    fn radiation(&self, submap: SubmapPosition, tile: LocalTile) -> i32;
    /// Sets the radiation on a tile.
    fn set_radiation(&mut self, submap: SubmapPosition, tile: LocalTile, radiation: i32);
    /// Whether the tile has a floor, from the map's floor cache. The cache
    /// starts all false and is rebuilt by the map, not by Fields.
    fn floor_cache(&self, submap: SubmapPosition, tile: LocalTile) -> bool;
    /// Marks the submap as no longer uniform, because a field was added to it.
    fn mark_not_uniform(&mut self, submap: SubmapPosition);
}

/// The Reality bubble's caches that a field change invalidates.
pub trait BubbleCaches {
    /// Whether the submap is properly requested, that is inside the bubble
    /// and simulated in full. Fields skips some rules outside it.
    fn is_properly_requested(&self, submap: SubmapPosition) -> bool;
    /// Marks the transparency cache dirty around the submap: a field changed
    /// what can be seen through.
    fn set_transparency_cache_dirty(&mut self, submap: SubmapPosition);
    /// Marks the seen cache dirty around the submap.
    fn set_seen_cache_dirty(&mut self, submap: SubmapPosition);
    /// A field of type `field_type` was added at `point`.
    fn field_added(&mut self, point: Tripoint, field_type: FieldTypeId);
    /// A field of type `field_type` was removed at `point`.
    fn field_removed(&mut self, point: Tripoint, field_type: FieldTypeId);
}

/// The Reality bubble's geometry, in absolute map squares, for the rules that
/// spread a field across the map.
pub trait BubbleMap {
    /// Whether nothing can pass through the tile.
    fn impassable(&self, point: Tripoint) -> bool;
    /// Whether gas seeps through the tile although it is impassable.
    fn permeable(&self, point: Tripoint) -> bool;
    /// Whether a rotated vehicle blocks the diagonal step from `from` to `to`.
    fn obstructed_by_vehicle_rotation(&self, from: Tripoint, to: Tripoint) -> bool;
    /// The distance between two tiles, square or round depending on the
    /// game's distance option.
    fn distance(&self, from: Tripoint, to: Tripoint) -> i32;
    /// The vehicle part on the tile, if any.
    fn vehicle_at(&self, point: Tripoint) -> Option<VehicleTile>;
}

/// What Fields needs to know about a vehicle on a tile.
#[derive(Copy, Clone, Debug, Default)]
pub struct VehicleTile {
    /// Whether the tile is inside the vehicle.
    pub is_inside: bool,
    /// Whether a part on the tile keeps fields off its occupant.
    pub nofields: bool,
}

/// The terrain and furniture flags the Fields rules read.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MapFlag {
    /// Burns as fuel.
    Flammable,
    /// Burns, and leaves ash when it burns away.
    FlammableAsh,
    /// Burns slowly.
    FlammableHard,
    /// Holds a fire, so that it doesn't spread from the tile.
    FireContainer,
    /// Has no floor: what is on the tile falls a level.
    NoFloor,
    /// Sealed: fields stay out of what it holds.
    Sealed,
    /// Lets a field affect what is on the tile although it is sealed.
    AllowFieldEffect,
    /// Deep water to swim in.
    Swimmable,
    /// Lets gas through.
    Permeable,
    /// Fungal, so fungicidal gas kills it.
    Fungus,
}

/// The catalogue of terrain and furniture types.
pub trait MapData {
    /// Whether a terrain has `flag`.
    fn terrain_has_flag(&self, terrain: TerrainId, flag: MapFlag) -> bool;
    /// Whether a piece of furniture has `flag`.
    fn furniture_has_flag(&self, furniture: FurnitureId, flag: MapFlag) -> bool;
    /// What it costs to move onto a terrain.
    fn terrain_move_cost(&self, terrain: TerrainId) -> i32;
    /// What a piece of furniture adds to the cost of moving onto its tile.
    fn furniture_move_cost(&self, furniture: FurnitureId) -> i32;
    /// The pit a fire leaves when it burns a floor away.
    fn pit_terrain(&self) -> TerrainId;
    /// The dirt a fire leaves when it burns terrain away.
    fn dirt_terrain(&self) -> TerrainId;
    /// The ash a fire leaves when it burns furniture away.
    fn ash_furniture(&self) -> FurnitureId;
    /// No furniture.
    fn null_furniture(&self) -> FurnitureId;
}

/// What a fire on a tile accumulates while it burns the items there.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct FireData {
    /// The fire's intensity.
    pub fire_intensity: i32,
    /// Smoke the burning items gave off.
    pub smoke_produced: f32,
    /// Fuel the burning items gave the fire.
    pub fuel_produced: f32,
    /// Whether the fire burns inside a container.
    pub contained: bool,
}

/// An item taken off a tile, opaque to Fields, ready to be put back on one.
#[derive(Debug, PartialEq, Eq)]
pub struct DetachedItem(pub u64);

/// The items on a tile, addressed by their index on the tile.
pub trait Items {
    /// How many items are on the tile.
    fn count(&self, at: SubmapTile) -> usize;
    /// The weight of an item, in grams.
    fn weight_g(&self, at: SubmapTile, index: usize) -> i64;
    /// Burns an item in the fire described by `fire`, adding the fuel and smoke
    /// it gives. Burning may draw, so it takes the dice. True when the item
    /// burned away.
    fn burn(
        &mut self,
        at: SubmapTile,
        index: usize,
        fire: &mut FireData,
        dice: &mut dyn Dice,
    ) -> bool;
    /// What an item leaves behind when `burned_g` grams of it burn, such as ash.
    /// A stub that replays hands out the products recorded for the burn it
    /// just answered.
    fn burnproducts(&mut self, at: SubmapTile, index: usize, burned_g: i64) -> Vec<DetachedItem>;
    /// Takes out of an item everything it holds that can be removed.
    fn take_removable_contents(&mut self, at: SubmapTile, index: usize) -> Vec<DetachedItem>;
    /// Takes an item off the tile.
    fn erase(&mut self, at: SubmapTile, index: usize) -> DetachedItem;
    /// Puts an item on the tile.
    fn push(&mut self, at: SubmapTile, item: DetachedItem);
    /// Whether an item can burn.
    fn flammable(&self, at: SubmapTile, index: usize) -> bool;
    /// Whether an item is a rock.
    fn is_rock(&self, at: SubmapTile, index: usize) -> bool;
    /// An item's age, in turns.
    fn age(&self, at: SubmapTile, index: usize) -> Turns;
    /// Makes an item new again.
    fn set_age_zero(&mut self, at: SubmapTile, index: usize);
}

/// A **Creature**, as Combat names it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct CreatureId(pub u32);

/// The damage types a field deals.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DamageType {
    /// Acid burns.
    Acid,
    /// Fire and heat.
    Heat,
    /// Electric shock.
    Electric,
}

/// Groups of materials a creature can be made of.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MaterialGroup {
    /// Flesh of any kind.
    Flesh,
    /// Materials that burn.
    Flammable,
    /// Materials that resist fire.
    Flameres,
    /// Flesh or vegetable matter.
    FleshNVeg,
}

/// How a message to the player reads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MessageType {
    /// Good news.
    Good,
    /// Bad news.
    Bad,
    /// Both.
    Mixed,
    /// A warning.
    Warning,
    /// Information.
    Info,
    /// Neither good nor bad.
    Neutral,
}

/// Where **Harm** to a **Creature** crosses out of Fields.
///
/// Queries answer what Fields asks about a creature standing in a field;
/// sinks are every call that changes one. Fields decides, draws and calls;
/// Combat deals the harm. Body parts, effects, traits, flags and materials
/// are named by their **Content** ids.
pub trait Combat {
    /// Whether the creature is a monster.
    fn is_monster(&self, creature: CreatureId) -> bool;
    /// Whether the creature is a character: the player or an NPC.
    fn is_character(&self, creature: CreatureId) -> bool;
    /// Whether the creature is the player.
    fn is_avatar(&self, creature: CreatureId) -> bool;
    /// Where the creature is, in absolute map squares.
    fn position(&self, creature: CreatureId) -> Tripoint;
    /// Whether the character is in a vehicle.
    fn in_vehicle(&self, creature: CreatureId) -> bool;
    /// Whether the character has a trait or mutation.
    fn has_trait(&self, creature: CreatureId, trait_id: &str) -> bool;
    /// Whether the character has a bionic, switched on.
    fn has_active_bionic(&self, creature: CreatureId, bionic: &str) -> bool;
    /// Whether the character wears an item of type `item_type`.
    fn is_wearing(&self, creature: CreatureId, item_type: &str) -> bool;
    /// Whether the character wears something with `flag`.
    fn worn_with_flag(&self, creature: CreatureId, flag: &str) -> bool;
    /// Whether the creature lies on the ground.
    fn is_on_ground(&self, creature: CreatureId) -> bool;
    /// Whether the character has both arms.
    fn has_two_arms(&self, creature: CreatureId) -> bool;
    /// Whether electricity can't harm the creature.
    fn is_electricity_immune(&self, creature: CreatureId) -> bool;
    /// Whether the creature is underwater.
    fn is_underwater(&self, creature: CreatureId) -> bool;
    /// The creature's armour against `damage_type` on a body part.
    fn get_armor_type(&self, creature: CreatureId, damage_type: DamageType, body_part: &str)
    -> i32;
    /// The creature's armour against cuts on a body part.
    fn get_armor_cut(&self, creature: CreatureId, body_part: &str) -> i32;
    /// The creature's environmental resistance on a body part.
    fn get_env_resist(&self, creature: CreatureId, body_part: &str) -> i32;
    /// How much of a body part the character's worn items cover, summed over them.
    fn worn_coverage(&self, creature: CreatureId, body_part: &str) -> i32;
    /// The mutation category the character is furthest along.
    fn get_highest_category(&self, creature: CreatureId) -> String;
    /// Every body part the creature has.
    fn get_all_body_parts(&self, creature: CreatureId) -> Vec<String>;
    /// A random body part, weighted by size. Combat draws it.
    fn get_random_body_part(&mut self, creature: CreatureId, dice: &mut dyn Dice) -> String;
    /// Whether the creature is immune to fields of `field_type`.
    fn is_immune_field(&self, creature: CreatureId, field_type: FieldTypeId) -> bool;
    /// Whether the creature is immune to an effect.
    fn is_immune_effect(&self, creature: CreatureId, effect: &str) -> bool;
    /// Whether the monster is underground, digging.
    fn digging(&self, creature: CreatureId) -> bool;
    /// Whether the monster can dig.
    fn digs(&self, creature: CreatureId) -> bool;
    /// Whether the monster flies.
    fn flies(&self, creature: CreatureId) -> bool;
    /// Whether the monster has a monster flag.
    fn has_monster_flag(&self, creature: CreatureId, flag: &str) -> bool;
    /// Whether the creature is made of `material`.
    fn made_of(&self, creature: CreatureId, material: &str) -> bool;
    /// Whether the creature is made of liquid.
    fn made_of_liquid(&self, creature: CreatureId) -> bool;
    /// Whether the creature is made of any material of `group`.
    fn made_of_any(&self, creature: CreatureId, group: MaterialGroup) -> bool;
    /// Whether the monster belongs to a species.
    fn in_species(&self, creature: CreatureId, species: &str) -> bool;

    /// Deals `amount` of `damage_type` to a body part, through armour, and
    /// returns the damage dealt. Combat may draw.
    fn deal_damage(
        &mut self,
        creature: CreatureId,
        body_part: &str,
        damage_type: DamageType,
        amount: i32,
        dice: &mut dyn Dice,
    ) -> i32;
    /// Takes `amount` hit points off a body part, past armour.
    fn apply_damage(&mut self, creature: CreatureId, body_part: &str, amount: i32);
    /// Takes `amount` hit points off every body part of the character.
    fn hurtall(&mut self, creature: CreatureId, amount: i32);
    /// Gives the creature an effect for `duration`, on a body part or the whole body.
    fn add_effect(
        &mut self,
        creature: CreatureId,
        effect: &str,
        duration: Turns,
        body_part: Option<&str>,
        intensity: i32,
    );
    /// Gives the creature an environmental effect, which it may resist through
    /// `vector` (a body part such as the eyes or mouth) against `strength`.
    /// Combat draws the resistance roll. True when the effect took hold.
    #[expect(
        clippy::too_many_arguments,
        reason = "the effect, its vector, strength, duration, body part and intensity are all Fields' to decide"
    )]
    fn add_env_effect(
        &mut self,
        creature: CreatureId,
        effect: &str,
        vector: &str,
        strength: i32,
        duration: Turns,
        body_part: Option<&str>,
        intensity: i32,
        dice: &mut dyn Dice,
    ) -> bool;
    /// Irradiates the creature with `rads`. False when it is radiation-proof.
    fn irradiate(&mut self, creature: CreatureId, rads: f32, dice: &mut dyn Dice) -> bool;
    /// Adds pain.
    fn mod_pain(&mut self, creature: CreatureId, amount: i32);
    /// Adds moves, or takes them away when `amount` is negative.
    fn mod_moves(&mut self, creature: CreatureId, amount: i32);
    /// Lets the creature die if its harm has killed it.
    fn check_dead_state(&mut self, creature: CreatureId);
    /// Teleports the creature somewhere nearby. Combat may draw.
    fn teleport(&mut self, creature: CreatureId, dice: &mut dyn Dice);
    /// Turns the monster fungal. True when it turned.
    fn make_fungus(&mut self, creature: CreatureId) -> bool;
    /// Tells the player something: `player` when it is about the player,
    /// `npc` when it is about an NPC the player sees (`None`: only the player
    /// hears of it). With no creature, the message is for the player alone.
    fn message(
        &mut self,
        creature: Option<CreatureId>,
        message_type: MessageType,
        player: &str,
        npc: Option<&str>,
    );
}

/// **Time** as Fields reads it: the current turn, and how many turns this
/// tick of the **Turn loop** covers.
#[derive(Copy, Clone, Debug)]
pub struct Time {
    /// The current turn, counted from the start of the game.
    pub turn: i32,
    /// How many turns this tick covers, at least 1.
    pub turns_this_tick: i32,
}

impl Time {
    /// How long this tick lasts, in turns.
    pub fn duration_this_tick(&self) -> Turns {
        self.turns_this_tick
    }

    /// Whether something that happens once every `frequency` turns happens in
    /// this tick. Turns divide by truncating toward zero, as in the Baseline.
    pub fn once_every_this_tick(&self, frequency: Turns) -> bool {
        if frequency <= 0 {
            return false;
        }
        let to = self.turn;
        let from = to - self.duration_this_tick();
        (to / frequency) - (from / frequency) > 0
    }
}

pub(crate) fn loaded_tile(
    store: &dyn SubmapStore,
    submap: SubmapPosition,
    local: LocalTile,
) -> Option<SubmapTile> {
    store.fields(submap)?;
    Some(SubmapTile { submap, local })
}
