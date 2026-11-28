//! Recorded cases in the `bn-draws/1` format: draws, calls out of Fields, the
//! definitions BN loaded, and tile states per turn.

use std::path::Path;

use dice::ForeignCall;
use serde_json::{Map, Value};

use crate::error::HarnessError;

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

/// What the replay walks through, in file order.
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
    /// The harness starts this turn.
    Turn(i32),
    /// The harness ends this turn.
    EndTurn(i32),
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

/// A recorded case of the `bn-draws/1` format.
#[derive(Clone, Debug, Default)]
pub struct Case {
    /// The case's name (its layout).
    pub name: String,
    /// The engine seed BN ran with.
    pub seed: u64,
    /// The number of turns recorded.
    pub turns: i32,
    /// Draws, calls out of Fields and turn marks, in file order.
    pub events: Vec<Event>,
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
            !matches!(key.as_str(), "k" | "before" | "label" | "fn")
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
    /// When a line is not JSON or a mark lacks what its kind needs.
    pub fn parse(source: &str) -> Result<Case, HarnessError> {
        let mut case = Case::default();
        for line in source.lines() {
            let value: Value = serde_json::from_str(line)
                .map_err(|error| HarnessError::Parse(format!("bad case line {line:?}: {error}")))?;
            let object = value
                .as_object()
                .ok_or_else(|| HarnessError::Parse(format!("not an object: {line}")))?;
            match object.get("k").and_then(Value::as_str) {
                Some("header") => {
                    case.name = text(object, "case");
                    case.seed = integer(object, "seed")?;
                    case.turns = integer(object, "turns")?;
                }
                Some("draw") if integer::<i64>(object, "d")? == 0 => {
                    case.events.push(Event::Draw(Draw {
                        index: integer(object, "i")?,
                        func: text(object, "fn"),
                        args: array(object, "args")?
                            .iter()
                            .map(number)
                            .collect::<Result<_, _>>()?,
                        result: number(object.get("r").unwrap_or(&Value::Null))?,
                        src: text(object, "src"),
                    }));
                }
                Some("bypass") => {
                    case.bypass_steps += integer::<i64>(object, "steps")?.max(0).unsigned_abs();
                }
                Some("mark") => case.parse_mark(&value, object)?,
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

    fn parse_mark(&mut self, value: &Value, object: &Object) -> Result<(), HarnessError> {
        match object.get("label").and_then(Value::as_str).unwrap_or("") {
            "turn" => self.events.push(Event::Turn(integer(object, "turn")?)),
            "end_turn" => self.events.push(Event::EndTurn(integer(object, "turn")?)),
            "call" => self.events.push(Event::Call(
                text(object, "fn"),
                numeric_fields(object)?,
                string_fields(object),
            )),
            "ret" => self.events.push(Event::Ret(
                text(object, "fn"),
                numeric_fields(object)?,
                list_field(object)?,
            )),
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
        self.events.iter().filter_map(|event| match event {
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
