//! Combat stub: an **Adapter** for Monsters' Combat **Port**, where **Harm**
//! crosses between Monsters and Combat.
//!
//! [`StubCombat`] **records every attack, every hit, every Harm and every
//! effect taken off a character, doing
//! nothing else**, and makes no draws. Every hit roll is 0, so every melee
//! attack misses, a gun fires no shot, and Harm landing on a monster does
//! what [`StubCombat::harm_landing`] says: by default, nothing.

use dice::Dice;
use monsters::ports::{
    Armour, AttackFacts, AttackOutcome, Combat, FireOutcome, Harm, HarmOutcome, MonsterHarmOutcome,
};
use monsters::{CharacterId, Creature, EffectId, Tile};

const MISSED: i32 = -1;

/// A call into Combat.
#[derive(Clone, Debug, PartialEq)]
pub enum CombatCall {
    /// A hit roll.
    HitRoll {
        /// The attack's accuracy.
        accuracy: f32,
    },
    /// A melee attack.
    MeleeAttack {
        /// The attacking monster's tile.
        attacker: Tile,
        /// Its target.
        target: Creature,
        /// Its hit roll.
        hit_roll: i32,
    },
    /// A melee hit that landed.
    MeleeHit {
        /// The attacking monster's tile.
        attacker: Tile,
        /// Its target.
        target: Creature,
        /// How far the swing beat the dodge.
        hit_spread: i32,
        /// The Harm it deals.
        harm: Harm,
    },
    /// Harm from a special attack.
    Harm {
        /// The attacking monster's tile.
        attacker: Tile,
        /// Its target.
        target: Creature,
        /// How far the swing beat the dodge.
        hit_spread: i32,
        /// The body parts it may land on, by weight.
        body_parts: Vec<(String, f32)>,
        /// The Harm.
        harm: Harm,
    },
    /// A character reacting to a hit.
    HitLanded {
        /// The attacking monster's tile.
        attacker: Tile,
        /// The character hit.
        target: CharacterId,
    },
    /// A monster firing its gun attack.
    GunFired {
        /// What Combat was given to fire it.
        attack: AttackFacts,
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
    /// An effect taken off a character.
    RemoveEffect {
        /// The character.
        target: CharacterId,
        /// The effect.
        effect: EffectId,
    },
}

/// Combat, faked: attacks miss, Harm on a monster does what it is told, every
/// call is recorded.
#[derive(Clone, Debug, Default)]
pub struct StubCombat {
    /// Every call, in order.
    pub calls: Vec<CombatCall>,
    /// What every Harm landing on a monster does to it: by default, nothing.
    pub harm_landing: MonsterHarmOutcome,
}

impl Combat for StubCombat {
    fn hit_roll(&mut self, accuracy: f32, _dice: &mut dyn Dice) -> f32 {
        self.calls.push(CombatCall::HitRoll { accuracy });
        0.0
    }

    fn melee_attack(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_roll: i32,
        _dice: &mut dyn Dice,
    ) -> i32 {
        self.calls.push(CombatCall::MeleeAttack {
            attacker,
            target,
            hit_roll,
        });
        MISSED
    }

    fn melee_hit_outcome(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> HarmOutcome {
        self.calls.push(CombatCall::MeleeHit {
            attacker,
            target,
            hit_spread,
            harm: harm.clone(),
        });
        HarmOutcome::default()
    }

    fn harm(
        &mut self,
        attacker: Tile,
        target: Creature,
        hit_spread: i32,
        body_parts: &[(String, f32)],
        harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> i32 {
        self.calls.push(CombatCall::Harm {
            attacker,
            target,
            hit_spread,
            body_parts: body_parts.to_vec(),
            harm: harm.clone(),
        });
        0
    }

    fn remove_effect(&mut self, target: CharacterId, effect: &EffectId, _dice: &mut dyn Dice) {
        self.calls.push(CombatCall::RemoveEffect {
            target,
            effect: effect.clone(),
        });
    }

    fn hit_landed(&mut self, attacker: Tile, target: CharacterId, _dice: &mut dyn Dice) {
        self.calls.push(CombatCall::HitLanded { attacker, target });
    }

    fn fire_gun_attack(&mut self, attack: &AttackFacts, _dice: &mut dyn Dice) -> FireOutcome {
        self.calls.push(CombatCall::GunFired {
            attack: attack.clone(),
        });
        FireOutcome {
            outcome: AttackOutcome::Fired {
                ammunition: None,
                rounds: 0,
            },
            monsters_harmed: Vec::new(),
        }
    }

    fn harm_received(
        &mut self,
        victim: Tile,
        armour: &Armour,
        harm: &Harm,
        _dice: &mut dyn Dice,
    ) -> MonsterHarmOutcome {
        self.calls.push(CombatCall::HarmReceived {
            victim,
            armour: armour.clone(),
            harm: harm.clone(),
        });
        self.harm_landing.clone()
    }
}
