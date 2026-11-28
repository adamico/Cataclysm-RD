//! Creature cases: a Creature standing in a tile's fields, replayed against
//! the recorder's monster layouts.
//!
//! [`ReplayCombat`] is the Combat Port answered from the case: queries come
//! from the creature definition BN recorded, and every sink BN reaches through
//! a recorded call (adding an effect, checking for death, an environmental
//! effect, teleporting, turning fungal) must be the next recorded call with
//! the same arguments. Dealing damage can't be recorded as a call: its draws
//! are consumed as the run of draws from outside Fields that follows (see
//! [`ReplayDice::skip_foreign_draws`]).

use crate::replay::ReplayDice;
use combat_stub::{RecordingCombat, StubCreature};
use dice::{Dice, ForeignCall};
use fields::ports::{Combat, CreatureId, DamageType, MaterialGroup};
use fields::{
    BionicId, BodyPartId, FieldTypeId, FieldTypes, MessageType, TraitId, Tripoint, Turns,
};
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// A [`ReplayDice`] shared by the Fields side and the Combat stub.
pub type Shared<'case> = Rc<RefCell<ReplayDice<'case>>>;

/// A `Dice` over a shared `ReplayDice`, so the Combat stub can read the same case.
pub struct SharedDice<'case>(pub Shared<'case>);

impl Dice for SharedDice<'_> {
    fn rng(&mut self, lo: i32, hi: i32) -> i32 {
        self.0.borrow_mut().rng(lo, hi)
    }
    fn rng_float(&mut self, lo: f64, hi: f64) -> f64 {
        self.0.borrow_mut().rng_float(lo, hi)
    }
    fn one_in(&mut self, chance: i32) -> bool {
        self.0.borrow_mut().one_in(chance)
    }
    fn x_in_y(&mut self, chances: f64, out_of: f64) -> bool {
        self.0.borrow_mut().x_in_y(chances, out_of)
    }
    fn dice(&mut self, number: i32, sides: i32) -> i32 {
        self.0.borrow_mut().dice(number, sides)
    }
    fn roll_remainder(&mut self, value: f64) -> i32 {
        self.0.borrow_mut().roll_remainder(value)
    }
    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        self.0.borrow_mut().foreign(name)
    }
    fn begin_unit(&mut self, unit: &dyn std::fmt::Display) {
        self.0.borrow_mut().begin_unit(unit);
    }
}

/// The stub Creature a creature case's recorded definition describes, at `position`.
pub fn stub_from_definition(definition: &Value, position: Tripoint) -> StubCreature {
    let flag = |key: &str| {
        definition
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    StubCreature {
        position,
        monster: flag("monster"),
        flies: flag("flies"),
        digs: flag("digs"),
        digging: flag("digging"),
        armor: definition
            .get("armor_heat_torso")
            .and_then(Value::as_i64)
            .and_then(|armor| i32::try_from(armor).ok())
            .unwrap_or(0),
        tags: definition
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|tag| tag.as_str().map(str::to_owned))
            .collect(),
        ..Default::default()
    }
}

/// The Combat Port answered from a creature case.
pub struct ReplayCombat<'case, 'types> {
    /// The recording stub that holds the creatures and answers the queries.
    pub inner: RecordingCombat,
    /// The case's replay, shared with the Fields side.
    pub dice: Shared<'case>,
    /// The field types, to name a field in an immunity tag.
    pub types: &'types FieldTypes,
    /// Sum of the moves taken from the creature.
    pub moves: i32,
    /// Sum of the damage applied.
    pub applied: i32,
    /// Damage was dealt or an effect added: hp then also changes on the
    /// Combat side (armour, effects that act when added).
    pub dealt: bool,
    /// Absolute tile of the layout's (0, 0), to place a teleported creature.
    pub origin: Tripoint,
}

impl ReplayCombat<'_, '_> {
    fn call(&self, name: &str) -> ForeignCall {
        let Some(call) = self.dice.borrow_mut().foreign(name) else {
            panic!("replay mismatch: no recorded call {name}");
        };
        call
    }
}

