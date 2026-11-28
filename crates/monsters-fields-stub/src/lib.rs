//! Fields stub: an **Adapter** for Monsters' Fields **Port**.
//!
//! [`StubFields`] has no fields anywhere: they never act on a monster, and it
//! **records every emission, doing nothing else**. It makes no draws.

use dice::Dice;
use monsters::ports::{FieldOutcome, Fields};
use monsters::{EmitId, MonsterTypeId, Tile};

/// A call into Fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldsCall {
    /// The fields on a tile were to act on its monster.
    ActOnMonster {
        /// The tile.
        tile: Tile,
        /// The monster's type.
        monster_type: MonsterTypeId,
    },
    /// A field was to be emitted.
    Emit {
        /// Where.
        tile: Tile,
        /// What.
        emission: EmitId,
    },
}

/// Fields, faked: no fields, every call recorded.
#[derive(Clone, Debug, Default)]
pub struct StubFields {
    /// Every call, in order.
    pub calls: Vec<FieldsCall>,
}

impl Fields for StubFields {
    fn act_on_monster(
        &mut self,
        tile: Tile,
        monster_type: &MonsterTypeId,
        _dice: &mut dyn Dice,
    ) -> FieldOutcome {
        self.calls.push(FieldsCall::ActOnMonster {
            tile,
            monster_type: monster_type.clone(),
        });
        FieldOutcome::default()
    }

    fn emit(&mut self, tile: Tile, emission: &EmitId, _dice: &mut dyn Dice) {
        self.calls.push(FieldsCall::Emit {
            tile,
            emission: emission.clone(),
        });
    }
}
