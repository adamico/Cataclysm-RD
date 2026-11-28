//! Reality bubble stub: an **Adapter** for Fields' **Ports** onto the
//! Reality bubble, with just enough per-submap storage and neighbour access
//! for Fields to run.
//!
//! * [`Region`]: the loaded submaps, each with its [`SubmapFields`] plus the
//!   non-field members Fields reads (terrain, furniture, radiation, floor
//!   cache, uniformity). Implements [`SubmapStore`].
//! * [`StubMapData`]: a terrain and furniture catalogue ([`MapData`]), hand-made
//!   by default, or built from a recorded case's definitions.
//! * [`StubItems`]: items per tile ([`Items`]). Live, burning is recorded and
//!   never destroys, produces fuel or smoke, or draws. Under replay, a burn takes
//!   its results and its draws from the recorded case.
//! * [`StubCaches`]: records cache invalidations ([`BubbleCaches`]).
//! * [`StubBubbleMap`]: impassable and permeable sets, vehicles and distance
//!   ([`BubbleMap`]). Vehicle rotation never obstructs.
//!
//! None of this is the real Reality bubble: nothing is loaded, the floor cache
//! is never rebuilt, and impassable or permeable tiles are not derived from
//! terrain.

use dice::Dice;
use fields::FieldTypeId;
use fields::Turns;
use fields::ports::{
    BubbleCaches, BubbleMap, DetachedItem, FireData, FurnitureId, Items, MapData, MapFlag,
    SubmapStore, TerrainId, VehicleTile,
};
use fields::{
    LocalTile, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapFields, SubmapPosition, SubmapTile, Tripoint,
};
use std::collections::{BTreeMap, HashMap, HashSet};

const BURN_PRODUCT_IDS_CLEAR_OF_LAYOUT_ITEMS_FROM: u64 = 1_000_000;

/// One loaded submap: the Fields part plus what Fields asks about, indexed `[x][y]`.
#[derive(Clone, Debug)]
pub struct SubmapSlot {
    /// The Fields part, which Fields owns.
    pub fields: SubmapFields,
    /// Terrain per tile.
    pub terrain: [[TerrainId; 12]; 12],
    /// Furniture per tile.
    pub furniture: [[FurnitureId; 12]; 12],
    /// Radiation per tile.
    pub radiation: [[i32; 12]; 12],
    /// Whether each tile has a floor, as the map would cache it; never rebuilt.
    pub floor_cache: [[bool; 12]; 12],
    /// True until anything on the submap changes.
    pub is_uniform: bool,
}

impl SubmapSlot {
    /// A uniform submap of `terrain`, with no furniture, radiation or fields.
    pub fn filled(terrain: TerrainId) -> Self {
        Self {
            fields: SubmapFields::default(),
            terrain: [[terrain; 12]; 12],
            furniture: [[FurnitureId(0); 12]; 12],
            radiation: [[0; 12]; 12],
            floor_cache: [[false; 12]; 12],
            is_uniform: true,
        }
    }
}

#[expect(
    clippy::cast_sign_loss,
    reason = "a local tile lies inside its submap, so its coordinates are not negative"
)]
fn cell(local: LocalTile) -> (usize, usize) {
    (local.x as usize, local.y as usize)
}

/// The loaded submaps, keyed by absolute submap position.
#[derive(Clone, Debug, Default)]
pub struct Region {
    /// Every loaded submap.
    pub submaps: BTreeMap<SubmapPosition, SubmapSlot>,
}

impl Region {
    /// A `width × height` block of submaps at `origin`, filled with `terrain`.
    pub fn block(origin: SubmapPosition, width: i32, height: i32, terrain: TerrainId) -> Self {
        let mut region = Region::default();
        for y in 0..height {
            for x in 0..width {
                region
                    .submaps
                    .insert(origin.offset(x, y, 0), SubmapSlot::filled(terrain));
            }
        }
        region
    }

