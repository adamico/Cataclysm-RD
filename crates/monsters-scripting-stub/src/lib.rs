//! Scripting stub: an **Adapter** for Monsters' Scripting **Port**.
//!
//! [`StubScripting`] runs no script: no monster has a scripted AI or
//! attitude, every move is allowed, and no Horde's target changes. It
//! **records every hook call, doing nothing else**.

use monsters::ports::{HordeTarget, Scripting};
use monsters::{Attitude, CharacterId, Creature, Effect, HordeBehaviourId, SubmapPosition, Tile};

/// A hook Monsters called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptingCall {
    /// A monster started its turn.
    MonsterDoesTurn {
        /// Its tile.
        monster: Tile,
    },
    /// A monster with a scripted AI was to take its turn.
    AiTakesTurn {
        /// Its tile.
        monster: Tile,
    },
    /// A monster was to move.
    MayMove {
        /// Where from.
        from: Tile,
        /// Where to.
        to: Tile,
        /// Whether forced.
        force: bool,
    },
    /// A monster died.
    MonsterDied {
        /// Its tile.
        monster: Tile,
    },
    /// An effect was added to a monster.
    EffectAdded {
        /// Its tile.
        monster: Tile,
        /// The effect.
        effect: Effect,
    },
    /// An effect on a monster took effect.
    EffectApplied {
        /// Its tile.
        monster: Tile,
        /// The effect.
        effect: Effect,
    },
    /// An effect was removed from a monster.
    EffectRemoved {
        /// Its tile.
        monster: Tile,
        /// The effect.
        effect: Effect,
    },
    /// A monster attacked in melee.
    MeleeAttacked {
        /// The attacking monster's tile.
        attacker: Tile,
        /// What it attacked.
        target: Creature,
        /// Whether the attack landed.
        hit: bool,
    },
    /// A monster was tamed.
    Tamed {
        /// Its tile.
        monster: Tile,
        /// Its new owner.
        owner: CharacterId,
    },
    /// A monster was placed from a submap.
    MonsterLoaded {
        /// Its tile.
        monster: Tile,
    },
    /// A new monster was spawned.
    MonsterSpawned {
        /// Its tile.
        monster: Tile,
    },
    /// A Horde's behaviour script was asked for a new target.
    HordeBehaviour {
        /// The script.
        behaviour: HordeBehaviourId,
        /// Where the Horde stands.
        position: SubmapPosition,
        /// Where it was heading.
        target: SubmapPosition,
    },
}

/// Scripting, faked: no scripts, every hook call recorded.
#[derive(Clone, Debug, Default)]
pub struct StubScripting {
    /// Every hook call, in order.
    pub calls: Vec<ScriptingCall>,
}

impl Scripting for StubScripting {
    fn monster_does_turn(&mut self, monster: Tile) {
        self.calls.push(ScriptingCall::MonsterDoesTurn { monster });
    }

    fn ai_takes_turn(&mut self, monster: Tile) -> bool {
        self.calls.push(ScriptingCall::AiTakesTurn { monster });
        false
    }

    fn may_move(&mut self, from: Tile, to: Tile, force: bool) -> bool {
        self.calls.push(ScriptingCall::MayMove { from, to, force });
        true
    }

    fn attitude(&self, _monster: Tile, _toward: Option<Creature>) -> Option<Attitude> {
        None
    }

    fn monster_died(&mut self, monster: Tile) {
        self.calls.push(ScriptingCall::MonsterDied { monster });
    }

    fn effect_added(&mut self, monster: Tile, effect: &Effect) {
        self.calls.push(ScriptingCall::EffectAdded {
            monster,
            effect: effect.clone(),
        });
    }

    fn effect_applied(&mut self, monster: Tile, effect: &Effect) {
        self.calls.push(ScriptingCall::EffectApplied {
            monster,
            effect: effect.clone(),
        });
    }

    fn effect_removed(&mut self, monster: Tile, effect: &Effect) {
        self.calls.push(ScriptingCall::EffectRemoved {
            monster,
            effect: effect.clone(),
        });
    }

    fn melee_attacked(&mut self, attacker: Tile, target: Creature, hit: bool) {
        self.calls.push(ScriptingCall::MeleeAttacked {
            attacker,
            target,
            hit,
        });
    }

    fn tamed(&mut self, monster: Tile, owner: CharacterId) {
        self.calls.push(ScriptingCall::Tamed { monster, owner });
    }

    fn monster_loaded(&mut self, monster: Tile) {
        self.calls.push(ScriptingCall::MonsterLoaded { monster });
    }

    fn monster_spawned(&mut self, monster: Tile) {
        self.calls.push(ScriptingCall::MonsterSpawned { monster });
    }

    fn horde_behaviour(
        &mut self,
        behaviour: &HordeBehaviourId,
        position: SubmapPosition,
        target: SubmapPosition,
    ) -> HordeTarget {
        self.calls.push(ScriptingCall::HordeBehaviour {
            behaviour: behaviour.clone(),
            position,
            target,
        });
        HordeTarget::default()
    }
}
