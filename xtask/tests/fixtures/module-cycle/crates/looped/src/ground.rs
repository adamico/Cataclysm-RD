use crate::sky::Sky;

pub struct Ground {
    pub above: Option<Box<Sky>>,
}