    /// Places a field the way the harness's layout loader does: added to the
    /// tile, then counted and cached on its submap when it is new.
    ///
    /// # Panics
    ///
    /// When `tile` is outside the loaded submaps.
    #[expect(
        clippy::expect_used,
        reason = "a layout placing a field outside the region is a test failure"
    )]
    pub fn place(
        &mut self,
        types: &fields::FieldTypes,
        tile: Tripoint,
        ty: FieldTypeId,
        intensity: i32,
        age: Turns,
    ) {
        let (submap, local) = tile.split();
        let slot = self.submaps.get_mut(&submap).expect("submap loaded");
        if slot.fields.get_mut(local).add(types, ty, intensity, age) {
            slot.fields.field_count += 1;
            slot.fields.field_cache.push(local);
        }
        slot.is_uniform = false;
    }

    /// Submap positions in the harness order: row-major (y, then x), per z.
    pub fn row_major(&self) -> Vec<SubmapPosition> {
        let mut positions: Vec<SubmapPosition> = self.submaps.keys().copied().collect();
        positions.sort_by_key(|position| (position.z, position.y, position.x));
        positions
    }

    /// Sets the terrain of `tile`.
    ///
    /// # Panics
    ///
    /// When `tile` is outside the loaded submaps.
    #[expect(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a layout setting terrain outside the region is a test failure"
    )]
    pub fn set_terrain_at(&mut self, tile: Tripoint, terrain: TerrainId) {
        let (submap, local) = tile.split();
        let (x, y) = cell(local);
        self.submaps.get_mut(&submap).unwrap().terrain[x][y] = terrain;
    }

    /// Sets the furniture of `tile`.
    ///
    /// # Panics
    ///
    /// When `tile` is outside the loaded submaps.
    #[expect(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a layout setting furniture outside the region is a test failure"
    )]
    pub fn set_furniture_at(&mut self, tile: Tripoint, furniture: FurnitureId) {
        let (submap, local) = tile.split();
        let (x, y) = cell(local);
        self.submaps.get_mut(&submap).unwrap().furniture[x][y] = furniture;
    }

    /// Every field entry, as (tile, type, intensity, age, alive), in no particular order.
    pub fn entries(&self) -> Vec<(Tripoint, FieldTypeId, i32, Turns, bool)> {
        let mut out = Vec::new();
        for (submap, slot) in &self.submaps {
            for x in 0..SUBMAP_WIDTH {
                for y in 0..SUBMAP_HEIGHT {
                    let local = LocalTile::new(x, y);
                    for entry in slot.fields.get(local).iter() {
                        out.push((
                            Tripoint::from_parts(*submap, local),
                            entry.field_type(),
                            entry.intensity(),
                            entry.age(),
                            entry.is_alive(),
                        ));
                    }
                }
            }
        }
        out
    }
}

#[expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "Fields asks only about loaded submaps and tiles inside them; anything else is a test failure"
)]
impl SubmapStore for Region {
    fn fields(&self, submap: SubmapPosition) -> Option<&SubmapFields> {
        self.submaps.get(&submap).map(|slot| &slot.fields)
    }
    fn fields_mut(&mut self, submap: SubmapPosition) -> Option<&mut SubmapFields> {
        self.submaps.get_mut(&submap).map(|slot| &mut slot.fields)
    }
    fn terrain(&self, submap: SubmapPosition, local: LocalTile) -> TerrainId {
        let (x, y) = cell(local);
        self.submaps[&submap].terrain[x][y]
    }
    fn furniture(&self, submap: SubmapPosition, local: LocalTile) -> FurnitureId {
        let (x, y) = cell(local);
        self.submaps[&submap].furniture[x][y]
    }
    fn set_terrain(&mut self, submap: SubmapPosition, local: LocalTile, terrain: TerrainId) {
        let (x, y) = cell(local);
        let slot = self.submaps.get_mut(&submap).unwrap();
        slot.is_uniform = false;
        slot.terrain[x][y] = terrain;
    }
    fn set_furniture(&mut self, submap: SubmapPosition, local: LocalTile, furniture: FurnitureId) {
        let (x, y) = cell(local);
        let slot = self.submaps.get_mut(&submap).unwrap();
        slot.is_uniform = false;
        slot.furniture[x][y] = furniture;
    }
    fn radiation(&self, submap: SubmapPosition, local: LocalTile) -> i32 {
        let (x, y) = cell(local);
        self.submaps[&submap].radiation[x][y]
    }
    fn set_radiation(&mut self, submap: SubmapPosition, local: LocalTile, radiation: i32) {
        let (x, y) = cell(local);
        let slot = self.submaps.get_mut(&submap).unwrap();
        slot.is_uniform = false;
        slot.radiation[x][y] = radiation;
    }
    fn floor_cache(&self, submap: SubmapPosition, local: LocalTile) -> bool {
        let (x, y) = cell(local);
        self.submaps[&submap].floor_cache[x][y]
    }
    fn mark_not_uniform(&mut self, submap: SubmapPosition) {
        if let Some(slot) = self.submaps.get_mut(&submap) {
            slot.is_uniform = false;
        }
    }
}

