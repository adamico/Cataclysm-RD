//! Combat stub: an **Adapter** for Monsters' Combat **Port**, where **Harm**
//! crosses between Monsters and Combat.
//!
//! [`StubCombat`] **records every attack and every Harm received, doing
//! nothing else**, and makes no draws. Every melee attack misses, and Harm
//! received takes no hit points off.

use dice::Dice;
use monsters::ports::{Armour, Combat, Harm, ItemTypeId};
use monsters::{Creature, Tile};

/// A call into Combat.
#[derive(Clone, Debug, PartialEq)]
pub enum CombatCall {
    /// A melee attack.
    MeleeAttack {
        /// The attacking monster's tile.
        attacker: Tile,
        /// Its target.
        target: Creature,
        /// Its accuracy.
        accuracy: i32,
        /// The Harm it would deal.
        harm: Harm,
    },
    /// A ranged attack.
    RangedAttack {
        /// The attacking monster's tile.
        attacker: Tile,
        /// Where it aimed.
        aim: Tile,
        /// What it fired.
        gun: ItemTypeId,
    },
    /// Harm landing on a monster.
    HarmReceived {
        /// The monster's tile.
        victim: Tile,
        /// Its armour.
        armour: Armour,
        /// The Harm.
        harm: Harm,
    },
}

/// Combat, faked: attacks miss, Harm takes nothing off, every call is recorded.
#[derive(Clone, Debug, Default)]
pub struct StubCombat {
    /// Every call, in order.
    pub calls: Vec<CombatCall>,
}

impl Combat for StubCombat {
    fn melee_attack(
        &mut self,
        attacker: Tile,
        target: Creature,
        accuracy: i32,
        harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> Option<i32> {
        self.calls.push(CombatCall::MeleeAttack {
            attacker,
            target,
            accuracy,
            harm: harm.clone(),
        });
        None
    }

    fn ranged_attack(&mut self, attacker: Tile, aim: Tile, gun: &ItemTypeId, _dice: &mut dyn Dice) {
        self.calls.push(CombatCall::RangedAttack {
            attacker,
            aim,
            gun: gun.clone(),
        });
    }

    fn harm_received(
        &mut self,
        victim: Tile,
        armour: &Armour,
        harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> i32 {
        self.calls.push(CombatCall::HarmReceived {
            victim,
            armour: armour.clone(),
            harm: harm.clone(),
        });
        0
    }
}
