use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use dice::{Dice, ForeignCall};
use monsters::ports::{
    Armour, AttackFacts, AttackOutcome, Characters, City, Combat, Corpse, FieldOutcome, Fields,
    FireOutcome, HandWrittenSpecials, Harm, HarmOutcome, HordeTarget, Items, Light, MapFlag,
    MonsterHarm, Neighbours, Perception, RealityBubble, Scent, Scripting, TrapFacts, TrapOutcome,
    WorldGeneration,
};
use monsters::{
    Attitude, CharacterId, Creature, DamageTypeId, DeathEffectId, DefenceId, Effect, EffectId,
    EmitId, HordeBehaviourId, ItemGroupId, ItemTypeId, MonsterTypeId, ScentTypeId, Sound,
    SpecialAttackId, SubmapPosition, TerrainId, Tile, Turns,
};
use monsters_characters_stub::StubCharacters;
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
///
/// How loud one of the turn's sounds is where a monster stands, and the
/// ambient noise there, is what BN passed to `monster::hear_sound` (the
/// `hears` mark of the `hear` unit for that sound and that monster's
/// tile): the sound is found among the turn's sounds by its source, volume
/// and category. A sound BN's monster on that tile didn't hear answers
/// silence (0 heard, 0 ambient), below any monster's threshold. Asking
/// about a sound BN's monster there didn't weigh (its `heeds` mark: the
/// sounds its kind doesn't ignore) is a mismatch.
///
/// The clearest line between two tiles is BN's `map::find_clear_path`
/// read of that turn between them (a leap's look at its landing); asking
/// for one BN didn't read that turn is a mismatch.
#[derive(Clone, Debug, Default)]
pub struct CaseRealityBubble {
    turn: Turns,
    clear_paths: HashMap<(Turns, Tile, Tile), Vec<Tile>>,
    sounds: HashMap<Turns, Vec<(u32, Tile, i32, String)>>,
    hearings: HashMap<(Turns, Tile, u32), (i32, i32)>,
    heedings: HashMap<(Turns, Tile), Vec<u32>>,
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
            sounds: HashMap::new(),
            heedings: case
                .heedings
                .iter()
                .map(|heeded| ((heeded.turn, heeded.listener), heeded.sounds.clone()))
                .collect(),
            hearings: case
                .hearings
                .iter()
                .map(|heard| {
                    (
                        (heard.turn, heard.listener, heard.sound),
                        (heard.heard_volume, heard.ambient),
                    )
                })
                .collect(),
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
            clear_paths: clear_paths_of(case),
            ..Self::default()
        };
        for sound in &case.sounds {
            bubble.sounds.entry(sound.turn).or_default().push((
                sound.index,
                sound.source,
                sound.volume,
                sound.category.clone(),
            ));
        }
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

fn tile_list(value: Option<&Value>) -> Vec<Tile> {
    let coordinate = |tile: &Value, index: usize| {
        tile.get(index)
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or_default()
    };
    value.and_then(Value::as_array).map_or_default(|tiles| {
        tiles
            .iter()
            .map(|tile| Tile {
                x: coordinate(tile, 0),
                y: coordinate(tile, 1),
                z: coordinate(tile, 2),
            })
            .collect()
    })
}

fn clear_paths_of(case: &Case) -> HashMap<(Turns, Tile, Tile), Vec<Tile>> {
    let mut paths = HashMap::new();
    for recorded in &case.recorded_turns {
        for call in case.calls_in_turn(recorded.turn) {
            if call.function != CLEAR_PATH {
                continue;
            }
            if let (Some(from), Some(to)) = (call.input_tile("from"), call.input_tile("to")) {
                paths.insert((recorded.turn, from, to), tile_list(call.inputs.get("r")));
            }
        }
    }
    paths
}

const CLEAR_PATH: &str = "map::find_clear_path";

impl RealityBubble for CaseRealityBubble {
    fn clear_path(&self, from: Tile, to: Tile) -> Vec<Tile> {
        self.clear_paths
            .get(&(self.turn, from, to))
            .cloned()
            .unwrap_or_else(|| {
                panic!(
                    "replay mismatch in turn {}: Rust asked for the clear path from {from:?} to \
                     {to:?}; BN never read {CLEAR_PATH} between them that turn",
                    self.turn
                )
            })
    }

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

