//! What Fields needs from its neighbours.

/// Harm dealt to a Creature.
pub trait Combat {
    /// Deals `amount` of fire damage.
    fn deal_damage(&mut self, amount: i32) -> i32;
    /// Whether the Creature is still alive.
    fn is_alive(&self) -> bool {
        true
    }
}
