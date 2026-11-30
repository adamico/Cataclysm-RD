//! Hand-written specials stub: an **Adapter** for Monsters' Port onto the
//! special attacks, death effects and defences not yet ported (ADR 0007).
//!
//! [`StubSpecials`] **records each use as a call, doing nothing else**, and
//! makes no draws. No special attack is ever used.

use dice::Dice;
use monsters::ports::HandWrittenSpecials;
use monsters::{Creature, DeathEffectId, DefenceId, Effect, SpecialAttackId, Tile};

/// A use of a hand-written special.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecialsCall {
    /// A monster tried a special attack.
    SpecialAttack {
        /// The attack.
        attack: SpecialAttackId,
        /// The monster's tile.
        monster: Tile,
    },
    /// A dead monster set off a death effect.
    DeathEffect {
        /// The effect.
        effect: DeathEffectId,
        /// Where the monster died.
        monster: Tile,
    },
    /// A monster defended itself.
    Defence {
        /// The defence.
        defence: DefenceId,
        /// The monster's tile.
        monster: Tile,
        /// Who hit it, if anyone.
        attacker: Option<Creature>,
    },
}

/// The hand-written specials, faked: every use recorded, none takes effect.
#[derive(Clone, Debug, Default)]
pub struct StubSpecials {
    /// Every use, in order.
    pub calls: Vec<SpecialsCall>,
}

impl HandWrittenSpecials for StubSpecials {
    fn special_attack_spending(
        &mut self,
        attack: &SpecialAttackId,
        monster: Tile,
        _moves: &mut i32,
        _effects: &mut Vec<Effect>,
        _dice: &mut dyn Dice,
    ) -> bool {
        self.calls.push(SpecialsCall::SpecialAttack {
            attack: attack.clone(),
            monster,
        });
        false
    }

    fn death_effect(&mut self, effect: &DeathEffectId, monster: Tile, _dice: &mut dyn Dice) {
        self.calls.push(SpecialsCall::DeathEffect {
            effect: effect.clone(),
            monster,
        });
    }

    fn defence(
        &mut self,
        defence: &DefenceId,
        monster: Tile,
        attacker: Option<Creature>,
        _dice: &mut dyn Dice,
    ) {
        self.calls.push(SpecialsCall::Defence {
            defence: defence.clone(),
            monster,
            attacker,
        });
    }
}
