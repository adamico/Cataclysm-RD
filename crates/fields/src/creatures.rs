use crate::content::{
    BionicId, BodyPartId, FieldEffect, FieldTypeId, MINUTES, MessageType, SECONDS, TraitId,
};
use crate::field::FieldEntry;
use crate::map_context::MapContext;
use crate::ports::{Combat, CreatureId, DamageType, MaterialGroup};
use crate::replay_unit::{CreatureUnit, ReplayUnit};
use crate::storage::SubmapTile;
use std::borrow::Cow;
use std::ops::ControlFlow;

const RM13_ARMOR_ON: &str = "rm13_armor_on";
const BIO_HEATSINK: BionicId = BionicId(Cow::Borrowed("bio_heatsink"));

const WEB_WALKER: TraitId = TraitId(Cow::Borrowed("WEB_WALKER"));
const ACID_PROOF: TraitId = TraitId(Cow::Borrowed("ACIDPROOF"));
const MYCUS_IDENTITY: TraitId = TraitId(Cow::Borrowed("M_IMMUNE"));
const ELECTRORECEPTORS: TraitId = TraitId(Cow::Borrowed("ELECTRORECEPTORS"));
const MYCUS_FIREPROOFING: TraitId = TraitId(Cow::Borrowed("M_SKIN2"));
const MYCOGENESIS: TraitId = TraitId(Cow::Borrowed("M_SKIN3"));
const MYCUS_THRESHOLD: TraitId = TraitId(Cow::Borrowed("THRESH_MYCUS"));
const MARLOSS_THRESHOLD: TraitId = TraitId(Cow::Borrowed("THRESH_MARLOSS"));

const NO_BODY_PART: BodyPartId = BodyPartId(Cow::Borrowed(""));
const TORSO: BodyPartId = BodyPartId(Cow::Borrowed("torso"));
const HEAD: BodyPartId = BodyPartId(Cow::Borrowed("head"));
const EYES: BodyPartId = BodyPartId(Cow::Borrowed("eyes"));
const MOUTH: BodyPartId = BodyPartId(Cow::Borrowed("mouth"));
const LEFT_ARM: BodyPartId = BodyPartId(Cow::Borrowed("arm_l"));
const RIGHT_ARM: BodyPartId = BodyPartId(Cow::Borrowed("arm_r"));
const LEFT_HAND: BodyPartId = BodyPartId(Cow::Borrowed("hand_l"));
const RIGHT_HAND: BodyPartId = BodyPartId(Cow::Borrowed("hand_r"));
const LEFT_LEG: BodyPartId = BodyPartId(Cow::Borrowed("leg_l"));
const RIGHT_LEG: BodyPartId = BodyPartId(Cow::Borrowed("leg_r"));
const LEFT_FOOT: BodyPartId = BodyPartId(Cow::Borrowed("foot_l"));
const RIGHT_FOOT: BodyPartId = BodyPartId(Cow::Borrowed("foot_r"));

const FEET: [BodyPartId; 2] = [LEFT_FOOT, RIGHT_FOOT];
const LIMBS_AND_TORSO: [BodyPartId; 5] = [LEFT_LEG, RIGHT_LEG, LEFT_HAND, RIGHT_HAND, TORSO];
const ARMS_AND_HEAD: [BodyPartId; 3] = [LEFT_ARM, RIGHT_ARM, HEAD];
const HANDS_AND_ARMS: [BodyPartId; 4] = [LEFT_HAND, RIGHT_HAND, LEFT_ARM, RIGHT_ARM];
const FEET_AND_LEGS: [BodyPartId; 4] = [LEFT_FOOT, RIGHT_FOOT, LEFT_LEG, RIGHT_LEG];

const FLAME_BURST_BURNS: [(BodyPartId, i32, i32); 3] =
    [(LEFT_LEG, 2, 6), (RIGHT_LEG, 2, 6), (TORSO, 4, 9)];

struct FireMessage {
    burn: &'static str,
    npc_burn: &'static str,
    warning: &'static str,
}

const FIRE_MESSAGES: [FireMessage; 4] = [
    FireMessage {
        burn: "You burn your legs and feet!",
        npc_burn: "<npcname> burns their legs and feet!",
        warning: "You're standing in a fire!",
    },
    FireMessage {
        burn: "You're burning up!",
        npc_burn: "<npcname> is burning up!",
        warning: "You're waist-deep in a fire!",
    },
    FireMessage {
        burn: "You're set ablaze!",
        npc_burn: "<npcname> is set ablaze!",
        warning: "You're surrounded by raging fire!",
    },
    FireMessage {
        burn: "Your whole body is burning!",
        npc_burn: "<npcname>s whole body is burning!",
        warning: "You're lying in fire!",
    },
];

const LYING_IN_FIRE: usize = 3;

struct BurnTier {
    damage: (i32, i32),
    slowdown: Option<i32>,
    incendiary_fire: (i32, i32),
}

