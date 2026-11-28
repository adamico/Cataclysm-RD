//! Combat stub: an **Adapter** for Fields' Combat **Port**, where **Harm** to
//! creatures crosses out of Fields.
//!
//! [`RecordingCombat`] answers creature queries from a hand-set
//! [`StubCreature`] and **records every sink call, doing nothing else**: no
//! Harm is applied, no effect is added, nobody moves or dies. Where the real
//! sink returns a value Fields branches on, the stub returns a fixed answer
//! and makes no draws, so a replay of a case that reaches draws on the
//! Creature side desyncs there. The fixed answers:
//!
//! - `get_random_body_part`: "torso";
//! - `deal_damage`: the whole `amount` is dealt (no armour);
//! - `add_env_effect`: applied (not resisted);
//! - `irradiate`: true (not proof against radiation);
//! - `teleport`: nobody moves;
//! - `make_fungus`: false (did not turn).

use dice::Dice;
use fields::ports::{Combat, CreatureId, DamageType, MaterialGroup};
use fields::{BionicId, BodyPartId, FieldTypeId, MessageType, TraitId, Tripoint, Turns};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// What a creature answers. Strings in `tags` cover traits, bionics, worn
/// item types, worn flags, monster flags, materials (`mat:veggy`,
/// `grp:Flesh`, `liquid`), species (`species:FUNGUS`), immunity to fields
/// (`immune_field`) and to effects (`immune:<effect>`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per yes-or-no query of the Combat Port"
)]
#[derive(Clone, Debug, Default)]
pub struct StubCreature {
    /// Where it stands.
    pub position: Tripoint,
    /// A monster, else a character.
    pub monster: bool,
    /// The player's own character.
    pub avatar: bool,
    /// In a vehicle.
    pub in_vehicle: bool,
    /// Lying on the ground.
    pub on_ground: bool,
    /// Has one arm, not two.
    pub one_arm: bool,
    /// Immune to electricity.
    pub electricity_immune: bool,
    /// Underwater.
    pub underwater: bool,
    /// Digging right now.
    pub digging: bool,
    /// Can dig.
    pub digs: bool,
    /// Flies.
    pub flies: bool,
    /// The string answers, as above.
    pub tags: HashSet<String>,
    /// Armour, the same against every damage type and on every body part.
    pub armor: i32,
    /// Environmental resistance, the same on every body part.
    pub env_resist: i32,
    /// Coverage of worn items, the same on every body part.
    pub coverage: i32,
    /// The mutation category it is closest to.
    pub highest_category: String,
}

/// One recorded call into Combat, with the arguments Fields passed.
#[expect(
    missing_docs,
    reason = "each variant and member mirrors the Combat Port method of the same name"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum CombatCall {
    DealDamage {
        creature: CreatureId,
        body_part: String,
        dt: DamageType,
        amount: i32,
    },
    ApplyDamage {
        creature: CreatureId,
        body_part: String,
        amount: i32,
    },
    Hurtall {
        creature: CreatureId,
        amount: i32,
    },
    AddEffect {
        creature: CreatureId,
        effect: String,
        duration: Turns,
        body_part: Option<String>,
        intensity: i32,
    },
    AddEnvEffect {
        creature: CreatureId,
        effect: String,
        vector: String,
        strength: i32,
        duration: Turns,
        body_part: Option<String>,
        intensity: i32,
    },
    Irradiate {
        creature: CreatureId,
        rads: f32,
    },
    ModPain {
        creature: CreatureId,
        n: i32,
    },
    ModMoves {
        creature: CreatureId,
        n: i32,
    },
    CheckDeadState {
        creature: CreatureId,
    },
    Teleport {
        creature: CreatureId,
    },
    MakeFungus {
        creature: CreatureId,
    },
    RandomBodyPart {
        creature: CreatureId,
    },
    Message {
        creature: Option<CreatureId>,
        ty: MessageType,
        player: String,
        npc: Option<String>,
    },
}

