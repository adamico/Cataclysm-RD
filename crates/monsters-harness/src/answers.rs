use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use dice::{Dice, ForeignCall};
use monsters::ports::{
    Characters, City, Corpse, FieldOutcome, Fields, HandWrittenSpecials, HordeTarget, Items, Light,
    MapFlag, Neighbours, Perception, RealityBubble, Scent, Scripting, TrapFacts, TrapOutcome,
    WorldGeneration,
};
use monsters::{
    Attitude, CharacterId, Creature, DeathEffectId, DefenceId, Effect, EmitId, HordeBehaviourId,
    ItemGroupId, ItemTypeId, MonsterTypeId, ScentTypeId, SpecialAttackId, SubmapPosition,
    TerrainId, Tile, Turns,
};
use monsters_combat_stub::StubCombat;
use monsters_items_stub::StubItems;
use monsters_npc_society_stub::StubNpcSociety;
use monsters_pathfinding_stub::StubPathfinding;
use monsters_scripting_stub::{ScriptingCall, StubScripting};
use monsters_world_generation_stub::StubWorldGeneration;
use serde_json::Value;

use crate::case::{Case, Definition, Event, OVERMAP_SUBMAPS, OVERMAP_TILE_SUBMAPS, RecordedCall};

const NO_FURNITURE: &str = "f_null";
const TERRAIN_READ: &str = "overmap::ter";

fn flag_name(flag: MapFlag) -> &'static str {
    match flag {
        MapFlag::Sharp => "SHARP",
        MapFlag::Rough => "ROUGH",
        MapFlag::NoFloor => "NO_FLOOR",
        MapFlag::Swimmable => "SWIMMABLE",
        MapFlag::DeepWater => "DEEP_WATER",
        MapFlag::Climbable => "CLIMBABLE",
        MapFlag::Burrowable => "BURROWABLE",
        MapFlag::Diggable => "DIGGABLE",
        MapFlag::RampUp => "RAMP_UP",
        MapFlag::RampDown => "RAMP_DOWN",
        MapFlag::GoesUp => "GOES_UP",
        MapFlag::GoesDown => "GOES_DOWN",
        MapFlag::WaterCube => "WATER_CUBE",
        MapFlag::Liquid => "LIQUID",
        MapFlag::FlatGround => "FLAT",
        MapFlag::Unstable => "UNSTABLE",
        MapFlag::NoSight => "NO_SIGHT",
        MapFlag::SmallPassage => "SMALL_PASSAGE",
    }
}

fn tile_argument(call: &ForeignCall, name: &str) -> Tile {
    let coordinate = |index: usize| {
        let member = format!("{name}.{index}");
        let value = call
            .args
            .iter()
            .chain(&call.ret)
            .find(|(recorded, _)| *recorded == member)
            .map_or_else(|| call.arg(&member), |(_, value)| *value);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the recorder writes tiles as exact integers"
        )]
        let coordinate = value as i32;
        coordinate
    };
    Tile {
        x: coordinate(0),
        y: coordinate(1),
        z: coordinate(2),
    }
}

fn site_of(call: &ForeignCall) -> String {
    let named = |key: &str| {
        call.string_arguments
            .iter()
            .find(|(name, _)| name == key)
            .map_or("", |(_, value)| value.as_str())
            .to_owned()
    };
    format!("unit `{}`, BN's call at {}", named("unit"), named("src"))
}

fn check_tile(call: &ForeignCall, name: &str, rust: Tile) {
    let recorded = tile_argument(call, name);
    assert!(
        recorded == rust,
        "replay mismatch in {}: Rust called {} for the monster on {rust:?}, BN for {recorded:?}",
        site_of(call),
        call.name
    );
}