const BURN_TIERS: [BurnTier; 3] = [
    BurnTier {
        damage: (2, 6),
        slowdown: None,
        incendiary_fire: (0, 0),
    },
    BurnTier {
        damage: (6, 12),
        slowdown: Some(20),
        incendiary_fire: (8, 12),
    },
    BurnTier {
        damage: (10, 20),
        slowdown: Some(40),
        incendiary_fire: (12, 16),
    },
];

#[derive(Clone, Copy, Default)]
struct Shelter {
    in_vehicle: bool,
    inside_vehicle: bool,
    keeps_fields_off: bool,
}

impl MapContext<'_> {
    fn next_entry(&self, tile: SubmapTile, after: Option<FieldTypeId>) -> Option<FieldTypeId> {
        self.store.field(tile)?.next_type(after)
    }
    fn entry_on(&self, tile: SubmapTile, field_type: FieldTypeId) -> Option<&FieldEntry> {
        self.store.field(tile)?.entry(field_type)
    }
    fn entry_alive(&self, tile: SubmapTile, field_type: FieldTypeId) -> bool {
        self.entry_on(tile, field_type)
            .is_some_and(FieldEntry::is_alive)
    }
    fn entry_intensity(&self, tile: SubmapTile, field_type: FieldTypeId) -> i32 {
        self.entry_on(tile, field_type)
            .map_or(0, FieldEntry::intensity)
    }
    fn set_entry_intensity(&mut self, tile: SubmapTile, field_type: FieldTypeId, intensity: i32) {
        let types = self.types;
        if let Some(entry) = self
            .store
            .field_mut(tile)
            .and_then(|field| field.entry_mut(field_type))
        {
            entry.set_intensity(types, intensity);
        }
    }
    fn entry_copy(&self, tile: SubmapTile, field_type: FieldTypeId) -> FieldEntry {
        self.entry_on(tile, field_type).cloned().unwrap_or_default()
    }
    fn begin_creature_unit(&mut self, tile: SubmapTile, field_type: FieldTypeId) {
        self.dice.begin_unit(&CreatureUnit {
            entry: ReplayUnit::of_entry(self.types, tile, field_type, self.turn),
        });
    }

    fn tell(
        &mut self,
        character: CreatureId,
        message_type: MessageType,
        text: &str,
        npc_text: Option<&str>,
    ) {
        self.combat
            .message(Some(character), message_type, text, npc_text);
    }
    fn deal(
        &mut self,
        creature: CreatureId,
        body_part: &BodyPartId,
        damage_type: DamageType,
        amount: i32,
    ) -> i32 {
        self.combat
            .deal_damage(creature, body_part, damage_type, amount, self.dice)
    }
    fn add_environmental_effect(
        &mut self,
        creature: CreatureId,
        effect: &str,
        vector: &BodyPartId,
        strength: i32,
        duration: i32,
    ) -> bool {
        self.combat.add_env_effect(
            creature, effect, vector, strength, duration, None, 1, self.dice,
        )
    }
    fn slow_down(&mut self, creature: CreatureId, low: i32, high: i32) {
        let moves = self.dice.rng(low, high);
        self.combat.mod_moves(creature, -moves);
    }
    fn stun(&mut self, monster: CreatureId, low: i32, high: i32) {
        let duration = self.dice.rng(low, high);
        self.combat
            .add_effect(monster, "stunned", duration, None, 0);
    }
}

/// One pass of the fields over the **Creatures** in an area: for each
/// creature, in the order given, what the fields on its tile do to it.
///
/// A monster's or a character's own rules come first. Webs hold them, acid,
/// fire and electricity harm them, gases poison or blind them, sap and
/// sludge slow them, a rift teleports the player, and bees sting. A digging
/// monster, or one in a vehicle, is immune; a monster's damage from every
/// field adds up and lands at once, on the torso, unless a fire-proof
/// monster stands in fire. Then every effect the fields' Content gives at
/// their intensity, unless a vehicle shields the creature from it. Every
/// **Harm** and effect goes out through [`Combat`].
///
/// Every live entry on a creature's tile is a [`CreatureUnit`].
pub fn creatures_in_fields(context: &mut MapContext<'_>, creatures: &[CreatureId]) {
    for &creature in creatures {
        creature_in_field(context, creature);
    }
}

pub(crate) fn creature_in_field(context: &mut MapContext<'_>, creature: CreatureId) {
    let mut shelter = Shelter::default();
    if context.combat.is_monster(creature) {
        monster_in_field(context, creature);
    } else if context.combat.is_character(creature) {
        shelter = character_shelter(context, creature);
        if shelter.keeps_fields_off {
            return;
        }
        character_in_field(context, creature, shelter);
    }
    content_effects(context, creature, shelter);
}

