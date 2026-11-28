//! NPC society stub: an **Adapter** for Monsters' NPC society **Port**.
//!
//! [`StubNpcSociety`] answers from its fields and **records every call that
//! would change a character or a monster's owner, doing nothing else**. No
//! monster is bonded, ridden or leashed.

use monsters::ports::NpcSociety;
use monsters::{CharacterId, FactionId, Tile};

/// A call that would have changed NPC society.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NpcSocietyCall {
    /// A monster attacked a character.
    AttackedByMonster {
        /// The character.
        character: CharacterId,
        /// The attacking monster's tile.
        attacker: Tile,
    },
    /// A monster was to become a pet.
    MakePet {
        /// The monster's tile.
        monster: Tile,
        /// Its owner.
        owner: CharacterId,
    },
}

/// NPC society, faked: one faction for every character, every change recorded.
#[derive(Clone, Debug, Default)]
pub struct StubNpcSociety {
    /// The player's character.
    pub player: CharacterId,
    /// The monster faction every character counts as.
    pub faction: FactionId,
    /// Every call that would have changed something, in order.
    pub calls: Vec<NpcSocietyCall>,
}

impl NpcSociety for StubNpcSociety {
    fn player(&self) -> CharacterId {
        self.player
    }

    fn faction_of(&self, _character: CharacterId) -> FactionId {
        self.faction.clone()
    }

    fn attacked_by_monster(&mut self, character: CharacterId, attacker: Tile) {
        self.calls.push(NpcSocietyCall::AttackedByMonster {
            character,
            attacker,
        });
    }

    fn make_pet(&mut self, monster: Tile, owner: CharacterId) {
        self.calls.push(NpcSocietyCall::MakePet { monster, owner });
    }

    fn bonded_character(&self, _monster: Tile) -> Option<CharacterId> {
        None
    }

    fn rider(&self, _monster: Tile) -> Option<CharacterId> {
        None
    }

    fn leash_holder(&self, _monster: Tile) -> Option<CharacterId> {
        None
    }
}
