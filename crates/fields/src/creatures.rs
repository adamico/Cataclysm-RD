use crate::content::{FieldTypeId, MINUTES, SECONDS};
use crate::field::FieldEntry;
use crate::map_rules::MapContext;
use crate::ports::{Combat, CreatureId, DamageType, MaterialGroup, MessageType};
use crate::replay_unit::{CreatureUnit, ReplayUnit};
use crate::storage::{SubmapTile, Tripoint};

const ITYPE_RM13_ARMOR_ON: &str = "rm13_armor_on";
const BIO_HEATSINK: &str = "bio_heatsink";

const PLAYER_BURN_MESSAGE: [&str; 4] = [
    "You burn your legs and feet!",
    "You're burning up!",
    "You're set ablaze!",
    "Your whole body is burning!",
];
const NPC_BURN_MESSAGE: [&str; 4] = [
    "<npcname> burns their legs and feet!",
    "<npcname> is burning up!",
    "<npcname> is set ablaze!",
    "<npcname>s whole body is burning!",
];
const PLAYER_WARN_MESSAGE: [&str; 4] = [
    "You're standing in a fire!",
    "You're waist-deep in a fire!",
    "You're surrounded by raging fire!",
    "You're lying in fire!",
];

impl MapContext<'_> {
    fn creature_tile(&self, point: Tripoint) -> Option<SubmapTile> {
        let (submap, local) = point.split();
        self.store.fields(submap)?;
        Some(SubmapTile { submap, local })
    }
    fn next_entry(&self, tile: SubmapTile, after: Option<FieldTypeId>) -> Option<FieldTypeId> {
        self.store
            .fields(tile.submap)?
            .get(tile.local)
            .next_type(after)
    }
    fn entry_on(&self, tile: SubmapTile, field_type: FieldTypeId) -> Option<&FieldEntry> {
        self.store
            .fields(tile.submap)?
            .get(tile.local)
            .entry(field_type)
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
            .fields_mut(tile.submap)
            .and_then(|fields| fields.get_mut(tile.local).entry_mut(field_type))
        {
            entry.set_intensity(types, intensity);
        }
    }
    fn entry_copy(&self, tile: SubmapTile, field_type: FieldTypeId) -> FieldEntry {
        self.entry_on(tile, field_type).cloned().unwrap_or_default()
    }
    fn begin_creature_unit(&mut self, tile: SubmapTile, field_type: FieldTypeId) {
        self.dice.begin_unit(&CreatureUnit {
            entry: ReplayUnit {
                submap: tile.submap,
                tile: tile.local,
                field_type: self.types.str_id(field_type),
                turn: self.turn,
            },
        });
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

#[expect(
    clippy::manual_midpoint,
    reason = "the Baseline halves the int sum, rounding toward zero"
)]
fn burn_body_part(
    context: &mut MapContext<'_>,
    character: CreatureId,
    intensity: i32,
    body_part: &str,
    scale: i32,
) -> i32 {
    let mut total_damage = 0;
    let damage = context.dice.rng(1, (scale + intensity) / 2);
    if context
        .combat
        .get_armor_type(character, DamageType::Acid, body_part)
        < damage
    {
        total_damage += context.combat.deal_damage(
            character,
            body_part,
            DamageType::Acid,
            damage,
            context.dice,
        );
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
    total_damage
}

fn add_env_effect_plain(
    context: &mut MapContext<'_>,
    creature: CreatureId,
    effect: &str,
    vector: &str,
    strength: i32,
    duration: i32,
) -> bool {
    context.combat.add_env_effect(
        creature,
        effect,
        vector,
        strength,
        duration,
        None,
        1,
        context.dice,
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "carried rule by rule from the Baseline; split in the refactor pass"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline draws the radiation dose as an int and passes it as a float"
)]
fn player_in_field(context: &mut MapContext<'_>, character: CreatureId) {
    let known = context.types.known.clone();
    let types = context.types;
    let position = context.combat.pos(character);
    let Some(here) = context.creature_tile(position) else {
        return;
    };
    let mut inside = false;
    if context.combat.in_vehicle(character)
        && let Some(part) = context.map.vehicle_at(position)
    {
        inside = part.is_inside;
    }
    let in_vehicle = context.combat.in_vehicle(character);

    let mut next = context.next_entry(here, None);
    while let Some(ft) = next {
        'entry: {
            if !context.entry_alive(here, ft) {
                break 'entry;
            }
            context.begin_creature_unit(here, ft);
            if ft == known.web {
                if !context.combat.has_trait(character, "WEB_WALKER") && !in_vehicle {
                    let i = context.entry_intensity(here, ft);
                    context.combat.add_effect(character, "webbed", 1, None, i);
                    context.set_entry_intensity(here, ft, 0);
                    break 'entry;
                } else if in_vehicle {
                    context.set_entry_intensity(here, ft, 0);
                    break 'entry;
                }
            }
            if ft == known.acid && !in_vehicle && !context.combat.has_trait(character, "ACIDPROOF")
            {
                let i = context.entry_intensity(here, ft);
                let mut total_damage = 0;
                total_damage += burn_body_part(context, character, i, "foot_l", 2);
                total_damage += burn_body_part(context, character, i, "foot_r", 2);
                let on_ground = context.combat.is_on_ground(character);
                if on_ground {
                    for body_part in ["leg_l", "leg_r", "hand_l", "hand_r", "torso"] {
                        total_damage += burn_body_part(context, character, i, body_part, 2);
                    }
                    if (!context.combat.has_two_arms(character) && context.dice.one_in(4))
                        || context.dice.one_in(2)
                    {
                        for body_part in ["arm_l", "arm_r", "head"] {
                            total_damage += burn_body_part(context, character, i, body_part, 1);
                        }
                    }
                }
                if on_ground && total_damage > 0 {
                    context.combat.message(
                        Some(character),
                        MessageType::Bad,
                        "The acid burns your body!",
                        Some("The acid burns <npcname>s body!"),
                    );
                } else if total_damage > 0 {
                    context.combat.message(
                        Some(character),
                        MessageType::Bad,
                        "The acid burns your legs and feet!",
                        Some("The acid burns <npcname>s legs and feet!"),
                    );
                } else if on_ground {
                    context.combat.message(
                        Some(character),
                        MessageType::Warning,
                        "You're lying in a pool of acid",
                        None,
                    );
                } else {
                    context.combat.message(
                        Some(character),
                        MessageType::Warning,
                        "You're standing in a pool of acid",
                        None,
                    );
                }
                context.combat.check_dead_state(character);
            }
            if ft == known.sap && !in_vehicle {
                let i = context.entry_intensity(here, ft);
                context.set_entry_intensity(here, ft, i - 1);
            }
            if ft == known.sludge && !in_vehicle {
                context.combat.message(
                    Some(character),
                    MessageType::Bad,
                    "The sludge is thick and sticky.  You struggle to pull free.",
                    None,
                );
                let i = context.entry_intensity(here, ft);
                context.combat.mod_moves(character, -(i * 300));
                context.set_entry_intensity(here, ft, 0);
            }
            if ft == known.fire
                && !context.combat.has_active_bionic(character, BIO_HEATSINK)
                && !context.combat.is_wearing(character, ITYPE_RM13_ARMOR_ON)
            {
                let mut adjusted_intensity = context.entry_intensity(here, ft);
                if in_vehicle {
                    if inside {
                        adjusted_intensity -= 2;
                    } else {
                        adjusted_intensity -= 1;
                    }
                }
                if adjusted_intensity >= 1 {
                    let burn_min = adjusted_intensity;
                    let burn_max = 3 * adjusted_intensity + 3;
                    let mut parts_burned: Vec<String> = Vec::new();
                    let mut message_num =
                        usize::try_from(adjusted_intensity - 1).unwrap_or_default();
                    if context.combat.is_on_ground(character) {
                        message_num = 3;
                        parts_burned = context.combat.get_all_body_parts(character);
                    } else {
                        if adjusted_intensity == 3 {
                            parts_burned
                                .extend(["hand_l", "hand_r", "arm_l", "arm_r"].map(String::from));
                        }
                        if (2..=3).contains(&adjusted_intensity) {
                            parts_burned.push("torso".into());
                        }
                        if (1..=3).contains(&adjusted_intensity) {
                            parts_burned
                                .extend(["foot_l", "foot_r", "leg_l", "leg_r"].map(String::from));
                        }
                    }
                    let mut total_damage = 0;
                    for part in &parts_burned {
                        let amount = context.dice.rng(burn_min, burn_max);
                        total_damage += context.combat.deal_damage(
                            character,
                            part,
                            DamageType::Heat,
                            amount,
                            context.dice,
                        );
                    }
                    if total_damage > 0 {
                        context.combat.message(
                            Some(character),
                            MessageType::Bad,
                            PLAYER_BURN_MESSAGE
                                .get(message_num)
                                .copied()
                                .unwrap_or_default(),
                            NPC_BURN_MESSAGE.get(message_num).copied(),
                        );
                    } else {
                        context.combat.message(
                            Some(character),
                            MessageType::Warning,
                            PLAYER_WARN_MESSAGE
                                .get(message_num)
                                .copied()
                                .unwrap_or_default(),
                            None,
                        );
                    }
                    context.combat.check_dead_state(character);
                }
            }
            if ft == known.tear_gas {
                let i = context.entry_intensity(here, ft);
                if (i > 1 || !context.dice.one_in(3)) && (!inside || context.dice.one_in(3)) {
                    add_env_effect_plain(context, character, "teargas", "eyes", 5, 20 * SECONDS);
                }
                let i = context.entry_intensity(here, ft);
                if i > 1 && (!inside || context.dice.one_in(3)) {
                    add_env_effect_plain(context, character, "blind", "eyes", i * 2, 10 * SECONDS);
                }
            }
            if ft == known.fungal_haze
                && !context.combat.has_trait(character, "M_IMMUNE")
                && (!inside || context.dice.one_in(4))
            {
                context.combat.add_env_effect(
                    character,
                    "fungus",
                    "mouth",
                    4,
                    10 * MINUTES,
                    None,
                    1,
                    context.dice,
                );
                context.combat.add_env_effect(
                    character,
                    "fungus",
                    "eyes",
                    4,
                    10 * MINUTES,
                    None,
                    1,
                    context.dice,
                );
            }
            if ft == known.dazzling {
                if context.entry_intensity(here, ft) > 1 || context.dice.one_in(5) {
                    add_env_effect_plain(context, character, "blind", "eyes", 10, 10);
                } else {
                    add_env_effect_plain(context, character, "blind", "eyes", 2, 2);
                }
            }

            let cur = context.entry_copy(here, ft);
            if cur.extra_radiation_min(types) > 0 {
                let (rmin, rmax) = (
                    cur.extra_radiation_min(types),
                    cur.extra_radiation_max(types),
                );
                let rads = context.dice.rng(rmin + 1, rmax * (rmax + 1)) as f32;
                let radiation_proof = !context.combat.irradiate(character, rads, context.dice);
                if cur.radiation_hurt_damage_min(types) > 0 && !radiation_proof {
                    let message = types
                        .get(ft)
                        .level(cur.intensity() - 1)
                        .radiation_hurt_message
                        .clone();
                    context
                        .combat
                        .message(Some(character), MessageType::Bad, &message, None);
                    let damage = context.dice.rng(
                        cur.radiation_hurt_damage_min(types),
                        cur.radiation_hurt_damage_max(types),
                    );
                    context.combat.hurtall(character, damage);
                }
            }
            if ft == known.flame_burst && !inside {
                if !context.combat.has_active_bionic(character, BIO_HEATSINK)
                    && !context.combat.is_wearing(character, ITYPE_RM13_ARMOR_ON)
                {
                    context.combat.message(
                        Some(character),
                        MessageType::Bad,
                        "You're torched by flames!",
                        Some("<npcname> is torched by flames!"),
                    );
                    let left_leg = context.dice.rng(2, 6);
                    context.combat.deal_damage(
                        character,
                        "leg_l",
                        DamageType::Heat,
                        left_leg,
                        context.dice,
                    );
                    let right_leg = context.dice.rng(2, 6);
                    context.combat.deal_damage(
                        character,
                        "leg_r",
                        DamageType::Heat,
                        right_leg,
                        context.dice,
                    );
                    let torso = context.dice.rng(4, 9);
                    context.combat.deal_damage(
                        character,
                        "torso",
                        DamageType::Heat,
                        torso,
                        context.dice,
                    );
                    context.combat.check_dead_state(character);
                } else {
                    context.combat.message(
                        Some(character),
                        MessageType::Neutral,
                        "These flames do not burn you.",
                        Some("Those flames do not burn <npcname>."),
                    );
                }
            }
            if ft == known.electricity && !context.combat.is_electricity_immune(character) {
                let mut total_damage = 0;
                for body_part in context.combat.get_all_body_parts(character) {
                    let i = context.entry_intensity(here, ft);
                    let dmg = context.dice.rng(1, i);
                    total_damage += context.combat.deal_damage(
                        character,
                        &body_part,
                        DamageType::Electric,
                        dmg,
                        context.dice,
                    );
                }
                if total_damage > 0 {
                    if context.combat.has_trait(character, "ELECTRORECEPTORS") {
                        context.combat.message(
                            Some(character),
                            MessageType::Bad,
                            "You're painfully electrocuted!",
                            Some("<npcname> is shocked!"),
                        );
                        context.combat.mod_pain(character, total_damage / 2);
                    } else {
                        context.combat.message(
                            Some(character),
                            MessageType::Bad,
                            "You're shocked!",
                            Some("<npcname> is shocked!"),
                        );
                    }
                } else {
                    context.combat.message(
                        Some(character),
                        MessageType::Neutral,
                        "The electric cloud doesn't affect you.",
                        Some("The electric cloud doesn't seem to affect <npcname>."),
                    );
                }
            }
            if ft == known.fatigue && !in_vehicle {
                let i = context.entry_intensity(here, ft);
                if context.dice.rng(0, 2) < i && context.combat.is_avatar(character) {
                    context.combat.message(
                        None,
                        MessageType::Bad,
                        "You're violently teleported!",
                        None,
                    );
                    context.combat.hurtall(character, i);
                    context.combat.teleport(character, context.dice);
                }
            }
            if ft == known.shock_vent || ft == known.acid_vent {
                context.set_entry_intensity(here, ft, 0);
            }
            if ft == known.bees && !context.combat.is_underwater(character) {
                let intensity = context.entry_intensity(here, ft);
                let mut i = 0;
                while i < context.dice.rng(1, 7) {
                    let body_part = context.combat.get_random_body_part(character, context.dice);
                    let sum_cover = context.combat.worn_coverage(character, &body_part);
                    if (context.combat.get_armor_cut(character, &body_part) <= 1
                        || (sum_cover < 100
                            && context.dice.x_in_y(f64::from(100 - sum_cover), 100.0)))
                        && context.combat.add_env_effect(
                            character,
                            "stung",
                            &body_part,
                            intensity,
                            9 * MINUTES,
                            None,
                            1,
                            context.dice,
                        )
                    {
                        let text = format!("The bees sting you in {body_part}!");
                        context
                            .combat
                            .message(Some(character), MessageType::Bad, &text, None);
                    }
                    i += 1;
                }
            }
            if ft == known.incendiary {
                if context.combat.has_trait(character, "M_SKIN2")
                    || context.combat.has_trait(character, "M_SKIN3")
                    || context.entry_intensity(here, ft) == 1
                {
                    context.combat.message(
                        Some(character),
                        MessageType::Bad,
                        "The incendiary burns you!",
                        Some("The incendiary burns <npcname>!"),
                    );
                    let damage = context.dice.rng(1, 3);
                    context.combat.hurtall(character, damage);
                } else {
                    context.combat.message(
                        Some(character),
                        MessageType::Bad,
                        "The incendiary melts into your skin!",
                        Some("The incendiary melts into <npcname>s skin!"),
                    );
                    context
                        .combat
                        .add_effect(character, "onfire", 8, Some("torso"), 0);
                    let damage = context.dice.rng(2, 6);
                    context.combat.hurtall(character, damage);
                }
            }
            if (ft == known.fungicidal_gas || ft == known.insecticidal_gas)
                && !inside
                && !(context.combat.worn_with_flag(character, "GAS_PROOF")
                    && context.combat.get_env_resist(character, "mouth") >= 15
                    && context.combat.get_env_resist(character, "eyes") >= 15)
            {
                let intensity = context.entry_intensity(here, ft);
                let mut inhaled = add_env_effect_plain(
                    context,
                    character,
                    "poison",
                    "mouth",
                    5,
                    intensity * 10 * SECONDS,
                );
                if context.combat.has_trait(character, "THRESH_MYCUS")
                    || context.combat.has_trait(character, "THRESH_MARLOSS")
                    || (ft == known.insecticidal_gas && {
                        let category = context.combat.get_highest_category(character);
                        category == "INSECT" || category == "SPIDER"
                    })
                {
                    inhaled |= add_env_effect_plain(
                        context,
                        character,
                        "badpoison",
                        "mouth",
                        5,
                        intensity * 10 * SECONDS,
                    );
                    let damage = context.dice.rng(intensity, intensity * 2);
                    context.combat.hurtall(character, damage);
                    let text = format!(
                        "The {} burns your skin.",
                        context.entry_copy(here, ft).name(types)
                    );
                    context
                        .combat
                        .message(Some(character), MessageType::Bad, &text, None);
                }
                if inhaled {
                    let text = format!(
                        "The {} makes you feel sick.",
                        context.entry_copy(here, ft).name(types)
                    );
                    context
                        .combat
                        .message(Some(character), MessageType::Bad, &text, None);
                }
            }
        }
        next = context.next_entry(here, Some(ft));
    }
}

