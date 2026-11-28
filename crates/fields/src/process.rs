use crate::content::{
    FieldType, FieldTypeId, FieldTypes, HOURS, KnownFieldTypes, MINUTES, Phase, Turns,
};
use crate::field::{Field, FieldEntry};
use crate::ports::{
    BubbleCaches, FireData, FurnitureId, Items, MapData, MapFlag, SubmapStore, TerrainId, Time,
};
use crate::replay_unit::ReplayUnit;
use crate::storage::{
    LocalTile, OVERMAP_DEPTH, OVERMAP_HEIGHT, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapFields,
    SubmapPosition, SubmapTile,
};
use dice::{Dice, random_entry, random_entry_removed};
use std::collections::HashSet;

/// The eight neighbours of a tile, as `(dx, dy)`, in the order spreading rules
/// walk them: row by row from the north-west.
pub const EIGHT_DIRECTIONS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

const ACID_VENT_RADIUS: i32 = 5;
const VENT_REFILL: i32 = 3;
const ELECTRICITY_ARC_TRIES: i32 = 10;

/// Everything one pass over a submap's fields reads and changes.
pub struct SubmapContext<'a> {
    /// The field types.
    pub types: &'a FieldTypes,
    /// The loaded submaps.
    pub store: &'a mut dyn SubmapStore,
    /// The terrain and furniture catalogue.
    pub map_data: &'a dyn MapData,
    /// The items on each tile.
    pub items: &'a mut dyn Items,
    /// The Reality bubble's caches that field changes invalidate.
    pub caches: &'a mut dyn BubbleCaches,
    /// The current **Time**.
    pub time: Time,
    /// The dice every drawing rule takes.
    pub dice: &'a mut dyn Dice,
}

#[derive(Clone, Copy)]
struct GroundReadOnce {
    terrain: TerrainId,
    furniture: FurnitureId,
}

#[derive(Clone, Copy)]
struct Entry {
    here: SubmapTile,
    field_type: FieldTypeId,
}

#[derive(Clone, Copy)]
enum BurnedAway {
    Terrain,
    Furniture,
}

fn rotated_directions(
    dice: &mut dyn Dice,
    offset: usize,
) -> impl Iterator<Item = (i32, i32)> + use<> {
    let start = usize::try_from(dice.rng(0, 7)).unwrap_or_default() + offset;
    EIGHT_DIRECTIONS.into_iter().cycle().skip(start).take(8)
}

fn random_offset(dice: &mut dyn Dice) -> (i32, i32) {
    let offset_x = dice.rng(-1, 1);
    let offset_y = dice.rng(-1, 1);
    (offset_x, offset_y)
}

fn bee_killers(known: &KnownFieldTypes) -> [FieldTypeId; 18] {
    [
        known.web,
        known.fire,
        known.smoke,
        known.toxic_gas,
        known.tear_gas,
        known.relax_gas,
        known.nuke_gas,
        known.gas_vent,
        known.smoke_vent,
        known.fungicidal_gas,
        known.insecticidal_gas,
        known.fire_vent,
        known.flame_burst,
        known.electricity,
        known.fatigue,
        known.shock_vent,
        known.plasma,
        known.laser,
    ]
}

