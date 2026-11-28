//! Scripting stub: an **Adapter** for Monsters' Scripting **Port**.
//!
//! [`StubScripting`] runs no script: it **records every hook call, doing
//! nothing else**.

use monsters::Tile;
use monsters::ports::Scripting;

/// Scripting, faked: no scripts, every hook call recorded.
#[derive(Clone, Debug, Default)]
pub struct StubScripting {
    /// The tile of every monster whose turn started, in order.
    pub turns_started: Vec<Tile>,
}

impl Scripting for StubScripting {
    fn monster_turn_starts(&mut self, monster: Tile) {
        self.turns_started.push(monster);
    }
}
