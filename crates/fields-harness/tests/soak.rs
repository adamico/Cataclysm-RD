//! The soak run on the busy layout reproduces the spike's Rust soak exactly.
//!
//! The spike compared that run against BN's (10 seeds, 100 turns, exact
//! permutation tests with Holm's correction: `soak/SOAK_RESULT.md`) and found
//! no difference. Reproducing its turn-100 summary row for row carries that
//! verdict over to this code.

#[cfg(test)]
mod soak {
    use std::collections::BTreeMap;

    use fields::FieldTypes;
    use fields_harness::case::Case;
    use fields_harness::layout::Layout;
    use fields_harness::world::World;

    const TURNS: i32 = 100;

    fn summary_rows(world: &World<'_>, seed: u64) -> Vec<String> {
        let mut by_type: BTreeMap<&str, Vec<(i32, i32)>> = BTreeMap::new();
        for (_, field_type, intensity, age, alive) in world.region.entries() {
            if alive {
                by_type
                    .entry(world.types.string_id(field_type))
                    .or_default()
                    .push((intensity, age));
            }
        }
        by_type
            .into_iter()
            .map(|(name, entries)| {
                let tiles = entries.len();
                let sum: i32 = entries.iter().map(|entry| entry.0).sum();
                let max = entries.iter().map(|entry| entry.0).max().unwrap();
                let ages: i32 = entries.iter().map(|entry| entry.1).sum();
                let mean_age = f64::from(ages) / f64::from(u32::try_from(tiles).unwrap());
                format!("{seed}\t{TURNS}\t{name}\t{tiles}\t{sum}\t{max}\t{mean_age:.2}")
            })
            .collect()
    }

    #[test]
    fn busy_soak_reproduces_the_spike_summary() {
        let content = fields_harness::content_dir().expect("no BN Content: set RD_CONTENT_DIR");
        let types = FieldTypes::load_bn(&content).unwrap();
        let soak = fields_harness::harness_dir().join("soak");
        let layout = Layout::load(&soak.join("layouts/busy.layout")).unwrap();
        let definitions = Case::load(&soak.join("busy-defs.case.jsonl")).unwrap();
        let seeds: Vec<u64> = std::fs::read_to_string(soak.join("seeds.txt"))
            .unwrap()
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.trim().parse().unwrap())
            .collect();
        let mut rows = Vec::new();
        for seed in seeds {
            let mut world = World::new(
                &types,
                &layout,
                &definitions.terrain_definitions,
                &definitions.furniture_definitions,
                &definitions.item_definitions,
            );
            let mut dice = fields_harness::soak_dice(seed);
            for _ in 0..TURNS {
                world.run_turn(&mut dice);
            }
            rows.extend(summary_rows(&world, seed));
        }
        rows.sort();
        let committed =
            std::fs::read_to_string(soak.join("results/busy-100turns.rust.summary.tsv")).unwrap();
        let mut want: Vec<String> = committed.lines().skip(1).map(str::to_owned).collect();
        want.sort();
        assert_eq!(rows, want);
    }
}
