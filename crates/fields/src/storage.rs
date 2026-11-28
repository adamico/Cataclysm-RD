use crate::content::{FieldTypeId, FieldTypes, Turns};
use crate::field::Field;

/// Tiles across one submap.
pub const SUBMAP_WIDTH: i32 = 12;
/// Tiles down one submap.
pub const SUBMAP_HEIGHT: i32 = 12;
/// How many z-levels lie below the surface.
pub const OVERMAP_DEPTH: i32 = 10;
/// How many z-levels lie above the surface.
pub const OVERMAP_HEIGHT: i32 = 10;

/// The absolute position of a submap, in submaps.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SubmapPosition {
    /// Submaps east.
    pub x: i32,
    /// Submaps south.
    pub y: i32,
    /// The z-level.
    pub z: i32,
}

impl SubmapPosition {
    /// The submap at `(x, y, z)`.
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
    /// The submap `(dx, dy, dz)` submaps away.
    #[must_use]
    pub fn offset(self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.z + dz)
    }
}

/// A tile inside a submap: `0..SUBMAP_WIDTH` across, `0..SUBMAP_HEIGHT` down.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LocalTile {
    /// Tiles from the submap's west edge.
    pub x: i32,
    /// Tiles from the submap's north edge.
    pub y: i32,
}

impl LocalTile {
    /// The tile at `(x, y)` inside its submap.
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// The absolute position of a tile, in tiles. The rules that work over the
/// whole Reality bubble rather than one submap use these.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Tripoint {
    /// Tiles east.
    pub x: i32,
    /// Tiles south.
    pub y: i32,
    /// The z-level.
    pub z: i32,
}

impl Tripoint {
    /// The tile at `(x, y, z)`.
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
    /// The tile `(dx, dy)` tiles away on the same z-level.
    #[must_use]
    pub fn offset(self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.z)
    }
    /// Splits into the submap holding the tile and the tile inside it.
    pub fn split(self) -> (SubmapPosition, LocalTile) {
        (
            SubmapPosition::new(
                self.x.div_euclid(SUBMAP_WIDTH),
                self.y.div_euclid(SUBMAP_HEIGHT),
                self.z,
            ),
            LocalTile::new(
                self.x.rem_euclid(SUBMAP_WIDTH),
                self.y.rem_euclid(SUBMAP_HEIGHT),
            ),
        )
    }
    /// The tile at `local` inside `submap`.
    pub fn from_parts(submap: SubmapPosition, local: LocalTile) -> Self {
        Self::new(
            submap.x * SUBMAP_WIDTH + local.x,
            submap.y * SUBMAP_HEIGHT + local.y,
            submap.z,
        )
    }
}

/// One tile of one submap.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SubmapTile {
    /// The submap.
    pub submap: SubmapPosition,
    /// The tile inside it.
    pub local: LocalTile,
}

/// What Fields keeps of one submap: each tile's [`Field`], the count of
/// entries and the cache of tiles that hold fields. The Reality bubble keeps
/// one per loaded submap and lends it out through
/// [`crate::ports::SubmapStore`].
#[derive(Clone, Debug)]
pub struct SubmapFields {
    tiles: Vec<Field>,
    /// The number of entries. Rules keep it by hand, as the Baseline does,
    /// and the gas remover does not decrement it.
    pub field_count: i32,
    /// The tiles that hold fields. Between compactions it may hold
    /// duplicates and tiles whose fields are gone, as in the Baseline.
    pub field_cache: Vec<LocalTile>,
}

impl Default for SubmapFields {
    fn default() -> Self {
        Self {
            tiles: vec![Field::default(); (SUBMAP_WIDTH * SUBMAP_HEIGHT) as usize],
            field_count: 0,
            field_cache: Vec::new(),
        }
    }
}

impl SubmapFields {
    #[expect(
        clippy::cast_sign_loss,
        reason = "a local tile's coordinates are inside the submap"
    )]
    fn index(local: LocalTile) -> usize {
        debug_assert!(
            (0..SUBMAP_WIDTH).contains(&local.x) && (0..SUBMAP_HEIGHT).contains(&local.y),
            "{local:?}"
        );
        (local.x * SUBMAP_HEIGHT + local.y) as usize
    }
    /// The field on `local`.
    ///
    /// # Panics
    ///
    /// When `local` lies outside the submap.
    #[expect(
        clippy::indexing_slicing,
        reason = "a local tile lies inside the submap's grid"
    )]
    pub fn get(&self, local: LocalTile) -> &Field {
        &self.tiles[Self::index(local)]
    }
    /// The field on `local`, to change.
    ///
    /// # Panics
    ///
    /// When `local` lies outside the submap.
    #[expect(
        clippy::indexing_slicing,
        reason = "a local tile lies inside the submap's grid"
    )]
    pub fn get_mut(&mut self, local: LocalTile) -> &mut Field {
        &mut self.tiles[Self::index(local)]
    }
    pub(crate) fn add_entry(
        &mut self,
        types: &FieldTypes,
        local: LocalTile,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        if !self.get_mut(local).add(types, field_type, intensity, age) {
            return false;
        }
        self.field_count += 1;
        self.field_cache.push(local);
        true
    }
    pub(crate) fn remove_entry(
        &mut self,
        types: &FieldTypes,
        local: LocalTile,
        field_type: FieldTypeId,
    ) -> bool {
        if !self.get_mut(local).remove(types, field_type) {
            return false;
        }
        self.field_count -= 1;
        true
    }
}
