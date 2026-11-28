//! The Observable dump `bn-fields-dump/1`, written byte for byte the way the
//! recorder writes it.

use std::fmt::Write;

use crate::world::World;

struct Row<'name> {
    z: i32,
    y: i32,
    x: i32,
    name: &'name str,
    intensity: i32,
    age: i32,
    alive: bool,
}

/// One snapshot: a `dump` line and one `f` line per field entry.
pub fn snapshot(world: &World<'_>, seed: u64, turn: i32) -> String {
    let multi_z = world.layout.z_levels() > 1;
    let mut rows: Vec<Row<'_>> = world
        .region
        .entries()
        .into_iter()
        .map(|(tile, field_type, intensity, age, alive)| {
            let (x, y, z) = world.relative(tile);
            Row {
                z,
                y,
                x,
                name: world.types.string_id(field_type),
                intensity,
                age,
                alive,
            }
        })
        .collect();
    rows.sort_by(|left, right| {
        (left.z, left.y, left.x, left.name.as_bytes()).cmp(&(
            right.z,
            right.y,
            right.x,
            right.name.as_bytes(),
        ))
    });
    let mut out = format!(
        "{{\"k\":\"dump\",\"format\":\"bn-fields-dump/1\",\"seed\":{seed},\"turn\":{turn},\"region\":[{},{}],\"entries\":{}}}\n",
        world.layout.width,
        world.layout.height,
        rows.len()
    );
    for row in rows {
        let z_member = if multi_z {
            format!(",\"z\":{}", row.z)
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "{{\"k\":\"f\",\"x\":{},\"y\":{}{z_member},\"t\":\"{}\",\"n\":{},\"age\":{},\"alive\":{}}}",
            row.x, row.y, row.name, row.intensity, row.age, row.alive,
        );
    }
    out
}

/// Splits a dump file into its snapshots (each a `dump` line and its `f` lines).
pub fn split_snapshots(source: &str) -> Vec<String> {
    let mut snapshots: Vec<String> = vec![];
    for line in source.lines() {
        if line.starts_with("{\"k\":\"dump\"") || snapshots.is_empty() {
            snapshots.push(String::new());
        }
        if let Some(current) = snapshots.last_mut() {
            current.push_str(line);
            current.push('\n');
        }
    }
    snapshots
}