impl SubmapContext<'_> {
    #[expect(clippy::expect_used, reason = "a pass only touches loaded submaps")]
    fn submap(&self, submap: SubmapPosition) -> &SubmapFields {
        self.store.fields(submap).expect("submap loaded")
    }
    #[expect(clippy::expect_used, reason = "a pass only touches loaded submaps")]
    fn submap_mut(&mut self, submap: SubmapPosition) -> &mut SubmapFields {
        self.store.fields_mut(submap).expect("submap loaded")
    }
    fn field(&self, tile: SubmapTile) -> &Field {
        self.submap(tile.submap).get(tile.local)
    }
    fn field_mut(&mut self, tile: SubmapTile) -> &mut Field {
        self.submap_mut(tile.submap).get_mut(tile.local)
    }
    #[expect(
        clippy::expect_used,
        reason = "a pass only reads the entry it is processing, which exists"
    )]
    fn entry(&self, entry: Entry) -> &FieldEntry {
        self.field(entry.here)
            .entry(entry.field_type)
            .expect("entry exists")
    }
    #[expect(
        clippy::expect_used,
        reason = "a pass only changes the entry it is processing, which exists"
    )]
    fn entry_mut(&mut self, entry: Entry) -> &mut FieldEntry {
        self.field_mut(entry.here)
            .entry_mut(entry.field_type)
            .expect("entry exists")
    }
    fn intensity_of(&self, entry: Entry) -> i32 {
        self.entry(entry).intensity()
    }
    fn age(&self, entry: Entry) -> Turns {
        self.entry(entry).age()
    }
    fn set_intensity_of(&mut self, entry: Entry, intensity: i32) {
        let types = self.types;
        self.entry_mut(entry).set_intensity(types, intensity);
    }
    fn strengthen(&mut self, entry: Entry) {
        self.set_intensity_of(entry, self.intensity_of(entry) + 1);
    }
    fn weaken(&mut self, entry: Entry) {
        self.set_intensity_of(entry, self.intensity_of(entry) - 1);
    }
    fn set_age(&mut self, entry: Entry, age: Turns) {
        self.entry_mut(entry).set_age(age);
    }
    fn mod_age(&mut self, entry: Entry, delta: Turns) {
        self.entry_mut(entry).mod_age(delta);
    }
    fn has(&self, tile: SubmapTile, field_type: FieldTypeId) -> bool {
        self.field(tile).find(field_type).is_some()
    }
    fn found_intensity(&self, tile: SubmapTile, field_type: FieldTypeId) -> Option<i32> {
        self.field(tile).find(field_type).map(FieldEntry::intensity)
    }
    fn change_found(
        &mut self,
        tile: SubmapTile,
        field_type: FieldTypeId,
        change: impl FnOnce(&mut FieldEntry, &FieldTypes),
    ) {
        let types = self.types;
        if let Some(found) = self.field_mut(tile).find_mut(field_type) {
            change(found, types);
        }
    }

    fn ground(&self, tile: SubmapTile) -> GroundReadOnce {
        GroundReadOnce {
            terrain: self.store.terrain(tile.submap, tile.local),
            furniture: self.store.furniture(tile.submap, tile.local),
        }
    }
    fn ground_has_flag(&self, ground: GroundReadOnce, flag: MapFlag) -> bool {
        self.map_data.terrain_has_flag(ground.terrain, flag)
            || self.map_data.furniture_has_flag(ground.furniture, flag)
    }
    fn flammable_terrain(&self, terrain: TerrainId) -> bool {
        let map_data = self.map_data;
        map_data.terrain_has_flag(terrain, MapFlag::Flammable)
            || map_data.terrain_has_flag(terrain, MapFlag::FlammableAsh)
            || map_data.terrain_has_flag(terrain, MapFlag::FlammableHard)
    }
    fn flammable_furniture(&self, furniture: FurnitureId) -> bool {
        let map_data = self.map_data;
        map_data.furniture_has_flag(furniture, MapFlag::Flammable)
            || map_data.furniture_has_flag(furniture, MapFlag::FlammableAsh)
            || map_data.furniture_has_flag(furniture, MapFlag::FlammableHard)
    }
    fn flammable_ground(&self, ground: GroundReadOnce) -> bool {
        self.flammable_terrain(ground.terrain) || self.flammable_furniture(ground.furniture)
    }
    fn any_flammable_item(&self, tile: SubmapTile) -> bool {
        (0..self.items.count(tile)).any(|item| self.items.flammable(tile, item))
    }
    fn passable(&self, tile: Option<SubmapTile>) -> bool {
        let Some(tile) = tile else { return false };
        let ground = self.ground(tile);
        self.map_data.terrain_move_cost(ground.terrain) != 0
            && self.map_data.furniture_move_cost(ground.furniture) >= 0
    }

    fn mark_field_cache_dirty(&mut self, submap: SubmapPosition, field_type: FieldTypeId) {
        if !field_type.is_some() {
            return;
        }
        let definition = self.types.get(field_type);
        if !definition.dirty_transparency_cache && definition.is_transparent() {
            return;
        }
        if !self.caches.is_properly_requested(submap) {
            return;
        }
        self.caches.set_transparency_cache_dirty(submap);
        self.caches.set_seen_cache_dirty(submap);
    }

    /// The tile `delta` away from `local` in the submap at `base`, across
    /// submap borders; `None` when that submap is not loaded.
    pub fn neighbor_tile(
        &self,
        base: SubmapPosition,
        local: LocalTile,
        delta: (i32, i32),
    ) -> Option<SubmapTile> {
        let x = local.x + delta.0;
        let y = local.y + delta.1;
        let submap_step = |coordinate: i32, size: i32| {
            if coordinate < 0 {
                -1
            } else {
                i32::from(coordinate >= size)
            }
        };
        let step_x = submap_step(x, SUBMAP_WIDTH);
        let step_y = submap_step(y, SUBMAP_HEIGHT);
        if step_x == 0 && step_y == 0 {
            return Some(SubmapTile {
                submap: base,
                local: LocalTile::new(x, y),
            });
        }
        let neighbour = base.offset(step_x, step_y, 0);
        self.store.fields(neighbour)?;
        Some(SubmapTile {
            submap: neighbour,
            local: LocalTile::new(
                (x + SUBMAP_WIDTH) % SUBMAP_WIDTH,
                (y + SUBMAP_HEIGHT) % SUBMAP_HEIGHT,
            ),
        })
    }
    fn neighbour_of(&self, entry: Entry, delta: (i32, i32)) -> Option<SubmapTile> {
        self.neighbor_tile(entry.here.submap, entry.here.local, delta)
    }
    fn level_above_or_below(&self, entry: Entry, levels: i32) -> Option<SubmapTile> {
        let submap = entry.here.submap.offset(0, 0, levels);
        self.store.fields(submap)?;
        Some(SubmapTile {
            submap,
            local: entry.here.local,
        })
    }

    fn insert_entry_keeping_uniform(
        &mut self,
        tile: SubmapTile,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        let types = self.types;
        let submap = self.submap_mut(tile.submap);
        if !submap
            .get_mut(tile.local)
            .add(types, field_type, intensity, age)
        {
            return false;
        }
        submap.field_count += 1;
        submap.field_cache.push(tile.local);
        true
    }
    fn insert_entry(
        &mut self,
        tile: SubmapTile,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        let inserted = self.insert_entry_keeping_uniform(tile, field_type, intensity, age);
        if inserted {
            self.store.mark_not_uniform(tile.submap);
        }
        inserted
    }
    fn add_field_at(
        &mut self,
        tile: Option<SubmapTile>,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        let Some(tile) = tile else { return false };
        self.insert_entry(tile, field_type, intensity, age);
        self.has(tile, field_type)
    }
    fn remove_entry(&mut self, entry: Entry) {
        let types = self.types;
        let submap = self.submap_mut(entry.here.submap);
        submap.field_count -= 1;
        submap
            .get_mut(entry.here.local)
            .remove(types, entry.field_type);
    }

    fn gas_can_spread_to(&self, gas: Entry, target: SubmapTile) -> bool {
        if self
            .found_intensity(target, gas.field_type)
            .is_some_and(|intensity| intensity >= self.intensity_of(gas))
        {
            return false;
        }
        self.passable(Some(target)) || self.ground_has_flag(self.ground(target), MapFlag::Permeable)
    }
    fn spread_gas(&mut self, gas: Entry, target: SubmapTile) {
        let age = self.age(gas);
        let intensity = self.intensity_of(gas);
        let age_share = age / intensity;
        if self.has(target, gas.field_type) {
            self.change_found(target, gas.field_type, |found, types| {
                found.set_intensity(types, found.intensity() + 1);
                found.mod_age(age_share);
            });
        } else if self.insert_entry(target, gas.field_type, 1, 0) {
            self.change_found(target, gas.field_type, |found, _| {
                found.set_age(age_share);
            });
        } else {
            return;
        }
        self.set_intensity_of(gas, intensity - 1);
        self.set_age(gas, age - age_share);
        self.mark_field_cache_dirty(target.submap, gas.field_type);
    }

    fn set_bubble_dirty(&mut self, in_bubble: bool, dirty: bool, submap: SubmapPosition) {
        if in_bubble && dirty {
            self.caches.set_transparency_cache_dirty(submap);
            self.caches.set_seen_cache_dirty(submap);
        }
    }
}