/// The Reality bubble as the case lays it out: one level of the `area`,
/// its terrain and furniture from the `ter_def` and `furn_def` marks, the
/// `tile` marks over the default terrain.
///
/// - inside: between the bubble's corners, any level;
/// - flags: the terrain's and the furniture's, BN's flag names;
/// - move cost: BN's `map::move_cost`, the terrain's and the furniture's
///   `movecost` added (2 on dirt), 0 when the terrain's is 0 or the
///   furniture's below 0;
/// - valid move: to a next tile on the same level that has a move cost,
///   or that the creature may bash; never off the level, since the case
///   records no level above or below;
/// - traps: the `tile` marks' traps;
/// - inside: within the `area` mark's corners, or a `bubble` mark's once
///   the player moved ([`CaseRealityBubble::shift`]);
/// - uniform: as the `submap` mark of the submap BN spawned into says; a
///   submap BN never spawned into isn't asked;
/// - outdoors: as BN's map answered where the case records it (the tiles
///   of a submap BN spawned into, a monster that may join a Horde), else
///   outdoors;
/// - fixed: a floor unless `NO_FLOOR`, nothing to climb, no vehicle, no
///   door opens, nothing bashes.
///
/// Springing a trap answers from the case's `map::creature_on_trap` call,
/// through [`Dice::foreign`]; its outcome is not read yet (nothing).
#[derive(Clone, Debug, Default)]
pub struct CaseRealityBubble {
    corners: (Tile, Tile),
    default_terrain: String,
    definitions: HashMap<String, Definition>,
    terrain: HashMap<Tile, String>,
    furniture: HashMap<Tile, String>,
    traps: HashMap<Tile, TrapFacts>,
    uniform: HashMap<SubmapPosition, bool>,
    outdoors: HashMap<Tile, bool>,
}

impl CaseRealityBubble {
    /// The player moved and the bubble shifted: it now spans `corners`.
    pub fn shift(&mut self, corners: (Tile, Tile)) {
        self.corners = corners;
    }

    /// The Reality bubble of `case`.
    pub fn of(case: &Case) -> Self {
        let mut bubble = Self {
            corners: case.area.corners,
            default_terrain: case.area.default_terrain.clone(),
            definitions: case
                .terrain
                .iter()
                .chain(&case.furniture)
                .map(|definition| (definition.id.clone(), definition.clone()))
                .collect(),
            uniform: case.uniform_submaps.clone(),
            outdoors: case.outdoors.clone(),
            ..Self::default()
        };
        for tile in &case.tiles {
            if let Some(terrain) = &tile.terrain {
                bubble.terrain.insert(tile.tile, terrain.clone());
            }
            if let Some(furniture) = &tile.furniture {
                bubble.furniture.insert(tile.tile, furniture.clone());
            }
            if let Some(trap) = &tile.trap {
                bubble.traps.insert(
                    tile.tile,
                    TrapFacts {
                        benign: trap.benign,
                        avoidance: trap.avoidance,
                    },
                );
            }
        }
        bubble
    }

    fn terrain_of(&self, tile: Tile) -> Option<&Definition> {
        let id = self.terrain.get(&tile).unwrap_or(&self.default_terrain);
        self.definitions.get(id)
    }

    fn furniture_of(&self, tile: Tile) -> Option<&Definition> {
        self.definitions.get(
            self.furniture
                .get(&tile)
                .map_or(NO_FURNITURE, String::as_str),
        )
    }
}

impl RealityBubble for CaseRealityBubble {
    fn is_inside(&self, tile: Tile) -> bool {
        let (least, most) = self.corners;
        (least.x..=most.x).contains(&tile.x) && (least.y..=most.y).contains(&tile.y)
    }

    /// The least corner of the `area` mark's bubble, or of the last
    /// `bubble` mark's once the player moved: BN's map shifts with them.
    fn north_west(&self) -> Tile {
        self.corners.0
    }

    fn has_flag(&self, tile: Tile, flag: MapFlag) -> bool {
        let name = flag_name(flag);
        [self.terrain_of(tile), self.furniture_of(tile)]
            .into_iter()
            .flatten()
            .any(|definition| definition.flags.iter().any(|has| has == name))
    }

    fn move_cost(&self, tile: Tile) -> i32 {
        if !self.is_inside(tile) {
            return 0;
        }
        let terrain = self.terrain_of(tile).map_or(0, |terrain| terrain.move_cost);
        let furniture = self
            .furniture_of(tile)
            .map_or(0, |furniture| furniture.move_cost);
        if terrain == 0 || furniture < 0 {
            return 0;
        }
        terrain + furniture
    }

    fn valid_move(&self, from: Tile, to: Tile, bash: bool, _flying: bool, _via_ramp: bool) -> bool {
        let next = (from.x - to.x).abs() <= 1 && (from.y - to.y).abs() <= 1;
        next && from.z == to.z && (self.move_cost(to) != 0 || (bash && self.is_inside(to)))
    }

    fn is_outside(&self, tile: Tile) -> bool {
        self.outdoors.get(&tile).copied().unwrap_or(true)
    }

    fn has_floor(&self, tile: Tile) -> bool {
        !self.has_flag(tile, MapFlag::NoFloor)
    }

