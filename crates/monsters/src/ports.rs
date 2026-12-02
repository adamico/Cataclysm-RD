//! The **Ports** of Monsters: what Monsters needs from its neighbouring
//! contexts, stated in Monsters' own terms (ADR 0006, ADR 0007).
//!
//! Each is fulfilled by an **Adapter** in a crate of its own; Monsters never
//! names another context's crate. Where the other side may draw, the call
//! takes the dice, and a replay stub answers it as a recorded foreign call.
//!
//! - [`RealityBubble`]: the tiles of the Reality bubble as BN's map answers
//!   for them, terrain, furniture and vehicles together: flags, move costs,
//!   doors, bashing and traps, and how loud a sound is when it reaches a
//!   tile. Whether a monster takes a step, where it spawns, and what it
//!   makes of a sound it hears, is its own judgement, in Monsters' rules.
//! - [`Characters`]: which character is the player, every character in the
//!   Reality bubble with its tile, and the player's sight for spawning.
//! - [`Items`]: what a death leaves behind, its corpse and its death drops,
//!   and the items a monster leaves on the ground.
//! - [`Perception`]: what a monster senses: sight and smell. Hearing is not
//!   here: a sound reaches Monsters through its interface, and the Reality
//!   bubble says how loud it is where a monster stands.
//! - [`Light`]: the light level on a tile, which sets how far a monster sees.
//! - [`Combat`]: attacks a monster makes, and **Harm** it receives.
//! - [`NpcSociety`]: factions, aggro, pets, bonding, riding and leashing.
//! - [`Fields`]: the fields on a monster's tile, and the fields it emits.
//! - [`WorldGeneration`]: the cities Hordes wander toward, and the overmap
//!   terrain they cross.
//! - [`Scripting`]: the Lua hooks Content's scripts set on monsters and Hordes.
//!
//! Two are temporary seams onto Monsters' own code that is not ported yet,
//! not neighbouring contexts. Each goes away once that code is ported:
//!
//! - [`HandWrittenSpecials`]: the special attacks, death effects and
//!   defences written as code.
//! - [`Pathfinding`]: the routes monsters walk.
//!
//! [`Neighbours`] lends a turn every Port it needs at once.

use dice::Dice;

use crate::content::{
    DamageTypeId, DeathEffectId, DefenceId, EffectId, EmitId, FactionId, FieldTypeId,
    HordeBehaviourId, ItemGroupId, ItemTypeId, MonsterTypeId, ScentTypeId, SpecialAttackId,
    TerrainId,
};
use crate::creature::{CharacterId, Creature};
use crate::monster::{Attitude, Effect};
use crate::observables::Sound;
use crate::position::{SubmapPosition, Tile, Turns};

/// The terrain and furniture flags Monsters reads, as BN's map answers for them.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MapFlag {
    /// Cuts what walks onto it.
    Sharp,
    /// Scrapes what walks onto it.
    Rough,
    /// Has no floor: what stands on it falls a level.
    NoFloor,
    /// Water to swim in.
    Swimmable,
    /// Water too deep to wade.
    DeepWater,
    /// Can be climbed.
    Climbable,
    /// Can be burrowed through.
    Burrowable,
    /// Can be dug.
    Diggable,
    /// A ramp up a level.
    RampUp,
    /// A ramp down a level.
    RampDown,
    /// Stairs or a ladder up a level.
    GoesUp,
    /// Stairs or a ladder down a level.
    GoesDown,
    /// Water filling the whole tile, up to the level above.
    WaterCube,
    /// A liquid.
    Liquid,
    /// Flat ground or a road.
    FlatGround,
    /// May give way under what stands on it.
    Unstable,
    /// Blocks sight.
    NoSight,
    /// A passage only small creatures fit through.
    SmallPassage,
}

/// A trap on a tile, as far as a monster judges it before it steps there.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrapFacts {
    /// Whether it does no harm, so a monster need not avoid it.
    pub benign: bool,
    /// How hard it is to notice and step around.
    pub avoidance: i32,
}

