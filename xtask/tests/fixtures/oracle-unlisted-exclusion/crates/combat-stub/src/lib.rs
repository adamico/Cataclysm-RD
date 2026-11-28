//! The `combat-stub` fixture crate.

use fields::ports::Combat;

pub struct StubCombat;

impl Combat for StubCombat {
    fn deal_damage(&mut self, amount: i32) -> i32 {
        amount
    }
}