/// The Combat stub: answers from [`StubCreature`]s and records every sink call.
#[derive(Debug, Default)]
pub struct RecordingCombat {
    /// The creatures it knows, by id.
    pub creatures: HashMap<CreatureId, StubCreature>,
    /// Every sink call, in order.
    pub calls: Vec<CombatCall>,
}

impl RecordingCombat {
    /// Adds `creature` under `id` and returns its id.
    pub fn add(&mut self, id: u32, creature: StubCreature) -> CreatureId {
        let id = CreatureId(id);
        self.creatures.insert(id, creature);
        id
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "Fields asks only about creatures the harness added: an unknown id is a test failure"
    )]
    fn creature(&self, id: CreatureId) -> &StubCreature {
        &self.creatures[&id]
    }
    fn tag(&self, id: CreatureId, tag: &str) -> bool {
        self.creature(id).tags.contains(tag)
    }
}

const ALL_BODY_PARTS: [&str; 12] = [
    "torso", "head", "eyes", "mouth", "arm_l", "arm_r", "hand_l", "hand_r", "leg_l", "leg_r",
    "foot_l", "foot_r",
];

impl Combat for RecordingCombat {
    fn is_monster(&self, id: CreatureId) -> bool {
        self.creature(id).monster
    }
    fn is_character(&self, id: CreatureId) -> bool {
        !self.creature(id).monster
    }
    fn is_avatar(&self, id: CreatureId) -> bool {
        self.creature(id).avatar
    }
    fn position(&self, id: CreatureId) -> Tripoint {
        self.creature(id).position
    }
    fn in_vehicle(&self, id: CreatureId) -> bool {
        self.creature(id).in_vehicle
    }
    fn has_trait(&self, id: CreatureId, trait_id: &TraitId) -> bool {
        self.tag(id, &trait_id.0)
    }
    fn has_active_bionic(&self, id: CreatureId, bionic: &BionicId) -> bool {
        self.tag(id, &bionic.0)
    }
    fn is_wearing(&self, id: CreatureId, itype: &str) -> bool {
        self.tag(id, itype)
    }
    fn worn_with_flag(&self, id: CreatureId, flag: &str) -> bool {
        self.tag(id, flag)
    }
    fn is_on_ground(&self, id: CreatureId) -> bool {
        self.creature(id).on_ground
    }
    fn has_two_arms(&self, id: CreatureId) -> bool {
        !self.creature(id).one_arm
    }
    fn is_electricity_immune(&self, id: CreatureId) -> bool {
        self.creature(id).electricity_immune
    }
    fn is_underwater(&self, id: CreatureId) -> bool {
        self.creature(id).underwater
    }
    fn get_armor_type(&self, id: CreatureId, _dt: DamageType, _body_part: &BodyPartId) -> i32 {
        self.creature(id).armor
    }
    fn get_armor_cut(&self, id: CreatureId, _body_part: &BodyPartId) -> i32 {
        self.creature(id).armor
    }
    fn get_env_resist(&self, id: CreatureId, _body_part: &BodyPartId) -> i32 {
        self.creature(id).env_resist
    }
    fn worn_coverage(&self, id: CreatureId, _body_part: &BodyPartId) -> i32 {
        self.creature(id).coverage
    }
    fn get_highest_category(&self, id: CreatureId) -> String {
        self.creature(id).highest_category.clone()
    }
    fn get_all_body_parts(&self, _id: CreatureId) -> Vec<BodyPartId> {
        ALL_BODY_PARTS
            .map(|body_part| BodyPartId(Cow::Borrowed(body_part)))
            .to_vec()
    }
    fn get_random_body_part(&mut self, id: CreatureId, _dice: &mut dyn Dice) -> BodyPartId {
        self.calls.push(CombatCall::RandomBodyPart { creature: id });
        BodyPartId(Cow::Borrowed("torso"))
    }
    fn is_immune_field(&self, id: CreatureId, _ty: FieldTypeId) -> bool {
        self.tag(id, "immune_field")
    }
    fn is_immune_effect(&self, id: CreatureId, effect: &str) -> bool {
        self.tag(id, &format!("immune:{effect}"))
    }
    fn digging(&self, id: CreatureId) -> bool {
        self.creature(id).digging
    }
    fn digs(&self, id: CreatureId) -> bool {
        self.creature(id).digs
    }
    fn flies(&self, id: CreatureId) -> bool {
        self.creature(id).flies
    }
    fn has_monster_flag(&self, id: CreatureId, flag: &str) -> bool {
        self.tag(id, flag)
    }
    fn made_of(&self, id: CreatureId, material: &str) -> bool {
        self.tag(id, &format!("mat:{material}"))
    }
    fn made_of_liquid(&self, id: CreatureId) -> bool {
        self.tag(id, "liquid")
    }
    fn made_of_any(&self, id: CreatureId, group: MaterialGroup) -> bool {
        self.tag(id, &format!("grp:{group:?}"))
    }
    fn in_species(&self, id: CreatureId, species: &str) -> bool {
        self.tag(id, &format!("species:{species}"))
    }

