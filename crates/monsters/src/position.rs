/// A count of game turns: a moment, counted from the start of the game, or a
/// duration. One turn is one second.
pub type Turns = i32;

pub(crate) const SUBMAP_WIDTH: i32 = 12;

/// A tile, in absolute map squares. A tile holds at most one monster, so a
/// monster is known by its tile.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tile {
    /// Tiles east.
    pub x: i32,
    /// Tiles south.
    pub y: i32,
    /// Levels up.
    pub z: i32,
}

impl Tile {
    /// The submap the tile lies in.
    pub fn submap(self) -> SubmapPosition {
        SubmapPosition {
            x: self.x.div_euclid(SUBMAP_WIDTH),
            y: self.y.div_euclid(SUBMAP_WIDTH),
            z: self.z,
        }
    }
}

/// A submap, in absolute submap coordinates: where a Horde stands on the
/// overmap, and the unit the Reality bubble loads.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubmapPosition {
    /// Submaps east.
    pub x: i32,
    /// Submaps south.
    pub y: i32,
    /// Levels up.
    pub z: i32,
}