/// One pass over the fields of the submap at `pos`, in the order the
/// submap's field cache lists its tiles and, on each tile, in field type id
/// order. Returns whether any fire was alive when processed.
///
/// Every rule follows the Baseline's branch order and draw order. Kept on
/// purpose: a tile's terrain and furniture are read once, before the fire
/// rule, so later rules on the same entry see the old terrain; bees spread to
/// every free neighbour, the later ones at the clamped intensity 1; the acid
/// vent never refills, because a stored intensity is never 0; and the gas
/// remover removes every dangerous gas on its target tile without
/// decrementing the submap's field count. Newborn entries (age 0) only age.
///
/// # Panics
///
/// When the store unloads the submap during the pass.
pub fn process_fields_in_submap(context: &mut SubmapContext<'_>, pos: SubmapPosition) -> bool {
    let Some(submap) = context.store.fields(pos) else {
        return false;
    };
    if submap.field_count == 0 {
        return false;
    }
    let in_bubble = context.caches.is_properly_requested(pos);
    let field_positions: Vec<LocalTile> = submap.field_cache.clone();
    let mut has_fire = false;
    for local in field_positions {
        let here = SubmapTile { submap: pos, local };
        if !context.field(here).displayed_field_type().is_some() {
            continue;
        }
        let mut dirty_transparency_cache = false;
        let mut next = context.field(here).next_type(None);
        while let Some(field_type) = next {
            let entry = Entry { here, field_type };
            has_fire |= process_entry(context, entry, &mut dirty_transparency_cache);
            next = context.field(here).next_type(Some(field_type));
            context.set_bubble_dirty(in_bubble, dirty_transparency_cache, pos);
        }
    }
    compact_field_cache(context.store, pos);
    has_fire
}

fn process_entry(
    context: &mut SubmapContext<'_>,
    entry: Entry,
    dirty_transparency_cache: &mut bool,
) -> bool {
    let types = context.types;
    let field_type = types.get(entry.field_type);
    context.dice.begin_unit(&ReplayUnit {
        submap: entry.here.submap,
        tile: entry.here.local,
        field_type: types.str_id(entry.field_type),
        turn: context.time.turn,
    });
    let start = context.entry(entry).clone();
    if !start.is_alive() {
        *dirty_transparency_cache |= field_type.dirty_transparency_cache
            || !field_type.is_transparent()
            || !field_type.get_transparent(start.intensity() - 1);
        context.remove_entry(entry);
        return false;
    }
    *dirty_transparency_cache |= field_type.dirty_transparency_cache;

    let is_newborn = start.age() == 0;
    if !is_newborn {
        upgrade_intensity(context, entry);
    }
    let ground = context.ground(entry.here);
    if context
        .map_data
        .terrain_has_flag(ground.terrain, MapFlag::Swimmable)
    {
        context.mod_age(entry, field_type.underwater_age_speedup);
    }
    if !is_newborn {
        run_rules(context, entry, field_type, ground);
    }
    age_and_decay(context, entry, field_type);

    if !context.entry(entry).is_alive() {
        *dirty_transparency_cache |=
            field_type.dirty_transparency_cache || !field_type.is_transparent();
        context.remove_entry(entry);
    }
    field_type.has_fire
}

