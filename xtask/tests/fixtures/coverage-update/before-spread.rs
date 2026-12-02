pub fn spread_fire(intensity: i32) -> bool {
    intensity > 1
}

pub fn decay(intensity: i32) -> i32 {
    let less = intensity - 1;
    less - 1
}

pub fn cool(intensity: i32) {
    let _ = intensity;
}

pub fn smother(heat: i32) -> i32 {
    let a = heat * 2;
    let b = heat * 3;
    a * b
}

pub fn quench(heat: i32) -> i32 {
    let _ = heat * 2;
    let _ = heat * 3;
    heat
}
