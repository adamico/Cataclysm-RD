use crate::content::{FieldTypeId, FieldTypes, Phase, Turns};
use crate::field::FieldEntry;
use crate::ports::{BubbleCaches, BubbleMap, Combat, CreatureId, SubmapStore};
use crate::quirks::LibstdcxxPriorityQueue;
use crate::storage::{SubmapTile, Tripoint};
use dice::{Dice, random_entry_removed};
use std::collections::BTreeSet;

const HOT_AIR_PUFFS: usize = 5;

const NEIGHBOUR_OFFSETS: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
    (1, 1),
];

const EAST: (i32, i32) = (1, 0);
const NORTH_EAST: (i32, i32) = (1, -1);
const SOUTH_EAST: (i32, i32) = (1, 1);
const SOUTH: (i32, i32) = (0, 1);
const SOUTH_WEST: (i32, i32) = (-1, 1);
const WEST: (i32, i32) = (-1, 0);
const NORTH_WEST: (i32, i32) = (-1, -1);
const NORTH: (i32, i32) = (0, -1);

const WIND_BLOCKERS: [(i32, [(i32, i32); 3]); 9] = [
    (330, [EAST, NORTH_EAST, SOUTH_EAST]),
    (301, [SOUTH_EAST, EAST, SOUTH]),
    (240, [SOUTH, SOUTH_WEST, SOUTH_EAST]),
    (211, [SOUTH_WEST, WEST, SOUTH]),
    (150, [WEST, NORTH_WEST, SOUTH_WEST]),
    (121, [NORTH_WEST, NORTH, WEST]),
    (60, [NORTH, NORTH_WEST, NORTH_EAST]),
    (31, [NORTH_EAST, EAST, NORTH]),
    (0, [EAST, NORTH_EAST, SOUTH_EAST]),
];

/// What an emitter puts out: a monster, an item or furniture that emits a field.
#[derive(Clone, Debug)]
pub struct Emit {
    /// The field type emitted.
    pub field: FieldTypeId,
    /// The highest intensity the emitted field reaches.
    pub intensity: i32,
    /// How much field is emitted, spread over tiles.
    pub qty: i32,
    /// The chance in 100 of emitting each time.
    pub chance: i32,
}

/// What the rules that work across the Reality bubble need: Fields' Content,
/// the **Ports** they reach the bubble and Combat through, and the dice.
/// These rules work in absolute map squares.
pub struct MapContext<'a> {
    /// The field types.
    pub types: &'a FieldTypes,
    /// The loaded submaps.
    pub store: &'a mut dyn SubmapStore,
    /// The caches a field change invalidates.
    pub caches: &'a mut dyn BubbleCaches,
    /// The bubble's geometry.
    pub map: &'a dyn BubbleMap,
    /// Where harm to creatures goes.
    pub combat: &'a mut dyn Combat,
    /// The dice every drawing rule takes.
    pub dice: &'a mut dyn Dice,
    /// The player, whom a field added on their tile hits at once.
    pub player: Option<CreatureId>,
    /// The current turn, counted from the start of the game: the turn of
    /// the replay units the creature rules start.
    pub turn: Turns,
}

type GasBlast = (f32, Tripoint);

impl MapContext<'_> {
    fn tile(&self, point: Tripoint) -> Option<SubmapTile> {
        let (submap, local) = point.split();
        self.store.fields(submap)?;
        Some(SubmapTile { submap, local })
    }

    /// The intensity of the field of `field_type` at `point`: 0 when there is
    /// none, or when its submap isn't loaded.
    pub fn get_field_intensity(&self, point: Tripoint, field_type: FieldTypeId) -> i32 {
        let Some(tile) = self.tile(point) else {
            return 0;
        };
        self.store
            .fields(tile.submap)
            .and_then(|fields| fields.get(tile.local).find(field_type))
            .map_or(0, FieldEntry::intensity)
    }

    fn store_add_field(
        &mut self,
        point: Tripoint,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        if !field_type.is_some() {
            return false;
        }
        let Some(tile) = self.tile(point) else {
            return false;
        };
        let intensity = intensity.min(self.types.get(field_type).max_intensity());
        if intensity <= 0 {
            return false;
        }
        self.store.mark_not_uniform(tile.submap);
        let types = self.types;
        let Some(submap) = self.store.fields_mut(tile.submap) else {
            return false;
        };
        if submap
            .get_mut(tile.local)
            .add(types, field_type, intensity, age)
        {
            submap.field_count += 1;
            submap.field_cache.push(tile.local);
        }
        self.caches.field_added(point, field_type);
        true
    }

    /// Adds a field of `field_type` at `point`, or strengthens the one there.
    /// With `hit_player`, a field added on the player's tile acts on them at once.
    /// False when nothing was added.
    pub fn add_field(
        &mut self,
        point: Tripoint,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
        hit_player: bool,
    ) -> bool {
        if !self.store_add_field(point, field_type, intensity, age) {
            return false;
        }
        if hit_player
            && let Some(player) = self.player
            && point == self.combat.pos(player)
        {
            crate::creatures::creature_in_field(self, player);
        }
        true
    }

    fn store_remove_field(&mut self, point: Tripoint, field_type: FieldTypeId) -> bool {
        let Some(tile) = self.tile(point) else {
            return false;
        };
        let types = self.types;
        let Some(submap) = self.store.fields_mut(tile.submap) else {
            return false;
        };
        if !submap.get_mut(tile.local).remove(types, field_type) {
            return false;
        }
        submap.field_count -= 1;
        self.caches.field_removed(point, field_type);
        true
    }

    /// Changes the intensity of the field of `field_type` at `point` by
    /// `offset`, adding the field or removing it as needed. A submap with no
    /// fields counted finds no field to change. Returns the new intensity.
    pub fn mod_field_intensity(
        &mut self,
        point: Tripoint,
        field_type: FieldTypeId,
        offset: i32,
    ) -> i32 {
        let Some(tile) = self.tile(point) else {
            return 0;
        };
        let types = self.types;
        let Some(submap) = self.store.fields_mut(tile.submap) else {
            return 0;
        };
        let has_any = submap.field_count > 0;
        if has_any && let Some(entry) = submap.get_mut(tile.local).find_mut(field_type) {
            let adjusted = entry.intensity() + offset;
            if adjusted > 0 {
                return entry.set_intensity(types, adjusted);
            }
            self.store_remove_field(point, field_type);
            return 0;
        }
        if offset <= 0 {
            return 0;
        }
        if self.store_add_field(point, field_type, offset, 0) {
            offset
        } else {
            0
        }
    }
}