    fn sound_at(&self, sound: &Sound, listener: Tile) -> (i32, i32) {
        let indices: Vec<u32> = self
            .sounds
            .get(&self.turn)
            .into_iter()
            .flatten()
            .filter(|(_, source, volume, category)| {
                *source == sound.source && *volume == sound.volume && *category == sound.kind
            })
            .map(|(index, ..)| *index)
            .collect();
        let heeded = self.heedings.get(&(self.turn, listener));
        assert!(
            heeded.is_some_and(|heeded| indices.iter().any(|index| heeded.contains(index))),
            "replay mismatch in turn {}: Rust's monster on {listener:?} weighs {sound:?} (the \
             turn's sounds {indices:?}); BN's there weighs {heeded:?}",
            self.turn
        );
        indices
            .iter()
            .find_map(|index| self.hearings.get(&(self.turn, listener, *index)))
            .copied()
            .unwrap_or((0, 0))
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
    sightings: HashMap<(Tile, Tile, i32), bool>,
    scents: HashMap<Tile, i32>,
    light: HashMap<Tile, f32>,
    sunlight: HashMap<Tile, bool>,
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
                    let range = call
                        .inputs
                        .get("range")
                        .and_then(Value::as_i64)
                        .and_then(|range| i32::try_from(range).ok());
                    if let (Some(from), Some(to), Some(range)) =
                        (call.input_tile("from"), call.input_tile("to"), range)
                    {
                        reads.sightings.insert((from, to, range), result != 0.0);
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
                "game::is_in_sunlight" => {
                    if let Some(at) = call.input_tile("at") {
                        reads.sunlight.insert(at, result != 0.0);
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
/// from the `character` mark) within the range BN passed, and the scent
/// read on a tile, its kind unrecorded. A read BN didn't make that turn,
/// or made with another range, is a mismatch, and so is one BN made that
/// Rust never asks ([`CaseNeighbours::end_turn`]).
///
/// A read of the terrain alone (a negative range) answers either way
/// round: BN keeps one answer per pair of tiles for the turn
/// (its terrain line-of-sight cache), read the way it was first
/// asked, so the case records it once.
#[derive(Debug, Default)]
pub struct CasePerception {
    turn: Turns,
    player: Tile,
    reads: TurnReads,
    asked: Mutex<BTreeSet<String>>,
}

fn sees_read(from: Tile, to: Tile, range: i32) -> String {
    format!("map::sees from {from:?} to {to:?} range {range}")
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
            .map(|&(from, to, range)| sees_read(from, to, range))
            .chain(self.reads.scents.keys().map(|&at| scent_read(at)));
        let mut unasked: Vec<String> = recorded.filter(|read| !asked.contains(read)).collect();
        unasked.sort();
        unasked
    }
}

impl Perception for CasePerception {
    fn sees(&self, viewer: Tile, range: i32, target: Creature) -> bool {
        let target_tile = match target {
            Creature::Monster(tile) => tile,
            Creature::Character(_) => self.player,
        };
        let mut key = (viewer, target_tile, range);
        if range < 0 && !self.reads.sightings.contains_key(&key) {
            key = (target_tile, viewer, range);
        }
        self.ask(sees_read(key.0, key.1, key.2));
        let seen = self.reads.sightings.get(&key).copied();
        seen.unwrap_or_else(|| {
            let ranges: Vec<i32> = self
                .reads
                .sightings
                .keys()
                .filter(|&&(from, to, _)| from == viewer && to == target_tile)
                .map(|&(_, _, range)| range)
                .collect();
            panic!(
                "replay mismatch in turn {}: Rust asked whether {viewer:?} sees {target:?} on \
                 {target_tile:?} within {range}; BN never asked map::sees that turn with that \
                 range (BN's ranges for the pair: {ranges:?})",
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

/// The light on a tile, as BN read it in the turn (`map::ambient_light_at`),
/// and whether a tile is in sunlight, as a gun attack that needs the sun
/// read it (the case's sunlight reads). A read BN didn't make that turn is a
/// mismatch, and so is a sunlight read BN made that Rust never asks
/// ([`CaseNeighbours::end_turn`]).
#[derive(Debug, Default)]
pub struct CaseLight {
    turn: Turns,
    reads: HashMap<Tile, f32>,
    sunlight: HashMap<Tile, bool>,
    sunlight_asked: Mutex<BTreeSet<Tile>>,
}

impl CaseLight {
    fn sunlight_unasked(&self) -> Vec<String> {
        let asked = self
            .sunlight_asked
            .lock()
            .map_or_default(|asked| asked.clone());
        let mut unasked: Vec<String> = self
            .sunlight
            .keys()
            .filter(|tile| !asked.contains(tile))
            .map(|tile| format!("game::is_in_sunlight at {tile:?}"))
            .collect();
        unasked.sort();
        unasked
    }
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

    fn in_sunlight(&self, tile: Tile) -> bool {
        if let Ok(mut asked) = self.sunlight_asked.lock() {
            asked.insert(tile);
        }
        self.sunlight.get(&tile).copied().unwrap_or_else(|| {
            panic!(
                "replay mismatch in turn {}: Rust asked whether {tile:?} is in sunlight; BN's \
                 gun attacks never read game::is_in_sunlight there that turn",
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

fn effects_on(call: &ForeignCall, monster: Tile) -> Vec<Effect> {
    let mut effects = Vec::new();
    for index in 0.. {
        let prefix = format!("inside.{index}");
        let Some(function) = named_text(call, &format!("{prefix}.fn")) else {
            break;
        };
        let on_monster = named_number(call, &format!("{prefix}.creature.monster.0")).is_some()
            && tile_argument(call, &format!("{prefix}.creature.monster")) == monster;
        if function != ADD_EFFECT || !on_monster {
            continue;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the recorder writes durations and intensities as integers"
        )]
        let number = |name: &str| call.arg(&format!("{prefix}.{name}")) as i32;
        effects.push(Effect {
            effect: EffectId(call.string_argument(&format!("{prefix}.eff")).to_owned()),
            intensity: number("intensity"),
            duration: number("dur"),
        });
    }
    effects
}

/// The hand-written specials, answered from the case's `mattack::*`,
/// `mdeath::*` and `mdefense::*` calls through [`Dice::foreign`]: BN's
/// function is the attack's id in lower case. A special attack is checked
/// for the monster and the moves it had (the call's `monster` and
/// `moves`), and answers whether it was used (`r`), the moves it left (the
/// `ret`'s `moves`), and the effects it put on the monster itself (the
/// `Creature::add_effect` calls inside it on that monster). Live dice
/// answer that none was used.
#[derive(Copy, Clone, Debug, Default)]
pub struct CaseSpecials;

impl HandWrittenSpecials for CaseSpecials {
    fn special_attack_spending(
        &mut self,
        attack: &SpecialAttackId,
        monster: Tile,
        moves: &mut i32,
        effects: &mut Vec<Effect>,
        dice: &mut dyn Dice,
    ) -> bool {
        let Some(call) = dice.foreign(&special_name("mattack", &attack.0)) else {
            return false;
        };
        check_creature(&call, "monster", Creature::Monster(monster));
        let had = integer_argument(&call, "moves");
        assert!(
            had == *moves,
            "replay mismatch in {}: Rust's monster had {} moves for {}, BN's {had}",
            site_of(&call),
            *moves,
            call.name
        );
        *moves = integer_result(&call, "moves");
        effects.extend(effects_on(&call, monster));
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

const FLOAT_TOLERANCE: f64 = 1e-4;

fn named_number(call: &ForeignCall, name: &str) -> Option<f64> {
    call.args
        .iter()
        .chain(&call.ret)
        .find(|(recorded, _)| recorded == name)
        .map(|(_, value)| *value)
}

fn named_text<'call>(call: &'call ForeignCall, name: &str) -> Option<&'call str> {
    call.string_arguments
        .iter()
        .find(|(recorded, _)| recorded == name)
        .map(|(_, value)| value.as_str())
}

fn creature_text(call: &ForeignCall, name: &str) -> String {
    if named_number(call, &format!("{name}.player")) == Some(1.0) {
        return "the player".to_owned();
    }
    if named_number(call, &format!("{name}.monster.0")).is_some() {
        return format!(
            "the monster on {:?}",
            tile_argument(call, &format!("{name}.monster"))
        );
    }
    named_text(call, &format!("{name}.character"))
        .map_or_else(|| "nobody".to_owned(), str::to_owned)
}

fn check_creature(call: &ForeignCall, name: &str, rust: Creature) {
    let matches = match rust {
        Creature::Character(_) => named_number(call, &format!("{name}.player")) == Some(1.0),
        Creature::Monster(tile) => {
            named_number(call, &format!("{name}.monster.0")).is_some()
                && tile_argument(call, &format!("{name}.monster")) == tile
        }
    };
    assert!(
        matches,
        "replay mismatch in {}: Rust's {} names {rust:?} as its {name}, BN's {}",
        site_of(call),
        call.name,
        creature_text(call, name)
    );
}

fn check_attacker(call: &ForeignCall, name: &str, attacker: Tile) {
    check_creature(call, name, Creature::Monster(attacker));
}

fn check_integer(call: &ForeignCall, name: &str, rust: i32) {
    let recorded = named_number(call, name);
    assert!(
        recorded == Some(f64::from(rust)),
        "replay mismatch in {}: Rust called {} with {name} {rust}, BN with {recorded:?}",
        site_of(call),
        call.name
    );
}

fn close(rust: f64, recorded: f64) -> bool {
    (rust - recorded).abs() <= FLOAT_TOLERANCE * recorded.abs().max(1.0)
}

type HarmTuple = (String, f64, f64, f64, f64);

fn recorded_harm(call: &ForeignCall, name: &str) -> Vec<HarmTuple> {
    let mut units = Vec::new();
    for index in 0.. {
        let unit = format!("{name}.{index}");
        let Some(damage_type) = named_text(call, &format!("{unit}.0")) else {
            break;
        };
        let part = |part: usize| named_number(call, &format!("{unit}.{part}")).unwrap_or(f64::NAN);
        units.push((damage_type.to_owned(), part(1), part(2), part(3), part(4)));
    }
    units
}

fn check_harm(call: &ForeignCall, name: &str, harm: &Harm) {
    let mut recorded = recorded_harm(call, name);
    let mut rust: Vec<HarmTuple> = harm
        .units
        .iter()
        .map(|unit| {
            (
                unit.damage_type.0.clone(),
                f64::from(unit.amount),
                f64::from(unit.armour_penetration),
                f64::from(unit.scale),
                f64::from(unit.armour_multiplier),
            )
        })
        .collect();
    recorded.sort_by(|left, right| left.0.cmp(&right.0));
    rust.sort_by(|left, right| left.0.cmp(&right.0));
    let same = recorded.len() == rust.len()
        && recorded.iter().zip(&rust).all(|(theirs, mine)| {
            theirs.0 == mine.0
                && close(mine.1, theirs.1)
                && close(mine.2, theirs.2)
                && close(mine.3, theirs.3)
                && close(mine.4, theirs.4)
        });
    assert!(
        same,
        "replay mismatch in {}: Rust's {} deals {rust:?}, BN's {recorded:?} \
         (type, amount, armour penetration, multiplier, armour multiplier)",
        site_of(call),
        call.name
    );
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the recorder writes hit points and spreads as exact integers"
)]
fn integer_result(call: &ForeignCall, name: &str) -> i32 {
    call.ret(name) as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the recorder writes moves as exact integers"
)]
fn integer_argument(call: &ForeignCall, name: &str) -> i32 {
    call.arg(name) as i32
}

/// Combat, answered from the case's calls through [`Dice::foreign`], each
/// checked against what Rust passes: the attacker (the monster's identity),
/// the target, and the numbers.
///
/// - hit roll: `melee::melee_hit_range`, BN's accuracy and its roll (`r`);
/// - a melee attack: `Creature::deal_melee_attack`, the hit roll, and how
///   far it beat the dodge (`r`);
/// - a melee hit: `Creature::deal_melee_hit`, the hit spread and the Harm,
///   and what it dealt: in all (`total`), of each damage type (`dealt`),
///   and the body part it landed on (`bp`). When the target is a monster,
///   BN's `monster::on_hit` inside the call is Monsters' own: its draws
///   follow the call;
/// - Harm from a special attack: `Creature::select_body_part` (the hit
///   spread) when Monsters picked no body part, then `Creature::deal_damage`,
///   on the part Monsters picked if it did, the Harm, and the damage it
///   dealt (`total`) on the part it landed on (the call's `bp`);
/// - an effect a hit gives a character: `Creature::add_effect`, the effect,
///   its duration and its body part (when Rust names none, BN's part for the
///   whole creature);
/// - a character's reaction to a hit: `Character::on_hit`;
/// - a monster's gun attack: `item::ammo_sufficient` (the gun, and the
///   ammunition loaded, which must be as much as the monster carries of
///   it, up to the gun's capacity, each kind carried once), then, if the
///   gun had enough, the recorded shot (the attacker, the aim, the gun and
///   its mode, and the stand-in shooter's stats, skills, critical hits and
///   friendliness), answering the rounds it fired (`r`) of that
///   ammunition, and what each round did to each monster it hit (its
///   `harmed`: the monster, the hit points it took off, and the effects it
///   put on, with their durations and intensities), in the order they
///   landed. The monster's own part of each hit (the effects' processing,
///   its death, its reaction to the hit) follows the shot.
///
/// Live dice answer that every attack misses and Harm takes nothing off.
/// Harm received is not recorded yet: it takes nothing off.
#[derive(Copy, Clone, Debug, Default)]
pub struct CaseCombat;

const ADD_EFFECT: &str = "Creature::add_effect";
const WHOLE_BODY: &str = "num_bp";
const NO_BODY_PART: &str = "bp_null";
const DEALT: &str = "dealt.";
const AMMUNITION_CHECK: &str = "item::ammo_sufficient";
const FIRE_GUN: &str = "ranged::fire_gun";
const NO_ITEM: &str = "null";
const DEFAULT_GUN_MODE: &str = "DEFAULT";
const INSIDE: &str = "inside";
const ROUND: &str = "projectile_attack";
const HARMED: &str = "harmed";

const STAND_IN_SKILL_LEVEL: i32 = 8;
const SKILLS: &str = "shooter.skills.";

#[expect(
    clippy::cast_possible_truncation,
    reason = "the recorder writes skill levels as exact integers"
)]
fn check_shooter(call: &ForeignCall, attack: &AttackFacts) {
    check_integer(call, "shooter.str", attack.strength);
    check_integer(call, "shooter.dex", attack.dexterity);
    check_integer(call, "shooter.int", attack.intelligence);
    check_integer(call, "shooter.per", attack.perception);
    check_integer(call, "shooter.no_crits", i32::from(attack.no_critical_hits));
    check_integer(call, "shooter.follows", i32::from(attack.friendly));
    let mut recorded: Vec<(String, i32)> = call
        .args
        .iter()
        .filter_map(|(name, level)| Some((name.strip_prefix(SKILLS)?.to_owned(), *level as i32)))
        .collect();
    let mut rust: Vec<(String, i32)> = attack
        .skills
        .iter()
        .filter(|(_, level)| *level != STAND_IN_SKILL_LEVEL)
        .cloned()
        .collect();
    recorded.sort();
    rust.sort();
    assert!(
        recorded == rust,
        "replay mismatch in {}: Rust's stand-in shooter has the skills {rust:?} (beyond level \
         {STAND_IN_SKILL_LEVEL}), BN's {recorded:?}",
        site_of(call)
    );
}

fn check_text(call: &ForeignCall, name: &str, rust: &str) {
    let recorded = named_text(call, name);
    assert!(
        recorded == Some(rust),
        "replay mismatch in {}: Rust called {} with {name} {rust:?}, BN with {recorded:?}",
        site_of(call),
        call.name
    );
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the recorder writes damage, durations and intensities as exact integers"
)]
fn monsters_harmed(shot: &ForeignCall) -> Vec<MonsterHarm> {
    let mut harmed = Vec::new();
    for round in 0.. {
        let Some(function) = named_text(shot, &format!("{INSIDE}.{round}.fn")) else {
            break;
        };
        if function != ROUND {
            continue;
        }
        for hit in 0.. {
            let landed = format!("{INSIDE}.{round}.{HARMED}.{hit}");
            if named_number(shot, &format!("{landed}.0.monster.0")).is_none() {
                break;
            }
            let mut effects = Vec::new();
            for index in 0.. {
                let effect = format!("{landed}.2.{index}");
                let Some(id) = named_text(shot, &format!("{effect}.0")) else {
                    break;
                };
                let part = |part: usize| shot.ret(&format!("{effect}.{part}")) as i32;
                effects.push(Effect {
                    effect: EffectId(id.to_owned()),
                    duration: part(1),
                    intensity: part(2),
                });
            }
            harmed.push(MonsterHarm {
                monster: tile_argument(shot, &format!("{landed}.0.monster")),
                effects,
                hit_points_lost: shot.ret(&format!("{landed}.1")) as i32,
            });
        }
    }
    harmed
}

impl Combat for CaseCombat {
    fn hit_roll(&mut self, accuracy: f32, dice: &mut dyn Dice) -> f32 {
        let Some(call) = dice.foreign("melee::melee_hit_range") else {
            return 0.0;
        };
        let recorded = named_number(&call, "accuracy").unwrap_or(f64::NAN);
        assert!(
            close(f64::from(accuracy), recorded),
            "replay mismatch in {}: Rust rolled a hit of accuracy {accuracy}, BN of {recorded}",
            site_of(&call)
        );
        #[expect(clippy::cast_possible_truncation, reason = "BN's hit roll is a float")]
        let roll = call.ret("r") as f32;
        roll
    }

    fn melee_attack(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_roll: i32,
        dice: &mut dyn Dice,
    ) -> i32 {
        let Some(call) = dice.foreign("Creature::deal_melee_attack") else {
            return -1;
        };
        check_attacker(&call, "source", attacker);
        check_creature(&call, "target", target);
        check_integer(&call, "hitroll", hit_roll);
        integer_result(&call, "r")
    }

    fn melee_hit_outcome(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> HarmOutcome {
        let Some(call) = dice.foreign("Creature::deal_melee_hit") else {
            return HarmOutcome::default();
        };
        check_attacker(&call, "source", attacker);
        check_creature(&call, "target", target);
        check_integer(&call, "hit_spread", hit_spread);
        check_harm(&call, "harm", harm);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the recorder writes the damage dealt as integers"
        )]
        let per_damage_type = call
            .ret
            .iter()
            .filter_map(|(name, amount)| {
                let damage_type = name.strip_prefix(DEALT)?;
                Some((DamageTypeId(damage_type.to_owned()), *amount as i32))
            })
            .collect();
        let body_part = named_text(&call, "bp")
            .filter(|part| !part.is_empty() && *part != NO_BODY_PART)
            .map(str::to_owned);
        HarmOutcome {
            total: integer_result(&call, "total"),
            per_damage_type,
            body_part,
        }
    }

    fn add_effect(
        &mut self,
        target: CharacterId,
        effect: &EffectId,
        duration: Turns,
        body_part: Option<&str>,
        dice: &mut dyn Dice,
    ) {
        let Some(call) = dice.foreign(ADD_EFFECT) else {
            return;
        };
        check_creature(&call, "creature", Creature::Character(target));
        let recorded = (
            call.string_argument("eff"),
            named_number(&call, "dur"),
            call.string_argument("bp"),
        );
        let rust = (
            effect.0.as_str(),
            Some(f64::from(duration)),
            body_part.unwrap_or(WHOLE_BODY),
        );
        assert!(
            recorded == rust,
            "replay mismatch in {}: Rust gives the character {rust:?} (effect, duration, body \
             part), BN {recorded:?}",
            site_of(&call)
        );
    }

    fn harm(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        body_parts: &[(String, f32)],
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> i32 {
        self.special_harm(attacker, target, hit_spread, body_parts, harm, dice)
            .total
    }

    fn special_harm(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        body_parts: &[(String, f32)],
        harm: &Harm,
        dice: &mut dyn Dice,
    ) -> HarmOutcome {
        let picked = body_parts.first().map(|(part, _)| part.as_str());
        if picked.is_none()
            && let Some(call) = dice.foreign("Creature::select_body_part")
        {
            check_attacker(&call, "source", attacker);
            check_creature(&call, "creature", target);
            check_integer(&call, "hit_roll", hit_spread);
        }
        let Some(call) = dice.foreign("Creature::deal_damage") else {
            return HarmOutcome::default();
        };
        check_attacker(&call, "source", attacker);
        check_creature(&call, "victim", target);
        check_harm(&call, "harm", harm);
        if let Some(picked) = picked {
            let recorded = call.string_argument("bp");
            assert!(
                recorded == picked,
                "replay mismatch in {}: Rust's special attack lands on the {picked}, BN's on \
                 the {recorded}",
                site_of(&call)
            );
        }
        HarmOutcome {
            total: integer_result(&call, "total"),
            per_damage_type: Vec::new(),
            body_part: named_text(&call, "bp")
                .filter(|part| !part.is_empty() && *part != NO_BODY_PART)
                .map(str::to_owned),
        }
    }

    fn hit_landed(&mut self, attacker: Tile, target: CharacterId, dice: &mut dyn Dice) {
        if let Some(call) = dice.foreign("Character::on_hit") {
            check_attacker(&call, "source", attacker);
            check_creature(&call, "target", Creature::Character(target));
        }
    }

    fn fire_gun_attack(&mut self, attack: &AttackFacts, dice: &mut dyn Dice) -> FireOutcome {
        let Some(check) = dice.foreign(AMMUNITION_CHECK) else {
            return FireOutcome {
                outcome: AttackOutcome::Fired {
                    ammunition: None,
                    rounds: 0,
                },
                monsters_harmed: Vec::new(),
            };
        };
        check_text(&check, "gun", &attack.gun.0);
        let firing = attack.guns.iter().any(|(gun, ammunition)| {
            *gun == attack.gun && ammunition.first() == attack.ammunition_slot.as_ref()
        });
        assert!(
            firing,
            "replay mismatch in {}: Rust's monster fires {:?} loading {:?} first, which isn't \
             among its type's gun attacks {:?}",
            site_of(&check),
            attack.gun,
            attack.ammunition_slot,
            attack.guns
        );
        let ammunition = named_text(&check, "ammo")
            .filter(|ammunition| !ammunition.is_empty() && *ammunition != NO_ITEM)
            .map(|ammunition| ItemTypeId(ammunition.to_owned()));
        let carried = ammunition.as_ref().map_or(0, |loaded| {
            attack
                .ammunition
                .iter()
                .filter(|(kind, _)| kind == loaded)
                .map(|(_, count)| *count)
                .sum()
        });
        let capacity = integer_argument(&check, "capacity");
        let loaded = if capacity > 0 {
            carried.min(capacity)
        } else {
            carried
        };
        check_integer(&check, "charges", loaded);
        let mut kinds: Vec<&ItemTypeId> = attack.ammunition.iter().map(|(kind, _)| kind).collect();
        kinds.sort_by(|left, right| left.0.cmp(&right.0));
        kinds.dedup();
        assert!(
            kinds.len() == attack.ammunition.len(),
            "replay mismatch in {}: Rust's monster carries one kind of ammunition twice: {:?} \
             (BN keeps one count of each)",
            site_of(&check),
            attack.ammunition
        );
        let out_of_ammunition = FireOutcome {
            outcome: AttackOutcome::OutOfAmmunition,
            monsters_harmed: Vec::new(),
        };
        if check.ret("r") == 0.0 {
            return out_of_ammunition;
        }
        let Some(shot) = dice.foreign(FIRE_GUN) else {
            return out_of_ammunition;
        };
        check_attacker(&shot, "attacker", attack.attacker);
        check_tile(&shot, "aim", attack.aim);
        check_text(&shot, "gun", &attack.gun.0);
        let mode = if attack.mode.is_empty() {
            DEFAULT_GUN_MODE
        } else {
            attack.mode.as_str()
        };
        check_text(&shot, "mode", mode);
        check_shooter(&shot, attack);
        FireOutcome {
            outcome: AttackOutcome::Fired {
                ammunition,
                rounds: integer_result(&shot, "r"),
            },
            monsters_harmed: monsters_harmed(&shot),
        }
    }

    fn harm_received(
        &mut self,
        _victim: Tile,
        _armour: &Armour,
        _harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> i32 {
        0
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
/// turn's `character` mark puts it, what the player sees for spawning,
/// from the turn's `spawn_sight` marks, and whether the player has an
/// effect a monster asks about, from the turn's `has_effect` marks.
#[derive(Debug, Default)]
pub struct CaseCharacters {
    /// The player's character.
    pub player: CharacterId,
    /// Where the player stands.
    pub at: Tile,
    turn: Turns,
    sights: HashMap<SubmapPosition, Vec<Tile>>,
    effects: HashMap<String, bool>,
    effects_asked: Mutex<BTreeSet<String>>,
}

impl CaseCharacters {
    fn effects_unasked(&self) -> Vec<String> {
        let asked = self
            .effects_asked
            .lock()
            .map_or_default(|asked| asked.clone());
        let mut unasked: Vec<String> = self
            .effects
            .keys()
            .filter(|effect| !asked.contains(*effect))
            .cloned()
            .collect();
        unasked.sort();
        unasked
    }
}

impl Characters for CaseCharacters {
    fn player(&self) -> CharacterId {
        self.player
    }

    fn characters(&self) -> Vec<(CharacterId, Tile)> {
        vec![(self.player, self.at)]
    }

    /// As [`StubCharacters`]: the recorded player is unarmed.
    fn power_rating(&self, character: CharacterId) -> f32 {
        StubCharacters::default().power_rating(character)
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

    /// # Panics
    ///
    /// When Rust asks about a character who isn't the player, or about an
    /// effect no monster of BN's asked the player about this turn.
    fn has_effect(&self, character: CharacterId, effect: &EffectId) -> bool {
        assert_eq!(
            character, self.player,
            "replay mismatch in turn {}: Rust asked whether {character:?} has `{}`, but the case \
             has only the player",
            self.turn, effect.0
        );
        let has = self.effects.get(&effect.0).copied().unwrap_or_else(|| {
            panic!(
                "replay mismatch in turn {}: Rust asked whether the player has `{}`, which no \
                 monster of BN's asked this turn",
                self.turn, effect.0
            )
        });
        if let Ok(mut asked) = self.effects_asked.lock() {
            asked.insert(effect.0.clone());
        }
        has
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

    fn melee_attacked(&mut self, monster: Tile, attacker: Creature, hit: bool) {
        self.stub.melee_attacked(monster, attacker, hit);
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
/// - Fields, Combat, Items and the hand-written specials: [`CaseFields`],
///   [`CaseCombat`], [`CaseItems`], [`CaseSpecials`], from the case's calls
///   through the dice;
/// - Scripting: [`CaseScripting`]: no script runs, every move is allowed,
///   and the spawn and loading hooks are BN's. BN's other hooks are
///   recorded but no Content registers one, so they change nothing;
///   Monsters' `monster_does_turn` and `monster_died`, which BN doesn't
///   record as Monsters', are accepted;
/// - NPC society, the pathfinder and World generation: the plain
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
    pub combat: CaseCombat,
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
    effects: HashMap<Turns, HashMap<String, bool>>,
}

impl CaseNeighbours {
    /// The neighbours of `case`, before its first turn.
    ///
    /// # Panics
    ///
    /// When the case answers whether the player has an effect both ways
    /// in one turn.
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
            effects: {
                let mut effects: HashMap<Turns, HashMap<String, bool>> = HashMap::new();
                for asked in &case.character_effects {
                    let answer = effects
                        .entry(asked.turn)
                        .or_default()
                        .entry(asked.effect.clone())
                        .or_insert(asked.has);
                    assert_eq!(
                        *answer, asked.has,
                        "the case answers whether the player has `{}` both ways in turn {}",
                        asked.effect, asked.turn
                    );
                }
                effects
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

    /// Turn `turn` starts: the player stands where the case says,
    /// Perception and Light answer the turn's reads, and the Reality bubble
    /// how loud the turn's sounds were.
    pub fn begin_turn(&mut self, turn: Turns) {
        self.reality_bubble.turn = turn;
        let player = self.players.get(&turn).copied().unwrap_or_default();
        self.characters.at = player;
        self.characters.turn = turn;
        self.characters.sights = self.sights.get(&turn).cloned().unwrap_or_default();
        self.characters.effects = self.effects.get(&turn).cloned().unwrap_or_default();
        self.characters.effects_asked = Mutex::new(BTreeSet::new());
        let reads = self.reads.get(&turn).cloned().unwrap_or_default();
        self.light = CaseLight {
            turn,
            reads: reads.light.clone(),
            sunlight: reads.sunlight.clone(),
            sunlight_asked: Mutex::new(BTreeSet::new()),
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
        let unasked = self.light.sunlight_unasked();
        assert!(
            unasked.is_empty(),
            "replay mismatch in turn {}: BN's gun attacks read what Rust never asked: {}",
            self.perception.turn,
            unasked.join("; ")
        );
        let unasked = self.characters.effects_unasked();
        assert!(
            unasked.is_empty(),
            "replay mismatch in turn {}: BN's monsters asked whether the player has {} and \
             Rust's never did",
            self.perception.turn,
            unasked.join(", ")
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
