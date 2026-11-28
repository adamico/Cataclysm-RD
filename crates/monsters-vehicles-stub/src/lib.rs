//! Vehicles stub: an **Adapter** for Monsters' Vehicles **Port**.
//!
//! [`StubVehicles`] has no vehicle anywhere: no tile has a part. It **records every bash, doing nothing else**, and
//! makes no draws.

use dice::Dice;
use monsters::Tile;
use monsters::ports::Vehicles;

/// A call that would have changed a vehicle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VehiclesCall {
    /// A vehicle part was to be bashed.
    Bash {
        /// Its tile.
        tile: Tile,
        /// How hard.
        strength: i32,
    },
}

/// Vehicles, faked: none anywhere, every bash recorded.
#[derive(Clone, Debug, Default)]
pub struct StubVehicles {
    /// Every call that would have changed a vehicle, in order.
    pub calls: Vec<VehiclesCall>,
}

impl Vehicles for StubVehicles {
    fn has_part(&self, _tile: Tile) -> bool {
        false
    }

    fn move_cost(&self, _tile: Tile) -> i32 {
        0
    }

    fn bash(&mut self, tile: Tile, strength: i32, _dice: &mut dyn Dice) -> bool {
        self.calls.push(VehiclesCall::Bash { tile, strength });
        false
    }
}
