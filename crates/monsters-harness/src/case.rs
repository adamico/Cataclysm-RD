use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;

use monsters::{MonsterTypeId, Tile, Turns};
use serde_json::{Map, Value};

/// The only case format this harness reads.
pub const CASE_FORMAT: &str = "bn-monsters/3";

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

/// A layout monster placed before the first turn: its `placed` unit's tile
/// and the type its `spawned` mark names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Where it was placed.
    pub tile: Tile,
    /// What it is.
    pub monster_type: MonsterTypeId,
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

/// One recorded replay unit.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedUnit {
    /// Its key as Rust's unit text writes it (`ReplayUnit`'s, or `placed
    /// tile (x,y,z)`); `None` for a unit that isn't Monsters' or that Rust
    /// has no key for yet.
    pub key: Option<String>,
    /// Its turn; `None` before the first turn.
    pub turn: Option<Turns>,
    /// How many units with the same key came before it in the turn.
    pub visit: u32,
    /// Its draws and calls. A call back into Monsters from inside another
    /// context's call (`"port":"Monsters"`, such as `monster::on_hit` inside
    /// Combat's melee hit) is not a call: its draws and calls are
    /// Monsters' own, so they follow the call they were made inside.
    pub events: Vec<Event>,
    /// The Arbitrary orders the unit walks (`order` marks with a `u`), by
    /// their `what` (`plan_factions`, `live_factions`) and then by the
    /// subject Rust asks for: `hostile <faction>` (the factions hostile to
    /// it), `members <faction>` (its monsters, each by its identity
    /// `(x,y,z)`), `factions` (the live faction map's factions).
    pub orders: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

/// A recorded Monsters case, `bn-monsters/3`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    /// The layout's name.
    pub name: String,
    /// The seed.
    pub seed: u64,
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
    /// The sounds the monsters hear before each turn, by turn and index.
    pub sounds: Vec<RecordedSound>,
    /// Every sound a monster heard, and how loud, in BN's order.
    pub hearings: Vec<RecordedHearing>,
    /// The sounds each monster that hears weighs, turn by turn.
    pub heedings: Vec<RecordedHeeding>,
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

fn unit_key(line: &Value) -> Option<String> {
    if let Some(at) = line.get("placed") {
        return Some(format!("placed tile {}", tile_text(tile_of(at)?)));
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

const MONSTERS_PORT: &str = "Monsters";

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
        self.case.units.push(RecordedUnit {
            key: unit_key(line),
            turn: integer(line, "turn"),
            visit: line
                .get("visit")
                .and_then(Value::as_u64)
                .and_then(|visit| u32::try_from(visit).ok())
                .unwrap_or(0),
            events: Vec::new(),
            orders: BTreeMap::new(),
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
        let depth = self.open_calls.get(&unit).map_or(0, Vec::len);
        if call.port == MONSTERS_PORT {
            if let Some(enclosing) = depth.checked_sub(1) {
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
            recorded.orders.insert(what, lists);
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

    /// The sounds the monsters hear before `turn`, in BN's order.
    pub fn sounds_in_turn(&self, turn: Turns) -> Vec<&RecordedSound> {
        self.sounds
            .iter()
            .filter(|sound| sound.turn == turn)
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