/// One terrain or furniture definition.
#[derive(Clone, Debug)]
pub struct TerrainDefinition {
    /// Its id in Content.
    pub id: &'static str,
    /// What it costs to move onto it.
    pub movecost: i32,
    /// The flags Fields reads.
    pub flags: Vec<MapFlag>,
}

/// A terrain and furniture catalogue, indexed by [`TerrainId`] and
/// [`FurnitureId`]. The default is hand-made, with the handful of ids the rules
/// name; its flags and costs are illustrative, not the Content's.
#[derive(Clone, Debug)]
pub struct StubMapData {
    /// Terrain definitions; the index is the [`TerrainId`].
    pub terrain: Vec<TerrainDefinition>,
    /// Furniture definitions; the index is the [`FurnitureId`].
    pub furniture: Vec<TerrainDefinition>,
}

impl Default for StubMapData {
    fn default() -> Self {
        use MapFlag::{
            FireContainer, Flammable, FlammableAsh, FlammableHard, Fungus, NoFloor, Permeable,
            Swimmable,
        };
        let define = |id, movecost, flags: &[MapFlag]| TerrainDefinition {
            id,
            movecost,
            flags: flags.to_vec(),
        };
        Self {
            terrain: vec![
                define("t_null", 2, &[]),
                define("t_dirt", 2, &[]),
                define("t_pit", 10, &[]),
                define("t_grass", 2, &[FlammableAsh]),
                define("t_floor", 2, &[FlammableHard]),
                define("t_wall_wood", 0, &[Flammable]),
                define("t_rock", 0, &[]),
                define("t_water_sh", 5, &[Swimmable]),
                define("t_open_air", 2, &[NoFloor]),
                define("t_fungus", 2, &[Fungus, FlammableAsh]),
                define("t_door_frame_permeable", 0, &[Permeable]),
            ],
            furniture: vec![
                define("f_null", 0, &[]),
                define("f_ash", 0, &[]),
                define("f_chair", 1, &[FlammableAsh]),
                define("f_fireplace", 1, &[FireContainer]),
                define("f_fungal_clump", 2, &[Fungus]),
            ],
        }
    }
}