fn walk_live_entries<'context>(
    context: &mut MapContext<'context>,
    here: SubmapTile,
    mut rule: impl FnMut(&mut MapContext<'context>, FieldTypeId) -> ControlFlow<()>,
) -> bool {
    let mut next = context.next_entry(here, None);
    while let Some(field_type) = next {
        if context.entry_alive(here, field_type) {
            context.begin_creature_unit(here, field_type);
            if rule(context, field_type).is_break() {
                return false;
            }
        }
        next = context.next_entry(here, Some(field_type));
    }
    true
}

fn character_shelter(context: &MapContext<'_>, character: CreatureId) -> Shelter {
    if !context.combat.in_vehicle(character) {
        return Shelter::default();
    }
    let part = context.map.vehicle_at(context.combat.position(character));
    Shelter {
        in_vehicle: true,
        inside_vehicle: part.is_some_and(|part| part.is_inside),
        keeps_fields_off: part.is_some_and(|part| part.nofields),
    }
}

fn content_effects(context: &mut MapContext<'_>, creature: CreatureId, shelter: Shelter) {
    let types = context.types;
    let Some(here) = context.tile(context.combat.position(creature)) else {
        return;
    };
    walk_live_entries(context, here, |context, field_type| {
        let entry = context.entry_copy(here, field_type);
        for effect in &entry.level(types).field_effects {
            content_effect(context, creature, field_type, effect, shelter);
        }
        ControlFlow::Continue(())
    });
}

fn shelter_shields_from(shelter: Shelter, effect: &FieldEffect) -> bool {
    (shelter.in_vehicle && effect.in_vehicle.immune)
        || (shelter.inside_vehicle && effect.inside_vehicle.immune)
        || (!shelter.inside_vehicle && effect.outside_vehicle.immune)
}

fn misses_its_chance(context: &mut MapContext<'_>, shelter: Shelter, effect: &FieldEffect) -> bool {
    (shelter.in_vehicle && !context.dice.one_in(effect.in_vehicle.chance))
        || (shelter.inside_vehicle && !context.dice.one_in(effect.inside_vehicle.chance))
        || (!shelter.inside_vehicle && !context.dice.one_in(effect.outside_vehicle.chance))
}

fn content_effect(
    context: &mut MapContext<'_>,
    creature: CreatureId,
    field_type: FieldTypeId,
    effect: &FieldEffect,
    shelter: Shelter,
) {
    if shelter_shields_from(shelter, effect) || misses_its_chance(context, shelter, effect) {
        return;
    }
    let duration = context.dice.rng(effect.min_duration, effect.max_duration);
    if context.combat.is_immune_field(creature, field_type)
        || context.combat.is_immune_effect(creature, &effect.id)
    {
        return;
    }
    let effect_added = if effect.is_environmental {
        let environmental_duration = context.dice.rng(effect.min_duration, effect.max_duration);
        context.add_environmental_effect(
            creature,
            &effect.id,
            effect.body_part.as_ref().unwrap_or(&NO_BODY_PART),
            effect.intensity,
            environmental_duration,
        )
    } else {
        context.combat.add_effect(
            creature,
            &effect.id,
            duration,
            effect.body_part.as_ref(),
            effect.intensity,
        );
        true
    };
    if effect_added {
        context.combat.message(
            Some(creature),
            effect.message_type,
            &effect.message,
            Some(&effect.message_npc),
        );
    }
}

fn character_in_field(context: &mut MapContext<'_>, character: CreatureId, shelter: Shelter) {
    let Some(here) = context.tile(context.combat.position(character)) else {
        return;
    };
    walk_live_entries(context, here, |context, field_type| {
        character_in_entry(context, character, here, field_type, shelter);
        ControlFlow::Continue(())
    });
}

fn character_in_entry(
    context: &mut MapContext<'_>,
    character: CreatureId,
    here: SubmapTile,
    field_type: FieldTypeId,
    shelter: Shelter,
) {
    let types = context.types;
    let known = &types.known;
    let intensity = context.entry_intensity(here, field_type);
    if field_type == known.web {
        if character_in_web(context, character, here, field_type, shelter).is_break() {
            return;
        }
    } else if field_type == known.acid {
        character_in_acid(context, character, intensity, shelter);
    } else if field_type == known.sap {
        if !shelter.in_vehicle {
            context.set_entry_intensity(here, field_type, intensity - 1);
        }
    } else if field_type == known.sludge {
        if !shelter.in_vehicle {
            context.tell(
                character,
                MessageType::Bad,
                "The sludge is thick and sticky.  You struggle to pull free.",
                None,
            );
            context.combat.mod_moves(character, -(intensity * 300));
            context.set_entry_intensity(here, field_type, 0);
        }
    } else if field_type == known.fire {
        character_in_fire(context, character, intensity, shelter);
    } else if field_type == known.tear_gas {
        character_in_tear_gas(context, character, intensity, shelter);
    } else if field_type == known.fungal_haze {
        character_in_fungal_haze(context, character, shelter);
    } else if field_type == known.dazzling {
        character_dazzled(context, character, intensity);
    }

    character_irradiated(context, character, here, field_type);

    if field_type == known.flame_burst {
        if !shelter.inside_vehicle {
            character_in_flame_burst(context, character);
        }
    } else if field_type == known.electricity {
        character_in_electricity(context, character, intensity);
    } else if field_type == known.fatigue {
        if !shelter.in_vehicle {
            character_in_rift(context, character, intensity);
        }
    } else if field_type == known.shock_vent || field_type == known.acid_vent {
        context.set_entry_intensity(here, field_type, 0);
    } else if field_type == known.bees {
        character_in_bees(context, character, intensity);
    } else if field_type == known.incendiary {
        character_in_incendiary(context, character, intensity);
    } else if field_type == known.fungicidal_gas || field_type == known.insecticidal_gas {
        character_in_pesticide(context, character, here, field_type, shelter);
    }
}

