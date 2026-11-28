//! **Fields**: spreading, decaying substances that occupy a tile, such as fire,
//! smoke, gas, blood and acid.
//!
//! Every rule that draws takes a [`dice::Dice`] (ADR 0004). Fields reaches its
//! neighbours only through the traits in [`ports`] (ADR 0006).
//!
//! The entry points are [`process_fields_in_submap`], one pass over a submap's
//! fields, and [`creature_in_field`], what a tile's fields do to a **Creature**
//! standing in it.

mod batch;
mod content;
mod creatures;
mod field;
mod map_rules;
pub mod ports;
mod process;
pub mod quirks;
mod replay_unit;
mod storage;

pub use batch::{BatchDecay, batch_turns_field, compute_field_decay};
pub use content::{
    DAYS, FieldEffect, FieldType, FieldTypeId, FieldTypes, HOURS, IntensityLevel, KnownFieldTypes,
    LoadError, MINUTES, Phase, SECONDS, StackingType, Turns,
};
pub use creatures::{creature_in_field, monster_in_field, player_in_field};
pub use field::{Field, FieldEntry};
pub use map_rules::{
    Emit, MapContext, create_hot_air, emit_field, get_wind_blockers, propagate_field,
};
pub use process::{EIGHT_DIRECTIONS, SubmapContext, compact_field_cache, process_fields_in_submap};
pub use replay_unit::ReplayUnit;
pub use storage::{
    LocalTile, OVERMAP_DEPTH, OVERMAP_HEIGHT, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapFields,
    SubmapPosition, SubmapTile, Tripoint,
};
