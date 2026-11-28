//! Light stub: an **Adapter** for Monsters' Light **Port**.
//!
//! [`StubLight`] lights no tile: every tile is dark.

use monsters::Tile;
use monsters::ports::Light;

/// Light, faked: every tile dark.
#[derive(Copy, Clone, Debug, Default)]
pub struct StubLight;

impl Light for StubLight {
    fn level(&self, _tile: Tile) -> f32 {
        0.0
    }
}