fn character_in_web(
    context: &mut MapContext<'_>,
    character: CreatureId,
    here: SubmapTile,
    web: FieldTypeId,
    shelter: Shelter,
) -> ControlFlow<()> {
    if shelter.in_vehicle {
        context.set_entry_intensity(here, web, 0);
        return ControlFlow::Break(());
    }
    if context.combat.has_trait(character, &WEB_WALKER) {
        return ControlFlow::Continue(());
    }
    let intensity = context.entry_intensity(here, web);
    context
        .combat
        .add_effect(character, "webbed", 1, None, intensity);
    context.set_entry_intensity(here, web, 0);
    ControlFlow::Break(())
}

fn corrode_body_part(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    body_part: &BodyPartId,
    scale: i32,
) -> i32 {
    let mut damage_dealt = 0;
    let damage = context.dice.rng(1, i32::midpoint(scale, intensity));
    if context
        .combat
        .get_armor_type(character, DamageType::Acid, body_part)
        < damage
    {
        damage_dealt = context.deal(character, body_part, DamageType::Acid, damage);
    }
    let duration = context.dice.rng(2, 1 + intensity);
    context.combat.add_env_effect(
        character,
        "corroding",
        body_part,
        2 + intensity,
        duration,
        Some(body_part),
        0,
        context.dice,
    );
    damage_dealt
}

fn corrode_body_parts(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    body_parts: &[BodyPartId],
    scale: i32,
) -> i32 {
    body_parts
        .iter()
        .map(|body_part| corrode_body_part(context, character, intensity, body_part, scale))
        .sum()
}

fn character_in_acid(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    shelter: Shelter,
) {
    if shelter.in_vehicle || context.combat.has_trait(character, &ACID_PROOF) {
        return;
    }
    let mut total_damage = corrode_body_parts(context, character, intensity, &FEET, 2);
    let on_ground = context.combat.is_on_ground(character);
    if on_ground {
        total_damage += corrode_body_parts(context, character, intensity, &LIMBS_AND_TORSO, 2);
        if (!context.combat.has_two_arms(character) && context.dice.one_in(4))
            || context.dice.one_in(2)
        {
            total_damage += corrode_body_parts(context, character, intensity, &ARMS_AND_HEAD, 1);
        }
    }
    match (total_damage > 0, on_ground) {
        (true, true) => context.tell(
            character,
            MessageType::Bad,
            "The acid burns your body!",
            Some("The acid burns <npcname>s body!"),
        ),
        (true, false) => context.tell(
            character,
            MessageType::Bad,
            "The acid burns your legs and feet!",
            Some("The acid burns <npcname>s legs and feet!"),
        ),
        (false, true) => context.tell(
            character,
            MessageType::Warning,
            "You're lying in a pool of acid",
            None,
        ),
        (false, false) => context.tell(
            character,
            MessageType::Warning,
            "You're standing in a pool of acid",
            None,
        ),
    }
    context.combat.check_dead_state(character);
}

fn heat_proof(combat: &dyn Combat, character: CreatureId) -> bool {
    combat.has_active_bionic(character, &BIO_HEATSINK)
        || combat.is_wearing(character, RM13_ARMOR_ON)
}

