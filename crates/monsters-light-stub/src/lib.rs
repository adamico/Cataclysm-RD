//! Light stub: an **Adapter** for Monsters' Light **Port**.
//!
//! [`StubLight`] lights no tile: every tile is dark, and only the tiles in
//! [`StubLight::sunlit`] are in sunlight.

use monsters::Tile;
use monsters::ports::Light;

/// Light, faked: every tile dark, the sun on the tiles it names.
#[derive(Clone, Debug, Default)]
pub struct StubLight {
    /// The tiles in sunlight.
    pub sunlit: Vec<Tile>,
}

impl Light for StubLight {
    fn level(&self, _tile: Tile) -> f32 {
        0.0
    }

    fn in_sunlight(&self, tile: Tile) -> bool {
        self.sunlit.contains(&tile)
    }
}
