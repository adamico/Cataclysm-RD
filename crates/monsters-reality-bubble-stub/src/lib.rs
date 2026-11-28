//! Reality bubble stub: an **Adapter** for Monsters' Reality bubble **Port**.
//!
//! [`StubRealityBubble`] answers every query with a fixed answer and makes no
//! draws, and **records every call that would change the world, doing nothing
//! else**: no door opens, nothing breaks, and a trap does nothing to the
//! monster that springs it. The fixed answers:
//!
//! - every tile is inside the Reality bubble, with no flags;
//! - every step costs 100 moves;
//! - no door can be opened, nothing can be bashed, and no tile can be spawned on.

use dice::Dice;
use monsters::ports::{MapFlag, RealityBubble, TrapOutcome};
use monsters::{MonsterTypeId, SubmapPosition, Tile};

/// What it costs to step onto any tile, in moves.
pub const MOVE_COST: i32 = 100;

/// A call that would have changed the Reality bubble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealityBubbleCall {
    /// A door was to open.
    OpenDoor {
        /// Its tile.
        tile: Tile,
        /// Whether from inside a building.
        from_inside: bool,
    },
    /// Something was to be bashed.
    Bash {
        /// Its tile.
        tile: Tile,
        /// How hard.
        strength: i32,
    },
    /// A trap was to spring.
    SpringTrap {
        /// Its tile.
        tile: Tile,
        /// The monster that stepped on it.
        monster_type: MonsterTypeId,
    },
}

/// The Reality bubble, faked: fixed answers, recorded changes.
#[derive(Clone, Debug, Default)]
pub struct StubRealityBubble {
    /// Every call that would have changed the world, in order.
    pub calls: Vec<RealityBubbleCall>,
}

impl RealityBubble for StubRealityBubble {
    fn is_inside(&self, _tile: Tile) -> bool {
        true
    }

    fn has_flag(&self, _tile: Tile, _flag: MapFlag) -> bool {
        false
    }

    fn move_cost(&self, _from: Tile, _to: Tile) -> i32 {
        MOVE_COST
    }

    fn can_open_door(&self, _tile: Tile, _from_inside: bool) -> bool {
        false
    }

    fn open_door(&mut self, tile: Tile, from_inside: bool) -> bool {
        self.calls
            .push(RealityBubbleCall::OpenDoor { tile, from_inside });
        false
    }

    fn bash_rating(&self, _tile: Tile, _strength: i32) -> i32 {
        0
    }

    fn bash(&mut self, tile: Tile, strength: i32, _dice: &mut dyn Dice) -> bool {
        self.calls.push(RealityBubbleCall::Bash { tile, strength });
        false
    }

    fn spring_trap(
        &mut self,
        tile: Tile,
        monster_type: &MonsterTypeId,
        _dice: &mut dyn Dice,
    ) -> TrapOutcome {
        self.calls.push(RealityBubbleCall::SpringTrap {
            tile,
            monster_type: monster_type.clone(),
        });
        TrapOutcome::default()
    }

    fn spawn_tiles(&self, _submap: SubmapPosition) -> Vec<Tile> {
        Vec::new()
    }
}
