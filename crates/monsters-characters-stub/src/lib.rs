//! Characters stub: an **Adapter** for Monsters' Characters **Port**.
//!
//! [`StubCharacters`] knows the characters in its list, and where they stand.

use monsters::ports::Characters;
use monsters::{CharacterId, Tile};

/// Characters, faked: a fixed list.
#[derive(Clone, Debug, Default)]
pub struct StubCharacters {
    /// The characters in the Reality bubble, and where they stand.
    pub characters: Vec<(CharacterId, Tile)>,
}

impl Characters for StubCharacters {
    fn characters(&self) -> Vec<(CharacterId, Tile)> {
        self.characters.clone()
    }
}
