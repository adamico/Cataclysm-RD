//! A copy-me template for a deep crate: a small interface over a private
//! implementation. Copy this folder to start a new crate, or delete it.
//!
//! The interface is what `lib.rs` re-exports by name. Everything in `mod`
//! declarations without `pub` is implementation, invisible outside the crate.

mod greeting;

pub use greeting::{Greeting, greet};
