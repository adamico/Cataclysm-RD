use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;

use monsters::ports::City;
use monsters::{Effect, EffectId, MonsterTypeId, SubmapPosition, Tile, Turns};
use serde_json::{Map, Value};

pub(crate) const OVERMAP_SUBMAPS: i32 = 360;
pub(crate) const OVERMAP_TILE_SUBMAPS: i32 = 2;

/// The only case format this harness reads.
pub const CASE_FORMAT: &str = "bn-monsters/4";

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
/// `(x,y,z)`), or over its type's regeneration modifiers
/// (`regeneration_modifiers`, whose subject is the type's id).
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
    /// Its draws and calls.
    pub events: Vec<Event>,
    /// The Arbitrary orders it walks, as BN recorded them.
    pub orders: Vec<RecordedOrder>,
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

/// A recorded Monsters case, `bn-monsters/4`.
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
    /// Every recorded turn, in order.
    pub recorded_turns: Vec<RecordedTurn>,
    /// Each monster type's species, in BN's order (`order` marks, `species`).
    pub species_orders: BTreeMap<String, Vec<String>>,
    /// Every replay unit, in the order BN ran them.
    pub units: Vec<RecordedUnit>,
    /// The cities of the overmaps near the player (`city` marks), each
    /// centred on the north-west submap of its central overmap tile, in
    /// World generation's order.
    pub cities: Vec<City>,
    /// The Hordes' moves and signals, in BN's order.
    pub horde_passes: Vec<HordePass>,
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
    if let Some(kind) = line.get("horde").and_then(Value::as_str) {
        return horde_key(line, kind);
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
    })
}

#[derive(Default)]
struct Reader {
    case: Case,
    unit_of: HashMap<u64, usize>,
    open_calls: HashMap<usize, Vec<RecordedCall>>,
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
        self.case.units.push(RecordedUnit {
            key: unit_key(line),
            turn: integer(line, "turn"),
            visit: line
                .get("visit")
                .and_then(Value::as_u64)
                .and_then(|visit| u32::try_from(visit).ok())
                .unwrap_or(0),
            events: Vec::new(),
            orders: Vec::new(),
        });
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
        call.outputs = Some(own_members(line));
        self.push_event(unit, Event::Call(call));
        Ok(())
    }

    fn read_mark(&mut self, line: &Value) -> Result<(), CaseError> {
        match line.get("label").and_then(Value::as_str).unwrap_or("") {
            "ter_def" => self.case.terrain.push(definition(line)?),
            "furn_def" => self.case.furniture.push(definition(line)?),
            "area" => self.read_area(line),
            "tile" => self.read_tile(line),
            "order" if line.get("what").and_then(Value::as_str) == Some("species") => {
                let species = line
                    .get("species")
                    .and_then(Value::as_array)
                    .map_or_default(|species| {
                        species
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    });
                self.case
                    .species_orders
                    .insert(text(line, "type").unwrap_or_default(), species);
            }
            "order" => self.read_unit_order(line),
            "layout" => self.read_layout(line)?,
            "spawned" if line.get("turn").is_none() => self.read_spawned(line),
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
            "move_hordes" => {
                if let Some(turn) = integer(line, "turn") {
                    self.case.horde_passes.push(HordePass::Move(turn));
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
            trap: text(line, "trap").map(|id| RecordedTrap {
                id,
                benign: line.get("benign").and_then(Value::as_bool) == Some(true),
                avoidance: integer(line, "avoidance").unwrap_or(0),
            }),
        });
    }

    fn read_unit_order(&mut self, line: &Value) {
        let what = text(line, "what").unwrap_or_default();
        let subject = match what.as_str() {
            "effects" => line.get("at").and_then(tile_of).map(tile_text),
            "regeneration_modifiers" => text(line, "type"),
            _ => None,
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
        }
    }

    fn read_spawned(&mut self, line: &Value) {
        let at = line.get("at").and_then(tile_of);
        let monster_type = text(line, "type");
        let placing = self
            .unit_of(line)
            .and_then(|unit| self.case.units.get(unit))
            .is_some_and(|unit| unit.turn.is_none());
        if let (true, Some(tile), Some(monster_type)) = (placing, at, monster_type) {
            self.case.placed.push(Placed {
                tile,
                monster_type: MonsterTypeId(monster_type),
                settings: None,
            });
        }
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