    fn deal_damage(
        &mut self,
        id: CreatureId,
        body_part: &BodyPartId,
        dt: DamageType,
        amount: i32,
        _dice: &mut dyn Dice,
    ) -> i32 {
        self.calls.push(CombatCall::DealDamage {
            creature: id,
            body_part: body_part.0.to_string(),
            dt,
            amount,
        });
        amount
    }
    fn apply_damage(&mut self, id: CreatureId, body_part: &BodyPartId, amount: i32) {
        self.calls.push(CombatCall::ApplyDamage {
            creature: id,
            body_part: body_part.0.to_string(),
            amount,
        });
    }
    fn hurtall(&mut self, id: CreatureId, amount: i32) {
        self.calls.push(CombatCall::Hurtall {
            creature: id,
            amount,
        });
    }
    fn add_effect(
        &mut self,
        id: CreatureId,
        effect: &str,
        duration: Turns,
        body_part: Option<&BodyPartId>,
        intensity: i32,
    ) {
        self.calls.push(CombatCall::AddEffect {
            creature: id,
            effect: effect.into(),
            duration,
            body_part: body_part.map(|body_part| body_part.0.to_string()),
            intensity,
        });
    }
    fn add_env_effect(
        &mut self,
        id: CreatureId,
        effect: &str,
        vector: &BodyPartId,
        strength: i32,
        duration: Turns,
        body_part: Option<&BodyPartId>,
        intensity: i32,
        _dice: &mut dyn Dice,
    ) -> bool {
        self.calls.push(CombatCall::AddEnvEffect {
            creature: id,
            effect: effect.into(),
            vector: vector.0.to_string(),
            strength,
            duration,
            body_part: body_part.map(|body_part| body_part.0.to_string()),
            intensity,
        });
        true
    }
    fn irradiate(&mut self, id: CreatureId, rads: f32, _dice: &mut dyn Dice) -> bool {
        self.calls
            .push(CombatCall::Irradiate { creature: id, rads });
        true
    }
    fn mod_pain(&mut self, id: CreatureId, n: i32) {
        self.calls.push(CombatCall::ModPain { creature: id, n });
    }
    fn mod_moves(&mut self, id: CreatureId, n: i32) {
        self.calls.push(CombatCall::ModMoves { creature: id, n });
    }
    fn check_dead_state(&mut self, id: CreatureId) {
        self.calls.push(CombatCall::CheckDeadState { creature: id });
    }
    fn teleport(&mut self, id: CreatureId, _dice: &mut dyn Dice) {
        self.calls.push(CombatCall::Teleport { creature: id });
    }
    fn make_fungus(&mut self, id: CreatureId) -> bool {
        self.calls.push(CombatCall::MakeFungus { creature: id });
        false
    }
    fn message(
        &mut self,
        id: Option<CreatureId>,
        ty: MessageType,
        player: &str,
        npc: Option<&str>,
    ) {
        self.calls.push(CombatCall::Message {
            creature: id,
            ty,
            player: player.into(),
            npc: npc.map(String::from),
        });
    }
}