fn upgrade_intensity(context: &mut SubmapContext<'_>, entry: Entry) {
    let types = context.types;
    let chance = context.entry(entry).intensity_upgrade_chance(types);
    if chance > 0 && context.dice.one_in(chance) {
        let duration = context.entry(entry).intensity_upgrade_duration(types);
        if duration > 0 && context.time.once_every_this_tick(duration) {
            context.strengthen(entry);
        }
    }
}

fn run_rules(
    context: &mut SubmapContext<'_>,
    entry: Entry,
    field_type: &FieldType,
    ground: GroundReadOnce,
) {
    let types = context.types;
    let known = &types.known;
    let is = |candidate: FieldTypeId| entry.field_type == candidate;
    if is(known.fire) {
        fire(context, entry, ground);
    }
    spread_as_gas(context, entry, field_type);
    if is(known.fungicidal_gas) {
        kill_fungus(context, entry, ground);
    } else if is(known.electricity) {
        electricity(context, entry);
    } else if is(known.fire_vent) {
        fire_vent(context, entry);
    } else if is(known.flame_burst) {
        context.weaken(entry);
    } else if is(known.incendiary) {
        incendiary(context, entry);
    } else if is(known.gas_remover) {
        remove_gas(context, entry);
    } else if is(known.shock_vent) {
        shock_vent(context, entry);
    } else if is(known.acid_vent) {
        acid_vent(context, entry);
    } else if is(known.push_items) {
        push_items(context, entry);
    } else if is(known.bees) {
        bees(context, entry);
    }
    emit_radiation(context, entry);
    if field_type.wandering_field.is_some() {
        wander(context, entry, field_type.wandering_field);
    }
}

fn age_and_decay(context: &mut SubmapContext<'_>, entry: Entry, field_type: &FieldType) {
    let aged = context.age(entry) + context.time.duration_this_tick();
    context.set_age(entry, aged);
    if field_type.half_life > 0 && aged > 0 && context.dice.dice(2, aged) > field_type.half_life {
        context.set_age(entry, 0);
        context.weaken(entry);
    }
}

fn fire(context: &mut SubmapContext<'_>, fire: Entry, ground: GroundReadOnce) {
    let map_data = context.map_data;
    let clamped_age = context.age(fire).max(-24 * HOURS);
    context.set_age(fire, clamped_age);

    let can_spread = !context.ground_has_flag(ground, MapFlag::FireContainer);
    let no_floor = map_data.terrain_has_flag(ground.terrain, MapFlag::NoFloor);
    let can_burn = !no_floor && can_spread && context.flammable_ground(ground);
    let is_sealed = context.ground_has_flag(ground, MapFlag::Sealed)
        && !context.ground_has_flag(ground, MapFlag::AllowFieldEffect);

    let mut time_added: Turns = 0;
    if !is_sealed && context.items.count(fire.here) > 0 {
        time_added = burn_items(context, fire, can_spread);
    }
    if can_burn {
        time_added += burn_ground(context, fire, ground);
    }
    if time_added != 0 {
        context.set_age(fire, context.age(fire) - time_added);
    } else if can_burn {
        let tick_turns = context.time.turns_this_tick;
        context.mod_age(fire, 10 * context.intensity_of(fire) * tick_turns);
    }

    if can_spread && fire.here.submap.z < OVERMAP_HEIGHT && context.intensity_of(fire) == 3 {
        fire_rises(context, fire);
    }

    let in_pit = can_spread && ground.terrain == map_data.pit_terrain();
    if can_spread && context.intensity_of(fire) > 1 && context.dice.one_in(3) {
        feed_neighbouring_fires(context, fire, in_pit);
    } else if context.age(fire) < 0 && context.intensity_of(fire) < 3 {
        grow_fire(context, fire);
    }
    if can_spread {
        spread_fire(context, fire, in_pit);
    }
    if no_floor && fire.here.submap.z > -OVERMAP_DEPTH {
        fire_falls(context, fire);
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline multiplies fuel by the tick's turn count as float"
)]
fn burn_items(context: &mut SubmapContext<'_>, fire: Entry, can_spread: bool) -> Turns {
    let here = fire.here;
    let mut new_content = Vec::new();
    let mut fire_data = FireData {
        fire_intensity: context.intensity_of(fire),
        contained: !can_spread,
        ..FireData::default()
    };
    let max_consumed = context.intensity_of(fire) * 2;
    let mut consumed = 0;
    let mut index = 0;
    while index < context.items.count(here) && consumed < max_consumed {
        let old_weight = context.items.weight_g(here, index);
        let destroyed = context
            .items
            .burn(here, index, &mut fire_data, context.dice);
        let new_weight = if destroyed {
            0
        } else {
            context.items.weight_g(here, index)
        };
        if old_weight != new_weight {
            new_content.extend(
                context
                    .items
                    .burnproducts(here, index, old_weight - new_weight),
            );
        }
        if destroyed {
            new_content.extend(context.items.take_removable_contents(here, index));
            context.items.erase(here, index);
            consumed += 1;
        } else {
            index += 1;
        }
    }
    for product in new_content {
        context.items.push(here, product);
    }
    let tick_turns = context.time.turns_this_tick;
    context
        .dice
        .roll_remainder(f64::from(fire_data.fuel_produced * tick_turns as f32))
}

