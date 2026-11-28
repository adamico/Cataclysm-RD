//! The Fields harness: the Rust side of the oracle that replays recorded BN
//! draws through Fields and compares its **Observables** (ADR 0004).
//!
//! * [`layout`]: the recorder's layout files, read the same way.
//! * [`case`]: recorded cases (draws, calls out of Fields, definitions, tile states).
//! * [`replay`]: [`replay::ReplayDice`], a [`dice::Dice`] that answers from a
//!   case's top-level draws and fails on any mismatch in helper, arguments or count.
//! * [`world`]: a region built from a layout, run turn by turn the way the recorder runs it.
//! * [`creature`]: creature cases, with a Combat Port answered from the case.
//! * [`dump`]: the Observable dump `bn-fields-dump/1`, byte-compatible with the recorder's.
//!
//! A mismatch against a recorded case panics: that is how a replay test fails.

#![expect(
    clippy::panic,
    reason = "a harness: a mismatch against the recorded case is a test failure"
)]

pub mod case;
pub mod creature;
pub mod dump;
pub mod error;
pub mod layout;
pub mod replay;
pub mod world;

use std::path::PathBuf;

const SOAK_SEED_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
const SOAK_SEED_MASK: u64 = 0xD1B5_4A32_D192_ED03;

/// BN's Content directory (`data/` of the Baseline): `$RD_CONTENT_DIR`, else
/// `~/.cache/cataclysm-rd/bn/data`. `None` when it holds no field types.
pub fn content_dir() -> Option<PathBuf> {
    let dir = match std::env::var_os("RD_CONTENT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".cache/cataclysm-rd/bn/data"),
    };
    dir.join("json/field_type.json").exists().then_some(dir)
}

/// The live dice of a soak run: [`dice::BaselineDice`] over `SplitMix64`, with the
/// soak seed mixed so that nearby seeds give unrelated streams.
pub fn soak_dice(seed: u64) -> dice::BaselineDice<dice::SplitMix64> {
    dice::BaselineDice::new(dice::SplitMix64(
        seed.wrapping_mul(SOAK_SEED_MULTIPLIER) ^ SOAK_SEED_MASK,
    ))
}

/// This crate's directory, which holds `cases/` and `soak/`.
pub fn harness_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
