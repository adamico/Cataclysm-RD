//! Characters stub: an **Adapter** for Monsters' Characters **Port**.
//!
//! [`StubCharacters`] knows the player and the characters in its list, and
//! where they stand, and which of them are hallucinations. Every character
//! looks as dangerous as an unarmed one, and the player sees no tile for
//! spawning.

use std::collections::BTreeSet;

use monsters::ports::Characters;
use monsters::{CharacterId, Tile};

const UNARMED_POWER_RATING: f32 = 2.0;

/// Characters, faked: a fixed list.
#[derive(Clone, Debug, Default)]
pub struct StubCharacters {
    /// The player's character.
    pub player: CharacterId,
    /// The characters in the Reality bubble, and where they stand.
    pub characters: Vec<(CharacterId, Tile)>,
    /// The characters that are hallucinations.
    pub hallucinations: BTreeSet<CharacterId>,
}

impl Characters for StubCharacters {
    fn player(&self) -> CharacterId {
        self.player
    }

    fn characters(&self) -> Vec<(CharacterId, Tile)> {
        self.characters.clone()
    }

    fn power_rating(&self, _character: CharacterId) -> f32 {
        UNARMED_POWER_RATING
    }

    fn player_sees_for_spawning(&self, _tile: Tile) -> bool {
        false
    }

    fn is_hallucination(&self, character: CharacterId) -> bool {
        self.hallucinations.contains(&character)
    }
}