fn character_in_fire(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    shelter: Shelter,
) {
    if heat_proof(&*context.combat, character) {
        return;
    }
    let vehicle_cover = match (shelter.in_vehicle, shelter.inside_vehicle) {
        (false, _) => 0,
        (true, true) => 2,
        (true, false) => 1,
    };
    let felt_intensity = intensity - vehicle_cover;
    if felt_intensity < 1 {
        return;
    }
    let mut message_level = usize::try_from(felt_intensity - 1).unwrap_or_default();
    let mut parts_burned: Vec<BodyPartId> = Vec::new();
    if context.combat.is_on_ground(character) {
        message_level = LYING_IN_FIRE;
        parts_burned = context.combat.get_all_body_parts(character);
    } else {
        if felt_intensity == 3 {
            parts_burned.extend(HANDS_AND_ARMS);
        }
        if (2..=3).contains(&felt_intensity) {
            parts_burned.push(TORSO);
        }
        if (1..=3).contains(&felt_intensity) {
            parts_burned.extend(FEET_AND_LEGS);
        }
    }
    let mut total_damage = 0;
    for part in &parts_burned {
        let amount = context.dice.rng(felt_intensity, 3 * felt_intensity + 3);
        total_damage += context.deal(character, part, DamageType::Heat, amount);
    }
    let message = FIRE_MESSAGES.get(message_level);
    if total_damage > 0 {
        context.tell(
            character,
            MessageType::Bad,
            message.map_or("", |message| message.burn),
            message.map(|message| message.npc_burn),
        );
    } else {
        context.tell(
            character,
            MessageType::Warning,
            message.map_or("", |message| message.warning),
            None,
        );
    }
    context.combat.check_dead_state(character);
}

fn character_in_tear_gas(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    shelter: Shelter,
) {
    if (intensity > 1 || !context.dice.one_in(3))
        && (!shelter.inside_vehicle || context.dice.one_in(3))
    {
        context.add_environmental_effect(character, "teargas", &EYES, 5, 20 * SECONDS);
    }
    if intensity > 1 && (!shelter.inside_vehicle || context.dice.one_in(3)) {
        context.add_environmental_effect(character, "blind", &EYES, intensity * 2, 10 * SECONDS);
    }
}

fn character_in_fungal_haze(context: &mut MapContext<'_>, character: CreatureId, shelter: Shelter) {
    if context.combat.has_trait(character, &MYCUS_IDENTITY)
        || (shelter.inside_vehicle && !context.dice.one_in(4))
    {
        return;
    }
    for vector in [MOUTH, EYES] {
        context.add_environmental_effect(character, "fungus", &vector, 4, 10 * MINUTES);
    }
}

fn character_dazzled(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    let blindness = if intensity > 1 || context.dice.one_in(5) {
        10
    } else {
        2
    };
    context.add_environmental_effect(character, "blind", &EYES, blindness, blindness);
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline draws the radiation dose as an int and passes it as a float"
)]
fn character_irradiated(
    context: &mut MapContext<'_>,
    character: CreatureId,
    here: SubmapTile,
    field_type: FieldTypeId,
) {
    let types = context.types;
    let entry = context.entry_copy(here, field_type);
    let radiation_min = entry.extra_radiation_min(types);
    if radiation_min <= 0 {
        return;
    }
    let radiation_max = entry.extra_radiation_max(types);
    let dose = context
        .dice
        .rng(radiation_min + 1, radiation_max * (radiation_max + 1)) as f32;
    let radiation_proof = !context.combat.irradiate(character, dose, context.dice);
    if entry.radiation_hurt_damage_min(types) <= 0 || radiation_proof {
        return;
    }
    let message = &entry.level(types).radiation_hurt_message;
    context.tell(character, MessageType::Bad, message, None);
    let damage = context.dice.rng(
        entry.radiation_hurt_damage_min(types),
        entry.radiation_hurt_damage_max(types),
    );
    context.combat.hurtall(character, damage);
}

fn character_in_flame_burst(context: &mut MapContext<'_>, character: CreatureId) {
    if heat_proof(&*context.combat, character) {
        context.tell(
            character,
            MessageType::Neutral,
            "These flames do not burn you.",
            Some("Those flames do not burn <npcname>."),
        );
        return;
    }
    context.tell(
        character,
        MessageType::Bad,
        "You're torched by flames!",
        Some("<npcname> is torched by flames!"),
    );
    for (body_part, low, high) in FLAME_BURST_BURNS {
        let damage = context.dice.rng(low, high);
        context.deal(character, &body_part, DamageType::Heat, damage);
    }
    context.combat.check_dead_state(character);
}

fn character_in_electricity(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    if context.combat.is_electricity_immune(character) {
        return;
    }
    let mut total_damage = 0;
    for body_part in context.combat.get_all_body_parts(character) {
        let damage = context.dice.rng(1, intensity);
        total_damage += context.deal(character, &body_part, DamageType::Electric, damage);
    }
    if total_damage <= 0 {
        context.tell(
            character,
            MessageType::Neutral,
            "The electric cloud doesn't affect you.",
            Some("The electric cloud doesn't seem to affect <npcname>."),
        );
    } else if context.combat.has_trait(character, &ELECTRORECEPTORS) {
        context.tell(
            character,
            MessageType::Bad,
            "You're painfully electrocuted!",
            Some("<npcname> is shocked!"),
        );
        context.combat.mod_pain(character, total_damage / 2);
    } else {
        context.tell(
            character,
            MessageType::Bad,
            "You're shocked!",
            Some("<npcname> is shocked!"),
        );
    }
}