fn burn_ground(context: &mut SubmapContext<'_>, fire: Entry, ground: GroundReadOnce) -> Turns {
    let map_data = context.map_data;
    if map_data.terrain_has_flag(ground.terrain, MapFlag::Swimmable) {
        context.mod_age(fire, 4 * MINUTES * context.time.turns_this_tick);
    }
    let fire_intensity = context.intensity_of(fire);
    let fuel = if context.ground_has_flag(ground, MapFlag::Flammable) {
        Some((5, BurnedAway::Terrain))
    } else if context.ground_has_flag(ground, MapFlag::FlammableHard) && context.dice.one_in(3) {
        Some((4, BurnedAway::Terrain))
    } else if map_data.terrain_has_flag(ground.terrain, MapFlag::FlammableAsh) {
        Some((5, BurnedAway::Terrain))
    } else if map_data.furniture_has_flag(ground.furniture, MapFlag::FlammableAsh) {
        Some((5, BurnedAway::Furniture))
    } else {
        None
    };
    let Some((burn_rate, burned_away)) = fuel else {
        return 0;
    };
    let time_added = context.time.duration_this_tick() * (burn_rate - fire_intensity);
    if fire_intensity > 1 && context.dice.one_in(200 - fire_intensity * 50) {
        let SubmapTile { submap, local } = fire.here;
        match burned_away {
            BurnedAway::Terrain => {
                context
                    .store
                    .set_terrain(submap, local, map_data.dirt_terrain());
            }
            BurnedAway::Furniture => {
                context
                    .store
                    .set_furniture(submap, local, map_data.ash_furniture());
            }
        }
    }
    time_added
}

fn fire_rises(context: &mut SubmapContext<'_>, fire: Entry) {
    let Some(above) = context.level_above_or_below(fire, 1) else {
        return;
    };
    let above_terrain = context.store.terrain(above.submap, above.local);
    if !context
        .map_data
        .terrain_has_flag(above_terrain, MapFlag::NoFloor)
        && !context.flammable_terrain(above_terrain)
    {
        return;
    }
    let fire_type = context.types.known.fire;
    if context.has(above, fire_type) {
        context.change_found(above, fire_type, |found, _| {
            found.mod_age(-2);
        });
    } else {
        context.insert_entry(above, fire_type, 1, 0);
    }
}

fn feed_neighbouring_fires(context: &mut SubmapContext<'_>, fire: Entry, in_pit: bool) {
    let pit_terrain = context.map_data.pit_terrain();
    for direction in rotated_directions(context.dice, 1) {
        if context.age(fire) >= 0 {
            continue;
        }
        let Some(target) = context.neighbour_of(fire, direction) else {
            continue;
        };
        let Some(neighbour) = context.field(target).find(fire.field_type).cloned() else {
            continue;
        };
        let in_same_pit =
            in_pit == (context.store.terrain(target.submap, target.local) == pit_terrain);
        if (neighbour.intensity() <= context.intensity_of(fire)
            || neighbour.age() > context.age(fire))
            && in_same_pit
        {
            context.change_found(target, fire.field_type, |found, types| {
                if neighbour.intensity() < 2 {
                    found.set_intensity(types, neighbour.intensity() + 1);
                }
                found.mod_age(-5 * MINUTES);
            });
            context.mod_age(fire, 5 * MINUTES);
        }
    }
}

fn grow_fire(context: &mut SubmapContext<'_>, fire: Entry) {
    let maximum_intensity = if context.age(fire) < -500 * MINUTES {
        3
    } else {
        let adjacent_fires = EIGHT_DIRECTIONS
            .into_iter()
            .filter(|direction| {
                context
                    .neighbour_of(fire, *direction)
                    .is_some_and(|target| context.has(target, fire.field_type))
            })
            .count();
        let by_neighbours = 1 + i32::from(adjacent_fires >= 3) + i32::from(adjacent_fires >= 7);
        if by_neighbours < 2 && context.age(fire) < -50 * MINUTES {
            2
        } else {
            by_neighbours
        }
    };
    if context.intensity_of(fire) < maximum_intensity {
        context.strengthen(fire);
        context.mod_age(fire, 10 * MINUTES * context.intensity_of(fire));
    }
}

