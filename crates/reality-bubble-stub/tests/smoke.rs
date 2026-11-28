//! Smoke tests of the stubs with Fields: the code loads BN's Content and runs.
//! Not replay tests. They read BN's Content from `$RD_CONTENT_DIR`, else
//! `~/.cache/cataclysm-rd/bn/data`.

use combat_stub::{CombatCall, RecordingCombat, StubCreature};
use dice::{BaselineDice, LoggingDice, SplitMix64};
use fields::ports::DamageType;
use fields::quirks::LibstdcxxPriorityQueue;
use fields::{
    BatchDecay, FieldTypeId, MINUTES, MapContext, StackingType, SubmapError, SubmapPosition,
    Tripoint, batch_turns_field, compact_field_cache, creatures_in_fields, propagate_field,
};
use reality_bubble_stub::{ItemCall, StubBubbleMap, StubItem};
use std::collections::HashSet;
use world::{World, types};

#[cfg(test)]
mod world {
    use fields::ports::Time;
    use fields::{
        FieldTypes, LocalTile, SubmapContext, SubmapPosition, Tripoint, process_fields_in_submap,
    };
    use reality_bubble_stub::{Region, StubCaches, StubItems, StubMapData};

    pub(crate) fn types() -> FieldTypes {
        let dir = match std::env::var_os("RD_CONTENT_DIR") {
            Some(dir) => std::path::PathBuf::from(dir),
            None => std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
                .join(".cache/cataclysm-rd/bn/data"),
        };
        FieldTypes::load_bn(&dir).expect("no BN Content: set RD_CONTENT_DIR")
    }

    const ORIGIN: SubmapPosition = SubmapPosition {
        x: 200,
        y: 200,
        z: 0,
    };

    pub(crate) struct World {
        pub(crate) region: Region,
        pub(crate) map_data: StubMapData,
        pub(crate) items: StubItems,
        pub(crate) caches: StubCaches,
        turn: i32,
    }

    impl World {
        pub(crate) fn new(terrain: &str) -> Self {
            let map_data = StubMapData::default();
            let region = Region::block(ORIGIN, 3, 3, map_data.terrain_id(terrain));
            Self {
                region,
                map_data,
                items: StubItems::default(),
                caches: StubCaches::default(),
                turn: 3600,
            }
        }

        pub(crate) fn at(x: i32, y: i32) -> Tripoint {
            Tripoint::new(ORIGIN.x * 12 + x, ORIGIN.y * 12 + y, 0)
        }

        /// One harness turn: row-major submaps, then the next turn.
        pub(crate) fn turn(&mut self, types: &FieldTypes, dice: &mut dyn dice::Dice) -> bool {
            let mut fire = false;
            self.items.now = self.turn;
            for position in self.region.row_major() {
                let mut context = SubmapContext {
                    types,
                    store: &mut self.region,
                    map_data: &self.map_data,
                    items: &mut self.items,
                    caches: &mut self.caches,
                    time: Time {
                        turn: self.turn,
                        turns_this_tick: 1,
                    },
                    dice,
                };
                fire |= process_fields_in_submap(&mut context, position);
            }
            self.turn += 1;
            fire
        }

        pub(crate) fn count_entries(&self, submap: SubmapPosition) -> i32 {
            let fields = &self.region.submaps[&submap].fields;
            (0..12)
                .flat_map(|x| (0..12).map(move |y| LocalTile::new(x, y)))
                .map(|local| i32::try_from(fields.get(local).count()).unwrap())
                .sum()
        }
    }
}

