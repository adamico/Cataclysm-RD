/// A count of game turns: a moment, counted from the start of the game, or a
/// duration. One turn is one second.
pub type Turns = i32;

pub(crate) const SUBMAP_WIDTH: i32 = 12;
pub(crate) const OVERMAP_WIDTH_IN_SUBMAPS: i32 = 360;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct OvermapPosition {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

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

impl SubmapPosition {
    pub(crate) fn overmap(self) -> OvermapPosition {
        OvermapPosition {
            x: self.x.div_euclid(OVERMAP_WIDTH_IN_SUBMAPS),
            y: self.y.div_euclid(OVERMAP_WIDTH_IN_SUBMAPS),
        }
    }

    pub(crate) fn on_overmap(self) -> Self {
        Self {
            x: self.x.rem_euclid(OVERMAP_WIDTH_IN_SUBMAPS),
            y: self.y.rem_euclid(OVERMAP_WIDTH_IN_SUBMAPS),
            z: self.z,
        }
    }
}
