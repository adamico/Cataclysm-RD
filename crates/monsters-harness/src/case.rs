use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;

use dice::Dice;
use monsters::ports::City;
use monsters::{
    CharacterId, Effect, EffectId, FactionId, Monster, MonsterType, MonsterTypeId, SubmapPosition,
    Tile, Turns,
};
use serde_json::{Map, Value};

pub(crate) const OVERMAP_SUBMAPS: i32 = 360;
pub(crate) const OVERMAP_TILE_SUBMAPS: i32 = 2;
pub(crate) const PLAYER: CharacterId = CharacterId(0);
const SUBMAP_TILES: i32 = 12;

/// The only case format this harness reads.
pub const CASE_FORMAT: &str = "bn-monsters/10";

/// A case that can't be read: the file, or what in it is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseError(pub String);

impl fmt::Display for CaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CaseError {}

/// A terrain or a furniture as the case defines it (`ter_def`, `furn_def`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// Its Content id.
    pub id: String,
    /// Its `movecost`, as BN's Content gives it (0: impassable).
    pub move_cost: i32,
    /// Every flag BN's map has for it.
    pub flags: Vec<String>,
    /// A terrain's own trap (an open pit's), if it has one.
    pub trap: Option<RecordedTrap>,
    /// Whether the terrain is lava, as BN tells it when a monster weighs a step.
    pub lava: bool,
    /// Whether the terrain is an open pit (plain, spiked or glass-lined), as
    /// BN tells it when a monster weighs a step.
    pub open_pit: bool,
}

/// A field the layout lays on a tile (`tile` mark with a `field`), and what
/// a monster weighing a step there reads of its type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordedField {
    /// Its Content id.
    pub id: String,
    /// Its intensity.
    pub intensity: i32,
    /// Whether its type is dangerous at any intensity.
    pub dangerous: bool,
    /// How it harms: `fume`, `acid`, `fire`, `elec`, as its type has them.
    pub dangers: Vec<String>,
    /// The monster types it never harms.
    pub harmless_to: Vec<String>,
}

/// A trap the layout puts on a tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedTrap {
    /// Its Content id.
    pub id: String,
    /// Whether it does no harm.
    pub benign: bool,
    /// How hard it is to notice and step around.
    pub avoidance: i32,
}

/// A layout tile that isn't the area's default (`tile` marks).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordedTile {
    /// The tile.
    pub tile: Tile,
    /// Its terrain, when not the default.
    pub terrain: Option<String>,
    /// Its furniture, if any.
    pub furniture: Option<String>,
    /// Its trap, if any.
    pub trap: Option<RecordedTrap>,
    /// A field on it, if any (one `tile` mark per field).
    pub field: Option<RecordedField>,
}

/// The area the layout lays out (`area` mark).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Area {
    /// The layout's tile 0,0, where the player stands.
    pub origin: Tile,
    /// The terrain of every tile no `tile` mark names.
    pub default_terrain: String,
    /// The Reality bubble's corners, the least first.
    pub corners: (Tile, Tile),
}

/// A layout monster placed before the first turn: its `placed` unit's tile,
/// the type its `spawned` mark names, and the layout's own settings for it
/// (its `layout` mark), when the layout has any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Where it was placed.
    pub tile: Tile,
    /// What it is.
    pub monster_type: MonsterTypeId,
    /// What the layout sets on it, if anything.
    pub settings: Option<LayoutSettings>,
}

impl Placed {
    /// The monster as BN placed it, with `dice` (its `placed` unit):
    /// `Monster::of_type`, or `Monster::of_type_with` and the layout's hit
    /// points and effects when it sets any.
    ///
    /// The layout's friendliness, when it sets one, is set on the monster
    /// as BN's `friendly` field is: `Monster::with_friendliness`.
    ///
    /// # Panics
    ///
    /// When the layout sets its moves, which Monsters can't place a monster
    /// with yet.
    pub fn monster(&self, monster_type: &MonsterType, dice: &mut dyn Dice) -> Monster {
        let Some(settings) = &self.settings else {
            return Monster::of_type(monster_type, self.tile, dice);
        };
        assert!(
            settings.moves.is_none(),
            "the layout sets a monster's moves, which Monsters can't place with yet: \
             {settings:?}"
        );
        let monster = Monster::of_type_with(
            monster_type,
            self.tile,
            settings.hit_points,
            &settings.effects,
            dice,
        );
        match settings.friendly {
            Some(friendly) => monster.with_friendliness(friendly),
            None => monster,
        }
    }
}

/// A layout NPC placed before the monsters (`npc` mark, in its
/// `placed_npc` unit): a bare NPC that never acts, as Monsters asks about
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedNpc {
    /// The character it is: the case's number for it (`id`, from 1; the
    /// player is `CharacterId(0)`).
    pub character: CharacterId,
    /// Where it stands.
    pub tile: Tile,
    /// The monster faction it counts as.
    pub faction: FactionId,
    /// Whether it is surely hostile to the player (BN's
    /// `npc::guaranteed_hostile`).
    pub guaranteed_hostile: bool,
    /// Whether it is a hallucination.
    pub hallucination: bool,
    /// How dangerous it looks to a monster that weighs its targets (BN's
    /// `Character::power_rating`).
    pub power: f32,
}

/// A monster attacking a placed NPC (BN's `npc::on_attacked`, NPC
/// society's `attacked_by_monster`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NpcAttacked {
    /// The turn.
    pub turn: Turns,
    /// The NPC attacked.
    pub character: CharacterId,
    /// The attacking monster's tile.
    pub attacker: Tile,
}

/// A layout's own settings for one of its monsters (`layout` mark), set
/// after placing it, in its `placed` unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutSettings {
    /// Its hit points: the layout's, else its type's.
    pub hit_points: i32,
    /// The effects added to it, in the layout's order, each with its
    /// duration in turns and its intensity.
    pub effects: Vec<Effect>,
    /// Its friendliness, if the layout sets it.
    pub friendly: Option<i32>,
    /// Its moves, if the layout sets them.
    pub moves: Option<i32>,
}

/// An Arbitrary order a unit walks (an `order` mark in a unit): over a
/// monster's effects (`effects`, whose subject is the monster's tile as
/// `(x,y,z)`), over its type's regeneration modifiers
/// (`regeneration_modifiers`, whose subject is the type's id), over the
/// monsters a submap loads (`loading`, subject `(x,y,z)`, the submap) or
/// over the monsters taken back that may join a Horde (`joining`, subject
/// `(x,y)`, the overmap); the last two order tiles `(x,y,z)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedOrder {
    /// What it orders (`what`).
    pub what: String,
    /// Whose order it is.
    pub subject: String,
    /// BN's order.
    pub order: Vec<String>,
}