    fn has_floor_or_support(&self, tile: Tile) -> bool {
        self.has_floor(tile)
    }

    fn climb_difficulty(&self, _tile: Tile) -> i32 {
        0
    }

    fn has_boardable_part(&self, _tile: Tile) -> bool {
        false
    }

    fn has_vehicle_obstacle(&self, _tile: Tile) -> bool {
        false
    }

    fn has_player_owned_vehicle(&self, _tile: Tile) -> bool {
        false
    }

    /// # Panics
    ///
    /// When BN never spawned into `submap`.
    fn is_uniform(&self, submap: SubmapPosition) -> bool {
        *self.uniform.get(&submap).unwrap_or_else(|| {
            panic!(
                "replay mismatch: Rust asked whether submap ({},{},{}) is uniform, \
                 where BN never spawned",
                submap.x, submap.y, submap.z
            )
        })
    }

    fn can_open_door(&self, _tile: Tile, _from_inside: bool) -> bool {
        false
    }

    fn open_door(&mut self, _tile: Tile, _from_inside: bool) -> bool {
        false
    }

    fn is_bashable(&self, _tile: Tile) -> bool {
        false
    }

    fn is_bashable_terrain(&self, _tile: Tile) -> bool {
        false
    }

    fn bash_rating(&self, _tile: Tile, _strength: i32) -> i32 {
        0
    }

    fn bash(&mut self, _tile: Tile, _strength: i32, dice: &mut dyn Dice) -> bool {
        dice.foreign("map::bash").is_some_and(|call| {
            call.ret
                .iter()
                .any(|(name, value)| name == "r" && *value != 0.0)
        })
    }

    fn trap(&self, tile: Tile) -> Option<TrapFacts> {
        self.traps.get(&tile).copied()
    }

    fn spring_trap(
        &mut self,
        tile: Tile,
        _monster_type: &MonsterTypeId,
        dice: &mut dyn Dice,
    ) -> TrapOutcome {
        if let Some(call) = dice.foreign("map::creature_on_trap") {
            check_tile(&call, "at", tile);
        }
        TrapOutcome::default()
    }
}

#[derive(Clone, Debug, Default)]
struct TurnReads {
    sightings: HashMap<(Tile, Tile), bool>,
    scents: HashMap<Tile, i32>,
    light: HashMap<Tile, f32>,
}

fn read_result(call: &RecordedCall) -> Option<f64> {
    let result = call.inputs.get("r")?;
    result
        .as_f64()
        .or_else(|| result.as_bool().map(|truth| f64::from(u8::from(truth))))
}

impl TurnReads {
    fn of(case: &Case, turn: Turns) -> Self {
        let mut reads = Self::default();
        for call in case.calls_in_turn(turn) {
            let Some(result) = read_result(call) else {
                continue;
            };
            match call.function.as_str() {
                "map::sees" => {
                    if let (Some(from), Some(to)) = (call.input_tile("from"), call.input_tile("to"))
                    {
                        reads.sightings.insert((from, to), result != 0.0);
                    }
                }
                "scent_map::get" => {
                    if let Some(at) = call.input_tile("at") {
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "a scent's strength is recorded as an integer"
                        )]
                        let strength = result as i32;
                        reads.scents.insert(at, strength);
                    }
                }
                "map::ambient_light_at" => {
                    if let Some(at) = call.input_tile("at") {
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "BN's light level is a float"
                        )]
                        let level = result as f32;
                        reads.light.insert(at, level);
                    }
                }
                _ => {}
            }
        }
        reads
    }
}

/// What a monster perceives, as BN read it in the turn: `map::sees` from
/// one tile to another (the target's tile: a monster's, or the player's
/// from the `character` mark), and the scent read on a tile, its kind
/// unrecorded. A read BN didn't make that turn is a mismatch, and so is one
/// BN made that Rust never asks ([`CaseNeighbours::end_turn`]).
#[derive(Debug, Default)]
pub struct CasePerception {
    turn: Turns,
    player: Tile,
    reads: TurnReads,
    asked: Mutex<BTreeSet<String>>,
}

fn sees_read(from: Tile, to: Tile) -> String {
    format!("map::sees from {from:?} to {to:?}")
}

fn scent_read(at: Tile) -> String {
    format!("scent_map::get at {at:?}")
}

impl CasePerception {
    fn ask(&self, read: String) {
        if let Ok(mut asked) = self.asked.lock() {
            asked.insert(read);
        }
    }