fn spread_fire(context: &mut SubmapContext<'_>, fire: Entry, in_pit: bool) {
    let types = context.types;
    let map_data = context.map_data;
    let pit_terrain = map_data.pit_terrain();
    for direction in rotated_directions(context.dice, 1) {
        let intensity = context.intensity_of(fire);
        if context.dice.one_in(intensity * 2) {
            continue;
        }
        let Some(target) = context.neighbour_of(fire, direction) else {
            continue;
        };
        if context.has(target, fire.field_type) {
            continue;
        }
        let target_ground = context.ground(target);
        if in_pit != (target_ground.terrain == pit_terrain) {
            continue;
        }
        let near_web = context.has(target, types.known.web);
        let mut spread_chance = 25 * (intensity - 1);
        if near_web {
            spread_chance = 50 + spread_chance / 2;
        }
        let has_flammable_items = context.any_flammable_item(target);
        let power = intensity + i32::from(context.dice.one_in(5));
        let target_has = |flag: MapFlag| {
            map_data.terrain_has_flag(target_ground.terrain, flag)
                || map_data.furniture_has_flag(target_ground.furniture, flag)
        };
        let can_ignite = context.dice.rng(1, 100) < spread_chance
            && (context.flammable_ground(target_ground) || near_web)
            && ((power >= 3 && context.age(fire) < 0 && context.dice.one_in(20))
                || (power >= 2 && target_has(MapFlag::Flammable) && context.dice.one_in(2))
                || (power >= 2 && target_has(MapFlag::FlammableAsh) && context.dice.one_in(2))
                || (power >= 3 && target_has(MapFlag::FlammableHard) && context.dice.one_in(5))
                || near_web
                || (has_flammable_items && context.dice.one_in(5)));
        if !can_ignite {
            continue;
        }
        if context.add_field_at(Some(target), fire.field_type, 1, 0) {
            context.change_found(target, fire.field_type, |found, _| {
                found.set_age(2 * MINUTES);
            });
            context.mod_age(fire, MINUTES);
        }
        if near_web && let Some(web) = context.field_mut(target).entry_mut(types.known.web) {
            web.set_intensity(types, 0);
        }
    }
}

fn fire_falls(context: &mut SubmapContext<'_>, fire: Entry) {
    let Some(below) = context.level_above_or_below(fire, -1) else {
        return;
    };
    let Some(below_intensity) = context.found_intensity(below, fire.field_type) else {
        context.insert_entry(below, fire.field_type, 1, 0);
        context.weaken(fire);
        return;
    };
    let intensity = context.intensity_of(fire);
    let mut new_intensity = intensity.max(below_intensity);
    if new_intensity < 3 && intensity == below_intensity {
        new_intensity += 1;
    }
    if below_intensity < 3 || context.dice.one_in(10) {
        context.set_intensity_of(fire, intensity - 1);
    }
    context.change_found(below, fire.field_type, |found, types| {
        found.set_intensity(types, new_intensity);
    });
}

fn spread_as_gas(context: &mut SubmapContext<'_>, gas: Entry, field_type: &FieldType) {
    if !context.entry(gas).gas_can_spread(context.types) {
        return;
    }
    let percent_spread = field_type.percent_spread;
    let SubmapTile { submap, local } = gas.here;
    if percent_spread <= 0
        || context.intensity_of(gas) <= 1
        || context.store.floor_cache(submap, local)
        || context.dice.rng(1, 100) > percent_spread
    {
        return;
    }
    let below = (submap.z > -OVERMAP_DEPTH)
        .then(|| context.level_above_or_below(gas, -1))
        .flatten();
    if let Some(below) = below
        && context.gas_can_spread_to(gas, below)
    {
        context.spread_gas(gas, below);
    } else {
        for direction in rotated_directions(context.dice, 0) {
            if let Some(target) = context.neighbour_of(gas, direction)
                && context.gas_can_spread_to(gas, target)
            {
                context.spread_gas(gas, target);
                break;
            }
        }
    }
    if field_type.outdoor_age_speedup > 0 {
        context.mod_age(gas, field_type.outdoor_age_speedup);
    }
}

fn kill_fungus(context: &mut SubmapContext<'_>, fungicide: Entry, ground: GroundReadOnce) {
    let map_data = context.map_data;
    let SubmapTile { submap, local } = fungicide.here;
    let chance = 10 / context.intensity_of(fungicide);
    if map_data.terrain_has_flag(ground.terrain, MapFlag::Fungus) && context.dice.one_in(chance) {
        context
            .store
            .set_terrain(submap, local, map_data.dirt_terrain());
    }
    if map_data.furniture_has_flag(ground.furniture, MapFlag::Fungus) && context.dice.one_in(chance)
    {
        context
            .store
            .set_furniture(submap, local, map_data.null_furniture());
    }
}

fn electricity(context: &mut SubmapContext<'_>, electricity: Entry) {
    if context.dice.one_in(5) {
        return;
    }
    if !context.passable(Some(electricity.here)) && context.intensity_of(electricity) > 1 {
        arc_out_of_wall(context, electricity);
    } else {
        discharge(context, electricity);
    }
}