impl StubMapData {
    /// The id of the terrain whose Content id is `id`.
    ///
    /// # Panics
    ///
    /// When the catalogue has no such terrain.
    #[expect(
        clippy::panic,
        reason = "a layout naming terrain the case did not define is a test failure"
    )]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a catalogue holds far fewer than 2^32 definitions"
    )]
    pub fn terrain_id(&self, id: &str) -> TerrainId {
        TerrainId(
            self.terrain
                .iter()
                .position(|definition| definition.id == id)
                .unwrap_or_else(|| panic!("unknown terrain {id}")) as u32,
        )
    }

    /// The id of the furniture whose Content id is `id`.
    ///
    /// # Panics
    ///
    /// When the catalogue has no such furniture.
    #[expect(
        clippy::panic,
        reason = "a layout naming furniture the case did not define is a test failure"
    )]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a catalogue holds far fewer than 2^32 definitions"
    )]
    pub fn furniture_id(&self, id: &str) -> FurnitureId {
        FurnitureId(
            self.furniture
                .iter()
                .position(|definition| definition.id == id)
                .unwrap_or_else(|| panic!("unknown furniture {id}")) as u32,
        )
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "terrain ids come from this catalogue"
    )]
    fn terrain_definition(&self, terrain: TerrainId) -> &TerrainDefinition {
        &self.terrain[terrain.0 as usize]
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "furniture ids come from this catalogue"
    )]
    fn furniture_definition(&self, furniture: FurnitureId) -> &TerrainDefinition {
        &self.furniture[furniture.0 as usize]
    }
}

impl MapData for StubMapData {
    fn terrain_has_flag(&self, terrain: TerrainId, flag: MapFlag) -> bool {
        self.terrain_definition(terrain).flags.contains(&flag)
    }
    fn furniture_has_flag(&self, furniture: FurnitureId, flag: MapFlag) -> bool {
        self.furniture_definition(furniture).flags.contains(&flag)
    }
    fn terrain_move_cost(&self, terrain: TerrainId) -> i32 {
        self.terrain_definition(terrain).movecost
    }
    fn furniture_move_cost(&self, furniture: FurnitureId) -> i32 {
        self.furniture_definition(furniture).movecost
    }
    fn pit_terrain(&self) -> TerrainId {
        self.terrain_id("t_pit")
    }
    fn dirt_terrain(&self) -> TerrainId {
        self.terrain_id("t_dirt")
    }
    fn ash_furniture(&self) -> FurnitureId {
        self.furniture_id("f_ash")
    }
    fn null_furniture(&self) -> FurnitureId {
        self.furniture_id("f_null")
    }
}

/// An item on a tile, with what Fields asks about it.
#[derive(Clone, Debug)]
pub struct StubItem {
    /// Its id, unique in the [`StubItems`].
    pub id: u64,
    /// It is a rock.
    pub rock: bool,
    /// It can burn.
    pub flammable: bool,
    /// Its weight in grams.
    pub weight_g: i64,
    /// The turn it was made; its age is counted from it.
    pub birthday: Turns,
}

/// One recorded call into the Items stub.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemCall {
    /// An item was burned, with the fire data Fields handed it.
    Burn {
        /// Its tile.
        at: SubmapTile,
        /// Its index on the tile.
        index: usize,
        /// The fire data, as Fields passed it.
        frd: FireData,
    },
    /// A detached item was put back on a tile.
    Pushed {
        /// The tile.
        to: SubmapTile,
        /// The item's id.
        id: u64,
    },
}

/// Items per tile.
#[derive(Debug, Default)]
pub struct StubItems {
    /// The items on each tile, in tile order.
    pub tiles: HashMap<SubmapTile, Vec<StubItem>>,
    /// The current turn, for item ages.
    pub now: Turns,
    /// Every recorded call, in order.
    pub calls: Vec<ItemCall>,
    pending: HashMap<u64, StubItem>,
    products_of_last_replayed_burn: Vec<StubItem>,
    next_id: u64,
}