fn check(what: &str, got: &str, want: &str) {
    assert!(got == want, "replay mismatch: Rust {what} {got}, BN {want}");
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the recorder writes tile coordinates as exact numbers"
)]
fn coordinate(value: f64) -> i32 {
    value as i32
}

impl Combat for ReplayCombat<'_, '_> {
    fn is_monster(&self, creature: CreatureId) -> bool {
        self.inner.is_monster(creature)
    }
    fn is_character(&self, creature: CreatureId) -> bool {
        self.inner.is_character(creature)
    }
    fn is_avatar(&self, creature: CreatureId) -> bool {
        self.inner.is_avatar(creature)
    }
    fn position(&self, creature: CreatureId) -> Tripoint {
        self.inner.position(creature)
    }
    fn in_vehicle(&self, creature: CreatureId) -> bool {
        self.inner.in_vehicle(creature)
    }
    fn has_trait(&self, creature: CreatureId, trait_id: &TraitId) -> bool {
        self.inner.has_trait(creature, trait_id)
    }
    fn has_active_bionic(&self, creature: CreatureId, bionic: &BionicId) -> bool {
        self.inner.has_active_bionic(creature, bionic)
    }
    fn is_wearing(&self, creature: CreatureId, itype: &str) -> bool {
        self.inner.is_wearing(creature, itype)
    }
    fn worn_with_flag(&self, creature: CreatureId, flag: &str) -> bool {
        self.inner.worn_with_flag(creature, flag)
    }
    fn is_on_ground(&self, creature: CreatureId) -> bool {
        self.inner.is_on_ground(creature)
    }
    fn has_two_arms(&self, creature: CreatureId) -> bool {
        self.inner.has_two_arms(creature)
    }
    fn is_electricity_immune(&self, creature: CreatureId) -> bool {
        self.inner.is_electricity_immune(creature)
    }
    fn is_underwater(&self, creature: CreatureId) -> bool {
        self.inner.is_underwater(creature)
    }
    fn get_armor_type(
        &self,
        creature: CreatureId,
        damage_type: DamageType,
        body_part: &BodyPartId,
    ) -> i32 {
        assert!(
            damage_type == DamageType::Heat && body_part.0 == "torso",
            "creature_def records heat/torso armour only"
        );
        self.inner.get_armor_type(creature, damage_type, body_part)
    }
    fn get_armor_cut(&self, creature: CreatureId, body_part: &BodyPartId) -> i32 {
        self.inner.get_armor_cut(creature, body_part)
    }
    fn get_env_resist(&self, creature: CreatureId, body_part: &BodyPartId) -> i32 {
        self.inner.get_env_resist(creature, body_part)
    }
    fn worn_coverage(&self, creature: CreatureId, body_part: &BodyPartId) -> i32 {
        self.inner.worn_coverage(creature, body_part)
    }
    fn get_highest_category(&self, creature: CreatureId) -> String {
        self.inner.get_highest_category(creature)
    }
    fn get_all_body_parts(&self, creature: CreatureId) -> Vec<BodyPartId> {
        self.inner.get_all_body_parts(creature)
    }
    fn get_random_body_part(&mut self, _creature: CreatureId, _dice: &mut dyn Dice) -> BodyPartId {
        panic!("get_random_body_part: player cases are not recorded")
    }
    fn is_immune_field(&self, creature: CreatureId, field_type: FieldTypeId) -> bool {
        self.inner.creatures.get(&creature).is_some_and(|creature| {
            creature.tags.contains(&format!(
                "immune_field:{}",
                self.types.string_id(field_type)
            ))
        })
    }
    fn is_immune_effect(&self, creature: CreatureId, effect: &str) -> bool {
        self.inner.is_immune_effect(creature, effect)
    }
    fn digging(&self, creature: CreatureId) -> bool {
        self.inner.digging(creature)
    }
    fn digs(&self, creature: CreatureId) -> bool {
        self.inner.digs(creature)
    }
    fn flies(&self, creature: CreatureId) -> bool {
        self.inner.flies(creature)
    }
    fn has_monster_flag(&self, creature: CreatureId, flag: &str) -> bool {
        self.inner.has_monster_flag(creature, flag)
    }
    fn made_of(&self, creature: CreatureId, material: &str) -> bool {
        assert_eq!(material, "veggy", "creature_def records mat:veggy only");
        self.inner.made_of(creature, material)
    }
    fn made_of_liquid(&self, creature: CreatureId) -> bool {
        self.inner.made_of_liquid(creature)
    }
    fn made_of_any(&self, creature: CreatureId, group: MaterialGroup) -> bool {
        self.inner.made_of_any(creature, group)
    }
    fn in_species(&self, creature: CreatureId, species: &str) -> bool {
        self.inner.in_species(creature, species)
    }