    fn unasked(&self) -> Vec<String> {
        let asked = self.asked.lock().map_or_default(|asked| asked.clone());
        let recorded = self
            .reads
            .sightings
            .keys()
            .map(|&(from, to)| sees_read(from, to))
            .chain(self.reads.scents.keys().map(|&at| scent_read(at)));
        let mut unasked: Vec<String> = recorded.filter(|read| !asked.contains(read)).collect();
        unasked.sort();
        unasked
    }
}

impl Perception for CasePerception {
    fn sees(&self, viewer: Tile, _range: i32, target: Creature) -> bool {
        let target_tile = match target {
            Creature::Monster(tile) => tile,
            Creature::Character(_) => self.player,
        };
        self.ask(sees_read(viewer, target_tile));
        let seen = self.reads.sightings.get(&(viewer, target_tile)).copied();
        seen.unwrap_or_else(|| {
            panic!(
                "replay mismatch in turn {}: Rust asked whether {viewer:?} sees {target:?} on \
                 {target_tile:?}; BN never asked map::sees that turn",
                self.turn
            )
        })
    }

    fn smells(&self, tile: Tile) -> Option<Scent> {
        self.ask(scent_read(tile));
        let strength = self.reads.scents.get(&tile).copied().unwrap_or_else(|| {
            panic!(
                "replay mismatch in turn {}: Rust smelled {tile:?}; BN never read \
                 scent_map::get there that turn",
                self.turn
            )
        });
        (strength > 0).then(|| Scent {
            strength,
            kind: ScentTypeId(String::new()),
        })
    }
}

/// The light on a tile, as BN read it in the turn (`map::ambient_light_at`).
/// A read BN didn't make that turn is a mismatch.
#[derive(Clone, Debug, Default)]
pub struct CaseLight {
    turn: Turns,
    reads: HashMap<Tile, f32>,
}

impl Light for CaseLight {
    fn level(&self, tile: Tile) -> f32 {
        self.reads.get(&tile).copied().unwrap_or_else(|| {
            panic!(
                "replay mismatch in turn {}: Rust read the light on {tile:?}; BN never read \
                 map::ambient_light_at there that turn",
                self.turn
            )
        })
    }
}

/// The fields on a monster's tile, answered from the case's
/// `map::creature_in_field` call through [`Dice::foreign`] (which serves
/// the draws BN made inside it): the hit points it took off. The tile it
/// checks is where BN says the monster stands (the `ret`'s `at`; the call
/// names the monster by its turn's identity). Live dice
/// answer no fields. Emitting answers `map::emit_field` the same way.
#[derive(Copy, Clone, Debug, Default)]
pub struct CaseFields;

impl Fields for CaseFields {
    fn act_on_monster(
        &mut self,
        tile: Tile,
        _monster_type: &MonsterTypeId,
        dice: &mut dyn Dice,
    ) -> FieldOutcome {
        let Some(call) = dice.foreign("map::creature_in_field") else {
            return FieldOutcome::default();
        };
        check_tile(&call, "at", tile);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "hit points are recorded as integers"
        )]
        let hit_points_lost = (call.arg("hp") - call.ret("hp")) as i32;
        FieldOutcome {
            hit_points_lost,
            effects: Vec::new(),
        }
    }

    fn emit(&mut self, _tile: Tile, _emission: &EmitId, dice: &mut dyn Dice) {
        dice.foreign("map::emit_field");
    }
}

const SPAWN_RATE_LEAST: f64 = 0.0;
const SPAWN_RATE_MOST: f64 = 1.0;

/// Items, answered from the case through [`Dice::foreign`]:
///
/// - death drops: BN's recorded call rolling the item group, which must be
///   the group Rust names, then the spawn-rate filter's one `rng_float(0, 1)`
///   for each item the group gave (`ret`'s `items`), which Items draws;
/// - a corpse: BN's recorded corpse call. BN makes the corpse inside the
///   normal death effect, so in the recorded cases it is answered with that
///   hand-written special, and Monsters doesn't call this;
/// - an item left on a tile: no call is recorded;
/// - a clutch of eggs: BN's recorded call adding the egg stack to the map
///   from `monster::reproduce`, whose tile, egg, count (`charges`), day
///   laid (`birthday`) and friendliness must be Rust's.
///
/// Every call is also kept, in order.
#[derive(Clone, Debug, Default)]
pub struct CaseItems {
    /// The items calls, in order, as the stub keeps them.
    pub calls: StubItems,
}

