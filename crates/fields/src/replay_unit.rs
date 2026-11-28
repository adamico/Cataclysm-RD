use std::fmt;

use crate::content::Turns;
use crate::storage::{LocalTile, SubmapPosition};

/// Fields' replay unit (ADR 0004): one field entry on one tile in one turn.
/// A pass over a submap starts one for every entry it visits, before the
/// entry's first draw, through [`dice::Dice::begin_unit`].
///
/// Its text is the key a recorded case files the unit's draws under:
/// `submap (x,y,z) tile (x,y) <field type id> turn <turn>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayUnit<'name> {
    /// The submap.
    pub submap: SubmapPosition,
    /// The tile in it.
    pub tile: LocalTile,
    /// The field type's string id.
    pub field_type: &'name str,
    /// The turn, counted from the start of the game.
    pub turn: Turns,
}

impl fmt::Display for ReplayUnit<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "submap ({},{},{}) tile ({},{}) {} turn {}",
            self.submap.x,
            self.submap.y,
            self.submap.z,
            self.tile.x,
            self.tile.y,
            self.field_type,
            self.turn
        )
    }
}