/// What a trap did to the monster that sprang it, for Monsters to apply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrapOutcome {
    /// The **Harm** it deals the monster, one for each foot or leg it hurts,
    /// in the order the trap deals them: each lands through [`Combat`] in
    /// turn. Empty when it deals none.
    pub harms: Vec<Harm>,
    /// The effects it gives the monster.
    pub effects: Vec<Effect>,
    /// The tile it moves the monster to, if it moves it.
    pub moved_to: Option<Tile>,
    /// The moves it costs the monster, such as stumbling over a cot or
    /// stepping on a spiked board: 0 when it costs none.
    pub moves_lost: i32,
}

/// A way a field harms what stands in it, which some monsters are immune to.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum FieldDanger {
    /// Gives off fumes.
    Fume,
    /// Burns with acid.
    Acid,
    /// Burns with fire.
    Fire,
    /// Shocks with electricity.
    Electricity,
}

/// A field on a tile that harms some of what stands in it, as BN's field
/// type describes it. Whether it harms a given monster is Monsters' rule,
/// from these facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DangerousField {
    /// The kind of field.
    pub field_type: FieldTypeId,
    /// How it harms, as many ways as its type has.
    pub dangers: Vec<FieldDanger>,
    /// The monster types it never harms.
    pub harmless_to: Vec<MonsterTypeId>,
}

/// What on a tile may harm a monster that steps there, as the map answers
/// for it. Whether a monster steps there, or is frightened by it, is
/// Monsters' rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileDangers {
    /// Whether its terrain is lava.
    pub lava: bool,
    /// Whether its terrain is an open pit, spiked, glass-lined or plain.
    pub open_pit: bool,
    /// The intensity of the fire burning on it: 0 when none is.
    pub fire_intensity: i32,
    /// Whether electricity is on it.
    pub electricity: bool,
    /// The fields on it that harm some of what stands in them.
    pub dangerous_fields: Vec<DangerousField>,
}

