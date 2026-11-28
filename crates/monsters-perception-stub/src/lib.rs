//! Perception stub: an **Adapter** for Monsters' Perception **Port**.
//!
//! [`StubPerception`] senses nothing: no monster sees anyone or smells a scent.

use monsters::ports::{Perception, Scent};
use monsters::{Creature, Tile};

/// Perception, faked: nothing is sensed.
#[derive(Copy, Clone, Debug, Default)]
pub struct StubPerception;

impl Perception for StubPerception {
    fn sees(&self, _viewer: Tile, _range: i32, _target: Creature) -> bool {
        false
    }

    fn smells(&self, _tile: Tile) -> Option<Scent> {
        None
    }
}