fn spark(context: &mut SubmapContext<'_>, electricity: Entry, target: Option<SubmapTile>) {
    let age = context.age(electricity) + 1;
    context.add_field_at(target, electricity.field_type, 1, age);
}

fn arc_out_of_wall(context: &mut SubmapContext<'_>, electricity: Entry) {
    let mut tries = 0;
    while tries < ELECTRICITY_ARC_TRIES
        && context.age(electricity) < 5 * MINUTES
        && context.intensity_of(electricity) > 1
    {
        let offset = random_offset(context.dice);
        if offset == (0, 0) {
            tries += 1;
            continue;
        }
        let target = context.neighbour_of(electricity, offset);
        if context.passable(target) {
            spark(context, electricity, target);
            context.weaken(electricity);
            tries = 0;
        } else {
            tries += 1;
        }
    }
}

fn discharge(context: &mut SubmapContext<'_>, electricity: Entry) {
    let mut grounded: Vec<(i32, i32)> = EIGHT_DIRECTIONS
        .into_iter()
        .filter(|direction| {
            let target = context.neighbour_of(electricity, *direction);
            target.is_some() && !context.passable(target)
        })
        .collect();
    if grounded.is_empty() {
        let offset = random_offset(context.dice);
        let target = context.neighbour_of(electricity, offset);
        let target_intensity =
            target.and_then(|tile| context.found_intensity(tile, electricity.field_type));
        if context.passable(target)
            && let Some(tile) = target
            && let Some(target_intensity) = target_intensity
            && target_intensity < 3
        {
            context.change_found(tile, electricity.field_type, |found, types| {
                found.set_intensity(types, target_intensity + 1);
            });
            context.weaken(electricity);
        } else if context.passable(target) {
            spark(context, electricity, target);
        }
        context.weaken(electricity);
    }
    while !grounded.is_empty() && context.intensity_of(electricity) > 1 {
        let direction = random_entry_removed(context.dice, &mut grounded);
        let target = context.neighbour_of(electricity, direction);
        spark(context, electricity, target);
        context.weaken(electricity);
    }
}

fn fire_vent(context: &mut SubmapContext<'_>, vent: Entry) {
    if context.intensity_of(vent) > 1 {
        if context.dice.one_in(3) {
            context.weaken(vent);
        }
    } else {
        let flame_burst = context.types.known.flame_burst;
        let age = context.age(vent);
        context.add_field_at(Some(vent.here), flame_burst, 1, age);
        context.set_intensity_of(vent, 0);
    }
}

fn incendiary(context: &mut SubmapContext<'_>, incendiary: Entry) {
    let offset = random_offset(context.dice);
    let Some(target) = context.neighbour_of(incendiary, offset) else {
        return;
    };
    let fire_type = context.types.known.fire;
    if context.flammable_ground(context.ground(target)) {
        context.add_field_at(Some(target), fire_type, 1, 0);
    }
    if context.any_flammable_item(target) {
        context.add_field_at(Some(target), fire_type, 1, 0);
    }
}

fn remove_gas(context: &mut SubmapContext<'_>, remover: Entry) {
    let types = context.types;
    let offset = random_offset(context.dice);
    let Some(target) = context.neighbour_of(remover, offset) else {
        return;
    };
    for field_type in context.field(target).types() {
        let definition = types.get(field_type);
        if definition.is_dangerous() && definition.phase == Phase::Gas {
            context.field_mut(target).remove(types, field_type);
        }
    }
}

fn shock_vent(context: &mut SubmapContext<'_>, vent: Entry) {
    if context.intensity_of(vent) > 1 {
        if context.dice.one_in(5) {
            context.weaken(vent);
        }
        return;
    }
    context.set_intensity_of(vent, VENT_REFILL);
    let bolts = context.dice.rng(3, 6);
    for _ in 0..bolts {
        lightning_bolt(context, vent);
    }
}

fn random_nonzero_direction(dice: &mut dyn Dice) -> (i32, i32) {
    loop {
        let direction = random_offset(dice);
        if direction != (0, 0) {
            return direction;
        }
    }
}

fn maybe_turn(dice: &mut dyn Dice, step: i32) -> i32 {
    if !dice.one_in(4) {
        return step;
    }
    if step == 0 { dice.rng(0, 1) * 2 - 1 } else { 0 }
}

fn lightning_bolt(context: &mut SubmapContext<'_>, vent: Entry) {
    let electricity = context.types.known.electricity;
    let (mut step_x, mut step_y) = random_nonzero_direction(context.dice);
    let length = context.dice.rng(4, 12);
    let mut offset = (0, 0);
    for _ in 0..length {
        offset = (offset.0 + step_x, offset.1 + step_y);
        let target = context.neighbour_of(vent, offset);
        let bolt_intensity = context.dice.rng(2, 3);
        context.add_field_at(target, electricity, bolt_intensity, 0);
        step_x = maybe_turn(context.dice, step_x);
        step_y = maybe_turn(context.dice, step_y);
    }
}