/// One recorded turn (`turn` and `character` marks).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecordedTurn {
    /// The turn, counted from the start of the game.
    pub turn: Turns,
    /// Where the player stands.
    pub player: Tile,
}

/// One of the sounds the monsters hear before a turn (`turn_sound` marks):
/// an entry of BN's sound cache when `sounds::process_sounds` runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedSound {
    /// The turn it is heard in.
    pub turn: Turns,
    /// Its index in the turn's sounds, which the `hear` units name.
    pub index: u32,
    /// Where it comes from.
    pub source: Tile,
    /// How loud it is at its source.
    pub volume: i32,
    /// Its category, BN's `sounds::sound_t` name (`movement`, `combat`, ...).
    pub category: String,
    /// What it sounds like.
    pub description: String,
    /// Whether it is the noise of something moving.
    pub movement: bool,
    /// Whether a monster made it.
    pub from_monster: bool,
    /// The monster faction that made it (empty: none).
    pub monster_faction: String,
}

/// How loud one of the turn's sounds was where a monster heard it (a `hear`
/// unit's `hears` mark): what BN passed to `monster::hear_sound`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedHearing {
    /// The turn it is heard in.
    pub turn: Turns,
    /// Where the monster stood when it heard it.
    pub listener: Tile,
    /// The sound's index in the turn's sounds ([`RecordedSound::index`]).
    pub sound: u32,
    /// How loud it was there, in BN's mdB.
    pub heard_volume: i32,
    /// The ambient noise there, in BN's mdB.
    pub ambient: i32,
}

/// The turn's sounds a monster weighs before it hears the loudest (a
/// `heeds` mark): those its kind doesn't ignore, BN's filtered list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedHeeding {
    /// The turn.
    pub turn: Turns,
    /// Where the monster stands.
    pub listener: Tile,
    /// The sounds it weighs, by their index in the turn's sounds.
    pub sounds: Vec<u32>,
}

/// A top-level (`d == 0`) draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    /// Its index in the case (`i`).
    pub index: u64,
    /// The dice helper (`fn`).
    pub function: String,
    /// Its arguments, booleans as 0 and 1.
    pub args: Vec<f64>,
    /// What it returned, booleans as 0 and 1.
    pub result: f64,
    /// BN's call site (`src`).
    pub src: String,
}

/// A call out of Monsters (`call` mark, and its `ret` unless it is a read).
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedCall {
    /// The Port it crosses.
    pub port: String,
    /// BN's function (`fn`).
    pub function: String,
    /// BN's call site (`src`).
    pub src: String,
    /// The `call` mark's own members: the call's inputs, and `r` for a read.
    pub inputs: Map<String, Value>,
    /// The `ret` mark's own members; `None` for a read, which has no `ret`.
    pub outputs: Option<Map<String, Value>>,
    /// What BN did inside the call: its draws and the calls it made.
    pub inside: Vec<Event>,
}

impl RecordedCall {
    /// Whether BN drew inside the call, at any depth of calls.
    pub fn draws_inside(&self) -> bool {
        self.inside.iter().any(|event| match event {
            Event::Draw(_) => true,
            Event::Call(call) => call.draws_inside(),
        })
    }

    /// The input tile `name` (`[x, y, z]`), or the tile of the input
    /// creature `name` (`{"monster": [x, y, z]}` or `{"at": [x, y, z]}`).
    pub fn input_tile(&self, name: &str) -> Option<Tile> {
        let value = self.inputs.get(name)?;
        tile_of(value)
            .or_else(|| value.get("monster").and_then(tile_of))
            .or_else(|| value.get("at").and_then(tile_of))
    }
}

/// A draw or a call, in the order BN made them.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A draw.
    Draw(Draw),
    /// A call out of Monsters.
    Call(RecordedCall),
}

/// A Scripting hook BN ran in a unit (a `call` mark with a `hook`), and the monster
/// it ran for: the unit's placed tile, or the tile of the monster the unit
/// last brought in (its `spawned` mark).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordedHook {
    /// The hook's name (`on_monster_spawn`, `on_monster_loaded`, ...).
    pub hook: String,
    /// The monster's tile, when the unit names one.
    pub monster: Option<Tile>,
}

/// One recorded replay unit.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedUnit {
    /// Its key as Rust's unit text writes it (`ReplayUnit`'s, `placed tile
    /// (x,y,z)`, or a death's `turn T death before|after tile (x,y,z) index
    /// i`); `None` for a unit that isn't Monsters' or that Rust has no key
    /// for yet.
    pub key: Option<String>,
    /// Its turn; `None` before the first turn.
    pub turn: Option<Turns>,
    /// How many units with the same key came before it in the turn.
    pub visit: u32,
    /// Its draws and calls. A call back into Monsters from inside another
    /// context's call (`"port":"Monsters"`, such as `monster::on_hit` inside
    /// Combat's melee hit) is not a call: its draws and calls are
    /// Monsters' own, so they follow the call they were made inside, or the
    /// enclosing call it names (`after`: a monster's gun's shot, for the rules
    /// a round runs on the monster it hit).
    pub events: Vec<Event>,
    /// The faction orders the unit walks (`order` marks with a `u`), by
    /// their `what` (`plan_factions`, `live_factions`) and then by the
    /// subject Rust asks for: `hostile <faction>` (the factions hostile to
    /// it), `members <faction>` (its monsters, each by its identity
    /// `(x,y,z)`), `factions` (the live faction map's factions).
    pub faction_orders: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// The other Arbitrary orders it walks (a monster's `effects`, its
    /// type's `regeneration_modifiers`, a submap's `loading`, an overmap's
    /// `joining`), as BN recorded them.
    pub orders: Vec<RecordedOrder>,
    /// The monsters it brought into the Reality bubble (`spawned` marks),
    /// in order: tile and type.
    pub spawned: Vec<(Tile, MonsterTypeId)>,
    /// The Scripting hooks BN ran in it, in order.
    pub hooks: Vec<RecordedHook>,
}

