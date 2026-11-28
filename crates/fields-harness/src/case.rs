//! Recorded cases in the `bn-draws/2` format: draws and calls out of Fields
//! filed by turn and replay unit, the definitions BN loaded, and tile states
//! per turn.

use std::collections::HashMap;
use std::path::Path;

use dice::ForeignCall;
use serde_json::{Map, Value};

use crate::error::HarnessError;

/// The case format this harness replays: draws keyed by replay unit.
pub const CASE_FORMAT: &str = "bn-draws/2";

/// One top-level draw (`d == 0`) of a recorded case.
#[derive(Clone, Debug)]
pub struct Draw {
    /// The draw's index in the recorded stream.
    pub index: u64,
    /// The dice helper BN called.
    pub func: String,
    /// Its arguments.
    pub args: Vec<f64>,
    /// What it returned.
    pub result: f64,
    /// BN's call site, when the recorder resolved it.
    pub src: String,
}

/// What the replay walks through within one replay unit, in file order.
#[derive(Clone, Debug)]
pub enum Event {
    /// A top-level draw.
    Draw(Draw),
    /// A call out of Fields: everything up to the matching [`Event::Ret`] belongs to it.
    /// Holds the name, the numeric arguments and the string arguments (with
    /// `src`, BN's call site, when recorded).
    Call(String, Vec<(String, f64)>, Vec<(String, String)>),
    /// The end of a call out of Fields: its name, numeric results and list of records.
    Ret(String, Vec<(String, f64)>, Vec<Vec<(String, f64)>>),
}

/// One replay unit of a turn, as BN ran it: its key, which occurrence of the
/// key it is within the turn (from 0), and its draws and calls.
#[derive(Clone, Debug)]
pub struct RecordedUnit {
    /// The unit's key: the text of a [`fields::ReplayUnit`], or of a
    /// [`fields::CreatureUnit`] in a creature case.
    pub key: String,
    /// Which occurrence of `key` in the turn this is, from 0.
    pub visit: u32,
    /// Its draws and calls out of Fields, in BN's order.
    pub events: Vec<Event>,
}

/// One harness turn of a case.
#[derive(Clone, Debug, Default)]
pub struct RecordedTurn {
    /// The harness turn, from 1.
    pub turn: i32,
    /// Draws and calls made outside any replay unit, in BN's order.
    pub outside: Vec<Event>,
    /// The replay units BN ran, in BN's order.
    pub units: Vec<RecordedUnit>,
}

impl RecordedTurn {
    fn events_mut(&mut self, unit: Option<usize>) -> Option<&mut Vec<Event>> {
        match unit {
            None => Some(&mut self.outside),
            Some(index) => self.units.get_mut(index).map(|unit| &mut unit.events),
        }
    }
}

/// A terrain or furniture definition as BN loaded it.
#[derive(Clone, Debug)]
pub struct Definition {
    /// Its string id.
    pub id: String,
    /// Its move cost.
    pub movecost: i32,
    /// Its flags.
    pub flags: Vec<String>,
}

/// An item the layout placed, with what BN says about it.
#[derive(Clone, Debug)]
pub struct ItemDefinition {
    /// Tile column in the region.
    pub x: i32,
    /// Tile row in the region.
    pub y: i32,
    /// Z-level.
    pub z: i32,
    /// Its item type.
    pub itype: String,
    /// Its weight in grams.
    pub weight_g: i64,
    /// Whether it can burn.
    pub flammable: bool,
    /// Whether it is a rock.
    pub rock: bool,
}

/// Non-field tile state after a turn (`tile` marks).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileState {
    /// Tile column in the region.
    pub x: i32,
    /// Tile row in the region.
    pub y: i32,
    /// Z-level.
    pub z: i32,
    /// Terrain id.
    pub terrain: String,
    /// Furniture id.
    pub furniture: String,
    /// Radiation.
    pub radiation: i32,
    /// Number of items.
    pub items: usize,
}