fn acid_vent(context: &mut SubmapContext<'_>, vent: Entry) {
    if context.intensity_of(vent) > 1 {
        if context.age(vent) >= MINUTES {
            context.weaken(vent);
            context.set_age(vent, 0);
        }
        return;
    }
    context.set_intensity_of(vent, VENT_REFILL);
    let acid = context.types.known.acid;
    for offset_x in -ACID_VENT_RADIUS..=ACID_VENT_RADIUS {
        for offset_y in -ACID_VENT_RADIUS..=ACID_VENT_RADIUS {
            if offset_x.abs() + offset_y.abs() > ACID_VENT_RADIUS {
                continue;
            }
            let Some(target) = context.neighbour_of(vent, (offset_x, offset_y)) else {
                continue;
            };
            if context.found_intensity(target, acid) != Some(0) {
                continue;
            }
            let new_intensity = (3 - i32::midpoint(offset_x.abs(), offset_y.abs())
                + i32::from(context.dice.one_in(3)))
            .clamp(0, 3);
            if new_intensity > 0 {
                context.add_field_at(Some(target), acid, new_intensity, 0);
            }
        }
    }
}

fn push_items(context: &mut SubmapContext<'_>, pusher: Entry) {
    let here = pusher.here;
    let mut index = 0;
    while index < context.items.count(here) {
        if !context.items.is_rock(here, index) || context.items.age(here, index) < 1 {
            index += 1;
            continue;
        }
        context.items.set_age_zero(here, index);
        let pushing_directions: Vec<(i32, i32)> = EIGHT_DIRECTIONS
            .into_iter()
            .filter(|direction| {
                context
                    .neighbour_of(pusher, *direction)
                    .is_some_and(|target| context.has(target, pusher.field_type))
            })
            .collect();
        if !pushing_directions.is_empty() {
            let direction = random_entry(context.dice, &pushing_directions);
            if let Some(target) = context.neighbour_of(pusher, direction) {
                let item = context.items.erase(here, index);
                context.items.push(target, item);
                continue;
            }
        }
        index += 1;
    }
}

fn bees(context: &mut SubmapContext<'_>, swarm: Entry) {
    if bee_killers(&context.types.known)
        .iter()
        .any(|killer| context.has(swarm.here, *killer))
    {
        context.set_intensity_of(swarm, 0);
        return;
    }
    for direction in rotated_directions(context.dice, 0) {
        if let Some(target) = context.neighbour_of(swarm, direction)
            && !context.has(target, swarm.field_type)
        {
            let (intensity, age) = (context.intensity_of(swarm), context.age(swarm));
            context.insert_entry(target, swarm.field_type, intensity, age);
            context.set_intensity_of(swarm, 0);
        }
    }
}

fn emit_radiation(context: &mut SubmapContext<'_>, entry: Entry) {
    let types = context.types;
    let emitter = context.entry(entry);
    if emitter.extra_radiation_max(types) <= 0 {
        return;
    }
    let (least, most) = (
        emitter.extra_radiation_min(types),
        emitter.extra_radiation_max(types),
    );
    let extra = context.dice.rng(least, most);
    let SubmapTile { submap, local } = entry.here;
    let radiation = context.store.radiation(submap, local);
    context
        .store
        .set_radiation(submap, local, radiation + extra);
}

fn wander(context: &mut SubmapContext<'_>, entry: Entry, wandering_field: FieldTypeId) {
    let intensity = context.intensity_of(entry);
    let radius = intensity - 1;
    let SubmapTile { submap, local } = entry.here;
    for offset_x in -radius..=radius {
        for offset_y in -radius..=radius {
            let target_local = LocalTile::new(local.x + offset_x, local.y + offset_y);
            if !(0..SUBMAP_WIDTH).contains(&target_local.x)
                || !(0..SUBMAP_HEIGHT).contains(&target_local.y)
            {
                continue;
            }
            let target = SubmapTile {
                submap,
                local: target_local,
            };
            match context.found_intensity(target, wandering_field) {
                Some(found) if found < intensity => {
                    context.change_found(target, wandering_field, |entry, types| {
                        entry.set_intensity(types, found + 1);
                    });
                }
                Some(_) => {}
                None => {
                    context.insert_entry_keeping_uniform(target, wandering_field, intensity, 0);
                }
            }
        }
    }
}

/// Drops tiles without a displayed field from the submap's field cache, and
/// duplicates, in one pass that keeps the first occurrence of each tile.
///
/// # Panics
///
/// When the submap at `pos` is not loaded.
#[expect(clippy::expect_used, reason = "only called on a loaded submap")]
pub fn compact_field_cache(store: &mut dyn SubmapStore, pos: SubmapPosition) {
    let submap = store.fields_mut(pos).expect("loaded");
    let mut seen = HashSet::new();
    let cache = std::mem::take(&mut submap.field_cache);
    submap.field_cache = cache
        .into_iter()
        .filter(|local| submap.get(*local).displayed_field_type().is_some() && seen.insert(*local))
        .collect();
}
