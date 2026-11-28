//! A region built from a layout and run the way the recorder runs it: origin
//! submap (200, 200), submaps in z then row-major order, one turn per tick,
//! starting at the layout's turn.

use fields::ports::{FurnitureId, MapFlag, SubmapStore, TerrainId, Time};
use fields::{
    FieldTypes, LocalTile, SUBMAP_HEIGHT, SUBMAP_WIDTH, SubmapContext, SubmapPosition, SubmapTile,
    Tripoint, process_fields_in_submap,
};
use reality_bubble_stub::{
    Region, StubCaches, StubItem, StubItems, StubMapData, TerrainDefinition,
};

use crate::case::{Definition, ItemDefinition, TileState};
use crate::layout::Layout;

/// The submap at the region's (0, 0) tile.
pub const ORIGIN: SubmapPosition = SubmapPosition {
    x: 200,
    y: 200,
    z: 0,
};

fn map_flag(name: &str) -> MapFlag {
    match name {
        "FLAMMABLE" => MapFlag::Flammable,
        "FLAMMABLE_ASH" => MapFlag::FlammableAsh,
        "FLAMMABLE_HARD" => MapFlag::FlammableHard,
        "FIRE_CONTAINER" => MapFlag::FireContainer,
        "NO_FLOOR" => MapFlag::NoFloor,
        "SEALED" => MapFlag::Sealed,
        "ALLOW_FIELD_EFFECT" => MapFlag::AllowFieldEffect,
        "SWIMMABLE" => MapFlag::Swimmable,
        "PERMEABLE" => MapFlag::Permeable,
        "FUNGUS" => MapFlag::Fungus,
        _ => panic!("unknown flag {name}"),
    }
}

/// The terrain and furniture catalogue for one case, from BN's own
/// definitions, so the stub can't drift from BN. The null terrain and
/// furniture come first, so the zero ids mean what they mean in BN.
pub fn map_data_from_definitions(
    terrains: &[Definition],
    furnitures: &[Definition],
) -> StubMapData {
    let convert = |definition: &Definition| TerrainDefinition {
        id: Box::leak(definition.id.clone().into_boxed_str()),
        movecost: definition.movecost,
        flags: definition.flags.iter().map(|name| map_flag(name)).collect(),
    };
    let mut terrain: Vec<TerrainDefinition> = terrains.iter().map(convert).collect();
    terrain.sort_by_key(|definition| definition.id != "t_null");
    let mut furniture: Vec<TerrainDefinition> = furnitures.iter().map(convert).collect();
    furniture.sort_by_key(|definition| definition.id != "f_null");
    StubMapData { terrain, furniture }
}

/// The order a harness turn processes the region's submaps in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubmapOrder {
    /// The recorder's order: z, then rows, then columns.
    #[default]
    Recorded,
    /// The recorder's order backwards. Replay units are keyed (ADR 0004), so
    /// a case whose submaps don't reach into each other replays either way.
    Reversed,
}

/// A region with its stubs, built from a layout.
pub struct World<'types> {
    /// The field types.
    pub types: &'types FieldTypes,
    /// The layout it was built from.
    pub layout: Layout,
    /// The loaded submaps.
    pub region: Region,
    /// The terrain and furniture catalogue.
    pub map_data: StubMapData,
    /// The items on the region's tiles.
    pub items: StubItems,
    /// The caches field changes invalidate.
    pub caches: StubCaches,
    /// The turn the next pass processes.
    pub turn: i32,
    /// Turns processed so far.
    pub done: i32,
    /// The order [`World::run_turn`] processes submaps in.
    pub order: SubmapOrder,
}

fn grid_cell<T: Copy>(grid: &[[T; 12]; 12], x: i32, y: i32) -> T {
    let row = usize::try_from(x).ok().and_then(|x| grid.get(x));
    let cell = row.and_then(|row| usize::try_from(y).ok().and_then(|y| row.get(y)));
    *cell.unwrap_or_else(|| panic!("no tile {x},{y} in a submap"))
}

impl<'types> World<'types> {
    /// The absolute tile of the region's tile (x, y) on z-level z.
    pub fn at(&self, x: i32, y: i32, z: i32) -> Tripoint {
        Tripoint::new(ORIGIN.x * SUBMAP_WIDTH + x, ORIGIN.y * SUBMAP_HEIGHT + y, z)
    }

