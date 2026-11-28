use crate::ground::Ground;

pub struct Sky {
    pub below: Option<Box<Ground>>,
}