    fn deal_damage(
        &mut self,
        creature: CreatureId,
        body_part: &BodyPartId,
        damage_type: DamageType,
        amount: i32,
        dice: &mut dyn Dice,
    ) -> i32 {
        self.dealt = true;
        let _ = dice;
        self.dice.borrow_mut().skip_foreign_draws();
        self.inner.deal_damage(
            creature,
            body_part,
            damage_type,
            amount,
            &mut dice::BaselineDice::new(dice::SplitMix64(0)),
        )
    }
    fn apply_damage(&mut self, creature: CreatureId, body_part: &BodyPartId, amount: i32) {
        self.applied += amount;
        self.inner.apply_damage(creature, body_part, amount);
    }
    fn hurtall(&mut self, creature: CreatureId, amount: i32) {
        self.inner.hurtall(creature, amount);
    }
    fn add_effect(
        &mut self,
        creature: CreatureId,
        effect: &str,
        duration: Turns,
        body_part: Option<&BodyPartId>,
        intensity: i32,
    ) {
        self.dealt = true;
        self.inner
            .add_effect(creature, effect, duration, body_part, intensity);
        let call = self.call("Creature::add_effect");
        check(
            "add_effect",
            &format!("({effect}, {duration}, {intensity})"),
            &format!(
                "({}, {}, {})",
                call.string_argument("eff"),
                call.arg("dur"),
                call.arg("intensity")
            ),
        );
    }
    fn add_env_effect(
        &mut self,
        creature: CreatureId,
        effect: &str,
        vector: &BodyPartId,
        strength: i32,
        duration: Turns,
        body_part: Option<&BodyPartId>,
        intensity: i32,
        dice: &mut dyn Dice,
    ) -> bool {
        self.inner.add_env_effect(
            creature, effect, vector, strength, duration, body_part, intensity, dice,
        );
        let call = self.call("Creature::add_env_effect");
        check(
            "add_env_effect",
            &format!("({effect}, {}, {strength}, {duration})", vector.0),
            &format!(
                "({}, {}, {}, {})",
                call.string_argument("eff"),
                call.string_argument("vector"),
                call.arg("strength"),
                call.arg("dur")
            ),
        );
        call.ret("r") != 0.0
    }
    fn irradiate(&mut self, _creature: CreatureId, _rads: f32, _dice: &mut dyn Dice) -> bool {
        panic!("irradiate: player cases are not recorded")
    }
    fn mod_pain(&mut self, creature: CreatureId, amount: i32) {
        self.inner.mod_pain(creature, amount);
    }
    fn mod_moves(&mut self, creature: CreatureId, amount: i32) {
        self.moves += amount;
        self.inner.mod_moves(creature, amount);
    }
    fn check_dead_state(&mut self, creature: CreatureId) {
        self.inner.check_dead_state(creature);
        self.call("Creature::check_dead_state");
    }
    fn teleport(&mut self, creature: CreatureId, dice: &mut dyn Dice) {
        self.inner.teleport(creature, dice);
        let call = self.call("teleport::teleport");
        let landed = self
            .origin
            .offset(coordinate(call.ret("x")), coordinate(call.ret("y")));
        if let Some(creature) = self.inner.creatures.get_mut(&creature) {
            creature.position = landed;
        }
    }
    fn make_fungus(&mut self, creature: CreatureId) -> bool {
        self.inner.make_fungus(creature);
        self.call("monster::make_fungus").ret("r") != 0.0
    }
    fn message(
        &mut self,
        creature: Option<CreatureId>,
        kind: MessageType,
        player: &str,
        npc: Option<&str>,
    ) {
        self.inner.message(creature, kind, player, npc);
    }
}