/// A loud sound signalling the Hordes (`signal` marks): one per sound,
/// however many overmaps BN signalled it on.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecordedSignal {
    /// The turn it was heard on.
    pub turn: Turns,
    /// Where it comes from, in absolute submaps.
    pub at: SubmapPosition,
    /// How far it reaches, in submaps.
    pub power: i32,
    /// Its index among the turn's sounds; `None` for a signal from outside
    /// them (`"other"`), which has no Horde key.
    pub sound: Option<usize>,
}

/// One pass over the Hordes, in the order BN made them.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HordePass {
    /// The Hordes move (`move_hordes` mark) on this turn.
    Move(Turns),
    /// A loud sound signals them.
    Signal(RecordedSignal),
}

impl HordePass {
    /// The turn it happens on.
    pub fn turn(&self) -> Turns {
        match self {
            Self::Move(turn) => *turn,
            Self::Signal(signal) => signal.turn,
        }
    }
}

/// What the player's spawning sight covers of a submap BN spawned into
/// (`spawn_sight` mark): recorded where BN checks it, off the bubble's
/// edge and on the player's level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnSight {
    /// The turn.
    pub turn: Turns,
    /// The submap, absolute.
    pub submap: SubmapPosition,
    /// How far the player sees, in tiles.
    pub range: i32,
    /// Every tile of the submap the player sees within the range.
    pub seen: Vec<Tile>,
}

/// A monster's question of whether a character next to it has an effect,
/// and BN's answer (`has_effect` mark): a grabbing monster's lifecycle
/// asking whether the player, or a placed NPC, is grabbed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterEffect {
    /// The turn.
    pub turn: Turns,
    /// The character asked about: the player, or a placed NPC by its number.
    pub character: CharacterId,
    /// The effect asked about (`grabbed`).
    pub effect: String,
    /// Whether the character had it.
    pub has: bool,
}

/// One step of a recorded turn that Monsters' public interface is driven
/// through, in BN's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnStep {
    /// A day begins (`daily_step` mark): BN's daily step of the groups
    /// near the player, before the Hordes move.
    DailyStep(Turns),
    /// The Hordes move (`move_hordes` mark), and with `WANDER_SPAWNS`
    /// monsters taken back join them.
    HordesMove(Turns),
    /// A loud sound signals the Hordes.
    Signal(RecordedSignal),
    /// The Reality bubble loads a submap and something comes in (a
    /// `spawn` unit).
    Spawn(Turns, SubmapPosition),
    /// A monster leaves the Reality bubble (`take_back` mark): its tile.
    TakeBack(Turns, Tile),
    /// The player moved and the Reality bubble shifted (`bubble` mark):
    /// its new corners, the least first.
    BubbleShift(Turns, (Tile, Tile)),
    /// The monsters' turn (`monmove` mark).
    MonsterTurn(Turns),
}

/// A recorded Monsters case, `bn-monsters/10`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    /// The layout's name.
    pub name: String,
    /// The seed.
    pub seed: u64,
    /// The layout file it was recorded from (`horde_moves.layout`).
    pub layout: String,
    /// The first recorded turn.
    pub start_turn: Turns,
    /// How many turns it recorded.
    pub turns: i32,
    /// The terrains the layout uses.
    pub terrain: Vec<Definition>,
    /// The furniture the layout uses.
    pub furniture: Vec<Definition>,
    /// The area.
    pub area: Area,
    /// The tiles that aren't the default.
    pub tiles: Vec<RecordedTile>,
    /// The layout's monsters, in the order BN placed them.
    pub placed: Vec<Placed>,
    /// The layout's NPCs, in the order BN placed them.
    pub npcs: Vec<PlacedNpc>,
    /// Every recorded turn, in order.
    pub recorded_turns: Vec<RecordedTurn>,
    /// Each monster type's species, in BN's order (`order` marks, `species`).
    pub species_orders: BTreeMap<String, Vec<String>>,
    /// Every replay unit, in the order BN ran them.
    pub units: Vec<RecordedUnit>,
    /// The sounds the monsters hear before each turn, by turn and index.
    pub sounds: Vec<RecordedSound>,
    /// Every sound a monster heard, and how loud, in BN's order.
    pub hearings: Vec<RecordedHearing>,
    /// The sounds each monster that hears weighs, turn by turn.
    pub heedings: Vec<RecordedHeeding>,
    /// The cities of the overmaps near the player (`city` marks), each
    /// centred on the north-west submap of its central overmap tile, in
    /// World generation's order.
    pub cities: Vec<City>,
    /// The Hordes' moves and signals, in BN's order.
    pub horde_passes: Vec<HordePass>,
    /// Every step of every turn, in BN's order.
    pub steps: Vec<TurnStep>,
    /// Whether each submap BN spawned into is uniform (`submap` marks).
    pub uniform_submaps: HashMap<SubmapPosition, bool>,
    /// Whether BN's map has a tile outdoors, where BN asked: every tile of
    /// a submap BN spawned into (`submap` marks' `indoors`), and the tile
    /// of each monster taken back that may join a Horde (`joining` orders).
    pub outdoors: HashMap<Tile, bool>,
    /// The player's spawning sight over each submap BN spawned into and
    /// checked it on.
    pub spawn_sights: Vec<SpawnSight>,
    /// Every question of a character's effects BN's monsters asked, in
    /// BN's order (`has_effect` marks).
    pub character_effects: Vec<CharacterEffect>,
}

fn tile_of(value: &Value) -> Option<Tile> {
    let coordinates = value.as_array()?;
    let coordinate = |index: usize| {
        coordinates
            .get(index)
            .and_then(Value::as_i64)
            .and_then(|number| i32::try_from(number).ok())
    };
    if coordinates.len() != 3 {
        return None;
    }
    Some(Tile {
        x: coordinate(0)?,
        y: coordinate(1)?,
        z: coordinate(2)?,
    })
}

fn character_id(value: &Value) -> Option<CharacterId> {
    value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .map(CharacterId)
}

fn recorded_character(creature: &Value) -> Option<CharacterId> {
    if creature.get("player").and_then(Value::as_bool) == Some(true) {
        return Some(PLAYER);
    }
    creature.get("npc").and_then(character_id)
}

fn tile_text(tile: Tile) -> String {
    format!("({},{},{})", tile.x, tile.y, tile.z)
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_bool().map(|truth| f64::from(u8::from(truth))))
}

fn text(line: &Value, name: &str) -> Option<String> {
    line.get(name).and_then(Value::as_str).map(str::to_owned)
}

fn integer(line: &Value, name: &str) -> Option<i32> {
    line.get(name)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
}

