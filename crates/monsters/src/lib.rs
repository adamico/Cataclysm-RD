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
//! This is the skeleton: the phases of a turn run, and no rule is ported yet.
//! A turn starts every unit and calls the per-turn script hook, and changes
//! nothing else. Attitude reads as hostile until its rule is ported.

mod content;
mod creature;
mod horde;
mod monster;
mod observables;
mod phases;
pub mod ports;
mod position;
mod replay_unit;
mod rules;
mod store;

pub use content::{
    DamageTypeId, DeathEffectId, DefenceId, EffectId, EmitId, FactionId, HordeBehaviourId,
    ItemGroupId, ItemTypeId, MonsterGroupId, MonsterTypeId, ScentTypeId, SpecialAttackId,
};
pub use creature::{CharacterId, Creature};
pub use horde::Horde;
pub use monster::{Attitude, Effect, Facing, Monster};
pub use observables::{
    Death, EffectIntensity, HordeObservable, MonsterMessage, MonsterObservable, Observables, Sound,
};
pub use position::{SubmapPosition, Tile, Turns};
pub use replay_unit::{HordeUnit, Phase, ReplayUnit};
pub use store::Monsters;