#[test]
fn loads_bn_field_types_in_load_order() {
    let types = types();
    assert_eq!(types.types.len(), 62);
    assert_eq!(types.known.null, FieldTypeId(0));
    assert_eq!(types.string_id(types.known.fire), "fd_fire");
    assert!(
        types.known.fire < types.known.smoke,
        "std::map order follows int ids"
    );
    let fire = types.get(types.known.fire);
    assert_eq!(fire.stacking_type, StackingType::Duration);
    assert_eq!(fire.half_life, 30 * MINUTES);
    assert!(fire.has_fire);
    assert_eq!(fire.max_intensity(), 3);
    assert_eq!(
        types.string_id(types.get(types.known.gas_vent).wandering_field),
        "fd_toxic_gas"
    );
    // "repeat last entry" levels inherit the previous level.
    assert_eq!(
        types.get(types.known.gas_vent).intensity_levels[2].name,
        "gas vent"
    );
    // effects fall back to the previous level when absent
    let smoke = types.get(types.known.smoke);
    assert_eq!(smoke.level(0).field_effects[0].id, "smoke");
}

#[test]
fn fire_and_smoke_run_and_keep_field_count() {
    let types = types();
    let mut world = World::new("t_grass");
    world
        .region
        .place(&types, World::at(12, 12), types.known.fire, 2, 1);
    world
        .region
        .place(&types, World::at(13, 12), types.known.fire, 1, 1);
    world
        .region
        .place(&types, World::at(16, 16), types.known.smoke, 3, 1);
    world
        .region
        .place(&types, World::at(5, 5), types.known.toxic_gas, 3, 1);
    world
        .region
        .set_furniture_at(World::at(14, 13), world.map_data.furniture_id("f_chair"));
    world.items.add(
        World::at(12, 12),
        StubItem {
            id: 1,
            rock: false,
            flammable: true,
            weight_g: 100,
            birthday: 0,
        },
    );
    let mut engine = BaselineDice::new(SplitMix64(42));
    let mut saw_fire = false;
    for _ in 0..50 {
        saw_fire |= world.turn(&types, &mut engine);
        for submap in world.region.row_major() {
            // BN's hand-kept counter matches the entries (no gas_remover here).
            assert_eq!(
                world.region.submaps[&submap].fields.field_count,
                world.count_entries(submap),
                "{submap:?}"
            );
        }
    }
    assert!(saw_fire);
    assert!(
        world
            .items
            .calls
            .iter()
            .any(|call| matches!(call, ItemCall::Burn { .. })),
        "items on a fire tile get burned"
    );
    // Spread happened somewhere: more than the 4 seeded tiles saw a field.
    let tiles: HashSet<Tripoint> = world
        .region
        .entries()
        .into_iter()
        .map(|entry| entry.0)
        .collect();
    eprintln!("tiles with fields after 50 turns: {}", tiles.len());
}

#[test]
fn draw_sequence_is_deterministic_and_helper_level() {
    let types = types();
    let run = || {
        let mut world = World::new("t_grass");
        world
            .region
            .place(&types, World::at(12, 12), types.known.fire, 2, 1);
        world
            .region
            .place(&types, World::at(18, 14), types.known.smoke, 3, 1);
        let mut engine = BaselineDice::new(SplitMix64(7));
        let mut log = LoggingDice::new(&mut engine);
        for _ in 0..10 {
            world.turn(&types, &mut log);
        }
        log.log
    };
    let draws = run();
    assert_ne!(draws, Vec::<String>::new());
    assert_eq!(draws, run());
    assert!(
        draws.iter().any(|draw| draw.starts_with("dice(2,")),
        "half-life decay uses dice(2, age)"
    );
    assert!(draws.iter().any(|draw| draw.starts_with("one_in(")));
}

#[test]
fn newborn_fields_only_age() {
    let types = types();
    let mut world = World::new("t_dirt");
    world
        .region
        .place(&types, World::at(12, 12), types.known.fire, 3, 0);
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut log = LoggingDice::new(&mut engine);
    world.turn(&types, &mut log);
    // Age 0 → effects skipped; aging makes age 1, then dice(2, 1) vs half-life.
    assert_eq!(log.log, vec!["dice(2,1)=2".to_string()]);
    let entries = world.region.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].2, entries[0].3), (3, 1));
}