fn pair_of(value: &Value) -> Option<(i32, i32)> {
    let coordinates = value.as_array()?;
    let coordinate = |index: usize| {
        coordinates
            .get(index)
            .and_then(Value::as_i64)
            .and_then(|number| i32::try_from(number).ok())
    };
    Some((coordinate(0)?, coordinate(1)?))
}

fn submap_of(tile: Tile) -> SubmapPosition {
    SubmapPosition {
        x: tile.x,
        y: tile.y,
        z: tile.z,
    }
}

fn tiles_of(value: Option<&Value>) -> Vec<Tile> {
    value
        .and_then(Value::as_array)
        .map_or_default(|tiles| tiles.iter().filter_map(tile_of).collect())
}

fn horde_key(line: &Value, kind: &str) -> Option<String> {
    let turn = integer(line, "turn")?;
    let what = match kind {
        "move" => "move".to_owned(),
        "signal" => format!("signal sound {}", line.get("sound")?.as_u64()?),
        _ => return None,
    };
    let (overmap_x, overmap_y) = pair_of(line.get("overmap")?)?;
    let submap = tile_of(line.get("submap")?)?;
    let index = integer(line, "index")?;
    Some(format!(
        "turn {turn} horde {what} overmap ({overmap_x},{overmap_y}) submap {} index {index}",
        tile_text(submap)
    ))
}

fn unit_key(line: &Value) -> Option<String> {
    if line.get("horde").and_then(Value::as_str) == Some("join") {
        let (overmap_x, overmap_y) = pair_of(line.get("overmap")?)?;
        return Some(format!(
            "turn {} horde join overmap ({overmap_x},{overmap_y})",
            integer(line, "turn")?
        ));
    }
    if let Some(kind) = line.get("horde").and_then(Value::as_str) {
        return horde_key(line, kind);
    }
    if line.get("spawn").and_then(Value::as_str) == Some("submap") {
        return Some(format!(
            "turn {} spawn submap {}",
            integer(line, "turn")?,
            tile_text(tile_of(line.get("submap")?)?)
        ));
    }
    if let Some(at) = line.get("placed") {
        return Some(format!("placed tile {}", tile_text(tile_of(at)?)));
    }
    if let Some(cleanup) = line.get("death").and_then(Value::as_str) {
        return Some(format!(
            "turn {} death {cleanup} tile {} index {}",
            integer(line, "turn")?,
            tile_text(tile_of(line.get("at")?)?),
            integer(line, "index")?
        ));
    }
    let tile = tile_of(line.get("monster")?)?;
    let turn = integer(line, "turn")?;
    let phase = text(line, "phase")?;
    if phase == "hear" {
        let sound = integer(line, "sound")?;
        return Some(format!(
            "turn {turn} tile {} hear sound {sound}",
            tile_text(tile)
        ));
    }
    if !matches!(phase.as_str(), "lifecycle" | "plan" | "act") {
        return None;
    }
    let iteration = integer(line, "iteration").unwrap_or(0);
    Some(format!(
        "turn {turn} tile {} {phase} iteration {iteration}",
        tile_text(tile)
    ))
}

const MARK_HEADER: [&str; 8] = ["k", "before", "label", "port", "fn", "pc", "u", "src"];

fn own_members(line: &Value) -> Map<String, Value> {
    line.as_object().map_or_default(|members| {
        members
            .iter()
            .filter(|(name, _)| !MARK_HEADER.contains(&name.as_str()))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    })
}

fn layout_effect(effect: &Value, line: &Value) -> Result<Effect, CaseError> {
    let whole = |index: usize| {
        effect
            .get(index)
            .and_then(Value::as_i64)
            .and_then(|number| i32::try_from(number).ok())
    };
    match (effect.get(0).and_then(Value::as_str), whole(1), whole(2)) {
        (Some(id), Some(duration), Some(intensity)) => Ok(Effect {
            effect: EffectId(id.to_owned()),
            intensity,
            duration,
        }),
        _ => Err(CaseError(format!(
            "a layout effect isn't [id, turns, intensity]: {line}"
        ))),
    }
}

fn definition(line: &Value) -> Result<Definition, CaseError> {
    Ok(Definition {
        id: text(line, "id").ok_or_else(|| CaseError(format!("no id in {line}")))?,
        move_cost: integer(line, "movecost").unwrap_or(0),
        flags: line
            .get("flags")
            .and_then(Value::as_array)
            .map_or_default(|flags| {
                flags
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            }),
        trap: recorded_trap(line),
        lava: line.get("lava").and_then(Value::as_bool) == Some(true),
        open_pit: line.get("open_pit").and_then(Value::as_bool) == Some(true),
    })
}

fn recorded_trap(line: &Value) -> Option<RecordedTrap> {
    text(line, "trap").map(|id| RecordedTrap {
        id,
        benign: line.get("benign").and_then(Value::as_bool) == Some(true),
        avoidance: integer(line, "avoidance").unwrap_or(0),
    })
}

fn recorded_field(line: &Value) -> Option<RecordedField> {
    let id = text(line, "field")?;
    let truth = |name: &str| line.get(name).and_then(Value::as_bool) == Some(true);
    Some(RecordedField {
        id,
        intensity: integer(line, "intensity").unwrap_or(0),
        dangerous: truth("dangerous"),
        dangers: ["fume", "acid", "fire", "elec"]
            .into_iter()
            .filter(|danger| truth(danger))
            .map(str::to_owned)
            .collect(),
        harmless_to: strings(line.get("immune")),
    })
}

const MONSTERS_PORT: &str = "Monsters";
const SPRUNG_TRAP: &str = "trap::trigger";
const COMBAT_PORT: &str = "Combat";
const LIFTED_AFTER: &str = "after";

fn identity_text(member: &Value) -> Option<String> {
    if let Some(tile) = member.get("monster").and_then(tile_of) {
        return Some(tile_text(tile));
    }
    member
        .get("born")
        .and_then(tile_of)
        .map(|tile| format!("born {}", tile_text(tile)))
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map_or_default(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    })
}

fn identities(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map_or_default(|items| items.iter().filter_map(identity_text).collect())
}

fn named_lists(
    line: &Value,
    list: &str,
    prefix: &str,
    read: fn(Option<&Value>) -> Vec<String>,
    into: &mut BTreeMap<String, Vec<String>>,
) {
    let Some(entries) = line.get(list).and_then(Value::as_array) else {
        return;
    };
    for entry in entries {
        let Some(name) = entry.get(0).and_then(Value::as_str) else {
            continue;
        };
        into.insert(format!("{prefix} {name}"), read(entry.get(1)));
    }
}

