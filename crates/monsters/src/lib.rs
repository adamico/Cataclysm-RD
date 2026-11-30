//! **Monsters**: non-player creatures that act on instinct. Monster types,
//! their turn-by-turn planning and acting, and the **Hordes** that roam the
//! overmap (ADR 0007).
//!
//! The entry point is [`Monsters`], what the **Turn loop** drives: a turn over
//! the Reality bubble, moving the Hordes, spawning into a submap and taking a
//! monster back out, hearing sounds, the daily step, and reading the
//! [`Observables`]. Every call that draws takes a [`dice::Dice`] and starts a
//! [`ReplayUnit`] or [`HordeUnit`] first (ADR 0004). Planning runs on a
//! [`thread_pool::ThreadPool`]. Monsters reaches its neighbours only through
//! the traits in [`ports`] (ADR 0006).
//!
//! A monster's facts come from its [`MonsterType`], loaded from **Content**
//! into [`MonsterTypes`], and a Horde's from its [`MonsterGroup`], in
//! [`MonsterGroups`]. Ported so far: a lone monster with nothing to chase,
//! wandering where it stands; its effects taking hold and wearing off, and
//! its regeneration; its death, outside an attack, at a turn's cleanup;
//! Hordes moving and answering loud sounds; monsters spawning into the
//! Reality bubble and taken back out of it; and the daily step: monsters
//! breeding, their newborns coming in at the next spawn, and dying groups
//! shrinking. Attitude reads as hostile until
//! its rule is ported.

mod content;
mod creature;
mod death;
mod effect_type;
mod effects;
mod horde;
mod horde_rules;
mod loading;
mod monster;
mod monster_group;
mod monster_type;
mod observables;
mod phases;
pub mod ports;
mod position;
mod quirks;
mod replay_unit;
mod reproduction;
mod rules;
mod spawning;
mod store;

pub use content::{
    DamageTypeId, DeathEffectId, DefenceId, EffectId, EmitId, FactionId, HordeBehaviourId,
    ItemGroupId, ItemTypeId, MonsterGroupId, MonsterTypeId, ScentTypeId, SpecialAttackId,
    TerrainId,
};
pub use creature::{CharacterId, Creature};
pub use horde::Horde;
pub use monster::{Attitude, Effect, Facing, Monster};
pub use monster_group::{MonsterGroup, MonsterGroups};
pub use monster_type::{LoadError, MonsterType, MonsterTypes};
pub use observables::{
    Death, EffectIntensity, HordeObservable, MonsterMessage, MonsterObservable, Observables, Sound,
};
pub use position::{SubmapPosition, Tile, Turns};
pub use replay_unit::{HordeUnit, Phase, ReplayUnit};
pub use store::Monsters;
