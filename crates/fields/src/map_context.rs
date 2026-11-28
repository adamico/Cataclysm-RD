use crate::content::{FieldTypeId, FieldTypes, Turns};
use crate::field::FieldEntry;
use crate::ports::{BubbleCaches, BubbleMap, Combat, CreatureId, SubmapStore};
use crate::storage::{SubmapTile, Tripoint};
use dice::Dice;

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

impl MapContext<'_> {
    pub(crate) fn tile(&self, point: Tripoint) -> Option<SubmapTile> {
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

    pub(crate) fn insert_field(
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

    fn remove_field(&mut self, point: Tripoint, field_type: FieldTypeId) -> bool {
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
            self.remove_field(point, field_type);
            return 0;
        }
        if offset > 0 && self.insert_field(point, field_type, offset, 0) {
            offset
        } else {
            0
        }
    }
}