fn character_in_rift(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    if context.dice.rng(0, 2) < intensity && context.combat.is_avatar(character) {
        context
            .combat
            .message(None, MessageType::Bad, "You're violently teleported!", None);
        context.combat.hurtall(character, intensity);
        context.combat.teleport(character, context.dice);
    }
}

fn character_in_bees(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    if context.combat.is_underwater(character) {
        return;
    }
    let mut stings = 0;
    while stings < context.dice.rng(1, 7) {
        bee_sting(context, character, intensity);
        stings += 1;
    }
}

fn bee_sting(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    let body_part = context.combat.get_random_body_part(character, context.dice);
    let coverage = context.combat.worn_coverage(character, &body_part);
    let gets_through = context.combat.get_armor_cut(character, &body_part) <= 1
        || (coverage < 100 && context.dice.x_in_y(f64::from(100 - coverage), 100.0));
    if gets_through
        && context.add_environmental_effect(character, "stung", &body_part, intensity, 9 * MINUTES)
    {
        let text = format!("The bees sting you in {}!", body_part.0);
        context.tell(character, MessageType::Bad, &text, None);
    }
}

fn character_in_incendiary(context: &mut MapContext<'_>, character: CreatureId, intensity: i32) {
    if context.combat.has_trait(character, &MYCUS_FIREPROOFING)
        || context.combat.has_trait(character, &MYCOGENESIS)
        || intensity == 1
    {
        context.tell(
            character,
            MessageType::Bad,
            "The incendiary burns you!",
            Some("The incendiary burns <npcname>!"),
        );
        let damage = context.dice.rng(1, 3);
        context.combat.hurtall(character, damage);
    } else {
        context.tell(
            character,
            MessageType::Bad,
            "The incendiary melts into your skin!",
            Some("The incendiary melts into <npcname>s skin!"),
        );
        context
            .combat
            .add_effect(character, "onfire", 8, Some(&TORSO), 0);
        let damage = context.dice.rng(2, 6);
        context.combat.hurtall(character, damage);
    }
}

fn gas_proof(combat: &dyn Combat, character: CreatureId) -> bool {
    combat.worn_with_flag(character, "GAS_PROOF")
        && combat.get_env_resist(character, &MOUTH) >= 15
        && combat.get_env_resist(character, &EYES) >= 15
}

fn pesticide_burns(combat: &dyn Combat, character: CreatureId, insecticide: bool) -> bool {
    combat.has_trait(character, &MYCUS_THRESHOLD)
        || combat.has_trait(character, &MARLOSS_THRESHOLD)
        || (insecticide && {
            let category = combat.get_highest_category(character);
            category == "INSECT" || category == "SPIDER"
        })
}

fn character_in_pesticide(
    context: &mut MapContext<'_>,
    character: CreatureId,
    here: SubmapTile,
    pesticide: FieldTypeId,
    shelter: Shelter,
) {
    if shelter.inside_vehicle || gas_proof(&*context.combat, character) {
        return;
    }
    let types = context.types;
    let intensity = context.entry_intensity(here, pesticide);
    let poison_duration = intensity * 10 * SECONDS;
    let mut inhaled =
        context.add_environmental_effect(character, "poison", &MOUTH, 5, poison_duration);
    let insecticide = pesticide == types.known.insecticidal_gas;
    if pesticide_burns(&*context.combat, character, insecticide) {
        inhaled |=
            context.add_environmental_effect(character, "badpoison", &MOUTH, 5, poison_duration);
        let damage = context.dice.rng(intensity, intensity * 2);
        context.combat.hurtall(character, damage);
        let text = format!(
            "The {} burns your skin.",
            context.entry_copy(here, pesticide).name(types)
        );
        context.tell(character, MessageType::Bad, &text, None);
    }
    if inhaled {
        let text = format!(
            "The {} makes you feel sick.",
            context.entry_copy(here, pesticide).name(types)
        );
        context.tell(character, MessageType::Bad, &text, None);
    }
}

fn fire_material_bonus(
    combat: &dyn Combat,
    monster: CreatureId,
    flammable: i32,
    flame_resistant: i32,
) -> i32 {
    let mut damage = 0;
    if combat.made_of_any(monster, MaterialGroup::Flesh) {
        damage += 3;
    }
    if combat.made_of(monster, "veggy") {
        damage += 12;
    }
    if combat.made_of_liquid(monster) || combat.made_of_any(monster, MaterialGroup::Flammable) {
        damage += flammable;
    }
    if combat.made_of_any(monster, MaterialGroup::Flameres) {
        damage += flame_resistant;
    }
    damage
}

fn fire_immune(combat: &dyn Combat, monster: CreatureId) -> bool {
    combat.has_monster_flag(monster, "FIREPROOF") || combat.has_monster_flag(monster, "FIREY")
}

fn breathes(combat: &dyn Combat, monster: CreatureId) -> bool {
    !combat.has_monster_flag(monster, "NO_BREATHE")
}

