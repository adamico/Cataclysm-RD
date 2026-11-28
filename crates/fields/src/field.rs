use crate::content::{FieldTypeId, FieldTypes, Phase, StackingType, Turns};
use std::collections::BTreeMap;
use std::ops::Bound;

/// One field of one type on a tile, with its intensity and age.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEntry {
    field_type: FieldTypeId,
    intensity: i32,
    age: Turns,
    is_alive: bool,
}

impl Default for FieldEntry {
    fn default() -> Self {
        Self {
            field_type: FieldTypeId::NULL,
            intensity: 1,
            age: 0,
            is_alive: false,
        }
    }
}

impl FieldEntry {
    /// A live entry. Unlike [`FieldEntry::set_intensity`], this does not clamp
    /// the intensity.
    pub fn new(field_type: FieldTypeId, intensity: i32, age: Turns) -> Self {
        Self {
            field_type,
            intensity,
            age,
            is_alive: true,
        }
    }
    /// Its field type.
    pub fn field_type(&self) -> FieldTypeId {
        self.field_type
    }
    /// Its intensity, from 1 to its type's maximum.
    pub fn intensity(&self) -> i32 {
        self.intensity
    }
    /// Its age.
    pub fn age(&self) -> Turns {
        self.age
    }
    /// False once its intensity has been set to zero or below; a dead entry
    /// is cleaned up on the next pass.
    pub fn is_alive(&self) -> bool {
        self.is_alive
    }
    /// Sets the intensity and returns the stored value: the entry lives only
    /// while `new_intensity > 0`, and the stored value is clamped to
    /// `1..=max_intensity`.
    pub fn set_intensity(&mut self, types: &FieldTypes, new_intensity: i32) -> i32 {
        self.is_alive = new_intensity > 0;
        self.intensity = new_intensity
            .min(types.get(self.field_type).max_intensity())
            .max(1);
        self.intensity
    }
    /// Sets the age and returns it.
    pub fn set_age(&mut self, age: Turns) -> Turns {
        self.age = age;
        age
    }
    /// Adds `delta` to the age and returns the new age.
    pub fn mod_age(&mut self, delta: Turns) -> Turns {
        self.set_age(self.age + delta)
    }

    /// The least extra radiation at this intensity.
    pub fn extra_radiation_min(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .extra_radiation_min
    }
    /// The most extra radiation at this intensity.
    pub fn extra_radiation_max(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .extra_radiation_max
    }
    /// The least radiation Harm at this intensity.
    pub fn radiation_hurt_damage_min(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .radiation_hurt_damage_min
    }
    /// The most radiation Harm at this intensity.
    pub fn radiation_hurt_damage_max(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .radiation_hurt_damage_max
    }
    /// The chance, at this intensity, that the entry grows one level.
    pub fn intensity_upgrade_chance(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .intensity_upgrade_chance
    }
    /// How old the entry must be, at this intensity, before it may grow.
    pub fn intensity_upgrade_duration(&self, types: &FieldTypes) -> Turns {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .intensity_upgrade_duration
    }
    /// Its name at this intensity.
    pub fn name<'types>(&self, types: &'types FieldTypes) -> &'types str {
        &types.get(self.field_type).level(self.intensity - 1).name
    }
    /// The move cost it adds to its tile at this intensity.
    pub fn move_cost(&self, types: &FieldTypes) -> i32 {
        types
            .get(self.field_type)
            .level(self.intensity - 1)
            .move_cost
    }
    /// Whether it may spread as a gas: alive, a gas, and with a spread chance.
    pub fn gas_can_spread(&self, types: &FieldTypes) -> bool {
        let field_type = types.get(self.field_type);
        self.is_alive && field_type.phase == Phase::Gas && field_type.percent_spread > 0
    }
}

/// One tile's fields: at most one entry per type, kept in field type id order,
/// which is the order rules run (and draw) in.
#[derive(Clone, Debug, Default)]
pub struct Field {
    entries: BTreeMap<FieldTypeId, FieldEntry>,
    displayed: FieldTypeId,
}