/// The loaded local world around the player, as BN's map answers for its
/// tiles: terrain, furniture, vehicles and traps together. The facts it
/// gives are the same for every monster; what a monster makes of them is
/// Monsters' own.
pub trait RealityBubble {
    /// Whether the tile is inside the Reality bubble.
    fn is_inside(&self, tile: Tile) -> bool;
    /// The Reality bubble's north-west tile, where BN's map counts its own
    /// coordinates from: a spawn point's newborn that can't have its own
    /// tile draws a tile near it in those coordinates. Only `x` and `y`
    /// count.
    fn north_west(&self) -> Tile;
    /// Whether the terrain or furniture on the tile has `flag`.
    fn has_flag(&self, tile: Tile, flag: MapFlag) -> bool;
    /// What it costs to step onto `tile`, in moves, as BN's map counts it:
    /// 0 when it is impassable, then a vehicle part's cost, then the
    /// terrain's and the furniture's.
    fn move_cost(&self, tile: Tile) -> i32;
    /// Whether a creature can move from `from` to the next tile `to`: one
    /// that may bash its way, flies, or goes by a ramp, as each flag says.
    fn valid_move(&self, from: Tile, to: Tile, bash: bool, flying: bool, via_ramp: bool) -> bool;
    /// Whether the tile is outdoors.
    fn is_outside(&self, tile: Tile) -> bool;
    /// Whether the tile has a floor of its own terrain.
    fn has_floor(&self, tile: Tile) -> bool;
    /// Whether the tile has a floor, or something under it holds a creature up.
    fn has_floor_or_support(&self, tile: Tile) -> bool;
    /// How hard the tile is to climb onto: 0 when it can't be climbed.
    fn climb_difficulty(&self, tile: Tile) -> i32;
    /// Whether a vehicle part with a place to board stands on the tile.
    fn has_boardable_part(&self, tile: Tile) -> bool;
    /// Whether a vehicle part that blocks the way stands on the tile.
    fn has_vehicle_obstacle(&self, tile: Tile) -> bool;
    /// Whether a vehicle the player owns stands on the tile.
    fn has_player_owned_vehicle(&self, tile: Tile) -> bool;
    /// Whether every tile of the submap is alike, so one tile answers for all.
    fn is_uniform(&self, submap: SubmapPosition) -> bool;
    /// Whether the door on `tile` can be opened, from inside a building or out.
    fn can_open_door(&self, tile: Tile, from_inside: bool) -> bool;
    /// Opens the door on `tile`. True when it opened.
    fn open_door(&mut self, tile: Tile, from_inside: bool) -> bool;
    /// Whether anything on `tile` can be bashed.
    fn is_bashable(&self, tile: Tile) -> bool;
    /// Whether the terrain on `tile` can be bashed.
    fn is_bashable_terrain(&self, tile: Tile) -> bool;
    /// How hard what is on `tile` is to bash, for a basher of `strength`:
    /// 0 when it can't be bashed.
    fn bash_rating(&self, tile: Tile, strength: i32) -> i32;
    /// Bashes what is on `tile` with `strength`. True when it broke.
    fn bash(&mut self, tile: Tile, strength: i32, dice: &mut dyn Dice) -> bool;
    /// The trap on `tile`, if any: the terrain's own trap first.
    fn trap(&self, tile: Tile) -> Option<TrapFacts>;
    /// Springs the trap on `tile` on the monster of `monster_type` standing
    /// there. What it did, for Monsters to apply. Whether the monster avoids
    /// it is Monsters' rule.
    fn spring_trap(
        &mut self,
        tile: Tile,
        monster_type: &MonsterTypeId,
        dice: &mut dyn Dice,
    ) -> TrapOutcome;
    /// How loud `sound`, one of the turn's sounds, is when it reaches
    /// `listener`, and the ambient noise there, both in hundredths of a
    /// decibel: `(heard, ambient)`. The map carries the sound over its
    /// terrain, walls and floors, and from where the listener stands sees
    /// its source or not; the ambient noise comes from the weather and the
    /// wind, indoors or out, above ground or below. Whether the monster
    /// there hears it is Monsters' rule. Unless an Adapter says otherwise,
    /// no sound reaches anyone: `(0, 0)`.
    fn sound_at(&self, _sound: &Sound, _listener: Tile) -> (i32, i32) {
        (0, 0)
    }
    /// What on `tile` may harm a monster that steps there: lava, an open
    /// pit, fire and its intensity, electricity, and dangerous fields.
    fn dangers(&self, tile: Tile) -> TileDangers;
    /// Whether a rotated vehicle's frame stands across the diagonal step from
    /// `from` to the next tile `to`, so a creature can't squeeze through
    /// (`map::obstructed_by_vehicle_rotation`). Unless an Adapter says
    /// otherwise, nothing does.
    fn vehicle_rotation_obstructs(&self, _from: Tile, _to: Tile) -> bool {
        false
    }
    /// The tiles of the clearest straight line from `from` to `to`, after
    /// `from` and up to `to`, as BN's map finds it (`map::find_clear_path`):
    /// of the lines between them, the first the map sees through, else the
    /// ideal one. Unless an Adapter says otherwise, none: the way is open.
    fn clear_path(&self, _from: Tile, _to: Tile) -> Vec<Tile> {
        Vec::new()
    }
    /// The tile of a moving vehicle that a monster on `from` sees within
    /// `range` tiles and would aim at, its controls first and else the
    /// nearest part on the line to it, as BN's gun attack finds it. Unless
    /// an Adapter says otherwise, none moves.
    fn moving_vehicle_aim(&self, _from: Tile, _range: i32) -> Option<Tile> {
        None
    }
}

