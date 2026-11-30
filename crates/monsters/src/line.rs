use std::cmp::Ordering;

use crate::position::Tile;

const AXES: usize = 3;

type Point = [i32; AXES];

const ACROSS: usize = 0;
const DOWN: usize = 1;
const LEVEL: usize = 2;

#[derive(Copy, Clone, Default)]
struct Walk {
    major: usize,
    locked: [Option<usize>; 2],
    first: Option<usize>,
    second: Option<usize>,
}

const fn point_of(tile: Tile) -> Point {
    [tile.x, tile.y, tile.z]
}

const fn tile_of(point: Point) -> Tile {
    Tile {
        x: point[ACROSS],
        y: point[DOWN],
        z: point[LEVEL],
    }
}

fn axis(point: &Point, index: usize) -> i32 {
    point.get(index).copied().unwrap_or_default()
}

fn step_along(point: &mut Point, index: usize, by: i32) {
    if let Some(value) = point.get_mut(index) {
        *value += by;
    }
}

fn walk_of(slopes: Point) -> Walk {
    let [x, y, z] = slopes;
    let major = |major: usize, first: usize, second: Option<usize>| Walk {
        major,
        first: Some(first),
        second,
        ..Walk::default()
    };
    let locked = |major: usize, locked: [Option<usize>; 2], first: Option<usize>| Walk {
        major,
        locked,
        first,
        second: None,
    };
    if z == 0 {
        return match x.cmp(&y) {
            Ordering::Equal => locked(ACROSS, [Some(DOWN), None], None),
            Ordering::Greater => major(ACROSS, DOWN, None),
            Ordering::Less => major(DOWN, ACROSS, None),
        };
    }
    if x == y && y == z {
        locked(ACROSS, [Some(DOWN), Some(LEVEL)], None)
    } else if z > x && z > y {
        major(LEVEL, ACROSS, Some(DOWN))
    } else if x > y && x > z {
        major(ACROSS, DOWN, Some(LEVEL))
    } else if y > z && y > x {
        major(DOWN, LEVEL, Some(ACROSS))
    } else if x == y {
        locked(ACROSS, [Some(DOWN), None], Some(LEVEL))
    } else if x == z {
        locked(ACROSS, [Some(LEVEL), None], Some(DOWN))
    } else if y == z {
        locked(DOWN, [Some(LEVEL), None], Some(ACROSS))
    } else if x > y {
        major(ACROSS, DOWN, Some(LEVEL))
    } else {
        major(DOWN, ACROSS, Some(LEVEL))
    }
}

pub(crate) fn line_to(from: Tile, to: Tile) -> Vec<Tile> {
    if from == to {
        return vec![from];
    }
    let (start, end) = (point_of(from), point_of(to));
    let sign = |index: usize| (axis(&end, index) - axis(&start, index)).signum();
    let twice = |index: usize| (axis(&end, index) - axis(&start, index)).abs() * 2;
    let walk = walk_of([twice(ACROSS), twice(DOWN), twice(LEVEL)]);
    let mut current = start;
    let mut first_error = 0;
    let mut second_error = 0;
    let mut line = Vec::new();
    while axis(&current, walk.major) != axis(&end, walk.major) {
        if let Some(index) = walk.first
            && first_error > 0
        {
            step_along(&mut current, index, sign(index));
            first_error -= twice(walk.major);
        }
        if let Some(index) = walk.second
            && second_error > 0
        {
            step_along(&mut current, index, sign(index));
            second_error -= twice(walk.major);
        }
        step_along(&mut current, walk.major, sign(walk.major));
        for index in walk.locked.into_iter().flatten() {
            step_along(&mut current, index, sign(index));
        }
        if let Some(index) = walk.first {
            first_error += twice(index);
        }
        if let Some(index) = walk.second {
            second_error += twice(index);
        }
        line.push(tile_of(current));
    }
    line
}

pub(crate) fn squares_in_direction(from: Tile, to: Tile) -> [Tile; 3] {
    let level = |x: i32, y: i32| Tile { x, y, z: from.z };
    let flat_to = Tile { z: from.z, ..to };
    let centre = line_to(from, flat_to).first().copied().unwrap_or(from);
    let centre = level(centre.x, centre.y);
    if from.x == centre.x {
        [
            centre,
            level(from.x + 1, centre.y),
            level(from.x - 1, centre.y),
        ]
    } else if from.y == centre.y {
        [
            centre,
            level(centre.x, from.y + 1),
            level(centre.x, from.y - 1),
        ]
    } else {
        [centre, level(from.x, centre.y), level(centre.x, from.y)]
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN measures the line as a float, and adds a double to an int tile"
)]
fn move_along_line(from: Tile, start: Tile, end: Tile, distance: i32) -> Tile {
    let squared = (end.x - start.x).pow(2) + (end.y - start.y).pow(2) + (end.z - start.z).pow(2);
    let length = f64::from(squared).sqrt() as f32;
    let slope = |delta: i32| {
        #[expect(
            clippy::cast_precision_loss,
            reason = "BN divides the int difference by the float length"
        )]
        let delta = delta as f32;
        f64::from(delta / length)
    };
    let along =
        |value: i32, delta: i32| (f64::from(value) + f64::from(distance) * slope(delta)) as i32;
    Tile {
        x: along(from.x, end.x - start.x),
        y: along(from.y, end.y - start.y),
        z: along(from.z, end.z - start.z),
    }
}

pub(crate) fn continue_line(start: Tile, end: Tile, distance: i32) -> Vec<Tile> {
    line_to(end, move_along_line(end, start, end, distance))
}
