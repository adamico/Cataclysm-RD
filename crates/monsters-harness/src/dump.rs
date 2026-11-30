use std::path::Path;

use monsters::{Attitude, Facing, Observables, Tile};
use serde_json::Value;

use crate::case::CaseError;

/// The only dump format this harness reads.
pub const DUMP_FORMAT: &str = "bn-monsters-dump/1";

/// One monster as a snapshot shows it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeenMonster {
    /// Where it stands.
    pub tile: Tile,
    /// Its type's id.
    pub monster_type: String,
    /// Its hit points.
    pub hit_points: i32,
    /// `left` or `right`.
    pub facing: String,
    /// Its attitude to the player, as the dump names it (`hostile`, ...).
    /// It is compared, but Monsters' attitude rule is a constant
    /// `Attitude::Hostile` until #39 ports it: a case whose recorded
    /// attitude isn't `hostile` fails until then, which is why every
    /// replayed layout is hostile.
    pub attitude: String,
    /// The effects its description shows, with their intensity, sorted.
    pub effects: Vec<(String, i32)>,
}

/// A sound a monster made.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeardSound {
    /// Where it comes from.
    pub tile: Tile,
    /// What it is: BN's description, Rust's kind.
    pub kind: String,
    /// How loud.
    pub volume: i32,
}

/// A death.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeenDeath {
    /// Where it died.
    pub tile: Tile,
    /// What died.
    pub monster_type: String,
}

/// A Horde.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeenHorde {
    /// Its absolute submap, `(x, y, z)`.
    pub submap: (i32, i32, i32),
    /// How many it holds.
    pub population: u32,
}

/// Monsters' Observables after one turn, in a form both sides write the
/// same way: BN's snapshot (a `dump` line and what follows it) and Rust's
/// [`Observables`]. Lists are sorted, so the order monsters act in doesn't
/// show; it isn't an Observable.
///
/// - monsters: the living ones (`dead` false; a death is in `deaths`);
/// - sounds: those monsters made;
/// - Hordes: every group on the overmaps near the player, Hordes or not
///   (Monsters shows the groups that are not Hordes among its Hordes).
///
/// Not compared yet: the turn-0 snapshot's `spawned` events (the placing,
/// which the test does itself), `take_back` events and messages (the dump's
/// carry no source), until a ticket ports a rule that makes them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The recorded turn's number `n`: 0 before the first turn.
    pub turn: i32,
    /// The monsters, by tile.
    pub monsters: Vec<SeenMonster>,
    /// The sounds monsters made, sorted.
    pub sounds: Vec<HeardSound>,
    /// The deaths, sorted.
    pub deaths: Vec<SeenDeath>,
    /// The groups, Hordes or not, sorted.
    pub hordes: Vec<SeenHorde>,
}

fn tile_of(value: Option<&Value>) -> Option<Tile> {
    let coordinates = value?.as_array()?;
    let coordinate = |index: usize| {
        coordinates
            .get(index)
            .and_then(Value::as_i64)
            .and_then(|number| i32::try_from(number).ok())
    };
    Some(Tile {
        x: coordinate(0)?,
        y: coordinate(1)?,
        z: coordinate(2)?,
    })
}

fn text(line: &Value, name: &str) -> String {
    line.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn integer(line: &Value, name: &str) -> i32 {
    line.get(name)
        .and_then(Value::as_i64)
        .and_then(|number| i32::try_from(number).ok())
        .unwrap_or(0)
}

fn shown_effects(line: &Value) -> Vec<(String, i32)> {
    let mut effects: Vec<(String, i32)> = line
        .get("effects")
        .and_then(Value::as_array)
        .map_or_default(|effects| {
            effects
                .iter()
                .filter_map(Value::as_array)
                .filter(|effect| effect.get(2).and_then(Value::as_bool) != Some(false))
                .map(|effect| {
                    (
                        effect
                            .first()
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        effect
                            .get(1)
                            .and_then(Value::as_i64)
                            .and_then(|number| i32::try_from(number).ok())
                            .unwrap_or(0),
                    )
                })
                .collect()
        });
    effects.sort();
    effects
}

fn attitude_name(attitude: Attitude) -> &'static str {
    match attitude {
        Attitude::Friendly => "friendly",
        Attitude::Passive => "passive",
        Attitude::Fleeing => "fleeing",
        Attitude::Tracking => "tracking",
        Attitude::Ignoring => "ignoring",
        Attitude::ZombieSlave => "zombie_slave",
        Attitude::Hostile => "hostile",
    }
}