/// The characters, the player and NPCs, as far as monsters find them.
pub trait Characters {
    /// The player's character.
    fn player(&self) -> CharacterId;
    /// Every character in the Reality bubble, and the tile it stands on.
    fn characters(&self) -> Vec<(CharacterId, Tile)>;
    /// How dangerous `character` looks to a monster that weighs its targets,
    /// from its weapon, size and armour, as BN's `Character::power_rating`.
    fn power_rating(&self, character: CharacterId) -> f32;
    /// Whether the player sees `tile` as BN's spawning checks it: a line of
    /// sight on the map from the player's tile, within half the map's width
    /// and the player's sight range at the ambient light of the player's
    /// level. Not what the player sees: no clairvoyance, no light on the tile.
    fn player_sees_for_spawning(&self, tile: Tile) -> bool;
    /// Whether `character` has `effect` now, as BN's `Creature::has_effect`
    /// on any body part: a grabbing monster keeps its hold only while a
    /// grabbed creature stands next to it. Unless an Adapter says
    /// otherwise, no character has any effect: `false`.
    fn has_effect(&self, _character: CharacterId, _effect: &EffectId) -> bool {
        false
    }
    /// Whether `character` has the trait `trait_name`, such as toxic flesh,
    /// which poisons a monster that bites it. Unless an Adapter says
    /// otherwise, no character has any trait: `false`.
    fn has_trait(&self, _character: CharacterId, _trait_name: &str) -> bool {
        false
    }
    /// Whether `character` is a hallucination, as BN's
    /// `Creature::is_hallucination`: a monster friendly to the player ignores
    /// a hallucinated NPC it would not be friendly to. Unless an Adapter says
    /// otherwise, no character is one: `false`.
    fn is_hallucination(&self, _character: CharacterId) -> bool {
        false
    }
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

/// The items monsters leave on the ground.
pub trait Items {
    /// Leaves `corpse` on `tile`. Rolling the bionics inside it, from its
    /// monster type's harvest, is an Items rule, so the call takes the dice.
    fn leave_corpse(&mut self, tile: Tile, corpse: &Corpse, dice: &mut dyn Dice);
    /// Drops a dead monster's death drops on `tile`, rolled from `group`:
    /// a monster type's death drops, or the weapon it fights with. Items
    /// rolls the group, then keeps each item at its spawn rate, as BN's
    /// options set it, so the call takes the dice.
    fn drop_death_drops(&mut self, tile: Tile, group: &ItemGroupId, dice: &mut dyn Dice);
    /// Leaves one item of `item_type` on `tile`, such as the bear trap a
    /// monster breaks free of. Making the item is an Items rule that may
    /// draw (whether a variable-sized item fits), so the call takes the dice.
    fn spawn_item(&mut self, tile: Tile, item_type: &ItemTypeId, dice: &mut dyn Dice);
    /// Drops one item of `item_type` on `tile` that is already made, such
    /// as the bear trap a monster dies held in: the monster carried it,
    /// so nothing is rolled and the call takes no dice.
    fn drop_item(&mut self, tile: Tile, item_type: &ItemTypeId);
    /// Lays a stack of `count` eggs of `egg` on `tile`, a monster's
    /// clutch, dated `laid_on`, the turn they were due, and marked to hatch
    /// friendly when `friendly`, for a pet's. Making the stack and placing
    /// it, spilling over to nearby tiles when the tile can't hold it, are
    /// Items rules, so the call takes the dice.
    fn lay_eggs(
        &mut self,
        tile: Tile,
        egg: &ItemTypeId,
        count: i32,
        laid_on: Turns,
        friendly: bool,
        dice: &mut dyn Dice,
    );
}

/// The scent on a tile: how strong it is, and what kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scent {
    /// How strong it is: more than 0.
    pub strength: i32,
    /// What kind it is.
    pub kind: ScentTypeId,
}

/// What a monster senses: what it sees, and what it smells. Planning asks it
/// from many monsters at once, so it only reads.
pub trait Perception: Sync {
    /// Whether there is a line of sight from `viewer` to `target` within
    /// `range` tiles, and `target` isn't hidden. A negative `range` asks for
    /// the terrain alone, at any distance. How far a monster sees is
    /// Monsters' own rule. A monster `target` is named by the tile it
    /// stands on now.
    fn sees(&self, viewer: Tile, range: i32, target: Creature) -> bool;
    /// The scent a monster smells on `tile`, if any.
    fn smells(&self, tile: Tile) -> Option<Scent>;
    /// Whether there is a line of sight from `viewer` to the tile `target`
    /// within `range` tiles, whatever stands there: a monster looking where
    /// it might leap. Unless an Adapter says otherwise, it is answered as
    /// [`Perception::sees`] a monster standing on `target`.
    fn sees_tile(&self, viewer: Tile, range: i32, target: Tile) -> bool {
        self.sees(viewer, range, Creature::Monster(target))
    }
}