impl Items for CaseItems {
    fn leave_corpse(&mut self, tile: Tile, corpse: &Corpse, dice: &mut dyn Dice) {
        self.calls.leave_corpse(tile, corpse, dice);
        dice.foreign("item::make_corpse");
    }

    fn drop_death_drops(&mut self, tile: Tile, group: &ItemGroupId, dice: &mut dyn Dice) {
        self.calls.drop_death_drops(tile, group, dice);
        let Some(call) = dice.foreign("item_group::items_from") else {
            return;
        };
        let named = |key: &str| {
            call.string_arguments
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert!(
            named("group") == Some(group.0.as_str()),
            "replay mismatch in {}: Rust dropped the death drops of {:?}, BN of {:?}",
            site_of(&call),
            group.0,
            named("group")
        );
        let items = call
            .string_arguments
            .iter()
            .filter(|(name, _)| name.starts_with("items."))
            .count();
        for _ in 0..items {
            dice.rng_float(SPAWN_RATE_LEAST, SPAWN_RATE_MOST);
        }
    }

    fn spawn_item(&mut self, tile: Tile, item_type: &ItemTypeId) {
        self.calls.spawn_item(tile, item_type);
    }

    fn lay_eggs(
        &mut self,
        tile: Tile,
        egg: &ItemTypeId,
        count: i32,
        laid_on: Turns,
        friendly: bool,
        dice: &mut dyn Dice,
    ) {
        self.calls
            .lay_eggs(tile, egg, count, laid_on, friendly, dice);
        let Some(call) = dice.foreign(EGG_LAYING) else {
            return;
        };
        let rust = Clutch {
            tile,
            egg: egg.0.clone(),
            count: f64::from(count),
            laid_on: f64::from(laid_on),
            friendly: f64::from(u8::from(friendly)),
        };
        let bn = Clutch {
            tile: tile_of_call(&call, "at"),
            egg: call
                .string_arguments
                .iter()
                .find(|(name, _)| name == "item")
                .map_or_default(|(_, value)| value.clone()),
            count: call.arg("charges"),
            laid_on: call.arg("birthday"),
            friendly: call.arg("friendly"),
        };
        assert!(
            rust == bn,
            "replay mismatch in {}: Rust laid {rust:?}, BN {bn:?}",
            site_of(&call)
        );
    }
}

const EGG_LAYING: &str = "map::add_item_or_charges";

#[derive(Debug, PartialEq)]
struct Clutch {
    tile: Tile,
    egg: String,
    count: f64,
    laid_on: f64,
    friendly: f64,
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a recorded tile's coordinates are whole numbers"
)]
fn tile_of_call(call: &ForeignCall, name: &str) -> Tile {
    let at = |index: usize| call.arg(&format!("{name}.{index}")) as i32;
    Tile {
        x: at(0),
        y: at(1),
        z: at(2),
    }
}

fn special_name(family: &str, id: &str) -> String {
    format!("{family}::{}", id.to_lowercase())
}

/// The hand-written specials, answered from the case's `mattack::*`,
/// `mdeath::*` and `mdefense::*` calls through [`Dice::foreign`]: BN's
/// function is the attack's id in lower case. A special attack answers
/// whether it was used (`r`). Live dice answer that none was.
#[derive(Copy, Clone, Debug, Default)]
pub struct CaseSpecials;

impl HandWrittenSpecials for CaseSpecials {
    fn special_attack(
        &mut self,
        attack: &SpecialAttackId,
        _monster: Tile,
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(call) = dice.foreign(&special_name("mattack", &attack.0)) else {
            return false;
        };
        call.ret("r") != 0.0
    }

    fn death_effect(&mut self, effect: &DeathEffectId, _monster: Tile, dice: &mut dyn Dice) {
        dice.foreign(&special_name("mdeath", &effect.0));
    }

    fn defence(
        &mut self,
        defence: &DefenceId,
        _monster: Tile,
        _attacker: Option<Creature>,
        dice: &mut dyn Dice,
    ) {
        dice.foreign(&special_name("mdefense", &defence.0));
    }
}

/// World generation as the case records it: the cities of each overmap
/// near the player (`city` marks), in World generation's order, and the
/// overmap terrain under each Horde BN moved, read before its move roll
/// (`overmap::ter` reads).
#[derive(Clone, Debug, Default)]
pub struct CaseWorldGeneration {
    /// Every recorded city.
    pub cities: Vec<City>,
    /// The overmap terrain BN read, by overmap tile (absolute, in overmap
    /// tiles of two submaps).
    pub terrain: HashMap<(i32, i32), String>,
}