/// A recorded case of the `bn-draws/2` format.
#[derive(Clone, Debug, Default)]
pub struct Case {
    /// The case's name (its layout).
    pub name: String,
    /// The engine seed BN ran with.
    pub seed: u64,
    /// The number of turns recorded.
    pub turns: i32,
    /// Draws and calls out of Fields, by turn and replay unit.
    pub recorded_turns: Vec<RecordedTurn>,
    /// BN's terrain definitions.
    pub terrain_definitions: Vec<Definition>,
    /// BN's furniture definitions.
    pub furniture_definitions: Vec<Definition>,
    /// BN's view of the layout's items.
    pub item_definitions: Vec<ItemDefinition>,
    /// `tiles[t]`: tile states after turn `t` (0 = layout).
    pub tiles: Vec<Vec<TileState>>,
    /// Steps where BN bypassed the dice helpers.
    pub bypass_steps: u64,
    /// Creature cases: BN's answers to the Combat queries.
    pub creature_definition: Option<Value>,
    /// Creature cases: (hp, moves, dead) after turn `t` (0 = placed).
    pub creature: Vec<(i32, i32, bool)>,
}

#[derive(Default)]
struct Filing {
    turn: Option<usize>,
    unit_index_by_file_number: HashMap<u64, usize>,
}

type Object = Map<String, Value>;

fn number(value: &Value) -> Result<f64, HarnessError> {
    match value {
        Value::Number(number) => number
            .as_f64()
            .ok_or_else(|| HarnessError::Parse(format!("not a number: {value}"))),
        Value::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        Value::String(text) if text == "inf" => Ok(f64::INFINITY),
        Value::String(text) if text == "-inf" => Ok(f64::NEG_INFINITY),
        Value::String(text) if text == "nan" => Ok(f64::NAN),
        _ => Err(HarnessError::Parse(format!("not a number: {value}"))),
    }
}

fn string_fields(object: &Object) -> Vec<(String, String)> {
    object
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "k" | "label" | "fn" | "pc"))
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect()
}

fn list_field(object: &Object) -> Result<Vec<Vec<(String, f64)>>, HarnessError> {
    object
        .values()
        .filter_map(Value::as_array)
        .flat_map(|array| {
            array
                .iter()
                .filter_map(Value::as_object)
                .map(numeric_fields)
        })
        .collect()
}

fn numeric_fields(object: &Object) -> Result<Vec<(String, f64)>, HarnessError> {
    object
        .iter()
        .filter(|(key, value)| {
            !matches!(key.as_str(), "k" | "before" | "label" | "fn" | "u")
                && (value.is_number() || value.is_boolean())
        })
        .map(|(key, value)| Ok((key.clone(), number(value)?)))
        .collect()
}

fn text(object: &Object, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn integer<T: TryFrom<i64>>(object: &Object, key: &str) -> Result<T, HarnessError> {
    let value = object.get(key).and_then(Value::as_i64).unwrap_or(0);
    T::try_from(value).map_err(|_| HarnessError::Parse(format!("{key} out of range: {value}")))
}

fn flag(object: &Object, key: &str) -> Result<bool, HarnessError> {
    object
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| HarnessError::Parse(format!("no boolean {key}")))
}

fn array<'value>(object: &'value Object, key: &str) -> Result<&'value Vec<Value>, HarnessError> {
    object
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| HarnessError::Parse(format!("no array {key}")))
}

fn unit_key(object: &Object) -> Result<String, HarnessError> {
    let coordinates = |key: &str| -> Result<Vec<i32>, HarnessError> {
        array(object, key)?
            .iter()
            .map(|value| {
                value
                    .as_i64()
                    .and_then(|value| i32::try_from(value).ok())
                    .ok_or_else(|| HarnessError::Parse(format!("bad {key} coordinate {value}")))
            })
            .collect()
    };
    let (submap, tile) = (coordinates("submap")?, coordinates("tile")?);
    let (&[x, y, z], &[tile_x, tile_y]) = (submap.as_slice(), tile.as_slice()) else {
        return Err(HarnessError::Parse(format!(
            "unit needs a submap (x,y,z) and a tile (x,y): {object:?}"
        )));
    };
    let field_type = text(object, "field");
    let entry = fields::ReplayUnit {
        submap: fields::SubmapPosition { x, y, z },
        tile: fields::LocalTile::new(tile_x, tile_y),
        field_type: &field_type,
        turn: integer(object, "turn")?,
    };
    if object.contains_key("creature") && flag(object, "creature")? {
        return Ok(fields::CreatureUnit { entry }.to_string());
    }
    Ok(entry.to_string())
}