fn breathes_and_is_organic(combat: &dyn Combat, monster: CreatureId) -> bool {
    combat.made_of_any(monster, MaterialGroup::FleshNVeg) && breathes(combat, monster)
}

fn burn_tier(intensity: i32) -> Option<&'static BurnTier> {
    BURN_TIERS.get(usize::try_from(intensity - 1).ok()?)
}

fn monster_in_field(context: &mut MapContext<'_>, monster: CreatureId) {
    if context.combat.digging(monster) {
        return;
    }
    let position = context.combat.position(monster);
    if context.map.vehicle_at(position).is_some() {
        return;
    }
    let Some(here) = context.tile(position) else {
        return;
    };
    let mut damage = 0;
    let walked_every_entry = walk_live_entries(context, here, |context, field_type| {
        monster_in_entry(context, monster, here, field_type, &mut damage)
    });
    if walked_every_entry && damage > 0 {
        context.combat.apply_damage(monster, &TORSO, damage);
        context.combat.check_dead_state(monster);
    }
}

fn monster_in_entry(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    here: SubmapTile,
    field_type: FieldTypeId,
    damage: &mut i32,
) -> ControlFlow<()> {
    let types = context.types;
    let known = &types.known;
    let intensity = context.entry_intensity(here, field_type);
    let combat = &*context.combat;
    if field_type == known.web {
        if !combat.has_monster_flag(monster, "WEBWALK") {
            context
                .combat
                .add_effect(monster, "webbed", 1, None, intensity);
            context.set_entry_intensity(here, field_type, 0);
        }
    } else if field_type == known.acid {
        if !combat.flies(monster) {
            monster_in_acid(context, monster, intensity);
        }
    } else if field_type == known.sap {
        context.combat.mod_moves(monster, -(intensity * 5));
        context.set_entry_intensity(here, field_type, intensity - 1);
    } else if field_type == known.sludge {
        if !combat.digs(monster)
            && !combat.flies(monster)
            && !combat.has_monster_flag(monster, "SLUDGEPROOF")
        {
            context.combat.mod_moves(monster, -(intensity * 300));
            context.set_entry_intensity(here, field_type, 0);
        }
    } else if field_type == known.fire {
        return monster_in_fire(context, monster, intensity, damage);
    } else if field_type == known.smoke {
        if breathes(combat, monster) {
            monster_in_smoke(context, monster, intensity);
        }
    } else if field_type == known.tear_gas {
        if breathes_and_is_organic(combat, monster) {
            monster_in_tear_gas(context, monster, intensity, damage);
        }
    } else if field_type == known.relax_gas {
        if breathes_and_is_organic(combat, monster) {
            context.stun(monster, intensity * 4, intensity * 8);
        }
    } else if field_type == known.dazzling {
        if combat.has_monster_flag(monster, "SEES")
            && !combat.has_monster_flag(monster, "ELECTRONIC")
        {
            monster_dazzled(context, monster, intensity);
        }
    } else if field_type == known.toxic_gas {
        if breathes(combat, monster) {
            *damage += intensity;
            context.combat.mod_moves(monster, -intensity);
        }
    } else if field_type == known.nuke_gas {
        if breathes(combat, monster) {
            monster_in_nuke_gas(context, monster, intensity, damage);
        }
    } else if field_type == known.flame_burst {
        return monster_in_flame_burst(context, monster, damage);
    } else if field_type == known.electricity {
        let shock = context.dice.rng(1, intensity * 3);
        context.deal(monster, &TORSO, DamageType::Electric, shock);
    } else if field_type == known.fatigue {
        if context.dice.rng(0, 2) < intensity {
            *damage += intensity;
            context.combat.teleport(monster, context.dice);
        }
    } else if field_type == known.incendiary {
        return monster_in_incendiary(context, monster, intensity, damage);
    } else if field_type == known.fungal_haze {
        monster_in_fungal_haze(context, monster, intensity, damage);
    } else if field_type == known.fungicidal_gas {
        if combat.in_species(monster, "FUNGUS") {
            monster_in_pesticide(context, monster, intensity, damage);
        }
    } else if field_type == known.insecticidal_gas
        && (combat.in_species(monster, "INSECT") || combat.in_species(monster, "SPIDER"))
    {
        monster_in_pesticide(context, monster, intensity, damage);
    }
    ControlFlow::Continue(())
}

fn monster_in_acid(context: &mut MapContext<'_>, monster: CreatureId, intensity: i32) {
    let acid_damage = context.dice.rng(intensity, intensity * 3);
    context.deal(monster, &TORSO, DamageType::Acid, acid_damage);
    context.combat.check_dead_state(monster);
    if acid_damage > 0 {
        let duration = context.dice.rng(acid_damage / 2, acid_damage * 2);
        context
            .combat
            .add_effect(monster, "corroding", duration, None, 0);
    }
}