fn facing_name(facing: Facing) -> &'static str {
    match facing {
        Facing::Left => "left",
        Facing::Right => "right",
    }
}

impl Snapshot {
    fn sort(&mut self) {
        self.monsters.sort();
        self.sounds.sort();
        self.deaths.sort();
        self.hordes.sort();
    }

    fn read_line(&mut self, line: &Value) {
        match line.get("k").and_then(Value::as_str).unwrap_or("") {
            "monster" if line.get("dead").and_then(Value::as_bool) != Some(true) => {
                self.monsters.push(SeenMonster {
                    tile: tile_of(line.get("at")).unwrap_or_default(),
                    monster_type: text(line, "type"),
                    hit_points: integer(line, "hp"),
                    facing: text(line, "facing"),
                    attitude: text(line, "attitude"),
                    effects: shown_effects(line),
                });
            }
            "sound" if line.get("from_monster").and_then(Value::as_bool) == Some(true) => {
                self.sounds.push(HeardSound {
                    tile: tile_of(line.get("at")).unwrap_or_default(),
                    kind: text(line, "description"),
                    volume: integer(line, "volume"),
                });
            }
            "death" => self.deaths.push(SeenDeath {
                tile: tile_of(line.get("at")).unwrap_or_default(),
                monster_type: text(line, "type"),
            }),
            "horde" => {
                let at = tile_of(line.get("at")).unwrap_or_default();
                self.hordes.push(SeenHorde {
                    submap: (at.x, at.y, at.z),
                    population: line
                        .get("population")
                        .and_then(Value::as_u64)
                        .and_then(|number| u32::try_from(number).ok())
                        .unwrap_or(0),
                });
            }
            _ => {}
        }
    }

    /// Every snapshot of a dump file's text, in order.
    ///
    /// # Errors
    ///
    /// When a line isn't JSON, or a snapshot has another format.
    pub fn parse_all(text: &str) -> Result<Vec<Self>, CaseError> {
        let mut snapshots: Vec<Self> = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let line: Value = serde_json::from_str(line)
                .map_err(|error| CaseError(format!("dump line {}: {error}", number + 1)))?;
            if line.get("k").and_then(Value::as_str) == Some("dump") {
                let format = line.get("format").and_then(Value::as_str).unwrap_or("");
                if format != DUMP_FORMAT {
                    return Err(CaseError(format!(
                        "dump format {format:?}: this harness reads only {DUMP_FORMAT}"
                    )));
                }
                snapshots.push(Self {
                    turn: integer(&line, "turn"),
                    ..Self::default()
                });
            } else if let Some(snapshot) = snapshots.last_mut() {
                snapshot.read_line(&line);
            }
        }
        for snapshot in &mut snapshots {
            snapshot.sort();
        }
        Ok(snapshots)
    }

    /// Every snapshot of the dump file at `path`, in order.
    ///
    /// # Errors
    ///
    /// When the file can't be read, or as [`Snapshot::parse_all`].
    pub fn load_all(path: &Path) -> Result<Vec<Self>, CaseError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| CaseError(format!("{}: {error}", path.display())))?;
        Self::parse_all(&text).map_err(|error| CaseError(format!("{}: {error}", path.display())))
    }

    /// Rust's Observables after recorded turn `turn`, as a snapshot.
    pub fn of(observables: &Observables, turn: i32) -> Self {
        let mut snapshot = Self {
            turn,
            monsters: observables
                .monsters
                .iter()
                .map(|monster| SeenMonster {
                    tile: monster.tile,
                    monster_type: monster.monster_type.0.clone(),
                    hit_points: monster.hit_points,
                    facing: facing_name(monster.facing).to_owned(),
                    attitude: attitude_name(monster.attitude).to_owned(),
                    effects: monster
                        .effects
                        .iter()
                        .map(|effect| (effect.effect.0.clone(), effect.intensity))
                        .collect(),
                })
                .collect(),
            sounds: observables
                .sounds
                .iter()
                .map(|sound| HeardSound {
                    tile: sound.source,
                    kind: sound.kind.clone(),
                    volume: sound.volume,
                })
                .collect(),
            deaths: observables
                .deaths
                .iter()
                .map(|death| SeenDeath {
                    tile: death.tile,
                    monster_type: death.monster_type.0.clone(),
                })
                .collect(),
            hordes: observables
                .hordes
                .iter()
                .map(|horde| SeenHorde {
                    submap: (horde.position.x, horde.position.y, horde.position.z),
                    population: horde.population,
                })
                .collect(),
        };
        for monster in &mut snapshot.monsters {
            monster.effects.sort();
        }
        snapshot.sort();
        snapshot
    }
}
