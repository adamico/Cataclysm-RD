//! Perception stub: an **Adapter** for Monsters' Perception **Port**.
//!
//! [`StubPerception`] senses nothing: no monster sees anyone, the player
//! sees no tile, no tile has a scent, and every tile is dark.

use monsters::ports::{Perception, Scent};
use monsters::{Creature, Tile};

/// Perception, faked: nothing is sensed.
#[derive(Copy, Clone, Debug, Default)]
pub struct StubPerception;

impl Perception for StubPerception {
    fn sees(&self, _viewer: Tile, _range: i32, _target: Creature) -> bool {
        false
    }

    fn player_sees(&self, _tile: Tile) -> bool {
        false
    }

    fn scent(&self, _tile: Tile) -> Option<Scent> {
        None
    }

    fn light(&self, _tile: Tile) -> f32 {
        0.0
    }
}