/// The light on the tiles of the Reality bubble. Planning asks it from many
/// monsters at once, so it only reads.
pub trait Light: Sync {
    /// The light level on `tile`.
    fn level(&self, tile: Tile) -> f32;
    /// Whether something lights `tile` beyond the light of the sky on its
    /// level, such as a lamp or a fire: a monster then sees it from as far
    /// as anyone can see. Unless an Adapter says otherwise, nothing does.
    fn is_lit(&self, _tile: Tile) -> bool {
        false
    }
    /// Whether `tile` is in sunlight: outdoors, by day, under a sky the
    /// weather lets the sun through.
    fn in_sunlight(&self, tile: Tile) -> bool;
}

/// **Harm** of one damage type.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmUnit {
    /// The damage type, which says which of the target's armour meets it.
    pub damage_type: DamageTypeId,
    /// How much damage, before armour and `scale`.
    pub amount: f32,
    /// How much armour it ignores.
    pub armour_penetration: f32,
    /// How much the armour it meets counts: 1 for all of it.
    pub armour_multiplier: f32,
    /// The share of `amount` that lands, from how well the attack went: 1
    /// for all of it.
    pub scale: f32,
}

/// **Harm**: damage of one or more types landing on a creature.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Harm {
    /// One unit per damage type.
    pub units: Vec<HarmUnit>,
}

/// What a melee hit dealt when it landed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarmOutcome {
    /// The damage it dealt in all: the hit points it took off.
    pub total: i32,
    /// What it dealt of each damage type, through the target's armour.
    pub per_damage_type: Vec<(DamageTypeId, i32)>,
    /// The body part it landed on: none for a target without body parts.
    pub body_part: Option<String>,
}

/// What **Harm** landing on a monster did to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonsterHarmOutcome {
    /// The hit points it took off, after armour.
    pub hit_points_lost: i32,
    /// The effects Combat put on the monster as the Harm landed, each as it
    /// stands on the monster after: Monsters keeps them as they are.
    pub effects: Vec<Effect>,
}

/// What Combat needs to fire a monster's gun attack: the gun, the mode it
/// fires in, and the stand-in shooter BN gives it, with the attack's stats
/// and skills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttackFacts {
    /// The monster that fires, by its identity.
    pub attacker: Tile,
    /// The tile it shoots at.
    pub aim: Tile,
    /// The gun it fires, by its item type.
    pub gun: ItemTypeId,
    /// The gun's mode for the range it fires at: empty for its default.
    pub mode: String,
    /// The ammunition the attack loads first, if it names any: else the
    /// gun's default.
    pub ammunition_slot: Option<ItemTypeId>,
    /// The ammunition the monster carries, and how much of each: Combat
    /// loads what fits the slot, the kind it has most of.
    pub ammunition: Vec<(ItemTypeId, i32)>,
    /// The monster type's gun attacks, each gun with the ammunition it
    /// names, which say what else fits the slot.
    pub guns: Vec<(ItemTypeId, Vec<ItemTypeId>)>,
    /// The shooter's skills and their levels.
    pub skills: Vec<(String, i32)>,
    /// The shooter's strength.
    pub strength: i32,
    /// The shooter's dexterity.
    pub dexterity: i32,
    /// The shooter's intelligence.
    pub intelligence: i32,
    /// The shooter's perception.
    pub perception: i32,
    /// Whether its shots never land critical hits.
    pub no_critical_hits: bool,
    /// Whether the monster is the player's friend, so the shooter follows
    /// the player.
    pub friendly: bool,
}

/// What came of a monster's gun attack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttackOutcome {
    /// The gun didn't have the ammunition to fire.
    OutOfAmmunition,
    /// The gun fired `rounds` shots of `ammunition`, if it loads any.
    Fired {
        /// The ammunition it loaded.
        ammunition: Option<ItemTypeId>,
        /// How many shots it fired, each a round spent.
        rounds: i32,
    },
}

/// The **Harm** one shot of a monster's gun landed on a monster, as Combat
/// dealt it: Monsters puts the effects on, takes the hit points off, and
/// the monster dies of it or reacts to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonsterHarm {
    /// The monster the shot hit, by its identity.
    pub monster: Tile,
    /// The effects the shot's Harm put on it, in the order Combat gave
    /// them, before it took the hit points off: a bullet or a cut deep
    /// enough makes it bleed.
    pub effects: Vec<Effect>,
    /// The hit points the shot took off.
    pub hit_points_lost: i32,
}