#[derive(Default)]
struct Reader {
    case: Case,
    unit_of: HashMap<u64, usize>,
    open_calls: HashMap<usize, Vec<RecordedCall>>,
    after_calls: HashMap<(usize, usize), Vec<Event>>,
    hear_units: HashMap<usize, (Turns, u32)>,
}

impl Reader {
    fn push_event(&mut self, unit: usize, event: Event) {
        if let Some(open) = self
            .open_calls
            .get_mut(&unit)
            .and_then(|calls| calls.last_mut())
        {
            open.inside.push(event);
        } else if let Some(recorded) = self.case.units.get_mut(unit) {
            recorded.events.push(event);
        }
    }

    fn unit_of(&self, line: &Value) -> Option<usize> {
        line.get("u")
            .and_then(Value::as_u64)
            .and_then(|number| self.unit_of.get(&number).copied())
    }

    fn read_header(&mut self, line: &Value) -> Result<(), CaseError> {
        let format = text(line, "format").unwrap_or_default();
        if format != CASE_FORMAT {
            return Err(CaseError(format!(
                "case format {format:?}: this harness reads only {CASE_FORMAT}"
            )));
        }
        self.case.name = text(line, "case").unwrap_or_default();
        self.case.layout = text(line, "layout").unwrap_or_default();
        self.case.seed = line.get("seed").and_then(Value::as_u64).unwrap_or(0);
        self.case.start_turn = integer(line, "start_turn").unwrap_or(0);
        self.case.turns = integer(line, "turns").unwrap_or(0);
        Ok(())
    }

    fn read_unit(&mut self, line: &Value) {
        let index = self.case.units.len();
        if let Some(number) = line.get("u").and_then(Value::as_u64) {
            self.unit_of.insert(number, index);
        }
        let sound = line
            .get("sound")
            .and_then(Value::as_u64)
            .and_then(|sound| u32::try_from(sound).ok());
        if let (Some("hear"), Some(turn), Some(sound)) = (
            line.get("phase").and_then(Value::as_str),
            integer(line, "turn"),
            sound,
        ) {
            self.hear_units.insert(index, (turn, sound));
        }
        if line.get("spawn").and_then(Value::as_str) == Some("submap")
            && let (Some(turn), Some(submap)) =
                (integer(line, "turn"), line.get("submap").and_then(tile_of))
        {
            self.case
                .steps
                .push(TurnStep::Spawn(turn, submap_of(submap)));
        }
        self.case.units.push(RecordedUnit {
            key: unit_key(line),
            turn: integer(line, "turn"),
            visit: line
                .get("visit")
                .and_then(Value::as_u64)
                .and_then(|visit| u32::try_from(visit).ok())
                .unwrap_or(0),
            events: Vec::new(),
            faction_orders: BTreeMap::new(),
            orders: Vec::new(),
            spawned: Vec::new(),
            hooks: Vec::new(),
        });
        if let Some(placed) = line.get("placed").and_then(tile_of)
            && let Some(unit) = self.case.units.last_mut()
        {
            unit.spawned.push((placed, MonsterTypeId::default()));
        }
    }

    fn read_draw(&mut self, line: &Value) -> Result<(), CaseError> {
        if line.get("d").and_then(Value::as_u64) != Some(0) {
            return Ok(());
        }
        let Some(unit) = self.unit_of(line) else {
            return Ok(());
        };
        let draw = Draw {
            index: line.get("i").and_then(Value::as_u64).unwrap_or(0),
            function: text(line, "fn").unwrap_or_default(),
            args: line
                .get("args")
                .and_then(Value::as_array)
                .map_or_default(|args| args.iter().filter_map(number).collect()),
            result: line
                .get("r")
                .and_then(number)
                .ok_or_else(|| CaseError(format!("draw without a result: {line}")))?,
            src: text(line, "src").unwrap_or_default(),
        };
        self.push_event(unit, Event::Draw(draw));
        Ok(())
    }

    fn read_call(&mut self, line: &Value) {
        let Some(unit) = self.unit_of(line) else {
            return;
        };
        if let Some(hook) = text(line, "hook")
            && let Some(recorded) = self.case.units.get_mut(unit)
        {
            let monster = recorded.spawned.last().map(|(tile, _)| *tile);
            recorded.hooks.push(RecordedHook { hook, monster });
        }
        let call = RecordedCall {
            port: text(line, "port").unwrap_or_default(),
            function: text(line, "fn").unwrap_or_default(),
            src: text(line, "src").unwrap_or_default(),
            inputs: own_members(line),
            outputs: None,
            inside: Vec::new(),
        };
        if line.get("r").is_some() {
            self.push_event(unit, Event::Call(call));
        } else {
            self.open_calls.entry(unit).or_default().push(call);
        }
    }

    fn read_ret(&mut self, line: &Value) -> Result<(), CaseError> {
        let Some(unit) = self.unit_of(line) else {
            return Ok(());
        };
        let function = text(line, "fn").unwrap_or_default();
        let mut call = self
            .open_calls
            .get_mut(&unit)
            .and_then(Vec::pop)
            .ok_or_else(|| CaseError(format!("a ret without its call: {line}")))?;
        if call.function != function {
            return Err(CaseError(format!(
                "ret of {function} closes a call to {}",
                call.function
            )));
        }
        let depth = self.open_calls.get(&unit).map_or(0, Vec::len);
        if call.port == MONSTERS_PORT {
            let named = call
                .inputs
                .get(LIFTED_AFTER)
                .and_then(Value::as_str)
                .and_then(|after| {
                    self.open_calls
                        .get(&unit)?
                        .iter()
                        .rposition(|open| open.function == after)
                });
            if let Some(enclosing) = named.or_else(|| depth.checked_sub(1)) {
                self.after_calls
                    .entry((unit, enclosing))
                    .or_default()
                    .extend(call.inside);
            } else {
                for event in call.inside {
                    self.push_event(unit, event);
                }
            }
            return Ok(());
        }
        call.outputs = Some(own_members(line));
        let in_sprung_trap = self
            .open_calls
            .get(&unit)
            .and_then(|calls| calls.last())
            .is_some_and(|enclosing| enclosing.function == SPRUNG_TRAP);
        if call.port == COMBAT_PORT
            && in_sprung_trap
            && let Some(enclosing) = depth.checked_sub(1)
        {
            let mut lifted = vec![Event::Call(call)];
            lifted.extend(self.after_calls.remove(&(unit, depth)).unwrap_or_default());
            self.after_calls
                .entry((unit, enclosing))
                .or_default()
                .extend(lifted);
            return Ok(());
        }
        self.push_event(unit, Event::Call(call));
        for event in self.after_calls.remove(&(unit, depth)).unwrap_or_default() {
            self.push_event(unit, event);
        }
        Ok(())
    }