fn definition(object: &Object) -> Result<Definition, HarnessError> {
    Ok(Definition {
        id: text(object, "id"),
        movecost: integer(object, "movecost")?,
        flags: array(object, "flags")?
            .iter()
            .map(|flag| {
                flag.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| HarnessError::Parse(format!("bad flag {flag}")))
            })
            .collect::<Result<_, _>>()?,
    })
}

impl Case {
    /// Whether it is a creature case: one Creature in fields each turn.
    pub fn is_creature_case(&self) -> bool {
        self.creature_definition.is_some()
    }

    /// Parses a case file's text.
    ///
    /// # Errors
    ///
    /// When the case is not of [`CASE_FORMAT`], a line is not JSON, a mark
    /// lacks what its kind needs, or a draw or call lies outside a turn or
    /// names a unit the case never opened.
    pub fn parse(source: &str) -> Result<Case, HarnessError> {
        let mut case = Case::default();
        let mut filing = Filing::default();
        for line in source.lines() {
            let value: Value = serde_json::from_str(line)
                .map_err(|error| HarnessError::Parse(format!("bad case line {line:?}: {error}")))?;
            let object = value
                .as_object()
                .ok_or_else(|| HarnessError::Parse(format!("not an object: {line}")))?;
            match object.get("k").and_then(Value::as_str) {
                Some("header") => case.parse_header(object)?,
                Some("draw") if integer::<i64>(object, "d")? == 0 => {
                    let draw = Event::Draw(Draw {
                        index: integer(object, "i")?,
                        func: text(object, "fn"),
                        args: array(object, "args")?
                            .iter()
                            .map(number)
                            .collect::<Result<_, _>>()?,
                        result: number(object.get("r").unwrap_or(&Value::Null))?,
                        src: text(object, "src"),
                    });
                    case.file(&filing, object, draw)?;
                }
                Some("unit") => case.open_unit(&mut filing, object)?,
                Some("bypass") => {
                    case.bypass_steps += integer::<i64>(object, "steps")?.max(0).unsigned_abs();
                }
                Some("mark") => case.parse_mark(&mut filing, &value, object)?,
                Some(_) => {}
                None => return Err(HarnessError::Parse(format!("no kind: {line}"))),
            }
        }
        let turns = usize::try_from(case.turns).unwrap_or(0);
        while case.tiles.len() <= turns {
            case.tiles.push(vec![]);
        }
        Ok(case)
    }

    fn parse_header(&mut self, object: &Object) -> Result<(), HarnessError> {
        let format = text(object, "format");
        if format != CASE_FORMAT {
            return Err(HarnessError::Parse(format!(
                "case format {format:?}: replay needs {CASE_FORMAT} (draws keyed by replay \
                 unit); record the case again with the recorder in tools/fields-recorder"
            )));
        }
        self.name = text(object, "case");
        self.seed = integer(object, "seed")?;
        self.turns = integer(object, "turns")?;
        Ok(())
    }

    fn open_unit(&mut self, filing: &mut Filing, object: &Object) -> Result<(), HarnessError> {
        let turn = filing
            .turn
            .and_then(|turn| self.recorded_turns.get_mut(turn))
            .ok_or_else(|| HarnessError::Parse(format!("unit outside a turn: {object:?}")))?;
        filing
            .unit_index_by_file_number
            .insert(integer(object, "u")?, turn.units.len());
        turn.units.push(RecordedUnit {
            key: unit_key(object)?,
            visit: integer(object, "visit")?,
            events: vec![],
        });
        Ok(())
    }

