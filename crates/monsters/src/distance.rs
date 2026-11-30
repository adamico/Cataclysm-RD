use crate::position::Tile;

fn squared(from: Tile, to: Tile) -> i32 {
    let (x, y, z) = (from.x - to.x, from.y - to.y, from.z - to.z);
    x * x + y * y + z * z
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps the distance as a float"
)]
pub(crate) fn circular_distance(from: Tile, to: Tile) -> f32 {
    f64::from(squared(from, to)).sqrt() as f32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN rounds the circular distance to whole tiles"
)]
pub(crate) fn distance(from: Tile, to: Tile) -> i32 {
    f64::from(circular_distance(from, to)).round() as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN's quick distance truncates its square root to whole tiles"
)]
pub(crate) fn quick_distance(from: Tile, to: Tile) -> i32 {
    f64::from(squared(from, to)).sqrt() as i32
}