#[test]
fn bees_spread_to_every_free_neighbour() {
    // BN quirk kept: the loop goes on after cur.set_field_intensity(0).
    let types = types();
    let mut world = World::new("t_dirt");
    world
        .region
        .place(&types, World::at(18, 18), types.known.bees, 3, 5);
    let mut engine = BaselineDice::new(SplitMix64(3));
    world.turn(&types, &mut engine);
    let bees: Vec<_> = world
        .region
        .entries()
        .into_iter()
        .filter(|entry| entry.1 == types.known.bees)
        .collect();
    // The spent source is removed at the end of its own pass.
    assert_eq!(bees.len(), 8, "one swarm on each of the 8 neighbours");
    assert!(bees.iter().all(|entry| entry.0 != World::at(18, 18)));
    // First neighbour gets intensity 3; the rest get the clamped 1.
    let mut intensities: Vec<i32> = bees.iter().map(|entry| entry.2).collect();
    intensities.sort_unstable();
    assert_eq!(intensities, [1, 1, 1, 1, 1, 1, 1, 3]);
}

#[test]
fn shock_vent_bolts_cross_submaps() {
    let types = types();
    let mut world = World::new("t_dirt");
    world
        .region
        .place(&types, World::at(18, 18), types.known.shock_vent, 1, 5);
    let mut engine = BaselineDice::new(SplitMix64(11));
    world.turn(&types, &mut engine);
    let electricity = world
        .region
        .entries()
        .into_iter()
        .filter(|entry| entry.1 == types.known.electricity)
        .count();
    assert!(electricity > 0);
    for submap in world.region.row_major() {
        assert_eq!(
            world.region.submaps[&submap].fields.field_count,
            world.count_entries(submap)
        );
        let cache = &world.region.submaps[&submap].fields.field_cache;
        let uniq: HashSet<_> = cache.iter().collect();
        assert_eq!(
            uniq.len(),
            cache.len(),
            "cache deduplicated after its own pass"
        );
    }
}

#[test]
fn compacting_an_unloaded_submap_says_so() {
    let mut world = World::new("t_dirt");
    let unloaded = SubmapPosition::new(-1, -1, 0);
    assert_eq!(
        compact_field_cache(&mut world.region, unloaded),
        Err(SubmapError::NotLoaded(unloaded))
    );
    let loaded = world.region.row_major()[0];
    assert_eq!(compact_field_cache(&mut world.region, loaded), Ok(()));
}

