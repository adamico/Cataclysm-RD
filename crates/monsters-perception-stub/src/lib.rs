//! Perception stub: an **Adapter** for Monsters' Perception **Port**.
//!
//! [`StubPerception`] senses nothing: no monster sees anyone, no tile has a
//! scent, and every tile is dark.

use monsters::ports::{Perception, ScentTypeId, Vision};
use monsters::{Creature, Tile};

/// Perception, faked: nothing is sensed.
#[derive(Copy, Clone, Debug, Default)]
pub struct StubPerception;

impl Perception for StubPerception {
    fn sees(&self, _viewer: Tile, _vision: Vision, _target: Creature) -> bool {
        false
    }

    fn scent(&self, _tile: Tile) -> i32 {
        0
    }

    fn scent_type(&self, _tile: Tile) -> Option<ScentTypeId> {
        None
    }

    fn light(&self, _tile: Tile) -> f32 {
        0.0
    }
}
