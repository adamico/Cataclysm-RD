//! The `fields` fixture crate.

mod batch;
pub mod ports;
mod spread;

pub use batch::batch_decay;
pub use spread::{decay, spread_fire};