impl StubItems {
    /// Puts `item` on `tile`, after the items already there.
    pub fn add(&mut self, tile: Tripoint, item: StubItem) {
        let (submap, local) = tile.split();
        self.tiles
            .entry(SubmapTile { submap, local })
            .or_default()
            .push(item);
    }
    fn list(&self, at: SubmapTile) -> &[StubItem] {
        self.tiles.get(&at).map_or(&[], Vec::as_slice)
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "Fields addresses only items it counted on the tile"
    )]
    fn item(&self, at: SubmapTile, index: usize) -> &StubItem {
        &self.list(at)[index]
    }
    #[expect(
        clippy::indexing_slicing,
        clippy::unwrap_used,
        reason = "Fields addresses only items it counted on the tile"
    )]
    fn item_mut(&mut self, at: SubmapTile, index: usize) -> &mut StubItem {
        &mut self.tiles.get_mut(&at).unwrap()[index]
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "recorded numbers are f64; burn sums are f32 and weights whole grams, as recorded"
)]
fn replayed_burn_inputs_and_products(
    items: &mut StubItems,
    at: SubmapTile,
    index: usize,
    frd: &FireData,
    call: &dice::ForeignCall,
) {
    let weight = items.item(at, index).weight_g;
    let recorded_with_nine_digits_so_compared_as_f32 = (
        weight as f64,
        f64::from(frd.fire_intensity),
        f64::from(i32::from(frd.contained)),
        frd.fuel_produced,
        frd.smoke_produced,
    );
    let want = (
        call.arg("weight_g"),
        call.arg("fire_intensity"),
        call.arg("contained"),
        call.arg("fuel_produced") as f32,
        call.arg("smoke_produced") as f32,
    );
    assert_eq!(
        recorded_with_nine_digits_so_compared_as_f32, want,
        "item::burn inputs (weight, fire_intensity, contained, fuel, smoke) at {at:?} #{index}"
    );
    items.products_of_last_replayed_burn = call
        .list
        .iter()
        .map(|product| {
            #[expect(
                clippy::unwrap_used,
                reason = "a recorded burn product without the member is a replay failure"
            )]
            let member = |key: &str| product.iter().find(|(name, _)| name == key).unwrap().1;
            items.next_id += 1;
            StubItem {
                id: BURN_PRODUCT_IDS_CLEAR_OF_LAYOUT_ITEMS_FROM + items.next_id,
                rock: false,
                flammable: member("flammable") != 0.0,
                weight_g: member("weight_g") as i64,
                birthday: items.now,
            }
        })
        .collect();
}

impl Items for StubItems {
    fn count(&self, at: SubmapTile) -> usize {
        self.list(at).len()
    }
    fn weight_g(&self, at: SubmapTile, index: usize) -> i64 {
        self.item(at, index).weight_g
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "recorded numbers are f64; burn sums are f32 and weights whole grams"
    )]
    fn burn(
        &mut self,
        at: SubmapTile,
        index: usize,
        frd: &mut FireData,
        dice: &mut dyn Dice,
    ) -> bool {
        self.calls.push(ItemCall::Burn {
            at,
            index,
            frd: *frd,
        });
        if let Some(call) = dice.foreign("item::burn") {
            replayed_burn_inputs_and_products(self, at, index, frd, &call);
            frd.fuel_produced = call.ret("fuel_produced") as f32;
            frd.smoke_produced = call.ret("smoke_produced") as f32;
            let destroyed = call.ret("destroyed") != 0.0;
            if !destroyed {
                self.item_mut(at, index).weight_g = call.ret("weight_g") as i64;
            }
            return destroyed;
        }
        false
    }
    fn burnproducts(
        &mut self,
        _at: SubmapTile,
        _index: usize,
        _burned_g: i64,
    ) -> Vec<DetachedItem> {
        let mut out = vec![];
        for item in std::mem::take(&mut self.products_of_last_replayed_burn) {
            out.push(DetachedItem(item.id));
            self.pending.insert(item.id, item);
        }
        out
    }
    fn take_removable_contents(&mut self, _at: SubmapTile, _index: usize) -> Vec<DetachedItem> {
        Vec::new()
    }
    #[expect(
        clippy::unwrap_used,
        reason = "Fields erases only items it counted on the tile"
    )]
    fn erase(&mut self, at: SubmapTile, index: usize) -> DetachedItem {
        let item = self.tiles.get_mut(&at).unwrap().remove(index);
        let id = item.id;
        self.pending.insert(id, item);
        DetachedItem(id)
    }
    fn push(&mut self, at: SubmapTile, item: DetachedItem) {
        if let Some(pending) = self.pending.remove(&item.0) {
            self.calls.push(ItemCall::Pushed {
                to: at,
                id: pending.id,
            });
            self.tiles.entry(at).or_default().push(pending);
        }
    }
    fn flammable(&self, at: SubmapTile, index: usize) -> bool {
        self.item(at, index).flammable
    }
    fn is_rock(&self, at: SubmapTile, index: usize) -> bool {
        self.item(at, index).rock
    }
    fn age(&self, at: SubmapTile, index: usize) -> Turns {
        self.now - self.item(at, index).birthday
    }
    fn set_age_zero(&mut self, at: SubmapTile, index: usize) {
        let now = self.now;
        self.item_mut(at, index).birthday = now;
    }
}