impl CaseWorldGeneration {
    /// The World generation `case` recorded.
    pub fn of(case: &Case) -> Self {
        let mut terrain = HashMap::new();
        for unit in &case.units {
            for event in &unit.events {
                let Event::Call(call) = event else {
                    continue;
                };
                if call.function != TERRAIN_READ {
                    continue;
                }
                let at = call.input_tile("at");
                let read = call.inputs.get("r").and_then(Value::as_str);
                if let (Some(at), Some(read)) = (at, read) {
                    terrain.insert(overmap_tile_of(at.x, at.y), read.to_owned());
                }
            }
        }
        Self {
            cities: case.cities.clone(),
            terrain,
        }
    }
}

fn overmap_of(position: SubmapPosition) -> (i32, i32) {
    (
        position.x.div_euclid(OVERMAP_SUBMAPS),
        position.y.div_euclid(OVERMAP_SUBMAPS),
    )
}

fn overmap_tile_of(x: i32, y: i32) -> (i32, i32) {
    (
        x.div_euclid(OVERMAP_TILE_SUBMAPS),
        y.div_euclid(OVERMAP_TILE_SUBMAPS),
    )
}

impl WorldGeneration for CaseWorldGeneration {
    fn cities(&self, on: SubmapPosition) -> Vec<City> {
        self.cities
            .iter()
            .filter(|city| overmap_of(city.centre) == overmap_of(on))
            .copied()
            .collect()
    }

    /// # Panics
    ///
    /// When BN never read the terrain of the overmap tile `at` lies in.
    fn terrain(&self, at: SubmapPosition) -> TerrainId {
        let tile = overmap_tile_of(at.x, at.y);
        TerrainId(self.terrain.get(&tile).cloned().unwrap_or_else(|| {
            panic!(
                "replay mismatch: Rust read the overmap terrain under submap ({},{},{}), \
                 which BN never read",
                at.x, at.y, at.z
            )
        }))
    }
}

/// Characters as the case records them: the player alone, where the
/// turn's `character` mark puts it, and what the player sees for
/// spawning, from the turn's `spawn_sight` marks.
#[derive(Clone, Debug, Default)]
pub struct CaseCharacters {
    /// The player's character.
    pub player: CharacterId,
    /// Where the player stands.
    pub at: Tile,
    turn: Turns,
    sights: HashMap<SubmapPosition, Vec<Tile>>,
}

impl Characters for CaseCharacters {
    fn player(&self) -> CharacterId {
        self.player
    }

    fn characters(&self) -> Vec<(CharacterId, Tile)> {
        vec![(self.player, self.at)]
    }

    /// # Panics
    ///
    /// When BN didn't check the player's sight on `tile`'s submap this turn.
    fn player_sees_for_spawning(&self, tile: Tile) -> bool {
        let submap = tile.submap();
        self.sights.get(&submap).map_or_else(
            || {
                panic!(
                    "replay mismatch in turn {}: Rust asked whether the player sees ({},{},{}) \
                     for spawning, but BN didn't check the player's sight on submap ({},{},{})",
                    self.turn, tile.x, tile.y, tile.z, submap.x, submap.y, submap.z
                )
            },
            |seen| seen.contains(&tile),
        )
    }
}

const SPAWN_HOOKS: [&str; 2] = ["on_creature_spawn", "on_monster_spawn"];
const LOADED_HOOKS: [&str; 2] = ["on_creature_loaded", "on_monster_loaded"];

/// Scripting as BN ran it: no script runs and every move is allowed, as
/// [`StubScripting`] does, and the hooks run when a monster is placed or
/// comes in are checked against the case's: each `monster_spawned` is BN's
/// `on_creature_spawn` and `on_monster_spawn`, each `monster_loaded` its
/// `on_creature_loaded` and `on_monster_loaded`, for the same monster's
/// tile, in the placing or in the same turn ([`CaseScripting::check`]).
#[derive(Clone, Debug, Default)]
pub struct CaseScripting {
    /// What Rust called, as the stub records it.
    pub stub: StubScripting,
    recorded: HashMap<Option<Turns>, Vec<(String, Tile)>>,
    checked: usize,
}

