//! NPC society stub: an **Adapter** for Monsters' NPC society **Port**.
//!
//! [`StubNpcSociety`] answers from its fields and **records every call that
//! would change a character or a monster's owner, doing nothing else**. No
//! monster is bonded, ridden or leashed.

use std::collections::BTreeMap;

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

/// What NPC society says about one NPC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StubNpc {
    /// The monster faction it counts as.
    pub faction: FactionId,
    /// Whether it is surely hostile to the player.
    pub guaranteed_hostile: bool,
}

/// NPC society, faked: each NPC as its entry says, every other character in
/// one faction and not surely hostile, every change recorded.
#[derive(Clone, Debug, Default)]
pub struct StubNpcSociety {
    /// The monster faction every character without an entry counts as.
    pub faction: FactionId,
    /// The NPCs with an entry of their own.
    pub npcs: BTreeMap<CharacterId, StubNpc>,
    /// Every call that would have changed something, in order.
    pub calls: Vec<NpcSocietyCall>,
}

impl NpcSociety for StubNpcSociety {
    fn faction_of(&self, character: CharacterId) -> FactionId {
        self.npcs
            .get(&character)
            .map_or_else(|| self.faction.clone(), |npc| npc.faction.clone())
    }

    fn guaranteed_hostile(&self, character: CharacterId) -> bool {
        self.npcs
            .get(&character)
            .is_some_and(|npc| npc.guaranteed_hostile)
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