/// One recorded cache invalidation.
#[derive(Clone, Debug, PartialEq)]
pub enum CacheCall {
    /// The transparency cache of a submap went dirty.
    TransparencyDirty(SubmapPosition),
    /// The seen cache of a submap went dirty.
    SeenDirty(SubmapPosition),
    /// A field of this type was added on this tile.
    FieldAdded(Tripoint, FieldTypeId),
    /// A field of this type was removed from this tile.
    FieldRemoved(Tripoint, FieldTypeId),
}

/// Records invalidations. `requested` holds the submaps the bubble properly
/// requested; the harness region is outside the bubble, so it starts empty.
#[derive(Debug, Default)]
pub struct StubCaches {
    /// The submaps the bubble properly requested.
    pub requested: HashSet<SubmapPosition>,
    /// Every invalidation, in order.
    pub calls: Vec<CacheCall>,
}

impl BubbleCaches for StubCaches {
    fn is_properly_requested(&self, submap: SubmapPosition) -> bool {
        self.requested.contains(&submap)
    }
    fn set_transparency_cache_dirty(&mut self, submap: SubmapPosition) {
        self.calls.push(CacheCall::TransparencyDirty(submap));
    }
    fn set_seen_cache_dirty(&mut self, submap: SubmapPosition) {
        self.calls.push(CacheCall::SeenDirty(submap));
    }
    fn field_added(&mut self, tile: Tripoint, ty: FieldTypeId) {
        self.calls.push(CacheCall::FieldAdded(tile, ty));
    }
    fn field_removed(&mut self, tile: Tripoint, ty: FieldTypeId) {
        self.calls.push(CacheCall::FieldRemoved(tile, ty));
    }
}

/// Geometry for the bubble-map rules, set up by hand.
#[derive(Debug, Default)]
pub struct StubBubbleMap {
    /// Tiles nothing can pass.
    pub impassable: HashSet<Tripoint>,
    /// Impassable tiles gas may still pass.
    pub permeable: HashSet<Tripoint>,
    /// Vehicle parts, by tile.
    pub vehicles: HashMap<Tripoint, VehicleTile>,
    /// The game option for round distances: rounded Euclidean when set,
    /// square (the default) when not.
    pub trigdist: bool,
}

impl BubbleMap for StubBubbleMap {
    fn impassable(&self, tile: Tripoint) -> bool {
        self.impassable.contains(&tile)
    }
    fn permeable(&self, tile: Tripoint) -> bool {
        self.permeable.contains(&tile)
    }
    fn obstructed_by_vehicle_rotation(&self, _from: Tripoint, _to: Tripoint) -> bool {
        false
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the Baseline rounds the distance to int"
    )]
    fn distance(&self, from: Tripoint, to: Tripoint) -> i32 {
        let dx = (from.x - to.x).abs();
        let dy = (from.y - to.y).abs();
        let dz = (from.z - to.z).abs();
        if self.trigdist {
            f64::from(dx * dx + dy * dy + dz * dz).sqrt().round() as i32
        } else {
            dx.max(dy).max(dz)
        }
    }
    fn vehicle_at(&self, tile: Tripoint) -> Option<VehicleTile> {
        self.vehicles.get(&tile).copied()
    }
}