impl Field {
    /// The entry of `field_type`, if any. Nothing is found while no type is
    /// displayed, even if entries exist.
    pub fn find(&self, field_type: FieldTypeId) -> Option<&FieldEntry> {
        if !self.displayed.is_some() {
            return None;
        }
        self.entries.get(&field_type)
    }
    /// The entry of `field_type`, to change, under the same rule as [`Field::find`].
    pub fn find_mut(&mut self, field_type: FieldTypeId) -> Option<&mut FieldEntry> {
        if !self.displayed.is_some() {
            return None;
        }
        self.entries.get_mut(&field_type)
    }

    /// The entry of `field_type`, to change, whatever is displayed.
    pub fn entry_mut(&mut self, field_type: FieldTypeId) -> Option<&mut FieldEntry> {
        self.entries.get_mut(&field_type)
    }
    /// The entry of `field_type`, whatever is displayed.
    pub fn entry(&self, field_type: FieldTypeId) -> Option<&FieldEntry> {
        self.entries.get(&field_type)
    }

    /// Adds a field. Returns true only if a new entry was inserted. An
    /// existing entry stacks intensity (clamped) or, for duration stacking,
    /// adds `age - half_life` to its age when `age < half_life`. Adding the
    /// null type does nothing.
    pub fn add(
        &mut self,
        types: &FieldTypes,
        field_type: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) -> bool {
        if !field_type.is_some() {
            return false;
        }
        if let Some(existing) = self.entries.get_mut(&field_type) {
            let definition = types.get(field_type);
            if definition.stacking_type == StackingType::Intensity {
                let stacked = existing.intensity() + intensity;
                existing.set_intensity(types, stacked);
            } else {
                let half_life = definition.half_life;
                if age < half_life {
                    existing.mod_age(age - half_life);
                }
            }
            return false;
        }
        if !self.displayed.is_some()
            || types.get(field_type).priority >= types.get(self.displayed).priority
        {
            self.displayed = field_type;
        }
        self.entries
            .insert(field_type, FieldEntry::new(field_type, intensity, age));
        true
    }

    /// Removes the entry of `field_type`, and displays the type of highest
    /// priority left (the last of equals wins). Returns whether there was one.
    pub fn remove(&mut self, types: &FieldTypes, field_type: FieldTypeId) -> bool {
        if self.entries.remove(&field_type).is_none() {
            return false;
        }
        self.displayed = FieldTypeId::NULL;
        for key in self.entries.keys() {
            if !self.displayed.is_some()
                || types.get(*key).priority >= types.get(self.displayed).priority
            {
                self.displayed = *key;
            }
        }
        true
    }

    /// How many entries the tile holds, dead ones included.
    pub fn count(&self) -> usize {
        self.entries.len()
    }
    /// The type shown for the tile.
    pub fn displayed_field_type(&self) -> FieldTypeId {
        self.displayed
    }
    /// The next type after `after` (or the first), so that a loop can walk the
    /// entries in order while entries are inserted or removed.
    pub fn next_type(&self, after: Option<FieldTypeId>) -> Option<FieldTypeId> {
        match after {
            None => self.entries.keys().next().copied(),
            Some(previous) => self
                .entries
                .range((Bound::Excluded(previous), Bound::Unbounded))
                .next()
                .map(|(key, _)| *key),
        }
    }
    /// The entries, in order.
    pub fn iter(&self) -> impl Iterator<Item = &FieldEntry> {
        self.entries.values()
    }
    /// The types of the entries, in order.
    pub fn types(&self) -> Vec<FieldTypeId> {
        self.entries.keys().copied().collect()
    }
    /// The move cost all entries add to the tile.
    pub fn total_move_cost(&self, types: &FieldTypes) -> i32 {
        self.entries
            .values()
            .map(|entry| entry.move_cost(types))
            .sum()
    }
}
