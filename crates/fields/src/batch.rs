use crate::content::FieldTypes;
use crate::ports::SubmapStore;
use crate::process::compact_field_cache;
use crate::storage::SubmapPosition;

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
///
/// # Panics
///
/// When the store unloads the submap while the batch runs.
#[expect(
    clippy::unwrap_used,
    reason = "the submap was loaded on entry, and each type walked is a key of its tile"
)]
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
    let positions = submap.field_cache.clone();
    for local in positions {
        let submap = store.fields_mut(position).unwrap();
        if !submap.get(local).displayed_field_type().is_some() {
            continue;
        }
        let mut next = submap.get(local).next_type(None);
        while let Some(field_type) = next {
            let submap = store.fields_mut(position).unwrap();
            let field = submap.get_mut(local);
            let entry = field.entry_mut(field_type).unwrap();
            if entry.is_alive() {
                let definition = types.get(field_type);
                if !definition.has_fire {
                    if definition.half_life > 0 {
                        let half_life = definition.half_life;
                        let current_age = entry.age();
                        let intensity = entry.intensity();
                        let (drops, remaining_age) =
                            compute_field_decay(intensity, half_life, current_age, turns);
                        if drops > 0 {
                            entry.set_intensity(types, intensity - drops);
                            entry.set_age(remaining_age);
                            if !entry.is_alive() {
                                submap.field_count -= 1;
                                let field = submap.get_mut(local);
                                field.remove(types, field_type);
                                next = field.next_type(Some(field_type));
                                continue;
                            }
                        } else {
                            entry.mod_age(turns);
                        }
                    } else {
                        entry.mod_age(turns);
                    }
                }
            }
            next = store
                .fields(position)
                .unwrap()
                .get(local)
                .next_type(Some(field_type));
        }
    }
    compact_field_cache(store, position);
}