    fn read_order(&mut self, line: &Value) {
        let what = text(line, "what").unwrap_or_default();
        if what == "species" {
            self.case.species_orders.insert(
                text(line, "type").unwrap_or_default(),
                strings(line.get("species")),
            );
            return;
        }
        if what != "plan_factions" && what != "live_factions" {
            self.read_unit_order(line);
            return;
        }
        let Some(unit) = self.unit_of(line) else {
            return;
        };
        let mut lists = BTreeMap::new();
        named_lists(line, "hostile", "hostile", strings, &mut lists);
        if what == "plan_factions" {
            named_lists(line, "members", "members", identities, &mut lists);
        } else {
            named_lists(line, "factions", "members", identities, &mut lists);
            let factions = line
                .get("factions")
                .and_then(Value::as_array)
                .map_or_default(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| entry.get(0).and_then(Value::as_str))
                        .map(str::to_owned)
                        .collect()
                });
            lists.insert("factions".to_owned(), factions);
        }
        if let Some(recorded) = self.case.units.get_mut(unit) {
            recorded.faction_orders.insert(what, lists);
        }
    }

    fn read_turn_sound(&mut self, line: &Value) {
        self.case.sounds.push(RecordedSound {
            turn: integer(line, "turn").unwrap_or(0),
            index: line
                .get("index")
                .and_then(Value::as_u64)
                .and_then(|index| u32::try_from(index).ok())
                .unwrap_or(0),
            source: line.get("at").and_then(tile_of).unwrap_or_default(),
            volume: integer(line, "volume").unwrap_or(0),
            category: text(line, "category").unwrap_or_default(),
            description: text(line, "description").unwrap_or_default(),
            movement: line.get("movement").and_then(Value::as_bool) == Some(true),
            from_monster: line.get("from_monster").and_then(Value::as_bool) == Some(true),
            monster_faction: text(line, "monfaction").unwrap_or_default(),
        });
    }

    fn read_hears(&mut self, line: &Value) {
        let heard = self
            .unit_of(line)
            .and_then(|unit| self.hear_units.get(&unit).copied());
        let listener = line.get("at").and_then(tile_of);
        if let (Some((turn, sound)), Some(listener)) = (heard, listener) {
            self.case.hearings.push(RecordedHearing {
                turn,
                listener,
                sound,
                heard_volume: integer(line, "heard_vol").unwrap_or(0),
                ambient: integer(line, "ambient").unwrap_or(0),
            });
        }
    }

    fn read_heeds(&mut self, line: &Value) {
        let (Some(turn), Some(listener)) =
            (integer(line, "turn"), line.get("at").and_then(tile_of))
        else {
            return;
        };
        let sounds = line
            .get("sounds")
            .and_then(Value::as_array)
            .map_or_default(|sounds| {
                sounds
                    .iter()
                    .filter_map(Value::as_u64)
                    .filter_map(|sound| u32::try_from(sound).ok())
                    .collect()
            });
        self.case.heedings.push(RecordedHeeding {
            turn,
            listener,
            sounds,
        });
    }

    fn read_mark(&mut self, line: &Value) -> Result<(), CaseError> {
        match line.get("label").and_then(Value::as_str).unwrap_or("") {
            "ter_def" => self.case.terrain.push(definition(line)?),
            "furn_def" => self.case.furniture.push(definition(line)?),
            "area" => self.read_area(line),
            "tile" => self.read_tile(line),
            "order" => self.read_order(line),
            "turn_sound" => self.read_turn_sound(line),
            "hears" => self.read_hears(line),
            "heeds" => self.read_heeds(line),
            "spawned" => self.read_spawned(line),
            "submap" => {
                if let (Some(at), Some(uniform)) = (
                    line.get("at").and_then(tile_of),
                    line.get("uniform").and_then(Value::as_bool),
                ) {
                    self.case.uniform_submaps.insert(submap_of(at), uniform);
                    for south in 0..SUBMAP_TILES {
                        for east in 0..SUBMAP_TILES {
                            let tile = Tile {
                                x: at.x * SUBMAP_TILES + east,
                                y: at.y * SUBMAP_TILES + south,
                                z: at.z,
                            };
                            self.case.outdoors.insert(tile, true);
                        }
                    }
                    for tile in tiles_of(line.get("indoors")) {
                        self.case.outdoors.insert(tile, false);
                    }
                }
            }
            "spawn_sight" => self.read_spawn_sight(line),
            "has_effect" => self.read_has_effect(line)?,
            "take_back" => {
                if let (Some(turn), Some(at)) = (self.turn(), line.get("at").and_then(tile_of)) {
                    self.case.steps.push(TurnStep::TakeBack(turn, at));
                }
            }
            "bubble" => {
                let corners = tiles_of(line.get("corners"));
                if let (Some(turn), [least, most]) = (integer(line, "turn"), corners.as_slice()) {
                    self.case
                        .steps
                        .push(TurnStep::BubbleShift(turn, (*least, *most)));
                }
            }
            "monmove" => {
                if let Some(turn) = integer(line, "turn") {
                    self.case.steps.push(TurnStep::MonsterTurn(turn));
                }
            }
            "layout" => self.read_layout(line)?,
            "npc" => self.read_npc(line)?,
            "turn" => {
                if let Some(turn) = integer(line, "turn") {
                    self.case.recorded_turns.push(RecordedTurn {
                        turn,
                        player: Tile::default(),
                    });
                }
            }
            "character" if line.get("player").and_then(Value::as_bool) == Some(true) => {
                let at = line.get("at").and_then(tile_of);
                if let (Some(recorded), Some(at)) = (self.case.recorded_turns.last_mut(), at) {
                    recorded.player = at;
                }
            }
            "call" => self.read_call(line),
            "ret" => self.read_ret(line)?,
            "city" => self.read_city(line),
            "daily_step" => {
                if let Some(turn) = integer(line, "turn") {
                    self.case.steps.push(TurnStep::DailyStep(turn));
                }
            }
            "move_hordes" => {
                if let Some(turn) = integer(line, "turn") {
                    self.case.horde_passes.push(HordePass::Move(turn));
                    self.case.steps.push(TurnStep::HordesMove(turn));
                }
            }
            "signal" => self.read_signal(line),
            _ => {}
        }
        Ok(())
    }

    fn read_area(&mut self, line: &Value) {
        let corners = line.get("bubble").and_then(Value::as_array);
        let corner = |index: usize| {
            corners
                .and_then(|corners| corners.get(index))
                .and_then(tile_of)
                .unwrap_or_default()
        };
        self.case.area = Area {
            origin: line.get("origin").and_then(tile_of).unwrap_or_default(),
            default_terrain: text(line, "default_ter").unwrap_or_default(),
            corners: (corner(0), corner(1)),
        };
    }

    fn read_tile(&mut self, line: &Value) {
        self.case.tiles.push(RecordedTile {
            tile: line.get("at").and_then(tile_of).unwrap_or_default(),
            terrain: text(line, "ter"),
            furniture: text(line, "furn"),
            trap: recorded_trap(line),
            field: recorded_field(line),
        });
    }

    fn read_city(&mut self, line: &Value) {
        let overmap = line.get("overmap").and_then(pair_of);
        let tile = line.get("omt").and_then(pair_of);
        if let (Some((overmap_x, overmap_y)), Some((tile_x, tile_y))) = (overmap, tile) {
            self.case.cities.push(City {
                centre: SubmapPosition {
                    x: overmap_x * OVERMAP_SUBMAPS + tile_x * OVERMAP_TILE_SUBMAPS,
                    y: overmap_y * OVERMAP_SUBMAPS + tile_y * OVERMAP_TILE_SUBMAPS,
                    z: 0,
                },
                size: integer(line, "size").unwrap_or(0),
            });
        }
    }

    fn read_layout(&mut self, line: &Value) -> Result<(), CaseError> {
        let effects = line
            .get("effects")
            .and_then(Value::as_array)
            .map_or_default(Clone::clone)
            .iter()
            .map(|effect| layout_effect(effect, line))
            .collect::<Result<Vec<Effect>, CaseError>>()?;
        let settings = LayoutSettings {
            hit_points: integer(line, "hp")
                .ok_or_else(|| CaseError(format!("a layout mark without hp: {line}")))?,
            effects,
            friendly: integer(line, "friendly"),
            moves: integer(line, "moves"),
        };
        let placing = self
            .unit_of(line)
            .and_then(|unit| self.case.units.get(unit))
            .and_then(|unit| unit.key.clone());
        let placed = self.case.placed.last_mut().filter(|placed| {
            placing.as_deref() == Some(format!("placed tile {}", tile_text(placed.tile)).as_str())
        });
        let Some(placed) = placed else {
            return Err(CaseError(format!(
                "a layout mark outside its monster's placed unit: {line}"
            )));
        };
        placed.settings = Some(settings);
        Ok(())
    }

    fn read_signal(&mut self, line: &Value) {
        let (Some(turn), Some(at)) = (
            self.case
                .recorded_turns
                .last()
                .map(|recorded| recorded.turn),
            line.get("at").and_then(tile_of),
        ) else {
            return;
        };
        let signal = RecordedSignal {
            turn,
            at: SubmapPosition {
                x: at.x,
                y: at.y,
                z: at.z,
            },
            power: integer(line, "power").unwrap_or(0),
            sound: line
                .get("sound")
                .and_then(Value::as_u64)
                .and_then(|sound| usize::try_from(sound).ok()),
        };
        if self.case.horde_passes.last() != Some(&HordePass::Signal(signal)) {
            self.case.horde_passes.push(HordePass::Signal(signal));
            self.case.steps.push(TurnStep::Signal(signal));
        }
    }

    fn turn(&self) -> Option<Turns> {
        self.case
            .recorded_turns
            .last()
            .map(|recorded| recorded.turn)
    }

    fn read_unit_order(&mut self, line: &Value) {
        let what = text(line, "what").unwrap_or_default();
        if what == "effects" || what == "regeneration_modifiers" {
            self.read_lifecycle_order(what, line);
            return;
        }
        let subject = match what.as_str() {
            "joining" => line
                .get("overmap")
                .and_then(pair_of)
                .map(|(x, y)| format!("({x},{y})")),
            "loading" => line.get("submap").and_then(tile_of).map(tile_text),
            _ => None,
        };
        let monsters = line.get("monsters").and_then(Value::as_array);
        for monster in monsters.into_iter().flatten() {
            if let (Some(at), Some(outside)) = (
                monster.get("at").and_then(tile_of),
                monster.get("outside").and_then(Value::as_bool),
            ) {
                self.case.outdoors.insert(at, outside);
            }
        }
        let tiles: Vec<String> = monsters.map_or_default(|monsters| {
            monsters
                .iter()
                .filter_map(|monster| {
                    tile_of(monster).or_else(|| monster.get("at").and_then(tile_of))
                })
                .map(tile_text)
                .collect()
        });
        if let (Some(subject), Some(unit)) = (subject, self.unit_of(line))
            && let Some(recorded) = self.case.units.get_mut(unit)
        {
            recorded.orders.push(RecordedOrder {
                what,
                subject,
                order: tiles,
            });
        }
    }

    fn read_lifecycle_order(&mut self, what: String, line: &Value) {
        let subject = if what == "effects" {
            line.get("at").and_then(tile_of).map(tile_text)
        } else {
            text(line, "type")
        };
        let (Some(subject), Some(unit)) = (subject, self.unit_of(line)) else {
            return;
        };
        let order = line
            .get("effects")
            .and_then(Value::as_array)
            .map_or_default(|effects| {
                effects
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            });
        if let Some(recorded) = self.case.units.get_mut(unit) {
            recorded.orders.push(RecordedOrder {
                what,
                subject,
                order,
            });
        }
    }

    fn read_spawn_sight(&mut self, line: &Value) {
        if let (Some(turn), Some(at)) = (self.turn(), line.get("at").and_then(tile_of)) {
            self.case.spawn_sights.push(SpawnSight {
                turn,
                submap: submap_of(at),
                range: integer(line, "range").unwrap_or(0),
                seen: tiles_of(line.get("seen")),
            });
        }
    }

    fn read_npc(&mut self, line: &Value) -> Result<(), CaseError> {
        let flag = |name: &str| line.get(name).and_then(Value::as_bool);
        let (
            Some(id),
            Some(tile),
            Some(faction),
            Some(guaranteed_hostile),
            Some(hallucination),
            Some(power),
        ) = (
            line.get("id").and_then(character_id),
            line.get("at").and_then(tile_of),
            text(line, "faction"),
            flag("guaranteed_hostile"),
            flag("hallucination"),
            line.get("power").and_then(Value::as_f64),
        )
        else {
            return Err(CaseError(format!("an npc mark lacks a field: {line}")));
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "BN's power rating is a float"
        )]
        let power = power as f32;
        self.case.npcs.push(PlacedNpc {
            character: id,
            tile,
            faction: FactionId(faction),
            guaranteed_hostile,
            hallucination,
            power,
        });
        Ok(())
    }

    fn read_has_effect(&mut self, line: &Value) -> Result<(), CaseError> {
        let Some(character) = line.get("character").and_then(recorded_character) else {
            return Err(CaseError(format!(
                "a has_effect mark asks about a character who is neither the player nor a \
                 placed NPC: {line}"
            )));
        };
        if let (Some(turn), Some(effect), Some(has)) = (
            self.turn(),
            text(line, "effect"),
            line.get("has").and_then(Value::as_bool),
        ) {
            self.case.character_effects.push(CharacterEffect {
                turn,
                character,
                effect,
                has,
            });
        }
        Ok(())
    }

    fn read_spawned(&mut self, line: &Value) {
        let (Some(tile), Some(monster_type)) =
            (line.get("at").and_then(tile_of), text(line, "type"))
        else {
            return;
        };
        let Some(unit) = self.unit_of(line) else {
            return;
        };
        let Some(recorded) = self.case.units.get_mut(unit) else {
            return;
        };
        if recorded.turn.is_none() {
            recorded.spawned.clear();
            self.case.placed.push(Placed {
                tile,
                monster_type: MonsterTypeId(monster_type.clone()),
                settings: None,
            });
        }
        recorded.spawned.push((tile, MonsterTypeId(monster_type)));
    }

    fn read_line(&mut self, line: &Value) -> Result<(), CaseError> {
        match line.get("k").and_then(Value::as_str).unwrap_or("") {
            "header" => self.read_header(line)?,
            "unit" => self.read_unit(line),
            "draw" => self.read_draw(line)?,
            "mark" => self.read_mark(line)?,
            "bypass" => {
                return Err(CaseError(format!(
                    "the case bypasses the dice helpers, so it can't be replayed: {line}"
                )));
            }
            _ => {}
        }
        Ok(())
    }
}