    /// Builds the region a layout describes, with BN's definitions from a case.
    ///
    /// # Panics
    ///
    /// When the case's items don't match the layout's, or the layout names an
    /// unknown field type, terrain or flag.
    pub fn new(
        types: &'types FieldTypes,
        layout: &Layout,
        terrains: &[Definition],
        furnitures: &[Definition],
        items: &[ItemDefinition],
    ) -> World<'types> {
        let map_data = map_data_from_definitions(terrains, furnitures);
        let default_terrain = map_data.terrain_id(&layout.default_terrain);
        let mut region = Region::default();
        for z in layout.lowest_z..=layout.highest_z {
            let block = Region::block(
                SubmapPosition { z, ..ORIGIN },
                layout.width,
                layout.height,
                default_terrain,
            );
            region.submaps.extend(block.submaps);
        }
        let mut world = World {
            types,
            layout: layout.clone(),
            region,
            map_data,
            items: StubItems::default(),
            caches: StubCaches::default(),
            turn: layout.time,
            done: 0,
            order: SubmapOrder::Recorded,
        };
        for cell in &layout.terrains {
            let tile = world.at(cell.x, cell.y, cell.z);
            let terrain = world.map_data.terrain_id(&cell.id);
            world.region.set_terrain_at(tile, terrain);
        }
        for cell in &layout.furnitures {
            let tile = world.at(cell.x, cell.y, cell.z);
            let furniture = world.map_data.furniture_id(&cell.id);
            world.region.set_furniture_at(tile, furniture);
        }
        for &(x, y, z, radiation) in &layout.radiations {
            let (submap, local) = world.at(x, y, z).split();
            world.region.set_radiation(submap, local, radiation);
        }
        assert_eq!(
            items.len(),
            layout.items.len(),
            "item definitions vs layout items"
        );
        for (id, definition) in (1..).zip(items) {
            let tile = world.at(definition.x, definition.y, definition.z);
            world.items.add(
                tile,
                StubItem {
                    id,
                    rock: definition.rock,
                    flammable: definition.flammable,
                    weight_g: definition.weight_g,
                    birthday: layout.time,
                },
            );
        }
        for field in &layout.fields {
            let field_type = types
                .id(&field.id)
                .unwrap_or_else(|| panic!("unknown field {}", field.id));
            let tile = world.at(field.x, field.y, field.z);
            world
                .region
                .place(types, tile, field_type, field.intensity, field.age);
        }
        world
    }

    /// One harness turn: every submap in [`World::order`], skipping those
    /// with no fields, then the next turn.
    pub fn run_turn(&mut self, dice: &mut dyn dice::Dice) {
        self.items.now = self.turn;
        let mut submaps = self.region.row_major();
        if self.order == SubmapOrder::Reversed {
            submaps.reverse();
        }
        for submap in submaps {
            let mut context = SubmapContext {
                types: self.types,
                store: &mut self.region,
                map_data: &self.map_data,
                items: &mut self.items,
                caches: &mut self.caches,
                time: Time {
                    turn: self.turn,
                    turns_this_tick: 1,
                },
                dice: &mut *dice,
            };
            process_fields_in_submap(&mut context, submap);
        }
        self.turn += 1;
        self.done += 1;
    }

    /// Region tile coordinates of an absolute tile.
    pub fn relative(&self, tile: Tripoint) -> (i32, i32, i32) {
        (
            tile.x - ORIGIN.x * SUBMAP_WIDTH,
            tile.y - ORIGIN.y * SUBMAP_HEIGHT,
            tile.z,
        )
    }

    /// Non-field state of every tile that differs from a default tile, sorted
    /// (the tile states of a case).
    ///
    /// # Panics
    ///
    /// When a submap holds a terrain or furniture id the catalogue doesn't know.
    pub fn tiles(&self) -> Vec<TileState> {
        let default_terrain = self.map_data.terrain_id(&self.layout.default_terrain);
        let null_furniture = self.map_data.furniture_id("f_null");
        let mut states = vec![];
        for (submap, slot) in &self.region.submaps {
            for x in 0..SUBMAP_WIDTH {
                for y in 0..SUBMAP_HEIGHT {
                    let local = LocalTile::new(x, y);
                    let terrain: TerrainId = grid_cell(&slot.terrain, x, y);
                    let furniture: FurnitureId = grid_cell(&slot.furniture, x, y);
                    let radiation = grid_cell(&slot.radiation, x, y);
                    let at = SubmapTile {
                        submap: *submap,
                        local,
                    };
                    let items = self.items.tiles.get(&at).map_or(0, Vec::len);
                    if terrain == default_terrain
                        && furniture == null_furniture
                        && radiation == 0
                        && items == 0
                    {
                        continue;
                    }
                    let (relative_x, relative_y, relative_z) =
                        self.relative(Tripoint::from_parts(*submap, local));
                    states.push(TileState {
                        x: relative_x,
                        y: relative_y,
                        z: relative_z,
                        terrain: self.terrain_name(terrain),
                        furniture: self.furniture_name(furniture),
                        radiation,
                        items,
                    });
                }
            }
        }
        states.sort();
        states
    }

    fn terrain_name(&self, terrain: TerrainId) -> String {
        let definition = usize::try_from(terrain.0)
            .ok()
            .and_then(|index| self.map_data.terrain.get(index));
        definition
            .unwrap_or_else(|| panic!("unknown terrain {terrain:?}"))
            .id
            .to_owned()
    }

    fn furniture_name(&self, furniture: FurnitureId) -> String {
        let definition = usize::try_from(furniture.0)
            .ok()
            .and_then(|index| self.map_data.furniture.get(index));
        definition
            .unwrap_or_else(|| panic!("unknown furniture {furniture:?}"))
            .id
            .to_owned()
    }
}