pub(crate) fn creature_in_field(context: &mut MapContext<'_>, critter: CreatureId) {
    let types = context.types;
    let mut in_vehicle = false;
    let mut inside_vehicle = false;
    if context.combat.is_monster(critter) {
        monster_in_field(context, critter);
    } else if context.combat.is_character(critter) {
        in_vehicle = context.combat.in_vehicle(critter);
        if in_vehicle && let Some(part) = context.map.vehicle_at(context.combat.pos(critter)) {
            if part.is_inside {
                inside_vehicle = true;
            }
            if part.nofields {
                return;
            }
        }
        player_in_field(context, critter);
    }

    let Some(here) = context.creature_tile(context.combat.pos(critter)) else {
        return;
    };
    let mut next = context.next_entry(here, None);
    while let Some(ty) = next {
        if context.entry_alive(here, ty) {
            context.begin_creature_unit(here, ty);
            let cur = context.entry_copy(here, ty);
            let effects = types
                .get(ty)
                .level(cur.intensity() - 1)
                .field_effects
                .clone();
            for effect in &effects {
                if in_vehicle && effect.immune_in_vehicle {
                    continue;
                }
                if inside_vehicle && effect.immune_inside_vehicle {
                    continue;
                }
                if !inside_vehicle && effect.immune_outside_vehicle {
                    continue;
                }
                if in_vehicle && !context.dice.one_in(effect.chance_in_vehicle) {
                    continue;
                }
                if inside_vehicle && !context.dice.one_in(effect.chance_inside_vehicle) {
                    continue;
                }
                if !inside_vehicle && !context.dice.one_in(effect.chance_outside_vehicle) {
                    continue;
                }
                let fx_duration = context.dice.rng(effect.min_duration, effect.max_duration);
                if context.combat.is_immune_field(critter, ty)
                    || context.combat.is_immune_effect(critter, &effect.id)
                {
                    continue;
                }
                let effect_added = if effect.is_environmental {
                    let vector = effect.body_part.as_deref().unwrap_or("");
                    let duration = context.dice.rng(effect.min_duration, effect.max_duration);
                    add_env_effect_plain(
                        context,
                        critter,
                        &effect.id,
                        vector,
                        effect.intensity,
                        duration,
                    )
                } else {
                    context.combat.add_effect(
                        critter,
                        &effect.id,
                        fx_duration,
                        effect.body_part.as_deref(),
                        effect.intensity,
                    );
                    true
                };
                if effect_added {
                    let ty = match effect.message_type.as_str() {
                        "good" => MessageType::Good,
                        "bad" => MessageType::Bad,
                        "mixed" => MessageType::Mixed,
                        "warning" => MessageType::Warning,
                        "info" => MessageType::Info,
                        _ => MessageType::Neutral,
                    };
                    context.combat.message(
                        Some(critter),
                        ty,
                        &effect.message,
                        Some(&effect.message_npc),
                    );
                }
            }
        }
        next = context.next_entry(here, Some(ty));
    }
}

