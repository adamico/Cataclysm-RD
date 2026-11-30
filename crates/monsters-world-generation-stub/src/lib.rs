//! World generation stub: an **Adapter** for Monsters' World generation **Port**.
//!
//! [`StubWorldGeneration`] knows the cities in its list, whatever overmap
//! is asked about, and one overmap terrain everywhere.

use monsters::ports::{City, WorldGeneration};
use monsters::{SubmapPosition, TerrainId};

const OPEN_FIELD: &str = "field";

/// World generation, faked: a fixed list of cities, on open fields.
#[derive(Clone, Debug, Default)]
pub struct StubWorldGeneration {
    /// The cities, in the order it gives them.
    pub cities: Vec<City>,
    /// The overmap terrain everywhere; an open field when none is given.
    pub terrain: Option<TerrainId>,
}

impl WorldGeneration for StubWorldGeneration {
    fn cities(&self, _on: SubmapPosition) -> Vec<City> {
        self.cities.clone()
    }

    fn terrain(&self, _at: SubmapPosition) -> TerrainId {
        self.terrain
            .clone()
            .unwrap_or_else(|| TerrainId(OPEN_FIELD.to_owned()))
    }
}
