//! Reality bubble stub: an **Adapter** for Monsters' Reality bubble **Port**.
//!
//! [`StubRealityBubble`] answers every query with a fixed answer and makes no
//! draws, and **records every call that would change the world, doing nothing
//! else**: no door opens and nothing breaks. The fixed answers:
//!
//! - every tile is inside the Reality bubble, outdoors, with a floor, no
//!   flags and no vehicle, and every submap is uniform;
//! - only the tiles in [`StubRealityBubble::traps`] hold a trap, which does
//!   what that list says to the monster that springs it;
//! - every step costs 100 moves and is a valid move, and nothing can be climbed;
//! - no door can be opened and nothing can be bashed;
//! - a sound made on a tile in [`StubRealityBubble::loudness`] is that loud
//!   wherever it is heard, with no ambient noise; any other reaches no one;
//! - only the tiles in [`StubRealityBubble::sunlit`] are in sunlight, and
//!   only those in [`StubRealityBubble::dangers`] hold any danger.

use dice::Dice;
use monsters::ports::{MapFlag, RealityBubble, TileDangers, TrapFacts, TrapOutcome};
use monsters::{MonsterTypeId, Sound, SubmapPosition, Tile};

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
    /// The tiles in sunlight.
    pub sunlit: Vec<Tile>,
    /// The tiles holding a danger, and what it is.
    pub dangers: Vec<(Tile, TileDangers)>,
    /// The tiles holding a trap, the trap, and what it does to the monster
    /// that springs it.
    pub traps: Vec<(Tile, TrapFacts, TrapOutcome)>,
    /// The tiles a sound may come from, and how loud, in hundredths of a
    /// decibel, it is wherever it is heard.
    pub loudness: Vec<(Tile, i32)>,
}

impl RealityBubble for StubRealityBubble {
    fn is_inside(&self, _tile: Tile) -> bool {
        true
    }

    fn north_west(&self) -> Tile {
        Tile::default()
    }

    fn has_flag(&self, _tile: Tile, _flag: MapFlag) -> bool {
        false
    }

    fn move_cost(&self, _tile: Tile) -> i32 {
        MOVE_COST
    }

    fn valid_move(
        &self,
        _from: Tile,
        _to: Tile,
        _bash: bool,
        _flying: bool,
        _via_ramp: bool,
    ) -> bool {
        true
    }

    fn is_outside(&self, _tile: Tile) -> bool {
        true
    }

    fn has_floor(&self, _tile: Tile) -> bool {
        true
    }

    fn has_floor_or_support(&self, _tile: Tile) -> bool {
        true
    }

    fn climb_difficulty(&self, _tile: Tile) -> i32 {
        0
    }

    fn has_boardable_part(&self, _tile: Tile) -> bool {
        false
    }

    fn has_vehicle_obstacle(&self, _tile: Tile) -> bool {
        false
    }

    fn has_player_owned_vehicle(&self, _tile: Tile) -> bool {
        false
    }

    fn is_uniform(&self, _submap: SubmapPosition) -> bool {
        true
    }

    fn can_open_door(&self, _tile: Tile, _from_inside: bool) -> bool {
        false
    }

    fn open_door(&mut self, tile: Tile, from_inside: bool) -> bool {
        self.calls
            .push(RealityBubbleCall::OpenDoor { tile, from_inside });
        false
    }

    fn is_bashable(&self, _tile: Tile) -> bool {
        false
    }

    fn is_bashable_terrain(&self, _tile: Tile) -> bool {
        false
    }

    fn bash_rating(&self, _tile: Tile, _strength: i32) -> i32 {
        0
    }

    fn bash(&mut self, tile: Tile, strength: i32, _dice: &mut dyn Dice) -> bool {
        self.calls.push(RealityBubbleCall::Bash { tile, strength });
        false
    }

    fn trap(&self, tile: Tile) -> Option<TrapFacts> {
        self.traps
            .iter()
            .find_map(|(at, trap, _)| (*at == tile).then_some(*trap))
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
        self.traps
            .iter()
            .find_map(|(at, _, outcome)| (*at == tile).then(|| outcome.clone()))
            .unwrap_or_default()
    }

    fn sound_at(&self, sound: &Sound, _listener: Tile) -> (i32, i32) {
        let heard = self
            .loudness
            .iter()
            .find_map(|(at, loudness)| (*at == sound.source).then_some(*loudness))
            .unwrap_or(0);
        (heard, 0)
    }

    fn dangers(&self, tile: Tile) -> TileDangers {
        self.dangers
            .iter()
            .find_map(|(at, dangers)| (*at == tile).then(|| dangers.clone()))
            .unwrap_or_default()
    }

    fn is_in_sunlight(&self, tile: Tile) -> bool {
        self.sunlit.contains(&tile)
    }
}
