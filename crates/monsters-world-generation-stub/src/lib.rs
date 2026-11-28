//! World generation stub: an **Adapter** for Monsters' World generation **Port**.
//!
//! [`StubWorldGeneration`] knows the cities in its list, and answers the
//! nearest one by the larger of the east-west and north-south distances.

use monsters::SubmapPosition;
use monsters::ports::{City, WorldGeneration};

/// World generation, faked: a fixed list of cities.
#[derive(Clone, Debug, Default)]
pub struct StubWorldGeneration {
    /// The cities.
    pub cities: Vec<City>,
}

impl WorldGeneration for StubWorldGeneration {
    fn nearest_city(&self, from: SubmapPosition) -> Option<City> {
        self.cities.iter().copied().min_by_key(|city| {
            (city.centre.x - from.x)
                .abs()
                .max((city.centre.y - from.y).abs())
        })
    }
}
