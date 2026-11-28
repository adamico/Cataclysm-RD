//! Items stub: an **Adapter** for Monsters' Items **Port**.
//!
//! [`StubItems`] **records every call as a foreign call, doing nothing
//! else**: no corpse is left and no death drop is rolled. It makes no draws.

use dice::Dice;
use monsters::ports::{ItemGroupId, Items};
use monsters::{MonsterTypeId, Tile};

/// A call into Items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemsCall {
    /// A corpse was to be left.
    LeaveCorpse {
        /// Where.
        tile: Tile,
        /// Whose.
        monster_type: MonsterTypeId,
    },
    /// Death drops were to be dropped.
    DropDeathDrops {
        /// Where.
        tile: Tile,
        /// The item group they are rolled from.
        group: ItemGroupId,
    },
}

/// Items, faked: every call recorded.
#[derive(Clone, Debug, Default)]
pub struct StubItems {
    /// Every call, in order.
    pub calls: Vec<ItemsCall>,
}

impl Items for StubItems {
    fn leave_corpse(&mut self, tile: Tile, monster_type: &MonsterTypeId) {
        self.calls.push(ItemsCall::LeaveCorpse {
            tile,
            monster_type: monster_type.clone(),
        });
    }

    fn drop_death_drops(&mut self, tile: Tile, group: &ItemGroupId, _dice: &mut dyn Dice) {
        self.calls.push(ItemsCall::DropDeathDrops {
            tile,
            group: group.clone(),
        });
    }
}