/// What came of a monster firing its gun attack: the shots fired, and what
/// each shot that hit a monster did to it, in the order the shots landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FireOutcome {
    /// The shots fired, and the ammunition they spent.
    pub outcome: AttackOutcome,
    /// What each shot that hit a monster did to it, in the order they landed.
    pub monsters_harmed: Vec<MonsterHarm>,
}

/// A monster's armour against each damage type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Armour {
    /// The armour per damage type; a type not listed has none.
    pub per_damage_type: Vec<(DamageTypeId, f32)>,
}

/// Where **Harm** crosses between Monsters and **Combat**: the attacks a
/// monster makes, and the Harm that lands on one.
///
/// A monster is named by its tile when the turn began (the replay unit's
/// identity), whether it attacks or is attacked. When the target of a melee
/// attack is a monster, Combat says how much Harm landed; Monsters takes the
/// hit points off and works out how the monster and its friends react.
pub trait Combat {
    /// How well an attack of `accuracy` lands, rolled as BN's melee hit
    /// roll (`melee::melee_hit_range`).
    fn hit_roll(&mut self, accuracy: f32, dice: &mut dyn Dice) -> f32;
    /// The monster on `attacker` swings at `target` with `hit_roll`, and
    /// the target tries to dodge (`Creature::deal_melee_attack`). How far the
    /// swing beat the dodge, the hit spread: below 0 it missed.
    fn melee_attack(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_roll: i32,
        dice: &mut dyn Dice,
    ) -> i32;
    /// The swing of `hit_spread` that the monster on `attacker` landed on
    /// `target` deals `harm` (`Creature::deal_melee_hit`): Combat picks the
    /// body part, the target blocks, and the Harm lands through its armour.
    /// What it dealt: the hit points it took off, how much of each damage
    /// type, and the body part it landed on.
    fn melee_hit_outcome(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> HarmOutcome;
    /// The character `target` gets `effect` for `duration`, on `body_part`
    /// or on the whole of it when that is none (`Creature::add_effect`): a
    /// monster's hit poisons it or makes it bleed. Which effects a hit gives
    /// is Monsters' rule; what the effect does to the character is Combat's,
    /// and may draw. Unless an Adapter says otherwise, it does nothing.
    fn add_effect(
        &mut self,
        _target: CharacterId,
        _effect: &EffectId,
        _duration: Turns,
        _body_part: Option<&str>,
        _dice: &mut dyn Dice,
    ) {
    }
    /// The character `target` loses `effect` on every body part
    /// (`Creature::remove_effect`), such as the grab a monster breaks free
    /// of. When to take one off is Monsters' rule; writes to a character's
    /// effects go through Combat, reads through [`Characters::has_effect`].
    /// Unless an Adapter says otherwise, it does nothing.
    fn remove_effect(&mut self, _target: CharacterId, _effect: &EffectId, _dice: &mut dyn Dice) {}
    /// `harm` from a special attack of the monster on `attacker` lands on
    /// `target` (`Creature::deal_damage`): on the body part `body_parts`
    /// names first, which Monsters picked by weight from the attack's parts,
    /// or, when it names none, on one Combat picks by `hit_spread`. The hit
    /// points it took off.
    fn harm(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        body_parts: &[(String, f32)],
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> i32;
    /// [`Combat::harm`], answering what it dealt: the hit points it took
    /// off, and the body part it landed on, the one `body_parts` names first
    /// or the one Combat picked. Unless an Adapter says otherwise, it is
    /// [`Combat::harm`]'s total, on the part Monsters picked.
    fn special_harm(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        body_parts: &[(String, f32)],
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> HarmOutcome {
        let total = self.harm(attacker, target, hit_spread, body_parts, harm, dice);
        HarmOutcome {
            total,
            per_damage_type: Vec::new(),
            body_part: body_parts.first().map(|(part, _)| part.clone()),
        }
    }
    /// The character `target` reacts to a hit from the monster on
    /// `attacker` (`Character::on_hit`).
    fn hit_landed(&mut self, attacker: Tile, target: CharacterId, dice: &mut dyn Dice);
    /// A monster fires its gun attack, as `attack` says through the
    /// stand-in shooter: Combat loads the ammunition, checks the gun has
    /// enough, and fires. What came of it, and the Harm each shot landed
    /// on a monster (`Creature::deal_projectile_attack`), in the order the
    /// shots landed: Monsters applies each in that order.
    fn fire_gun_attack(&mut self, attack: &AttackFacts, dice: &mut dyn Dice) -> FireOutcome;
    /// The creature a monster friendly to the player, on `attacker`, aims
    /// its gun at, within `range` tiles, and the tile it stands on: the most
    /// dangerous hostile it sees for its distance, none that would put the
    /// player's friends in the line of fire
    /// as BN aims a friendly turret. Unless an Adapter
    /// says otherwise, there is none.
    fn hostile_target_for_ally(
        &mut self,
        _attacker: Tile,
        _range: i32,
        _gun: &ItemTypeId,
    ) -> Option<(Creature, Tile)> {
        None
    }
    /// `harm` lands on the monster on `victim`, through `armour`
    /// (`Creature::deal_damage`): the hit points it takes off, and the
    /// effects Combat puts on the monster as it lands, such as bleeding from
    /// a deep cut, already processed as they were put on.
    fn harm_received(
        &mut self,
        victim: Tile,
        armour: &Armour,
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> MonsterHarmOutcome;
}

/// What NPC society says about characters and the monsters they keep.
pub trait NpcSociety {
    /// The monster faction a character counts as.
    fn faction_of(&self, character: CharacterId) -> FactionId;
    /// Whether the NPC `character` is surely hostile to the player, as BN's
    /// `npc::guaranteed_hostile`: a monster friendly to the player is then
    /// not friendly to it.
    fn guaranteed_hostile(&self, character: CharacterId) -> bool;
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
    /// Its centre: the north-west submap of its central overmap tile.
    pub centre: SubmapPosition,
    /// Its size, in overmap tiles.
    pub size: i32,
}

/// What World generation made of the world beyond the Reality bubble, as
/// far as Hordes cross it.
pub trait WorldGeneration {
    /// The cities on the overmap that `on` lies on, in the order World
    /// generation keeps them: of two equally near, a Horde heads for the
    /// first.
    fn cities(&self, on: SubmapPosition) -> Vec<City>;
    /// The overmap terrain of the overmap tile that `at` lies in: forests
    /// and rivers slow a Horde down.
    fn terrain(&self, at: SubmapPosition) -> TerrainId;
}

/// What a Horde's behaviour script chose: either may be left as it was.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct HordeTarget {
    /// Where the Horde heads now, if the script chose.
    pub target: Option<SubmapPosition>,
    /// How keen it is to get there, if the script chose.
    pub interest: Option<i32>,
}

/// The Lua hooks Content's scripts set on monsters and Hordes, as BN runs
/// them. A notification's hooks return nothing.
pub trait Scripting {
    /// The monster on `monster` starts its turn, before it moves: BN runs
    /// the Creature hooks, then the monster hooks.
    fn monster_does_turn(&mut self, monster: Tile);
    /// The monster on `monster`, whose type has a scripted AI, takes its
    /// turn by script. True when the script took it, in place of the plan.
    fn ai_takes_turn(&mut self, monster: Tile) -> bool;
    /// Whether the scripts let the monster on `from` move to `to`, forced
    /// or not.
    fn may_move(&mut self, from: Tile, to: Tile, force: bool) -> bool;
    /// The attitude a scripted monster type gives the monster on `monster`
    /// toward `toward`, if it gives one.
    fn attitude(&self, monster: Tile, toward: Option<Creature>) -> Option<Attitude>;
    /// The monster on `monster` died.
    fn monster_died(&mut self, monster: Tile);
    /// `effect` was added to the monster on `monster`.
    fn effect_added(&mut self, monster: Tile, effect: &Effect);
    /// `effect` on the monster on `monster` takes effect this turn.
    fn effect_applied(&mut self, monster: Tile, effect: &Effect);
    /// `effect` was removed from the monster on `monster`.
    fn effect_removed(&mut self, monster: Tile, effect: &Effect);
    /// The monster on `attacker` attacked `target` in melee, and `hit` says
    /// whether it landed (BN's `on_creature_melee_attacked` hooks).
    fn melee_attacked(&mut self, attacker: Tile, target: Creature, hit: bool);
    /// The monster on `monster` was tamed by `owner`.
    fn tamed(&mut self, monster: Tile, owner: CharacterId);
    /// The monster on `monster` was placed in the Reality bubble from a
    /// submap: BN runs the Creature hooks, then the monster hooks.
    fn monster_loaded(&mut self, monster: Tile);
    /// A new monster on `monster` was spawned: BN runs the Creature hooks,
    /// then the monster hooks.
    fn monster_spawned(&mut self, monster: Tile);
    /// The Horde at `position`, heading for `target`, reached it or lost
    /// interest: its `behaviour` script may choose a new target.
    fn horde_behaviour(
        &mut self,
        behaviour: &HordeBehaviourId,
        position: SubmapPosition,
        target: SubmapPosition,
    ) -> HordeTarget;
}

/// The special attacks, death effects and defences that are code, not
/// **Content**, and that Monsters has not ported yet (ADR 0007).
///
/// A temporary seam onto Monsters' own unported code, not a neighbouring
/// context: it goes away once the specials are ported.
pub trait HandWrittenSpecials {
    /// The monster on `monster`, with `moves` to act with, tries `attack`.
    /// True when it was used. The attack takes what it spends from `moves`
    /// (a grab that lands spends its swing), and pushes onto `effects` the
    /// effects it puts on the monster itself (`grabbing`, and the mark of a
    /// swing at the player); Monsters puts them on as it puts on its own.
    fn special_attack_spending(
        &mut self,
        attack: &SpecialAttackId,
        monster: Tile,
        moves: &mut i32,
        effects: &mut Vec<Effect>,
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

/// The routes monsters walk, as BN's pathfinder finds them (ADR 0007).
///
/// A temporary seam onto Monsters' own unported code, not a neighbouring
/// context: it goes away once the pathfinder is ported.
pub trait Pathfinding {
    /// The route the monster of `monster_type` walks from `from` to `to`,
    /// with its type's pathfinding settings: its tiles in order, `from`
    /// first and `to` last, as BN's monster keeps it, or empty when there
    /// is none. Choosing among equally good tiles draws.
    fn route(
        &mut self,
        monster_type: &MonsterTypeId,
        from: Tile,
        to: Tile,
        dice: &mut dyn Dice,
    ) -> Vec<Tile>;
}

/// Every Port a monster's turn reaches, lent for the turn.
pub struct Neighbours<'world> {
    /// The Reality bubble: the tiles monsters stand on, step onto, bash and
    /// spring traps on.
    pub reality_bubble: &'world mut dyn RealityBubble,
    /// Where the player and NPCs are, how strong they look, and their effects.
    pub characters: &'world dyn Characters,
    /// Where the items a monster leaves behind go.
    pub items: &'world mut dyn Items,
    /// What each monster sees and smells.
    pub perception: &'world dyn Perception,
    /// How lit each tile is, which bounds how far a monster sees.
    pub light: &'world dyn Light,
    /// What a monster's attacks do to their targets.
    pub combat: &'world mut dyn Combat,
    /// The faction a character counts as, and the pets, mounts and leashed
    /// monsters characters keep.
    pub npc_society: &'world mut dyn NpcSociety,
    /// The fields on a monster's tile, and the fields it gives off.
    pub fields: &'world mut dyn Fields,
    /// The Lua hooks Content's scripts set on monsters: on their turns,
    /// moves, attitudes, effects and deaths.
    pub scripting: &'world mut dyn Scripting,
    /// The special attacks, death effects and defences that are code, not
    /// **Content**, and that Monsters has not ported yet.
    pub specials: &'world mut dyn HandWrittenSpecials,
    /// The pathfinder not yet ported.
    pub pathfinding: &'world mut dyn Pathfinding,
}
