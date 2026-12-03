pub fn ignite(heat: i32) -> bool {
    heat > 9
}

pub fn spread_fire(intensity: i32) -> bool {
    intensity > 2
}

pub fn decay(intensity: i32) -> i32 {
    let less = intensity - 1;
    (less) - 2
}

pub fn smother(heat: i32) -> i32 {
    let _ = heat;
    let a = heat * 4;
    let b = heat * 3;
    a
}

pub fn quench(heat: i32) -> i32 {
    let _ = heat * 3;
    heat
}