impl CaseScripting {
    /// Scripting for `case`.
    pub fn of(case: &Case) -> Self {
        let mut recorded: HashMap<Option<Turns>, Vec<(String, Tile)>> = HashMap::new();
        for unit in &case.units {
            for hook in &unit.hooks {
                if !SPAWN_HOOKS.contains(&hook.hook.as_str())
                    && !LOADED_HOOKS.contains(&hook.hook.as_str())
                {
                    continue;
                }
                let Some(monster) = hook.monster else {
                    continue;
                };
                recorded
                    .entry(unit.turn)
                    .or_default()
                    .push((hook.hook.clone(), monster));
            }
        }
        for hooks in recorded.values_mut() {
            hooks.sort();
        }
        Self {
            recorded,
            ..Self::default()
        }
    }

    /// The hooks Rust ran since the last check are BN's of `turn` (`None`:
    /// the placing), as a multiset.
    ///
    /// # Panics
    ///
    /// When they differ, listing both.
    pub fn check(&mut self, turn: Option<Turns>) {
        let mut rust: Vec<(String, Tile)> = Vec::new();
        for call in self.stub.calls.iter().skip(self.checked) {
            let (hooks, monster) = match call {
                ScriptingCall::MonsterSpawned { monster } => (SPAWN_HOOKS, *monster),
                ScriptingCall::MonsterLoaded { monster } => (LOADED_HOOKS, *monster),
                _ => continue,
            };
            rust.extend(hooks.iter().map(|hook| ((*hook).to_owned(), monster)));
        }
        self.checked = self.stub.calls.len();
        rust.sort();
        let bns = self.recorded.get(&turn).cloned().unwrap_or_default();
        let when = turn.map_or_else(|| "the placing".to_owned(), |turn| format!("turn {turn}"));
        assert_eq!(
            rust, bns,
            "replay mismatch in {when}: Scripting's spawn and loading hooks differ (left: Rust, right: BN)"
        );
    }
}

impl Scripting for CaseScripting {
    fn monster_does_turn(&mut self, monster: Tile) {
        self.stub.monster_does_turn(monster);
    }

    fn ai_takes_turn(&mut self, monster: Tile) -> bool {
        self.stub.ai_takes_turn(monster)
    }

    fn may_move(&mut self, from: Tile, to: Tile, force: bool) -> bool {
        self.stub.may_move(from, to, force)
    }

    fn attitude(&self, monster: Tile, toward: Option<Creature>) -> Option<Attitude> {
        self.stub.attitude(monster, toward)
    }

    fn monster_died(&mut self, monster: Tile) {
        self.stub.monster_died(monster);
    }

    fn effect_added(&mut self, monster: Tile, effect: &Effect) {
        self.stub.effect_added(monster, effect);
    }

    fn effect_applied(&mut self, monster: Tile, effect: &Effect) {
        self.stub.effect_applied(monster, effect);
    }

    fn effect_removed(&mut self, monster: Tile, effect: &Effect) {
        self.stub.effect_removed(monster, effect);
    }

    fn melee_attacked(&mut self, monster: Tile, attacker: Creature) {
        self.stub.melee_attacked(monster, attacker);
    }

    fn tamed(&mut self, monster: Tile, owner: CharacterId) {
        self.stub.tamed(monster, owner);
    }

    fn monster_loaded(&mut self, monster: Tile) {
        self.stub.monster_loaded(monster);
    }

    fn monster_spawned(&mut self, monster: Tile) {
        self.stub.monster_spawned(monster);
    }

    fn horde_behaviour(
        &mut self,
        behaviour: &HordeBehaviourId,
        position: SubmapPosition,
        target: SubmapPosition,
    ) -> HordeTarget {
        self.stub.horde_behaviour(behaviour, position, target)
    }
}

