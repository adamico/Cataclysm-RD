//! Layout files: what the recorder places in a region before the first turn,
//! read the way the recorder reads them.

use std::path::Path;

use crate::error::HarnessError;

/// Something placed on one tile: terrain, furniture, an item or a monster.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// Tile column in the region.
    pub x: i32,
    /// Tile row in the region.
    pub y: i32,
    /// Z-level.
    pub z: i32,
    /// What is placed, by string id.
    pub id: String,
}

/// A field entry placed on one tile.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldCell {
    /// Tile column in the region.
    pub x: i32,
    /// Tile row in the region.
    pub y: i32,
    /// Z-level.
    pub z: i32,
    /// The field type's string id.
    pub id: String,
    /// Its intensity.
    pub intensity: i32,
    /// Its age in turns.
    pub age: i32,
}

/// A parsed layout file.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The file's stem.
    pub name: String,
    /// Width of the region, in submaps.
    pub width: i32,
    /// Height of the region, in submaps.
    pub height: i32,
    /// Lowest z-level.
    pub lowest_z: i32,
    /// Highest z-level.
    pub highest_z: i32,
    /// The turn the run starts at.
    pub time: i32,
    /// Terrain of every tile the layout doesn't name.
    pub default_terrain: String,
    /// Terrain placed.
    pub terrains: Vec<Cell>,
    /// Furniture placed.
    pub furnitures: Vec<Cell>,
    /// Items placed.
    pub items: Vec<Cell>,
    /// Radiation placed: (x, y, z, amount).
    pub radiations: Vec<(i32, i32, i32, i32)>,
    /// Field entries placed.
    pub fields: Vec<FieldCell>,
    /// Creature cases: the monsters placed.
    pub monsters: Vec<Cell>,
}

struct Directive<'line> {
    raw: &'line str,
    words: Vec<&'line str>,
}

impl<'line> Directive<'line> {
    fn word(&self, index: usize) -> Result<&'line str, HarnessError> {
        self.words
            .get(index)
            .copied()
            .ok_or_else(|| HarnessError::Parse(format!("missing word in {:?}", self.raw)))
    }

    fn number(&self, index: usize) -> Result<i32, HarnessError> {
        self.word(index)?
            .parse()
            .map_err(|_| HarnessError::Parse(format!("bad number in {:?}", self.raw)))
    }

    fn optional_z(&self, index: usize) -> Result<i32, HarnessError> {
        match self.words.get(index) {
            Some(word) => word
                .parse()
                .map_err(|_| HarnessError::Parse(format!("bad z in {:?}", self.raw))),
            None => Ok(0),
        }
    }

    fn cell(&self, z_index: usize) -> Result<Cell, HarnessError> {
        Ok(Cell {
            x: self.number(1)?,
            y: self.number(2)?,
            z: self.optional_z(z_index)?,
            id: self.word(3)?.into(),
        })
    }
}

impl Layout {
    /// The number of z-levels.
    pub fn z_levels(&self) -> i32 {
        self.highest_z - self.lowest_z + 1
    }

    /// Parses a layout's text.
    ///
    /// # Errors
    ///
    /// On an unknown directive or a malformed one.
    pub fn parse(name: &str, source: &str) -> Result<Layout, HarnessError> {
        let mut layout = Layout {
            name: name.to_owned(),
            width: 1,
            height: 1,
            lowest_z: 0,
            highest_z: 0,
            time: 3600,
            default_terrain: "t_dirt".into(),
            terrains: vec![],
            furnitures: vec![],
            items: vec![],
            radiations: vec![],
            fields: vec![],
            monsters: vec![],
        };
        for raw in source.lines() {
            let line = raw.split('#').next().unwrap_or("");
            let directive = Directive {
                raw,
                words: line.split_whitespace().collect(),
            };
            let Some(&keyword) = directive.words.first() else {
                continue;
            };
            match keyword {
                "region" => {
                    layout.width = directive.number(1)?;
                    layout.height = directive.number(2)?;
                }
                "zlevels" => {
                    layout.lowest_z = directive.number(1)?;
                    layout.highest_z = directive.number(2)?;
                }
                "clock" => layout.time = directive.number(1)?,
                "ter" if directive.word(1)? == "all" => {
                    layout.default_terrain = directive.word(2)?.into();
                }
                "ter" => layout.terrains.push(directive.cell(4)?),
                "furn" => layout.furnitures.push(directive.cell(4)?),
                "item" => layout.items.push(directive.cell(4)?),
                "monster" => layout.monsters.push(Cell {
                    x: directive.number(1)?,
                    y: directive.number(2)?,
                    z: 0,
                    id: directive.word(3)?.into(),
                }),
                "rad" => layout.radiations.push((
                    directive.number(1)?,
                    directive.number(2)?,
                    directive.optional_z(4)?,
                    directive.number(3)?,
                )),
                "field" => layout.fields.push(FieldCell {
                    x: directive.number(1)?,
                    y: directive.number(2)?,
                    z: directive.optional_z(6)?,
                    id: directive.word(3)?.into(),
                    intensity: directive.number(4)?,
                    age: directive.number(5)?,
                }),
                other => return Err(HarnessError::Parse(format!("bad layout directive {other}"))),
            }
        }
        Ok(layout)
    }

    /// Reads and parses a layout file, named after its stem.
    ///
    /// # Errors
    ///
    /// When the file can't be read, or [`Layout::parse`] fails on it.
    pub fn load(path: &Path) -> Result<Layout, HarnessError> {
        let name = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let source = std::fs::read_to_string(path)
            .map_err(|error| HarnessError::Read(path.to_path_buf(), error))?;
        Layout::parse(&name, &source)
    }
}