impl Case {
    /// Reads a case from its JSON lines. Refuses any format but
    /// [`CASE_FORMAT`], and a case that bypasses the dice helpers.
    ///
    /// # Errors
    ///
    /// When a line isn't JSON, the format is another, or a call isn't closed.
    pub fn parse(text: &str) -> Result<Self, CaseError> {
        let mut reader = Reader::default();
        for (number, line) in text.lines().enumerate() {
            let line: Value = serde_json::from_str(line)
                .map_err(|error| CaseError(format!("line {}: {error}", number + 1)))?;
            if number == 0 && line.get("k").and_then(Value::as_str) != Some("header") {
                return Err(CaseError("the first line is not the header".to_owned()));
            }
            reader.read_line(&line)?;
        }
        if reader.open_calls.values().any(|calls| !calls.is_empty()) {
            return Err(CaseError("a call without its ret".to_owned()));
        }
        Ok(reader.case)
    }

    /// Reads the case file at `path`.
    ///
    /// # Errors
    ///
    /// When the file can't be read, or as [`Case::parse`].
    pub fn load(path: &Path) -> Result<Self, CaseError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| CaseError(format!("{}: {error}", path.display())))?;
        Self::parse(&text).map_err(|error| CaseError(format!("{}: {error}", path.display())))
    }

    /// Where the player stands at the start of `turn`.
    pub fn player_at(&self, turn: Turns) -> Option<Tile> {
        self.recorded_turns
            .iter()
            .find(|recorded| recorded.turn == turn)
            .map(|recorded| recorded.player)
    }

    /// The sounds the monsters hear before `turn`, in BN's order.
    pub fn sounds_in_turn(&self, turn: Turns) -> Vec<&RecordedSound> {
        self.sounds
            .iter()
            .filter(|sound| sound.turn == turn)
            .collect()
    }

    /// The NPCs BN's monsters attacked in `turn` (BN's `npc::on_attacked`
    /// calls, those made inside other calls too), in BN's order.
    ///
    /// # Errors
    ///
    /// When a call doesn't name the NPC or the attacker's tile.
    pub fn npcs_attacked_in_turn(&self, turn: Turns) -> Result<Vec<NpcAttacked>, CaseError> {
        self.calls_in_turn(turn)
            .into_iter()
            .filter(|call| call.function == "npc::on_attacked")
            .map(|call| {
                let (Some(character), Some(attacker)) = (
                    call.inputs.get("npc").and_then(recorded_character),
                    call.input_tile("attacker"),
                ) else {
                    return Err(CaseError(format!(
                        "an npc::on_attacked call in turn {turn} lacks its NPC or its attacker: \
                         {:?}",
                        call.inputs
                    )));
                };
                Ok(NpcAttacked {
                    turn,
                    character,
                    attacker,
                })
            })
            .collect()
    }

    /// The calls BN's monsters made themselves in the units of `turn`, not
    /// those made inside other calls.
    pub fn own_calls_in_turn(&self, turn: Turns) -> Vec<&RecordedCall> {
        self.units
            .iter()
            .filter(|unit| unit.turn == Some(turn))
            .flat_map(|unit| &unit.events)
            .filter_map(|event| match event {
                Event::Call(call) => Some(call),
                Event::Draw(_) => None,
            })
            .collect()
    }

    /// Every call BN made in the units of `turn`, those made inside other
    /// calls too.
    pub fn calls_in_turn(&self, turn: Turns) -> Vec<&RecordedCall> {
        fn collect<'case>(events: &'case [Event], into: &mut Vec<&'case RecordedCall>) {
            for event in events {
                if let Event::Call(call) = event {
                    into.push(call);
                    collect(&call.inside, into);
                }
            }
        }
        let mut calls = Vec::new();
        for unit in self.units.iter().filter(|unit| unit.turn == Some(turn)) {
            collect(&unit.events, &mut calls);
        }
        calls
    }
}