fn set_ablaze(context: &mut MapContext<'_>, monster: CreatureId, low: i32, high: i32) {
    let duration = context.dice.rng(low, high);
    context
        .combat
        .add_effect(monster, "onfire", duration, None, 0);
}

fn monster_in_fire(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) -> ControlFlow<()> {
    if fire_immune(&*context.combat, monster) {
        return ControlFlow::Break(());
    }
    *damage += fire_material_bonus(&*context.combat, monster, 20, -20);
    let flies = context.combat.flies(monster);
    if flies {
        *damage -= 15;
    }
    *damage -= context
        .combat
        .get_armor_type(monster, DamageType::Heat, &TORSO);
    let Some(tier) = burn_tier(intensity) else {
        return ControlFlow::Continue(());
    };
    *damage += context.dice.rng(tier.damage.0, tier.damage.1);
    if let Some(slowdown) = tier.slowdown
        && (!flies || (intensity == 3 && context.dice.one_in(3)))
    {
        context.combat.mod_moves(monster, -slowdown);
        if *damage > 0 {
            set_ablaze(context, monster, *damage / 2, *damage * 2);
        }
    }
    ControlFlow::Continue(())
}

fn monster_in_smoke(context: &mut MapContext<'_>, monster: CreatureId, intensity: i32) {
    if intensity == 3 {
        context.slow_down(monster, 10, 20);
    }
    if context.combat.made_of(monster, "veggy") {
        context.slow_down(monster, 1, intensity * 12);
    }
}

fn monster_in_tear_gas(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) {
    match intensity {
        3 => {
            context.stun(monster, MINUTES, 2 * MINUTES);
            *damage += context.dice.rng(4, 10);
        }
        2 => {
            context.stun(monster, 5, 10);
            *damage += context.dice.rng(2, 5);
        }
        _ => context.stun(monster, 1, 5),
    }
    if context.combat.made_of(monster, "veggy") {
        context.slow_down(monster, intensity * 5, intensity * 12);
        *damage += intensity * context.dice.rng(8, 14);
    }
    if context.combat.has_monster_flag(monster, "SEES") {
        context
            .combat
            .add_effect(monster, "blind", intensity * 8, None, 0);
    }
}

fn monster_dazzled(context: &mut MapContext<'_>, monster: CreatureId, intensity: i32) {
    context
        .combat
        .add_effect(monster, "blind", intensity * 12, None, 0);
    let stun = intensity * context.dice.rng(5, 12);
    context.combat.add_effect(monster, "stunned", stun, None, 0);
}

fn monster_in_nuke_gas(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) {
    let (slowdown, harm) = match intensity {
        3 => ((60, 120), (30, 50)),
        2 => ((20, 50), (10, 25)),
        _ => ((0, 15), (0, 12)),
    };
    context.slow_down(monster, slowdown.0, slowdown.1);
    *damage += context.dice.rng(harm.0, harm.1);
    if context.combat.made_of(monster, "veggy") {
        context.slow_down(monster, intensity * 5, intensity * 12);
        *damage *= intensity;
    }
}

fn monster_in_flame_burst(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    damage: &mut i32,
) -> ControlFlow<()> {
    if fire_immune(&*context.combat, monster) {
        return ControlFlow::Break(());
    }
    *damage += fire_material_bonus(&*context.combat, monster, 50, -25);
    *damage += context.dice.rng(0, 8);
    context.combat.mod_moves(monster, -20);
    ControlFlow::Continue(())
}

fn monster_in_incendiary(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) -> ControlFlow<()> {
    if fire_immune(&*context.combat, monster) {
        return ControlFlow::Break(());
    }
    *damage += fire_material_bonus(&*context.combat, monster, 20, -5);
    let Some(tier) = burn_tier(intensity) else {
        return ControlFlow::Continue(());
    };
    let catches_fire = !(context.combat.made_of_liquid(monster)
        || context.combat.made_of_any(monster, MaterialGroup::Flameres));
    *damage += context.dice.rng(tier.damage.0, tier.damage.1);
    if let Some(slowdown) = tier.slowdown {
        context.combat.mod_moves(monster, -slowdown);
        if catches_fire {
            set_ablaze(
                context,
                monster,
                tier.incendiary_fire.0,
                tier.incendiary_fire.1,
            );
        }
    }
    ControlFlow::Continue(())
}

fn monster_in_fungal_haze(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) {
    if context.combat.in_species(monster, "FUNGUS")
        || !breathes(&*context.combat, monster)
        || context.combat.make_fungus(monster)
    {
        return;
    }
    context.slow_down(monster, 10 * intensity, 30 * intensity);
    *damage += context.dice.rng(0, 10 * intensity);
}

fn monster_in_pesticide(
    context: &mut MapContext<'_>,
    monster: CreatureId,
    intensity: i32,
    damage: &mut i32,
) {
    context.slow_down(monster, 10 * intensity, 30 * intensity);
    *damage += context.dice.rng(4, 7 * intensity);
}