/// Every Port of Monsters, answered from one recorded case (ADR 0004): what
/// a replay test lends [`monsters::Monsters`] each turn.
///
/// - Reality bubble: [`CaseRealityBubble`];
/// - Characters: [`CaseCharacters`];
/// - Perception and Light: [`CasePerception`], [`CaseLight`], from the turn's reads;
/// - Fields, Items and the hand-written specials: [`CaseFields`],
///   [`CaseItems`], [`CaseSpecials`], from the case's calls through the dice;
/// - Scripting: [`CaseScripting`]: no script runs, every move is allowed,
///   and the spawn and loading hooks are BN's. BN's other hooks are
///   recorded but no Content registers one, so they change nothing;
///   Monsters' `monster_does_turn` and `monster_died`, which BN doesn't
///   record as Monsters', are accepted;
/// - Combat, NPC society, the pathfinder and World generation: the plain
///   stubs, until a ticket ports a rule that calls them.
///
/// Call [`CaseNeighbours::end_placing`] once the layout's monsters are
/// placed, [`CaseNeighbours::begin_turn`] before each turn and
/// [`CaseNeighbours::end_turn`] after it.
#[derive(Debug, Default)]
pub struct CaseNeighbours {
    /// The Reality bubble.
    pub reality_bubble: CaseRealityBubble,
    /// Characters.
    pub characters: CaseCharacters,
    /// Items.
    pub items: CaseItems,
    /// Perception.
    pub perception: CasePerception,
    /// Light.
    pub light: CaseLight,
    /// Combat.
    pub combat: StubCombat,
    /// NPC society.
    pub npc_society: StubNpcSociety,
    /// Fields.
    pub fields: CaseFields,
    /// Scripting.
    pub scripting: CaseScripting,
    /// The hand-written specials.
    pub specials: CaseSpecials,
    /// The pathfinder.
    pub pathfinding: StubPathfinding,
    /// World generation.
    pub world_generation: StubWorldGeneration,
    reads: HashMap<Turns, TurnReads>,
    players: HashMap<Turns, Tile>,
    sights: HashMap<Turns, HashMap<SubmapPosition, Vec<Tile>>>,
}

impl CaseNeighbours {
    /// The neighbours of `case`, before its first turn.
    pub fn of(case: &Case) -> Self {
        let player = CharacterId::default();
        let first = case
            .recorded_turns
            .first()
            .map_or_else(Tile::default, |recorded| recorded.player);
        Self {
            reality_bubble: CaseRealityBubble::of(case),
            characters: CaseCharacters {
                player,
                at: first,
                ..CaseCharacters::default()
            },
            scripting: CaseScripting::of(case),
            sights: {
                let mut sights: HashMap<Turns, HashMap<SubmapPosition, Vec<Tile>>> = HashMap::new();
                for sight in &case.spawn_sights {
                    sights
                        .entry(sight.turn)
                        .or_default()
                        .insert(sight.submap, sight.seen.clone());
                }
                sights
            },
            reads: case
                .recorded_turns
                .iter()
                .map(|recorded| (recorded.turn, TurnReads::of(case, recorded.turn)))
                .collect(),
            players: case
                .recorded_turns
                .iter()
                .map(|recorded| (recorded.turn, recorded.player))
                .collect(),
            ..Self::default()
        }
    }

    /// Turn `turn` starts: the player stands where the case says, and
    /// Perception and Light answer the turn's reads.
    pub fn begin_turn(&mut self, turn: Turns) {
        let player = self.players.get(&turn).copied().unwrap_or_default();
        self.characters.at = player;
        self.characters.turn = turn;
        self.characters.sights = self.sights.get(&turn).cloned().unwrap_or_default();
        let reads = self.reads.get(&turn).cloned().unwrap_or_default();
        self.light = CaseLight {
            turn,
            reads: reads.light.clone(),
        };
        self.perception = CasePerception {
            turn,
            player,
            reads,
            asked: Mutex::new(BTreeSet::new()),
        };
    }

    /// The turn is over: Rust asked Perception every read BN made in it.
    /// BN's reads of the light are not checked: the case records the
    /// player's too.
    ///
    /// # Panics
    ///
    /// When BN made a read Rust didn't, naming it.
    pub fn end_turn(&mut self) {
        self.scripting.check(Some(self.perception.turn));
        let unasked = self.perception.unasked();
        assert!(
            unasked.is_empty(),
            "replay mismatch in turn {}: BN read what Rust never asked: {}",
            self.perception.turn,
            unasked.join("; ")
        );
    }

    /// The layout's monsters are placed: Scripting's spawn hooks ran for
    /// each, as BN's did.
    ///
    /// # Panics
    ///
    /// When the hooks differ.
    pub fn end_placing(&mut self) {
        self.scripting.check(None);
    }

    /// Lends the Ports to one call of Monsters.
    pub fn neighbours(&mut self) -> Neighbours<'_> {
        Neighbours {
            reality_bubble: &mut self.reality_bubble,
            characters: &self.characters,
            items: &mut self.items,
            perception: &self.perception,
            light: &self.light,
            combat: &mut self.combat,
            npc_society: &mut self.npc_society,
            fields: &mut self.fields,
            scripting: &mut self.scripting,
            specials: &mut self.specials,
            pathfinding: &mut self.pathfinding,
        }
    }
}
