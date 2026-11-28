use crate::content::{FieldTypeId, FieldTypes, HOURS, MINUTES, Phase, Turns};
use crate::field::{Field, FieldEntry};
use crate::ports::{
    BubbleCaches, FireData, FurnitureId, Items, MapData, MapFlag, SubmapStore, TerrainId, Time,
};
use crate::replay_unit::ReplayUnit;
use crate::storage::{
    LocalTile, OVERMAP_DEPTH, OVERMAP_HEIGHT, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapPosition,
    SubmapTile,
};
use dice::{Dice, random_entry, random_entry_removed};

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

impl SubmapContext<'_> {
    #[expect(
        clippy::expect_used,
        reason = "a pass only touches tiles of loaded submaps that hold the entry"
    )]
    fn field(&self, tile: SubmapTile) -> &Field {
        self.store
            .fields(tile.submap)
            .expect("submap loaded")
            .get(tile.local)
    }
    #[expect(
        clippy::expect_used,
        reason = "a pass only touches tiles of loaded submaps that hold the entry"
    )]
    fn field_mut(&mut self, tile: SubmapTile) -> &mut Field {
        self.store
            .fields_mut(tile.submap)
            .expect("submap loaded")
            .get_mut(tile.local)
    }
    #[expect(
        clippy::expect_used,
        reason = "a pass only touches tiles of loaded submaps that hold the entry"
    )]
    fn entry(&self, tile: SubmapTile, ty: FieldTypeId) -> &FieldEntry {
        self.field(tile).entry(ty).expect("entry exists")
    }
    #[expect(
        clippy::expect_used,
        reason = "a pass only touches tiles of loaded submaps that hold the entry"
    )]
    fn entry_mut(&mut self, tile: SubmapTile, ty: FieldTypeId) -> &mut FieldEntry {
        self.field_mut(tile).entry_mut(ty).expect("entry exists")
    }
    fn intensity_of(&self, tile: SubmapTile, ty: FieldTypeId) -> i32 {
        self.entry(tile, ty).intensity()
    }
    fn age(&self, tile: SubmapTile, ty: FieldTypeId) -> Turns {
        self.entry(tile, ty).age()
    }
    fn set_intensity_of(&mut self, tile: SubmapTile, ty: FieldTypeId, intensity: i32) {
        let types = self.types;
        self.entry_mut(tile, ty).set_intensity(types, intensity);
    }
    fn set_age(&mut self, tile: SubmapTile, ty: FieldTypeId, age: Turns) {
        self.entry_mut(tile, ty).set_age(age);
    }
    fn mod_age(&mut self, tile: SubmapTile, ty: FieldTypeId, delta: Turns) {
        self.entry_mut(tile, ty).mod_age(delta);
    }
    fn has(&self, tile: SubmapTile, ty: FieldTypeId) -> bool {
        self.field(tile).find(ty).is_some()
    }
    fn terrain(&self, tile: SubmapTile) -> TerrainId {
        self.store.terrain(tile.submap, tile.local)
    }
    fn terrain_furniture_has_flag(&self, tile: SubmapTile, flag: MapFlag) -> bool {
        self.map_data
            .terrain_has_flag(self.store.terrain(tile.submap, tile.local), flag)
            || self
                .map_data
                .furniture_has_flag(self.store.furniture(tile.submap, tile.local), flag)
    }
    fn check_flammable_terrain(&self, terrain: TerrainId) -> bool {
        let map_data = self.map_data;
        map_data.terrain_has_flag(terrain, MapFlag::Flammable)
            || map_data.terrain_has_flag(terrain, MapFlag::FlammableAsh)
            || map_data.terrain_has_flag(terrain, MapFlag::FlammableHard)
    }
    fn check_flammable_furniture(&self, furniture: FurnitureId) -> bool {
        let map_data = self.map_data;
        map_data.furniture_has_flag(furniture, MapFlag::Flammable)
            || map_data.furniture_has_flag(furniture, MapFlag::FlammableAsh)
            || map_data.furniture_has_flag(furniture, MapFlag::FlammableHard)
    }
    fn any_flammable_item(&self, tile: SubmapTile) -> bool {
        (0..self.items.count(tile)).any(|item| self.items.flammable(tile, item))
    }

    fn mark_field_cache_dirty(&mut self, abs_submap: SubmapPosition, ty: FieldTypeId) {
        if !ty.is_some() {
            return;
        }
        let data = self.types.get(ty);
        if !data.dirty_transparency_cache && data.is_transparent() {
            return;
        }
        if !self.caches.is_properly_requested(abs_submap) {
            return;
        }
        self.caches.set_transparency_cache_dirty(abs_submap);
        self.caches.set_seen_cache_dirty(abs_submap);
    }

    /// The tile `delta` away from `local` in the submap at `base`, across
    /// submap borders; `None` when that submap is not loaded.
    pub fn neighbor_tile(
        &self,
        base: SubmapPosition,
        local: LocalTile,
        delta: (i32, i32),
    ) -> Option<SubmapTile> {
        let nx = local.x + delta.0;
        let ny = local.y + delta.1;
        let dsx = if nx < 0 {
            -1
        } else {
            i32::from(nx >= SUBMAP_WIDTH)
        };
        let dsy = if ny < 0 {
            -1
        } else {
            i32::from(ny >= SUBMAP_HEIGHT)
        };
        if dsx == 0 && dsy == 0 {
            return Some(SubmapTile {
                submap: base,
                local: LocalTile::new(nx, ny),
            });
        }
        let nbr = base.offset(dsx, dsy, 0);
        self.store.fields(nbr)?;
        Some(SubmapTile {
            submap: nbr,
            local: LocalTile::new(
                (nx + SUBMAP_WIDTH) % SUBMAP_WIDTH,
                (ny + SUBMAP_HEIGHT) % SUBMAP_HEIGHT,
            ),
        })
    }

    #[expect(
        clippy::expect_used,
        reason = "a pass only touches tiles of loaded submaps that hold the entry"
    )]
    fn add_raw(
        &mut self,
        dst: SubmapTile,
        ty: FieldTypeId,
        intensity: i32,
        age: Turns,
        touch_uniform: bool,
    ) -> bool {
        let types = self.types;
        let submap = self.store.fields_mut(dst.submap).expect("loaded");
        if submap.get_mut(dst.local).add(types, ty, intensity, age) {
            submap.field_count += 1;
            submap.field_cache.push(dst.local);
            if touch_uniform {
                self.store.mark_not_uniform(dst.submap);
            }
            return true;
        }
        false
    }

    fn sub_add_field(
        &mut self,
        dst: Option<SubmapTile>,
        ty: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        let Some(dst) = dst else { return false };
        self.add_raw(dst, ty, intensity, age, true);
        self.has(dst, ty)
    }

    fn sub_passable(&self, tile: Option<SubmapTile>) -> bool {
        let Some(tile) = tile else { return false };
        let terrain = self.store.terrain(tile.submap, tile.local);
        let frn = self.store.furniture(tile.submap, tile.local);
        if self.map_data.terrain_move_cost(terrain) == 0 {
            return false;
        }
        if self.map_data.furniture_move_cost(frn) < 0 {
            return false;
        }
        true
    }

    fn gas_can_spread_sub(&self, cur_ty: FieldTypeId, cur_i: i32, dst: Option<SubmapTile>) -> bool {
        let Some(dst) = dst else { return false };
        if let Some(found) = self.field(dst).find(cur_ty)
            && found.intensity() >= cur_i
        {
            return false;
        }
        let terrain = self.store.terrain(dst.submap, dst.local);
        let frn = self.store.furniture(dst.submap, dst.local);
        if self.map_data.terrain_move_cost(terrain) == 0
            || self.map_data.furniture_move_cost(frn) < 0
        {
            return self.terrain_furniture_has_flag(dst, MapFlag::Permeable);
        }
        true
    }

    #[expect(
        clippy::unwrap_used,
        reason = "the entry was just found on the target tile"
    )]
    fn gas_spread_sub(&mut self, cur: SubmapTile, ty: FieldTypeId, dst: SubmapTile) {
        let age = self.age(cur, ty);
        let intens = self.intensity_of(cur, ty);
        let age_frac = age / intens;
        if self.has(dst, ty) {
            let fi = self.field(dst).find(ty).unwrap().intensity();
            let types = self.types;
            self.field_mut(dst)
                .find_mut(ty)
                .unwrap()
                .set_intensity(types, fi + 1);
            self.set_intensity_of(cur, ty, intens - 1);
            self.field_mut(dst).find_mut(ty).unwrap().mod_age(age_frac);
            self.set_age(cur, ty, age - age_frac);
            self.mark_field_cache_dirty(dst.submap, ty);
        } else if self.add_raw(dst, ty, 1, 0, true) {
            if let Some(found) = self.field_mut(dst).find_mut(ty) {
                found.set_age(age_frac);
            }
            self.set_intensity_of(cur, ty, intens - 1);
            self.set_age(cur, ty, age - age_frac);
            self.mark_field_cache_dirty(dst.submap, ty);
        }
    }

    fn set_bubble_dirty(&mut self, in_bubble: bool, dirty: bool, pos: SubmapPosition) {
        if in_bubble && dirty {
            self.caches.set_transparency_cache_dirty(pos);
            self.caches.set_seen_cache_dirty(pos);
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
#[expect(
    clippy::too_many_lines,
    reason = "carried rule by rule from the Baseline; split in the refactor pass"
)]
#[expect(
    clippy::unwrap_used,
    reason = "the submap stays loaded and its entries exist while the pass runs"
)]
#[expect(
    clippy::cast_sign_loss,
    reason = "dice draws in 0..=7 pick one of the eight directions"
)]
#[expect(
    clippy::indexing_slicing,
    reason = "direction indices are taken modulo 8"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline multiplies fuel by the tick's turn count as float"
)]
pub fn process_fields_in_submap(context: &mut SubmapContext<'_>, pos: SubmapPosition) -> bool {
    let Some(submap) = context.store.fields(pos) else {
        return false;
    };
    if submap.field_count == 0 {
        return false;
    }
    let in_bubble = context.caches.is_properly_requested(pos);
    let types = context.types;
    let known = &types.known;

    let mut has_fire = false;
    let field_positions: Vec<LocalTile> = submap.field_cache.clone();
    for local in field_positions {
        let here = SubmapTile { submap: pos, local };
        let mut dirty_transparency_cache = false;

        if !context.field(here).displayed_field_type().is_some() {
            continue;
        }

        let mut next = context.field(here).next_type(None);
        while let Some(ty) = next {
            context.dice.begin_unit(&ReplayUnit {
                submap: pos,
                tile: local,
                field_type: types.str_id(ty),
                turn: context.time.turn,
            });
            let cur_entry = context.entry(here, ty).clone();

            if !cur_entry.is_alive() {
                context.store.fields_mut(pos).unwrap().field_count -= 1;
                let cur_field_type = types.get(ty);
                if cur_field_type.dirty_transparency_cache
                    || !cur_field_type.is_transparent()
                    || !cur_field_type.get_transparent(cur_entry.intensity() - 1)
                {
                    dirty_transparency_cache = true;
                }
                context.field_mut(here).remove(types, ty);
                context.set_bubble_dirty(in_bubble, dirty_transparency_cache, pos);
                next = context.field(here).next_type(Some(ty));
                continue;
            }

            dirty_transparency_cache |= types.get(ty).dirty_transparency_cache;

            if types.get(ty).has_fire {
                has_fire = true;
            }

            let is_newborn = cur_entry.age() == 0;
            let cur_field_type_id = if is_newborn { known.null } else { ty };
            let cur_field_type = types.get(cur_field_type_id);

            if !is_newborn {
                let chance = context.entry(here, ty).intensity_upgrade_chance(types);
                if chance > 0 && context.dice.one_in(chance) {
                    let duration = context.entry(here, ty).intensity_upgrade_duration(types);
                    if duration > 0 && context.time.once_every_this_tick(duration) {
                        let changed_intensity = context.intensity_of(here, ty) + 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                    }
                }
            }

            let terrain = context.store.terrain(pos, local);
            let frn = context.store.furniture(pos, local);
            let md = context.map_data;
            let tf = |flag: MapFlag| {
                md.terrain_has_flag(terrain, flag) || md.furniture_has_flag(frn, flag)
            };

            if md.terrain_has_flag(terrain, MapFlag::Swimmable) {
                let speedup = types.get(ty).underwater_age_speedup;
                context.mod_age(here, ty, speedup);
            }

            if cur_field_type_id == known.fire {
                let changed_age = context.age(here, ty).max(-24 * HOURS);
                context.set_age(here, ty, changed_age);

                let can_spread = !tf(MapFlag::FireContainer);
                let no_floor = md.terrain_has_flag(terrain, MapFlag::NoFloor);
                let can_burn = !no_floor
                    && can_spread
                    && (context.check_flammable_terrain(terrain)
                        || context.check_flammable_furniture(frn));
                let is_sealed = tf(MapFlag::Sealed) && !tf(MapFlag::AllowFieldEffect);

                let tick_turns = context.time.turns_this_tick;
                let tick_duration = context.time.duration_this_tick();
                let mut time_added: Turns = 0;

                if !is_sealed && context.items.count(here) > 0 {
                    let mut new_content = Vec::new();
                    let mut frd = FireData {
                        fire_intensity: context.intensity_of(here, ty),
                        contained: !can_spread,
                        ..FireData::default()
                    };
                    let max_c = context.intensity_of(here, ty) * 2;
                    let mut consumed = 0;
                    let mut index = 0;
                    while index < context.items.count(here) && consumed < max_c {
                        let old_weight = context.items.weight_g(here, index);
                        let destroyed = context.items.burn(here, index, &mut frd, context.dice);
                        let new_weight = if destroyed {
                            0
                        } else {
                            context.items.weight_g(here, index)
                        };
                        if old_weight != new_weight {
                            new_content.extend(context.items.burnproducts(
                                here,
                                index,
                                old_weight - new_weight,
                            ));
                        }
                        if destroyed {
                            new_content.extend(context.items.take_removable_contents(here, index));
                            context.items.erase(here, index);
                            consumed += 1;
                        } else {
                            index += 1;
                        }
                    }
                    for prod in new_content {
                        context.items.push(here, prod);
                    }
                    time_added = context
                        .dice
                        .roll_remainder(f64::from(frd.fuel_produced * tick_turns as f32));
                }

                if can_burn {
                    if md.terrain_has_flag(terrain, MapFlag::Swimmable) {
                        context.mod_age(here, ty, 4 * MINUTES * tick_turns);
                    }
                    let fire_intensity = context.intensity_of(here, ty);
                    let burns_surface_away = |dice: &mut dyn Dice| {
                        fire_intensity > 1 && dice.one_in(200 - fire_intensity * 50)
                    };
                    if tf(MapFlag::Flammable) {
                        time_added += tick_duration * (5 - fire_intensity);
                        if burns_surface_away(context.dice) {
                            context.store.set_terrain(pos, local, md.dirt_terrain());
                        }
                    } else if tf(MapFlag::FlammableHard) && context.dice.one_in(3) {
                        time_added += tick_duration * (4 - fire_intensity);
                        if burns_surface_away(context.dice) {
                            context.store.set_terrain(pos, local, md.dirt_terrain());
                        }
                    } else if md.terrain_has_flag(terrain, MapFlag::FlammableAsh) {
                        time_added += tick_duration * (5 - fire_intensity);
                        if burns_surface_away(context.dice) {
                            context.store.set_terrain(pos, local, md.dirt_terrain());
                        }
                    } else if md.furniture_has_flag(frn, MapFlag::FlammableAsh) {
                        time_added += tick_duration * (5 - fire_intensity);
                        if burns_surface_away(context.dice) {
                            context.store.set_furniture(pos, local, md.ash_furniture());
                        }
                    }
                }

                if time_added != 0 {
                    let changed_age = context.age(here, ty);
                    context.set_age(here, ty, changed_age - time_added);
                } else if can_burn {
                    let fire_intensity = context.intensity_of(here, ty);
                    context.mod_age(here, ty, 10 * fire_intensity * tick_turns);
                }

                if can_spread && pos.z < OVERMAP_HEIGHT && context.intensity_of(here, ty) == 3 {
                    let above_pos = pos.offset(0, 0, 1);
                    if context.store.fields(above_pos).is_some() {
                        let above = SubmapTile {
                            submap: above_pos,
                            local,
                        };
                        let above_terrain = context.store.terrain(above_pos, local);
                        if md.terrain_has_flag(above_terrain, MapFlag::NoFloor)
                            || md.terrain_has_flag(above_terrain, MapFlag::Flammable)
                            || md.terrain_has_flag(above_terrain, MapFlag::FlammableAsh)
                            || md.terrain_has_flag(above_terrain, MapFlag::FlammableHard)
                        {
                            if context.has(above, known.fire) {
                                context
                                    .field_mut(above)
                                    .find_mut(known.fire)
                                    .unwrap()
                                    .mod_age(-2);
                            } else {
                                context.add_raw(above, known.fire, 1, 0, true);
                            }
                        }
                    }
                }

                let pit_terrain = md.pit_terrain();
                let in_pit = can_spread && terrain == pit_terrain;
                let mut adjacent_fires = 0;

                if can_spread && context.intensity_of(here, ty) > 1 && context.dice.one_in(3) {
                    let end_it = context.dice.rng(0, 7) as usize;
                    for step in 0..8usize {
                        if context.age(here, ty) >= 0 {
                            continue;
                        }
                        let direction = (end_it + 1 + step) % 8;
                        let Some(dst) =
                            context.neighbor_tile(pos, local, EIGHT_DIRECTIONS[direction])
                        else {
                            continue;
                        };
                        let dstfld = context.field(dst).find(known.fire).cloned();
                        if let Some(df) = &dstfld {
                            if (df.intensity() <= context.intensity_of(here, ty)
                                || df.age() > context.age(here, ty))
                                && (in_pit == (context.terrain(dst) == pit_terrain))
                            {
                                if df.intensity() < 2 {
                                    context
                                        .field_mut(dst)
                                        .find_mut(known.fire)
                                        .unwrap()
                                        .set_intensity(types, df.intensity() + 1);
                                }
                                context
                                    .field_mut(dst)
                                    .find_mut(known.fire)
                                    .unwrap()
                                    .mod_age(-5 * MINUTES);
                                context.mod_age(here, ty, 5 * MINUTES);
                            }
                            adjacent_fires += 1;
                        }
                    }
                } else if context.age(here, ty) < 0 && context.intensity_of(here, ty) < 3 {
                    let mut maximum_intensity;
                    if context.age(here, ty) < -500 * MINUTES {
                        maximum_intensity = 3;
                    } else {
                        for direction in EIGHT_DIRECTIONS {
                            if let Some(dst) = context.neighbor_tile(pos, local, direction)
                                && context.has(dst, known.fire)
                            {
                                adjacent_fires += 1;
                            }
                        }
                        maximum_intensity =
                            1 + i32::from(adjacent_fires >= 3) + i32::from(adjacent_fires >= 7);
                        if maximum_intensity < 2 && context.age(here, ty) < -50 * MINUTES {
                            maximum_intensity = 2;
                        }
                    }
                    if context.intensity_of(here, ty) < maximum_intensity {
                        let changed_intensity = context.intensity_of(here, ty) + 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                        let changed_intensity = context.intensity_of(here, ty);
                        context.mod_age(here, ty, 10 * MINUTES * changed_intensity);
                    }
                }
                let _ = adjacent_fires;

                if can_spread {
                    let end_i = context.dice.rng(0, 7) as usize;
                    for step in 0..8usize {
                        let ci = context.intensity_of(here, ty);
                        if context.dice.one_in(ci * 2) {
                            continue;
                        }
                        let Some(dst) = context.neighbor_tile(
                            pos,
                            local,
                            EIGHT_DIRECTIONS[(end_i + 1 + step) % 8],
                        ) else {
                            continue;
                        };
                        if context.has(dst, known.fire) {
                            continue;
                        }
                        let dter = context.store.terrain(dst.submap, dst.local);
                        let dfur = context.store.furniture(dst.submap, dst.local);
                        if in_pit != (dter == pit_terrain) {
                            continue;
                        }
                        let nearweb = context.has(dst, known.web);
                        let mut spread_chance = 25 * (ci - 1);
                        if nearweb {
                            spread_chance = 50 + spread_chance / 2;
                        }
                        let dst_has_flammable_items = context.any_flammable_item(dst);
                        let power = ci + i32::from(context.dice.one_in(5));
                        let dflag = |flag: MapFlag| {
                            md.terrain_has_flag(dter, flag) || md.furniture_has_flag(dfur, flag)
                        };
                        let can_ignite = context.dice.rng(1, 100) < spread_chance
                            && (context.check_flammable_terrain(dter)
                                || context.check_flammable_furniture(dfur)
                                || nearweb)
                            && ((power >= 3
                                && context.age(here, ty) < 0
                                && context.dice.one_in(20))
                                || (power >= 2
                                    && dflag(MapFlag::Flammable)
                                    && context.dice.one_in(2))
                                || (power >= 2
                                    && dflag(MapFlag::FlammableAsh)
                                    && context.dice.one_in(2))
                                || (power >= 3
                                    && dflag(MapFlag::FlammableHard)
                                    && context.dice.one_in(5))
                                || nearweb
                                || (dst_has_flammable_items && context.dice.one_in(5)));
                        if can_ignite {
                            if context.sub_add_field(Some(dst), known.fire, 1, 0) {
                                context
                                    .field_mut(dst)
                                    .find_mut(known.fire)
                                    .unwrap()
                                    .set_age(2 * MINUTES);
                                context.mod_age(here, ty, MINUTES);
                            }
                            if nearweb {
                                context
                                    .field_mut(dst)
                                    .entry_mut(known.web)
                                    .unwrap()
                                    .set_intensity(types, 0);
                            }
                        }
                    }
                }

                if no_floor && pos.z > -OVERMAP_DEPTH {
                    let below_pos = pos.offset(0, 0, -1);
                    if context.store.fields(below_pos).is_some() {
                        let below = SubmapTile {
                            submap: below_pos,
                            local,
                        };
                        if context.has(below, known.fire) {
                            let bi = context.field(below).find(known.fire).unwrap().intensity();
                            let ci = context.intensity_of(here, ty);
                            let mut new_i = ci.max(bi);
                            if new_i < 3 && ci == bi {
                                new_i += 1;
                            }
                            if bi < 3 || context.dice.one_in(10) {
                                context.set_intensity_of(here, ty, ci - 1);
                            }
                            context
                                .field_mut(below)
                                .find_mut(known.fire)
                                .unwrap()
                                .set_intensity(types, new_i);
                        } else {
                            context.add_raw(below, known.fire, 1, 0, true);
                            let changed_intensity = context.intensity_of(here, ty) - 1;
                            context.set_intensity_of(here, ty, changed_intensity);
                        }
                    }
                }
            }

            if !is_newborn && context.entry(here, ty).gas_can_spread(types) {
                let gas_pct = cur_field_type.percent_spread;
                if gas_pct > 0
                    && context.intensity_of(here, ty) > 1
                    && !context.store.floor_cache(pos, local)
                    && context.dice.rng(1, 100) <= gas_pct
                {
                    let mut spread_done = false;
                    if pos.z > -OVERMAP_DEPTH {
                        let below_pos = pos.offset(0, 0, -1);
                        if context.store.fields(below_pos).is_some() {
                            let dst = SubmapTile {
                                submap: below_pos,
                                local,
                            };
                            if context.gas_can_spread_sub(
                                ty,
                                context.intensity_of(here, ty),
                                Some(dst),
                            ) {
                                context.gas_spread_sub(here, ty, dst);
                                spread_done = true;
                            }
                        }
                    }
                    if !spread_done {
                        let start = context.dice.rng(0, 7) as usize;
                        for step in 0..8usize {
                            if spread_done {
                                continue;
                            }
                            let dst = context.neighbor_tile(
                                pos,
                                local,
                                EIGHT_DIRECTIONS[(start + step) % 8],
                            );
                            if context.gas_can_spread_sub(ty, context.intensity_of(here, ty), dst) {
                                context.gas_spread_sub(here, ty, dst.unwrap());
                                spread_done = true;
                            }
                        }
                    }
                    let outdoor_speedup = cur_field_type.outdoor_age_speedup;
                    if outdoor_speedup > 0 {
                        context.mod_age(here, ty, outdoor_speedup);
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.fungicidal_gas {
                let intensity = context.intensity_of(here, ty);
                if md.terrain_has_flag(terrain, MapFlag::Fungus)
                    && context.dice.one_in(10 / intensity)
                {
                    context.store.set_terrain(pos, local, md.dirt_terrain());
                }
                if md.furniture_has_flag(frn, MapFlag::Fungus)
                    && context.dice.one_in(10 / intensity)
                {
                    context.store.set_furniture(pos, local, md.null_furniture());
                }
            }

            if !is_newborn && cur_field_type_id == known.electricity && !context.dice.one_in(5) {
                let selfp = Some(here);
                if !context.sub_passable(selfp) && context.intensity_of(here, ty) > 1 {
                    let mut tries = 0;
                    while tries < 10
                        && context.age(here, ty) < 5 * MINUTES
                        && context.intensity_of(here, ty) > 1
                    {
                        let dx = context.dice.rng(-1, 1);
                        let dy = context.dice.rng(-1, 1);
                        if dx == 0 && dy == 0 {
                            tries += 1;
                            continue;
                        }
                        let dst = context.neighbor_tile(pos, local, (dx, dy));
                        if context.sub_passable(dst) {
                            let changed_age = context.age(here, ty) + 1;
                            context.sub_add_field(dst, known.electricity, 1, changed_age);
                            let changed_intensity = context.intensity_of(here, ty) - 1;
                            context.set_intensity_of(here, ty, changed_intensity);
                            tries = 0;
                        } else {
                            tries += 1;
                        }
                    }
                } else {
                    let mut grounded: Vec<(i32, i32)> = Vec::new();
                    for direction in EIGHT_DIRECTIONS {
                        let dst = context.neighbor_tile(pos, local, direction);
                        if dst.is_some() && !context.sub_passable(dst) {
                            grounded.push(direction);
                        }
                    }
                    if grounded.is_empty() {
                        let dx = context.dice.rng(-1, 1);
                        let dy = context.dice.rng(-1, 1);
                        let dst = context.neighbor_tile(pos, local, (dx, dy));
                        let electricity_i = dst.and_then(|tile| {
                            context
                                .field(tile)
                                .find(known.electricity)
                                .map(FieldEntry::intensity)
                        });
                        if context.sub_passable(dst)
                            && electricity_i.is_some_and(|intensity| intensity < 3)
                        {
                            let target = dst.unwrap();
                            let ei = context
                                .field(target)
                                .find(known.electricity)
                                .unwrap()
                                .intensity();
                            context
                                .field_mut(target)
                                .find_mut(known.electricity)
                                .unwrap()
                                .set_intensity(types, ei + 1);
                            let changed_intensity = context.intensity_of(here, ty) - 1;
                            context.set_intensity_of(here, ty, changed_intensity);
                        } else if context.sub_passable(dst) {
                            let changed_age = context.age(here, ty) + 1;
                            context.sub_add_field(dst, known.electricity, 1, changed_age);
                        }
                        let changed_intensity = context.intensity_of(here, ty) - 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                    }
                    while !grounded.is_empty() && context.intensity_of(here, ty) > 1 {
                        let direction = random_entry_removed(context.dice, &mut grounded);
                        let dst = context.neighbor_tile(pos, local, direction);
                        let changed_age = context.age(here, ty) + 1;
                        context.sub_add_field(dst, known.electricity, 1, changed_age);
                        let changed_intensity = context.intensity_of(here, ty) - 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.fire_vent {
                if context.intensity_of(here, ty) > 1 {
                    if context.dice.one_in(3) {
                        let changed_intensity = context.intensity_of(here, ty) - 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                    }
                } else {
                    let changed_age = context.age(here, ty);
                    context.sub_add_field(Some(here), known.flame_burst, 1, changed_age);
                    context.set_intensity_of(here, ty, 0);
                }
            }

            if !is_newborn && cur_field_type_id == known.flame_burst {
                if context.intensity_of(here, ty) > 1 {
                    let changed_intensity = context.intensity_of(here, ty) - 1;
                    context.set_intensity_of(here, ty, changed_intensity);
                } else {
                    context.set_intensity_of(here, ty, 0);
                }
            }

            if !is_newborn && cur_field_type_id == known.incendiary {
                let dx = context.dice.rng(-1, 1);
                let dy = context.dice.rng(-1, 1);
                if let Some(dst) = context.neighbor_tile(pos, local, (dx, dy)) {
                    if context.terrain_furniture_has_flag(dst, MapFlag::Flammable)
                        || context.terrain_furniture_has_flag(dst, MapFlag::FlammableAsh)
                        || context.terrain_furniture_has_flag(dst, MapFlag::FlammableHard)
                    {
                        context.sub_add_field(Some(dst), known.fire, 1, 0);
                    }
                    if context.any_flammable_item(dst) {
                        context.sub_add_field(Some(dst), known.fire, 1, 0);
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.gas_remover {
                let dx = context.dice.rng(-1, 1);
                let dy = context.dice.rng(-1, 1);
                if let Some(dst) = context.neighbor_tile(pos, local, (dx, dy)) {
                    for fty in context.field(dst).types() {
                        let definition = types.get(fty);
                        if definition.is_dangerous() && definition.phase == Phase::Gas {
                            context.field_mut(dst).remove(types, fty);
                        }
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.shock_vent {
                if context.intensity_of(here, ty) > 1 {
                    if context.dice.one_in(5) {
                        let changed_intensity = context.intensity_of(here, ty) - 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                    }
                } else {
                    context.set_intensity_of(here, ty, 3);
                    let num_bolts = context.dice.rng(3, 6);
                    for _b in 0..num_bolts {
                        let mut xdir = 0;
                        let mut ydir = 0;
                        while xdir == 0 && ydir == 0 {
                            xdir = context.dice.rng(-1, 1);
                            ydir = context.dice.rng(-1, 1);
                        }
                        let dist = context.dice.rng(4, 12);
                        let mut cx = local.x;
                        let mut cy = local.y;
                        for _n in 0..dist {
                            cx += xdir;
                            cy += ydir;
                            let delta = (cx - local.x, cy - local.y);
                            let bolt_dst = context.neighbor_tile(pos, local, delta);
                            let bi = context.dice.rng(2, 3);
                            context.sub_add_field(bolt_dst, known.electricity, bi, 0);
                            if context.dice.one_in(4) {
                                xdir = if xdir == 0 {
                                    context.dice.rng(0, 1) * 2 - 1
                                } else {
                                    0
                                };
                            }
                            if context.dice.one_in(4) {
                                ydir = if ydir == 0 {
                                    context.dice.rng(0, 1) * 2 - 1
                                } else {
                                    0
                                };
                            }
                        }
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.acid_vent {
                if context.intensity_of(here, ty) > 1 {
                    if context.age(here, ty) >= MINUTES {
                        let changed_intensity = context.intensity_of(here, ty) - 1;
                        context.set_intensity_of(here, ty, changed_intensity);
                        context.set_age(here, ty, 0);
                    }
                } else {
                    context.set_intensity_of(here, ty, 3);
                    for dx in -5..=5i32 {
                        for dy in -5..=5i32 {
                            if dx.abs() + dy.abs() > 5 {
                                continue;
                            }
                            let Some(dst) = context.neighbor_tile(pos, local, (dx, dy)) else {
                                continue;
                            };
                            let acid0 = context
                                .field(dst)
                                .find(known.acid)
                                .is_some_and(|acid| acid.intensity() == 0);
                            if acid0 {
                                let mut new_intensity = 3 - i32::midpoint(dx.abs(), dy.abs())
                                    + i32::from(context.dice.one_in(3));
                                new_intensity = new_intensity.clamp(0, 3);
                                if new_intensity > 0 {
                                    context.sub_add_field(Some(dst), known.acid, new_intensity, 0);
                                }
                            }
                        }
                    }
                }
            }

            if !is_newborn && cur_field_type_id == known.push_items {
                let mut index = 0;
                while index < context.items.count(here) {
                    if !context.items.is_rock(here, index) || context.items.age(here, index) < 1 {
                        index += 1;
                        continue;
                    }
                    context.items.set_age_zero(here, index);
                    let mut valid_dirs: Vec<(i32, i32)> = Vec::new();
                    for direction in EIGHT_DIRECTIONS {
                        if let Some(dst) = context.neighbor_tile(pos, local, direction)
                            && context.has(dst, known.push_items)
                        {
                            valid_dirs.push(direction);
                        }
                    }
                    if !valid_dirs.is_empty() {
                        let target_d = random_entry(context.dice, &valid_dirs);
                        if let Some(dst) = context.neighbor_tile(pos, local, target_d) {
                            let detached = context.items.erase(here, index);
                            context.items.push(dst, detached);
                            continue;
                        }
                    }
                    index += 1;
                }
            }

            if !is_newborn && cur_field_type_id == known.bees {
                let bee_killers = [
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
                ];
                let killed = bee_killers.iter().any(|killer| context.has(here, *killer));
                if killed {
                    context.set_intensity_of(here, ty, 0);
                } else {
                    let start = context.dice.rng(0, 7) as usize;
                    for step in 0..8usize {
                        let dst =
                            context.neighbor_tile(pos, local, EIGHT_DIRECTIONS[(start + step) % 8]);
                        if let Some(dst) = dst
                            && !context.has(dst, known.bees)
                        {
                            let (ci, ca) = (context.intensity_of(here, ty), context.age(here, ty));
                            context.add_raw(dst, known.bees, ci, ca, true);
                            context.set_intensity_of(here, ty, 0);
                        }
                    }
                }
            }

            if !is_newborn && context.entry(here, ty).extra_radiation_max(types) > 0 {
                let entry = context.entry(here, ty);
                let (lo, hi) = (
                    entry.extra_radiation_min(types),
                    entry.extra_radiation_max(types),
                );
                let extra = context.dice.rng(lo, hi);
                let radiation = context.store.radiation(pos, local);
                context.store.set_radiation(pos, local, radiation + extra);
            }

            if !is_newborn && cur_field_type.wandering_field.is_some() {
                let wtype = cur_field_type.wandering_field;
                let wintens = context.intensity_of(here, ty);
                let wradius = wintens - 1;
                for wx in -wradius..=wradius {
                    for wy in -wradius..=wradius {
                        let wl = LocalTile::new(local.x + wx, local.y + wy);
                        if wl.x < 0 || wl.x >= SUBMAP_WIDTH || wl.y < 0 || wl.y >= SUBMAP_HEIGHT {
                            continue;
                        }
                        let wt = SubmapTile {
                            submap: pos,
                            local: wl,
                        };
                        if let Some(wi) = context.field(wt).find(wtype).map(FieldEntry::intensity) {
                            if wi < wintens {
                                context
                                    .field_mut(wt)
                                    .find_mut(wtype)
                                    .unwrap()
                                    .set_intensity(types, wi + 1);
                            }
                        } else {
                            context.add_raw(wt, wtype, wintens, 0, false);
                        }
                    }
                }
            }

            let tick = context.time.duration_this_tick();
            let aged = context.age(here, ty) + tick;
            context.set_age(here, ty, aged);
            let fdata = types.get(ty);
            if fdata.half_life > 0 && context.age(here, ty) > 0 {
                let age = context.age(here, ty);
                if context.dice.dice(2, age) > fdata.half_life {
                    context.set_age(here, ty, 0);
                    let changed_intensity = context.intensity_of(here, ty) - 1;
                    context.set_intensity_of(here, ty, changed_intensity);
                }
            }

            if !context.entry(here, ty).is_alive() {
                context.store.fields_mut(pos).unwrap().field_count -= 1;
                let removed = types.get(ty);
                dirty_transparency_cache = dirty_transparency_cache
                    || removed.dirty_transparency_cache
                    || !removed.is_transparent();
                context.field_mut(here).remove(types, ty);
            }
            next = context.field(here).next_type(Some(ty));

            context.set_bubble_dirty(in_bubble, dirty_transparency_cache, pos);
        }
    }

    compact_field_cache(context.store, pos);
    has_fire
}

/// Drops tiles without a displayed field from the submap's field cache, and
/// duplicates, in one pass that keeps the first occurrence of each tile.
///
/// # Panics
///
/// When the submap at `pos` is not loaded.
#[expect(clippy::expect_used, reason = "only called on a loaded submap")]
#[expect(clippy::cast_sign_loss, reason = "cached tiles lie inside the submap")]
#[expect(
    clippy::indexing_slicing,
    reason = "cached tiles lie inside the submap"
)]
pub fn compact_field_cache(store: &mut dyn SubmapStore, pos: SubmapPosition) {
    let submap = store.fields_mut(pos).expect("loaded");
    let mut seen = [false; (SUBMAP_WIDTH * SUBMAP_HEIGHT) as usize];
    let cache = std::mem::take(&mut submap.field_cache);
    let kept: Vec<LocalTile> = cache
        .into_iter()
        .filter(|local| {
            if !submap.get(*local).displayed_field_type().is_some() {
                return false;
            }
            let index = (local.x + local.y * SUBMAP_WIDTH) as usize;
            if seen[index] {
                return false;
            }
            seen[index] = true;
            true
        })
        .collect();
    submap.field_cache = kept;
}
