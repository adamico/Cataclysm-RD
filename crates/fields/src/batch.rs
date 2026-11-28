use crate::content::{FieldTypeId, FieldTypes};
use crate::ports::SubmapStore;
use crate::process::compact_field_cache;
use crate::storage::{LocalTile, SubmapFields, SubmapPosition};

/// The opt-in switch for batch decay, an **Approximation** (ADR 0004).
///
/// When a submap comes back after turns it did not simulate, the Baseline
/// replaces the per-turn half-life decay roll with a deterministic linear
/// drop. That is not **Gameplay equivalence** with running those turns, and
/// replay does not check it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum BatchDecay {
    /// Do nothing (the default): the caller simulates the turns or accepts the gap.
    #[default]
    Off,
    /// The Baseline's linear decay.
    Approximate,
}

/// Linear decay over `elapsed_turns`: returns how many intensity levels the
/// entry drops (at most `current_intensity`) and the age it is left with.
pub fn compute_field_decay(
    current_intensity: i32,
    half_life_turns: i32,
    current_age_turns: i32,
    elapsed_turns: i32,
) -> (i32, i32) {
    if half_life_turns <= 0 || current_intensity <= 0 {
        return (0, current_age_turns + elapsed_turns);
    }
    let total_age = current_age_turns + elapsed_turns;
    let drops = total_age / half_life_turns;
    let remaining = total_age % half_life_turns;
    (drops.min(current_intensity), remaining)
}

/// Batch decay of the submap at `position` over `turns` unsimulated turns,
/// when `mode` opts in. Fire is never batch-decayed, dead entries are left
/// for the next pass, and nothing is drawn.
pub fn batch_turns_field(
    mode: BatchDecay,
    types: &FieldTypes,
    store: &mut dyn SubmapStore,
    position: SubmapPosition,
    turns: i32,
) {
    if mode == BatchDecay::Off {
        return;
    }
    let Some(submap) = store.fields_mut(position) else {
        return;
    };
    if turns <= 0 || submap.field_count == 0 {
        return;
    }
    for local in submap.field_cache.clone() {
        if !submap.get(local).displayed_field_type().is_some() {
            continue;
        }
        let mut next = submap.get(local).next_type(None);
        while let Some(field_type) = next {
            decay_entry(types, submap, local, field_type, turns);
            next = submap.get(local).next_type(Some(field_type));
        }
    }
    compact_field_cache(store, position);
}

fn decay_entry(
    types: &FieldTypes,
    submap: &mut SubmapFields,
    local: LocalTile,
    field_type: FieldTypeId,
    turns: i32,
) {
    let definition = types.get(field_type);
    let Some(entry) = submap.get_mut(local).entry_mut(field_type) else {
        return;
    };
    if !entry.is_alive() || definition.has_fire {
        return;
    }
    let intensity = entry.intensity();
    let (drops, remaining_age) =
        compute_field_decay(intensity, definition.half_life, entry.age(), turns);
    if drops <= 0 {
        entry.mod_age(turns);
        return;
    }
    entry.set_intensity(types, intensity - drops);
    entry.set_age(remaining_age);
    if !entry.is_alive() {
        submap.field_count -= 1;
        submap.get_mut(local).remove(types, field_type);
    }
}
