//! **Fields**: spreading, decaying substances that occupy a tile, such as fire,
//! smoke, gas, blood and acid.
//!
//! Every rule that draws takes a [`dice::Dice`] (ADR 0004). Fields reaches its
//! neighbours only through the traits in [`ports`] (ADR 0006).
//!
//! The entry points are [`process_fields_in_submap`], one pass over a submap's
//! fields, and [`creatures_in_fields`], one pass of the fields over the
//! **Creatures** in an area: what the fields on each one's tile do to it.

mod batch;
mod content;
mod creatures;
mod field;
mod map_context;
mod map_rules;
pub mod ports;
mod process;
pub mod quirks;
mod replay_unit;
mod storage;

pub use batch::{BatchDecay, batch_turns_field, compute_field_decay};
pub use content::{
    BionicId, BodyPartId, DAYS, FieldEffect, FieldType, FieldTypeId, FieldTypes, HOURS,
    IntensityLevel, KnownFieldTypes, LoadError, MINUTES, MessageType, MonsterGroupId, Phase,
    SECONDS, StackingType, TraitId, Turns, VehicleShelter,
};
pub use creatures::creatures_in_fields;
pub use field::{Field, FieldEntry};
pub use map_context::MapContext;
pub use map_rules::{Emit, create_hot_air, emit_field, propagate_field, wind_blockers};
pub use process::{
    EIGHT_DIRECTIONS, SubmapContext, SubmapError, compact_field_cache, process_fields_in_submap,
};
pub use replay_unit::{CreatureUnit, ReplayUnit};
pub use storage::{
    LocalTile, OVERMAP_DEPTH, OVERMAP_HEIGHT, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapFields,
    SubmapPosition, SubmapTile, Tripoint,
};
