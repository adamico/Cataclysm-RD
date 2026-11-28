use crate::content::{FieldTypeId, Phase, Turns};
use crate::creatures::creature_in_field;
use crate::map_context::MapContext;
use crate::quirks::LibstdcxxPriorityQueue;
use crate::storage::Tripoint;
use dice::random_entry_removed;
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
    pub quantity: i32,
    /// The chance in 100 of emitting each time.
    pub chance: i32,
}

impl MapContext<'_> {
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
        if !self.insert_field(point, field_type, intensity, age) {
            return false;
        }
        if hit_player
            && let Some(player) = self.player
            && point == self.combat.position(player)
        {
            creature_in_field(self, player);
        }
        true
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

/// The three tiles next to `position` that block wind blowing from `wind_direction`
/// (in degrees). A negative direction gives three default points.
pub fn wind_blockers(wind_direction: i32, position: Tripoint) -> (Tripoint, Tripoint, Tripoint) {
    let neighbour = |(offset_x, offset_y): (i32, i32)| position.offset(offset_x, offset_y);
    WIND_BLOCKERS
        .iter()
        .find(|(threshold, _)| wind_direction >= *threshold)
        .map_or_else(Default::default, |(_, [first, second, third])| {
            (neighbour(*first), neighbour(*second), neighbour(*third))
        })
}

/// Lets an emitter put out its field at `position`, with its chance scaled by
/// `multiplier`. A chance over 100 emits more field instead.
#[expect(
    clippy::cast_precision_loss,
    reason = "the Baseline scales the int chance and quantity as floats"
)]
pub fn emit_field(
    context: &mut MapContext<'_>,
    position: Tripoint,
    emitter: Option<&Emit>,
    multiplier: f32,
) {
    let Some(emitter) = emitter else { return };
    let chance = emitter.chance as f32 * multiplier;
    if context.dice.x_in_y(f64::from(chance), 100.0) {
        let quantity = if chance > 100.0 {
            context
                .dice
                .roll_remainder(f64::from(emitter.quantity as f32 * chance / 100.0f32))
        } else {
            emitter.quantity
        };
        propagate_field(
            context,
            position,
            emitter.field,
            quantity,
            emitter.intensity,
        );
    }
}

#[derive(Clone, Copy)]
struct QueuedTile {
    distance: i32,
    point: Tripoint,
}

/// Spreads `amount` of field of type `field_type` out from `center`, up to
/// `max_intensity` per tile, nearest tiles first. Tiles the same distance away
/// fill in random order, and gas seeps through permeable tiles.
///
/// Ties between tiles the same distance away come out of the queue in the
/// Baseline's heap order ([`LibstdcxxPriorityQueue`]), which the random pick
/// among them depends on.
pub fn propagate_field(
    context: &mut MapContext<'_>,
    center: Tripoint,
    field_type: FieldTypeId,
    mut amount: i32,
    max_intensity: i32,
) {
    let mut open = LibstdcxxPriorityQueue::new(|first: &QueuedTile, second: &QueuedTile| {
        first.distance > second.distance
    });
    let mut closed: BTreeSet<Tripoint> = BTreeSet::new();
    open.push(QueuedTile {
        distance: 0,
        point: center,
    });

    let not_gas = context.types.get(field_type).phase != Phase::Gas;

    while amount > 0 && !open.is_empty() {
        if closed.contains(&open.top().point) {
            open.pop();
            continue;
        }

        let mut front: Vec<QueuedTile> = vec![*open.top()];
        let front_intensity = context.get_field_intensity(open.top().point, field_type);
        open.pop();
        while !open.is_empty()
            && context.get_field_intensity(open.top().point, field_type) == front_intensity
        {
            if !closed.contains(&open.top().point) {
                front.push(*open.top());
            }
            open.pop();
        }

        let front_size = i32::try_from(front.len()).unwrap_or(i32::MAX);
        let increment = 1.max(amount / front_size);

        while !front.is_empty() {
            let blast = random_entry_removed(context.dice, &mut front).point;
            closed.insert(blast);
            let current_intensity = context.get_field_intensity(blast, field_type);
            if current_intensity < max_intensity {
                let bonus = (max_intensity - current_intensity).min(increment);
                context.mod_field_intensity(blast, field_type, bonus);
                amount -= bonus;
            } else {
                amount -= 1;
            }

            if amount <= 0 {
                return;
            }

            for (offset_x, offset_y) in NEIGHBOUR_OFFSETS {
                let neighbour = blast.offset(offset_x, offset_y);
                if closed.contains(&neighbour) {
                    continue;
                }
                if context.map.impassable(neighbour)
                    && (not_gas || !context.map.permeable(neighbour))
                {
                    closed.insert(neighbour);
                    continue;
                }
                if !context.map.obstructed_by_vehicle_rotation(blast, neighbour) {
                    open.push(QueuedTile {
                        distance: context.map.distance(center, neighbour),
                        point: neighbour,
                    });
                }
            }
        }
    }
}