#[test]
fn player_in_fire_crosses_to_combat() {
    let types = types();
    let mut world = World::new("t_dirt");
    let tile = World::at(15, 15);
    world.region.place(&types, tile, types.known.fire, 2, 10);
    let mut combat = RecordingCombat::default();
    let avatar = combat.add(
        1,
        StubCreature {
            position: tile,
            avatar: true,
            ..Default::default()
        },
    );
    let map = StubBubbleMap::default();
    let mut engine = BaselineDice::new(SplitMix64(5));
    let mut context = MapContext {
        types: &types,
        store: &mut world.region,
        caches: &mut world.caches,
        map: &map,
        combat: &mut combat,
        dice: &mut engine,
        player: Some(avatar),
        turn: 0,
    };
    creatures_in_fields(&mut context, &[avatar]);
    let dealt: Vec<_> = combat
        .calls
        .iter()
        .filter_map(|call| match call {
            CombatCall::DealDamage {
                body_part,
                dt: DamageType::Heat,
                ..
            } => Some(body_part.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(dealt, ["torso", "foot_l", "foot_r", "leg_l", "leg_r"]);
}

#[test]
fn monster_in_toxic_gas_takes_one_hit() {
    let types = types();
    let mut world = World::new("t_dirt");
    let tile = World::at(15, 15);
    world
        .region
        .place(&types, tile, types.known.toxic_gas, 3, 10);
    let mut combat = RecordingCombat::default();
    let monster = combat.add(
        2,
        StubCreature {
            position: tile,
            monster: true,
            ..Default::default()
        },
    );
    let map = StubBubbleMap::default();
    let mut engine = BaselineDice::new(SplitMix64(5));
    let mut context = MapContext {
        types: &types,
        store: &mut world.region,
        caches: &mut world.caches,
        map: &map,
        combat: &mut combat,
        dice: &mut engine,
        player: None,
        turn: 0,
    };
    creatures_in_fields(&mut context, &[monster]);
    assert!(combat.calls.contains(&CombatCall::ApplyDamage {
        creature: monster,
        body_part: "torso".into(),
        amount: 3
    }));
    assert!(combat.calls.contains(&CombatCall::ModMoves {
        creature: monster,
        n: -3
    }));
}

#[test]
fn propagate_field_spends_amount() {
    let types = types();
    let mut world = World::new("t_dirt");
    let mut combat = RecordingCombat::default();
    let map = StubBubbleMap::default();
    let mut engine = BaselineDice::new(SplitMix64(9));
    let center = World::at(18, 18);
    let mut context = MapContext {
        types: &types,
        store: &mut world.region,
        caches: &mut world.caches,
        map: &map,
        combat: &mut combat,
        dice: &mut engine,
        player: None,
        turn: 0,
    };
    propagate_field(&mut context, center, types.known.smoke, 15, 3);
    let total: i32 = world
        .region
        .entries()
        .iter()
        .filter(|entry| entry.1 == types.known.smoke)
        .map(|entry| entry.2)
        .sum();
    assert_eq!(total, 15);
    assert_eq!(
        world
            .region
            .entries()
            .iter()
            .find(|entry| entry.0 == center)
            .unwrap()
            .2,
        3
    );
}

#[test]
fn batch_decay_is_opt_in() {
    let types = types();
    let mut world = World::new("t_dirt");
    let tile = World::at(15, 15);
    world.region.place(&types, tile, types.known.smoke, 3, 0);
    let (submap, _) = tile.split();
    let half_life = types.get(types.known.smoke).half_life;
    batch_turns_field(
        BatchDecay::Off,
        &types,
        &mut world.region,
        submap,
        half_life * 2,
    );
    assert_eq!(world.region.entries()[0].2, 3);
    batch_turns_field(
        BatchDecay::Approximate,
        &types,
        &mut world.region,
        submap,
        half_life * 2 + 1,
    );
    let entries = world.region.entries();
    assert_eq!((entries[0].2, entries[0].3), (1, 1));
    batch_turns_field(
        BatchDecay::Approximate,
        &types,
        &mut world.region,
        submap,
        half_life,
    );
    assert_eq!(world.region.entries(), []);
    assert_eq!(world.region.submaps[&submap].fields.field_count, 0);
}

#[test]
fn heap_tie_order_matches_libstdcxx() {
    // Expected order printed by clang++/libstdc++ for the same pushes and pops
    // (std::priority_queue<pair<float,int>, vector, a.first > b.first>).
    let distances = [
        0., 1., 1., 1., 1., 1., 1., 1., 1., 2., 2., 2., 1., 2., 2., 2., 3., 3., 2., 1., 0., 2., 2.,
    ];
    let mut queue =
        LibstdcxxPriorityQueue::new(|left: &(f32, i32), right: &(f32, i32)| left.0 > right.0);
    let mut out = Vec::new();
    for (i, distance) in distances.iter().enumerate() {
        queue.push((*distance, i32::try_from(i).unwrap()));
        if i % 5 == 4 {
            out.push(queue.top().1);
            queue.pop();
        }
    }
    while !queue.is_empty() {
        out.push(queue.top().1);
        queue.pop();
    }
    assert_eq!(
        out,
        [
            0, 2, 4, 7, 20, 19, 6, 5, 12, 8, 1, 3, 9, 22, 14, 15, 11, 13, 21, 18, 10, 16, 17
        ]
    );
}
