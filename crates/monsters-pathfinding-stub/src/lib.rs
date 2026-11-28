//! Pathfinding stub: an **Adapter** for Monsters' temporary seam onto the
//! pathfinder it has not ported yet (ADR 0007).
//!
//! [`StubPathfinding`] finds no route: it **records each route asked for as
//! a call, doing nothing else**, and makes no draws.

use dice::Dice;
use monsters::ports::Pathfinding;
use monsters::{MonsterTypeId, Tile};

/// A route a monster asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteCall {
    /// The monster's type, whose settings the route follows.
    pub monster_type: MonsterTypeId,
    /// Where the route starts.
    pub from: Tile,
    /// Where it ends.
    pub to: Tile,
}

/// The pathfinder, faked: no route, every request recorded.
#[derive(Clone, Debug, Default)]
pub struct StubPathfinding {
    /// Every route asked for, in order.
    pub calls: Vec<RouteCall>,
}

impl Pathfinding for StubPathfinding {
    fn route(
        &mut self,
        monster_type: &MonsterTypeId,
        from: Tile,
        to: Tile,
        _dice: &mut dyn Dice,
    ) -> Vec<Tile> {
        self.calls.push(RouteCall {
            monster_type: monster_type.clone(),
            from,
            to,
        });
        Vec::new()
    }
}