/// Puffs hot air of `intensity` (1 to 4) around `point`: five puffs, each on a
/// random tile next to it or on it. Any other intensity does nothing.
///
/// Each puff draws its x offset before its y offset, the order the Reference
/// build evaluates them in.
pub fn create_hot_air(context: &mut MapContext<'_>, point: Tripoint, intensity: i32) {
    let known = &context.types.known;
    let hot_air = match intensity {
        1 => known.hot_air1,
        2 => known.hot_air2,
        3 => known.hot_air3,
        4 => known.hot_air4,
        _ => return,
    };
    for _ in 0..HOT_AIR_PUFFS {
        let offset_x = context.dice.rng(-1, 1);
        let offset_y = context.dice.rng(-1, 1);
        context.add_field(point.offset(offset_x, offset_y), hot_air, 1, 0, true);
    }
}

/// The three tiles next to `pos` that block wind blowing from `winddirection`
/// (in degrees). A negative direction gives three default points.
pub fn get_wind_blockers(winddirection: i32, pos: Tripoint) -> (Tripoint, Tripoint, Tripoint) {
    let mut blockers = (
        Tripoint::default(),
        Tripoint::default(),
        Tripoint::default(),
    );
    for (threshold, [first, second, third]) in WIND_BLOCKERS {
        if winddirection >= threshold {
            blockers = (
                pos.offset(first.0, first.1),
                pos.offset(second.0, second.1),
                pos.offset(third.0, third.1),
            );
            break;
        }
    }
    blockers
}

/// Lets an emitter put out its field at `pos`, with its chance scaled by
/// `mul`. A chance over 100 emits more field instead.
#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline scales the int chance and quantity as floats"
)]
pub fn emit_field(context: &mut MapContext<'_>, pos: Tripoint, src: Option<&Emit>, mul: f32) {
    let Some(src) = src else { return };
    let chance = src.chance as f32 * mul;
    if context.dice.x_in_y(f64::from(chance), 100.0) {
        let qty = if chance > 100.0 {
            context
                .dice
                .roll_remainder(f64::from(src.qty as f32 * chance / 100.0f32))
        } else {
            src.qty
        };
        propagate_field(context, pos, src.field, qty, src.intensity);
    }
}

/// Spreads `amount` of field of type `field_type` out from `center`, up to
/// `max_intensity` per tile, nearest tiles first. Tiles the same distance away
/// fill in random order, and gas seeps through permeable tiles.
///
/// Ties between tiles the same distance away come out of the queue in the
/// Baseline's heap order ([`LibstdcxxPriorityQueue`]), which the random pick
/// among them depends on.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "the Baseline divides by the front's size as an int and queues distances as floats"
)]
pub fn propagate_field(
    context: &mut MapContext<'_>,
    center: Tripoint,
    field_type: FieldTypeId,
    mut amount: i32,
    max_intensity: i32,
) {
    let mut open =
        LibstdcxxPriorityQueue::new(|first: &GasBlast, second: &GasBlast| first.0 > second.0);
    let mut closed: BTreeSet<Tripoint> = BTreeSet::new();
    open.push((0.0, center));

    let not_gas = context.types.get(field_type).phase != Phase::Gas;

    while amount > 0 && !open.is_empty() {
        if closed.contains(&open.top().1) {
            open.pop();
            continue;
        }

        let mut gas_front: Vec<GasBlast> = vec![*open.top()];
        let front_intensity = context.get_field_intensity(open.top().1, field_type);
        open.pop();
        while !open.is_empty()
            && context.get_field_intensity(open.top().1, field_type) == front_intensity
        {
            if !closed.contains(&open.top().1) {
                gas_front.push(*open.top());
            }
            open.pop();
        }

        let increment = 1.max(amount / gas_front.len() as i32);

        while !gas_front.is_empty() {
            let blast = random_entry_removed(context.dice, &mut gas_front);
            closed.insert(blast.1);
            let current_intensity = context.get_field_intensity(blast.1, field_type);
            if current_intensity < max_intensity {
                let bonus = (max_intensity - current_intensity).min(increment);
                context.mod_field_intensity(blast.1, field_type, bonus);
                amount -= bonus;
            } else {
                amount -= 1;
            }

            if amount <= 0 {
                return;
            }

            for (offset_x, offset_y) in NEIGHBOUR_OFFSETS {
                let neighbour = blast.1.offset(offset_x, offset_y);
                if closed.contains(&neighbour) {
                    continue;
                }
                if context.map.impassable(neighbour)
                    && (not_gas || !context.map.permeable(neighbour))
                {
                    closed.insert(neighbour);
                    continue;
                }
                if !context
                    .map
                    .obstructed_by_vehicle_rotation(blast.1, neighbour)
                {
                    open.push((context.map.rl_dist(center, neighbour) as f32, neighbour));
                }
            }
        }
    }
}