fn fire_material_bonus(
    combat: &dyn Combat,
    monster: CreatureId,
    flammable: i32,
    flameres: i32,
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
        damage += flameres;
    }
    damage
}

#[expect(
    clippy::too_many_lines,
    reason = "carried rule by rule from the Baseline; split in the refactor pass"
)]
fn monster_in_field(context: &mut MapContext<'_>, monster: CreatureId) {
    let known = context.types.known.clone();
    if context.combat.digging(monster) {
        return;
    }
    let position = context.combat.pos(monster);
    if context.map.vehicle_at(position).is_some() {
        return;
    }
    let Some(here) = context.creature_tile(position) else {
        return;
    };

    let mut damage = 0;
    let mut next = context.next_entry(here, None);
    while let Some(ft) = next {
        if !context.entry_alive(here, ft) {
            next = context.next_entry(here, Some(ft));
            continue;
        }
        context.begin_creature_unit(here, ft);
        if ft == known.web && !context.combat.has_monster_flag(monster, "WEBWALK") {
            let i = context.entry_intensity(here, ft);
            context.combat.add_effect(monster, "webbed", 1, None, i);
            context.set_entry_intensity(here, ft, 0);
        }
        if ft == known.acid && !context.combat.flies(monster) {
            let i = context.entry_intensity(here, ft);
            let roll = context.dice.rng(i, i * 3);
            context
                .combat
                .deal_damage(monster, "torso", DamageType::Acid, roll, context.dice);
            context.combat.check_dead_state(monster);
            if roll > 0 {
                let duration = context.dice.rng(roll / 2, roll * 2);
                context
                    .combat
                    .add_effect(monster, "corroding", duration, None, 0);
            }
        }
        if ft == known.sap {
            let i = context.entry_intensity(here, ft);
            context.combat.mod_moves(monster, -(i * 5));
            context.set_entry_intensity(here, ft, i - 1);
        }
        if ft == known.sludge
            && !context.combat.digs(monster)
            && !context.combat.flies(monster)
            && !context.combat.has_monster_flag(monster, "SLUDGEPROOF")
        {
            let i = context.entry_intensity(here, ft);
            context.combat.mod_moves(monster, -(i * 300));
            context.set_entry_intensity(here, ft, 0);
        }
        if ft == known.fire {
            if context.combat.has_monster_flag(monster, "FIREPROOF")
                || context.combat.has_monster_flag(monster, "FIREY")
            {
                return;
            }
            damage += fire_material_bonus(&*context.combat, monster, 20, -20);
            if context.combat.flies(monster) {
                damage -= 15;
            }
            damage -= context
                .combat
                .get_armor_type(monster, DamageType::Heat, "torso");
            let i = context.entry_intensity(here, ft);
            if i == 1 {
                damage += context.dice.rng(2, 6);
            } else if i == 2 {
                damage += context.dice.rng(6, 12);
                if !context.combat.flies(monster) {
                    context.combat.mod_moves(monster, -20);
                    if damage > 0 {
                        let roll = context.dice.rng(damage / 2, damage * 2);
                        context.combat.add_effect(monster, "onfire", roll, None, 0);
                    }
                }
            } else if i == 3 {
                damage += context.dice.rng(10, 20);
                if !context.combat.flies(monster) || context.dice.one_in(3) {
                    context.combat.mod_moves(monster, -40);
                    if damage > 0 {
                        let roll = context.dice.rng(damage / 2, damage * 2);
                        context.combat.add_effect(monster, "onfire", roll, None, 0);
                    }
                }
            }
        }
        if ft == known.smoke && !context.combat.has_monster_flag(monster, "NO_BREATHE") {
            let i = context.entry_intensity(here, ft);
            if i == 3 {
                let moves = context.dice.rng(10, 20);
                context.combat.mod_moves(monster, -moves);
            }
            if context.combat.made_of(monster, "veggy") {
                let moves = context.dice.rng(1, i * 12);
                context.combat.mod_moves(monster, -moves);
            }
        }
        if ft == known.tear_gas
            && context
                .combat
                .made_of_any(monster, MaterialGroup::FleshNVeg)
            && !context.combat.has_monster_flag(monster, "NO_BREATHE")
        {
            let i = context.entry_intensity(here, ft);
            if i == 3 {
                let roll = context.dice.rng(MINUTES, 2 * MINUTES);
                context.combat.add_effect(monster, "stunned", roll, None, 0);
                damage += context.dice.rng(4, 10);
            } else if i == 2 {
                let roll = context.dice.rng(5, 10);
                context.combat.add_effect(monster, "stunned", roll, None, 0);
                damage += context.dice.rng(2, 5);
            } else {
                let roll = context.dice.rng(1, 5);
                context.combat.add_effect(monster, "stunned", roll, None, 0);
            }
            if context.combat.made_of(monster, "veggy") {
                let moves = context.dice.rng(i * 5, i * 12);
                context.combat.mod_moves(monster, -moves);
                damage += i * context.dice.rng(8, 14);
            }
            if context.combat.has_monster_flag(monster, "SEES") {
                context.combat.add_effect(monster, "blind", i * 8, None, 0);
            }
        }
        if ft == known.relax_gas
            && context
                .combat
                .made_of_any(monster, MaterialGroup::FleshNVeg)
            && !context.combat.has_monster_flag(monster, "NO_BREATHE")
        {
            let i = context.entry_intensity(here, ft);
            let roll = context.dice.rng(i * 4, i * 8);
            context.combat.add_effect(monster, "stunned", roll, None, 0);
        }
        if ft == known.dazzling
            && context.combat.has_monster_flag(monster, "SEES")
            && !context.combat.has_monster_flag(monster, "ELECTRONIC")
        {
            let i = context.entry_intensity(here, ft);
            context.combat.add_effect(monster, "blind", i * 12, None, 0);
            let roll = i * context.dice.rng(5, 12);
            context.combat.add_effect(monster, "stunned", roll, None, 0);
        }
        if ft == known.toxic_gas && !context.combat.has_monster_flag(monster, "NO_BREATHE") {
            let i = context.entry_intensity(here, ft);
            damage += i;
            context.combat.mod_moves(monster, -i);
        }
        if ft == known.nuke_gas && !context.combat.has_monster_flag(monster, "NO_BREATHE") {
            let i = context.entry_intensity(here, ft);
            if i == 3 {
                let moves = context.dice.rng(60, 120);
                context.combat.mod_moves(monster, -moves);
                damage += context.dice.rng(30, 50);
            } else if i == 2 {
                let moves = context.dice.rng(20, 50);
                context.combat.mod_moves(monster, -moves);
                damage += context.dice.rng(10, 25);
            } else {
                let moves = context.dice.rng(0, 15);
                context.combat.mod_moves(monster, -moves);
                damage += context.dice.rng(0, 12);
            }
            if context.combat.made_of(monster, "veggy") {
                let moves = context.dice.rng(i * 5, i * 12);
                context.combat.mod_moves(monster, -moves);
                damage *= i;
            }
        }
        if ft == known.flame_burst {
            if context.combat.has_monster_flag(monster, "FIREPROOF")
                || context.combat.has_monster_flag(monster, "FIREY")
            {
                return;
            }
            damage += fire_material_bonus(&*context.combat, monster, 50, -25);
            damage += context.dice.rng(0, 8);
            context.combat.mod_moves(monster, -20);
        }
        if ft == known.electricity {
            let i = context.entry_intensity(here, ft);
            let roll = context.dice.rng(1, i * 3);
            context
                .combat
                .deal_damage(monster, "torso", DamageType::Electric, roll, context.dice);
        }
        if ft == known.fatigue {
            let i = context.entry_intensity(here, ft);
            if context.dice.rng(0, 2) < i {
                damage += i;
                context.combat.teleport(monster, context.dice);
            }
        }
        if ft == known.incendiary {
            if context.combat.has_monster_flag(monster, "FIREPROOF")
                || context.combat.has_monster_flag(monster, "FIREY")
            {
                return;
            }
            damage += fire_material_bonus(&*context.combat, monster, 20, -5);
            let i = context.entry_intensity(here, ft);
            let no_onfire = context.combat.made_of_liquid(monster)
                || context.combat.made_of_any(monster, MaterialGroup::Flameres);
            if i == 1 {
                damage += context.dice.rng(2, 6);
            } else if i == 2 {
                damage += context.dice.rng(6, 12);
                context.combat.mod_moves(monster, -20);
                if !no_onfire {
                    let roll = context.dice.rng(8, 12);
                    context.combat.add_effect(monster, "onfire", roll, None, 0);
                }
            } else if i == 3 {
                damage += context.dice.rng(10, 20);
                context.combat.mod_moves(monster, -40);
                if !no_onfire {
                    let roll = context.dice.rng(12, 16);
                    context.combat.add_effect(monster, "onfire", roll, None, 0);
                }
            }
        }
        if ft == known.fungal_haze
            && !context.combat.in_species(monster, "FUNGUS")
            && !context.combat.has_monster_flag(monster, "NO_BREATHE")
            && !context.combat.make_fungus(monster)
        {
            let i = context.entry_intensity(here, ft);
            let moves = context.dice.rng(10 * i, 30 * i);
            context.combat.mod_moves(monster, -moves);
            damage += context.dice.rng(0, 10 * i);
        }
        if ft == known.fungicidal_gas && context.combat.in_species(monster, "FUNGUS") {
            let i = context.entry_intensity(here, ft);
            let moves = context.dice.rng(10 * i, 30 * i);
            context.combat.mod_moves(monster, -moves);
            damage += context.dice.rng(4, 7 * i);
        }
        if ft == known.insecticidal_gas
            && (context.combat.in_species(monster, "INSECT")
                || context.combat.in_species(monster, "SPIDER"))
        {
            let i = context.entry_intensity(here, ft);
            let moves = context.dice.rng(10 * i, 30 * i);
            context.combat.mod_moves(monster, -moves);
            damage += context.dice.rng(4, 7 * i);
        }
        next = context.next_entry(here, Some(ft));
    }

    if damage > 0 {
        context.combat.apply_damage(monster, "torso", damage);
        context.combat.check_dead_state(monster);
    }
}
