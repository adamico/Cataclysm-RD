//! Which submap a tile lies in.

use monsters::{SubmapPosition, Tile};

#[test]
fn a_tile_lies_in_the_submap_of_twelve_by_twelve_tiles_that_holds_it() {
    assert_eq!(
        Tile { x: 23, y: 12, z: 2 }.submap(),
        SubmapPosition { x: 1, y: 1, z: 2 }
    );
}

#[test]
fn a_tile_west_or_north_of_the_origin_lies_in_a_negative_submap() {
    assert_eq!(
        Tile {
            x: -1,
            y: -12,
            z: 0
        }
        .submap(),
        SubmapPosition { x: -1, y: -1, z: 0 }
    );
    assert_eq!(
        Tile {
            x: -13,
            y: -13,
            z: 0
        }
        .submap(),
        SubmapPosition { x: -2, y: -2, z: 0 }
    );
}