    fn file(&mut self, filing: &Filing, object: &Object, event: Event) -> Result<(), HarnessError> {
        let unit = if object.contains_key("u") {
            let ordinal: u64 = integer(object, "u")?;
            Some(
                *filing
                    .unit_index_by_file_number
                    .get(&ordinal)
                    .ok_or_else(|| {
                        HarnessError::Parse(format!(
                            "unit {ordinal} not opened this turn: {object:?}"
                        ))
                    })?,
            )
        } else {
            None
        };
        filing
            .turn
            .and_then(|turn| self.recorded_turns.get_mut(turn))
            .and_then(|turn| turn.events_mut(unit))
            .ok_or_else(|| HarnessError::Parse(format!("outside a turn: {object:?}")))?
            .push(event);
        Ok(())
    }

    fn parse_mark(
        &mut self,
        filing: &mut Filing,
        value: &Value,
        object: &Object,
    ) -> Result<(), HarnessError> {
        match object.get("label").and_then(Value::as_str).unwrap_or("") {
            "turn" => {
                filing.turn = Some(self.recorded_turns.len());
                filing.unit_index_by_file_number.clear();
                self.recorded_turns.push(RecordedTurn {
                    turn: integer(object, "turn")?,
                    ..RecordedTurn::default()
                });
            }
            "end_turn" => filing.turn = None,
            "call" => {
                let call = Event::Call(
                    text(object, "fn"),
                    numeric_fields(object)?,
                    string_fields(object),
                );
                self.file(filing, object, call)?;
            }
            "ret" => {
                let ret = Event::Ret(
                    text(object, "fn"),
                    numeric_fields(object)?,
                    list_field(object)?,
                );
                self.file(filing, object, ret)?;
            }
            "ter_def" => self.terrain_definitions.push(definition(object)?),
            "furn_def" => self.furniture_definitions.push(definition(object)?),
            "item_def" => self.item_definitions.push(ItemDefinition {
                x: integer(object, "x")?,
                y: integer(object, "y")?,
                z: integer(object, "z")?,
                itype: text(object, "itype"),
                weight_g: integer(object, "weight_g")?,
                flammable: flag(object, "flammable")?,
                rock: flag(object, "rock")?,
            }),
            "creature_def" => self.creature_definition = Some(value.clone()),
            "creature" => {
                self.creature.push((
                    integer(object, "hp")?,
                    integer(object, "moves")?,
                    flag(object, "dead")?,
                ));
            }
            "tile" => {
                let turn: usize = integer(object, "turn")?;
                while self.tiles.len() <= turn {
                    self.tiles.push(vec![]);
                }
                let state = TileState {
                    x: integer(object, "x")?,
                    y: integer(object, "y")?,
                    z: integer(object, "z")?,
                    terrain: text(object, "ter"),
                    furniture: text(object, "furn"),
                    radiation: integer(object, "rad")?,
                    items: integer(object, "items")?,
                };
                if let Some(tiles) = self.tiles.get_mut(turn) {
                    tiles.push(state);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Reads and parses a case file.
    ///
    /// # Errors
    ///
    /// When the file can't be read, or [`Case::parse`] fails on it.
    pub fn load(path: &Path) -> Result<Case, HarnessError> {
        let source = std::fs::read_to_string(path)
            .map_err(|error| HarnessError::Read(path.to_path_buf(), error))?;
        Case::parse(&source)
    }

    /// Draw call sites (`src`) in this case, for coverage.
    pub fn draw_sites(&self) -> impl Iterator<Item = &str> {
        self.recorded_turns
            .iter()
            .flat_map(|turn| {
                turn.outside
                    .iter()
                    .chain(turn.units.iter().flat_map(|unit| &unit.events))
            })
            .filter_map(|event| match event {
                Event::Draw(draw) => Some(draw.src.as_str()),
                _ => None,
            })
    }
}

/// Turns a recorded call and its return into the value a stub sees.
pub fn foreign_call(
    name: &str,
    args: Vec<(String, f64)>,
    string_arguments: Vec<(String, String)>,
    ret: Vec<(String, f64)>,
    list: Vec<Vec<(String, f64)>>,
) -> ForeignCall {
    ForeignCall {
        name: name.to_owned(),
        args,
        ret,
        string_arguments,
        list,
    }
}
