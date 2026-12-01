//! Items stub: an **Adapter** for Monsters' Items **Port**.
//!
//! [`StubItems`] **records every call as a foreign call, doing nothing
//! else**: no corpse is made and no bionic or death drop is rolled, and no egg is laid. It makes no draws.

use dice::Dice;
use monsters::ports::{Corpse, Items};
use monsters::{ItemGroupId, ItemTypeId, Tile, Turns};

/// A call into Items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemsCall {
    /// A corpse was to be left.
    LeaveCorpse {
        /// Where.
        tile: Tile,
        /// The corpse, as Monsters decided it.
        corpse: Corpse,
    },
    /// Death drops were to be dropped.
    DropDeathDrops {
        /// Where.
        tile: Tile,
        /// The item group they are rolled from.
        group: ItemGroupId,
    },
    /// An item was to be left.
    SpawnItem {
        /// Where.
        tile: Tile,
        /// Its type.
        item_type: ItemTypeId,
    },
    /// An item already made was to be dropped.
    DropItem {
        /// Where.
        tile: Tile,
        /// Its type.
        item_type: ItemTypeId,
    },
    /// A clutch of eggs was to be laid.
    LayEggs {
        /// Where.
        tile: Tile,
        /// The egg's item type.
        egg: ItemTypeId,
        /// How many.
        count: i32,
        /// The turn they were due.
        laid_on: Turns,
        /// Whether they hatch friendly.
        friendly: bool,
    },
}

/// Items, faked: every call recorded.
#[derive(Clone, Debug, Default)]
pub struct StubItems {
    /// Every call, in order.
    pub calls: Vec<ItemsCall>,
}

impl Items for StubItems {
    fn leave_corpse(&mut self, tile: Tile, corpse: &Corpse, _dice: &mut dyn Dice) {
        self.calls.push(ItemsCall::LeaveCorpse {
            tile,
            corpse: corpse.clone(),
        });
    }

    fn drop_death_drops(&mut self, tile: Tile, group: &ItemGroupId, _dice: &mut dyn Dice) {
        self.calls.push(ItemsCall::DropDeathDrops {
            tile,
            group: group.clone(),
        });
    }

    fn spawn_item(&mut self, tile: Tile, item_type: &ItemTypeId, _dice: &mut dyn Dice) {
        self.calls.push(ItemsCall::SpawnItem {
            tile,
            item_type: item_type.clone(),
        });
    }

    fn drop_item(&mut self, tile: Tile, item_type: &ItemTypeId) {
        self.calls.push(ItemsCall::DropItem {
            tile,
            item_type: item_type.clone(),
        });
    }

    fn lay_eggs(
        &mut self,
        tile: Tile,
        egg: &ItemTypeId,
        count: i32,
        laid_on: Turns,
        friendly: bool,
        _dice: &mut dyn Dice,
    ) {
        self.calls.push(ItemsCall::LayEggs {
            tile,
            egg: egg.clone(),
            count,
            laid_on,
            friendly,
        });
    }
}
