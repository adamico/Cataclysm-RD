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
//! into [`MonsterTypes`], with the monster factions that say who it may
//! fight, and a Horde's from its [`MonsterGroup`], in [`MonsterGroups`].
//! Ported so far: a monster wandering where it stands, and one that sees a
//! character or a hostile monster within the sight its light allows, chases
//! it and fights it in melee through Combat, and one that hears the turn's
//! sounds and wanders toward the loudest, or away from it; its judgement of
//! the ground it steps on (doors, bashing with its group, climbing,
//! swimming and flying, sharp and rough tiles, fire, lava, pits, dangerous
//! fields and sunlight, traps it avoids or springs, drowning) and its
//! struggle free of grabs, snares, webs and traps; its effects taking hold
//! and wearing off, its regeneration, and its burning in sunlight; its death at a turn's
//! cleanup, or in a fight; Hordes moving and answering loud sounds;
//! monsters spawning into the Reality bubble and taken back out of it; and
//! the daily step: monsters breeding, their newborns coming in at the next
//! spawn, and dying groups shrinking. Its attitude is worked out each time
//! it is read.

mod acting;
mod actors;
mod attitude;
mod bashing;
mod content;
mod creature;
mod damage_types;
mod death;
mod distance;
mod effect_type;
mod effects;
mod escaping;
mod faction;
mod flags;
mod gun;
mod hearing;
mod horde;
mod horde_rules;
mod leap;
mod line;
mod loading;
mod melee;
mod monster;
mod monster_group;
mod monster_type;
mod movement;
mod observables;
mod phases;
mod planning;
pub mod ports;
mod position;
mod pushing;
mod quirks;
mod replay_unit;
mod reproduction;
mod rules;
mod scene;
mod sight;
mod spawning;
mod special_attacks;
mod store;
mod traps;

pub use content::{
    DamageTypeId, DeathEffectId, DefenceId, EffectId, EmitId, FactionId, FieldTypeId,
    HordeBehaviourId, ItemGroupId, ItemTypeId, MonsterGroupId, MonsterTypeId, ScentTypeId,
    SpecialAttackId, TerrainId,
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
