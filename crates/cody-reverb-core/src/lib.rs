//! The logic of Cody Reverb, an algorithmic stereo reverb: its signal processing and the texts it
//! shows, in English and German.
//!
//! The crate knows nothing of plugin APIs, GUIs or files, so its tests need no host. The plugin,
//! `crates/cody-reverb`, connects it to the hosts through nih-plug. The dependencies of this crate
//! are only crates without plugin APIs, GUI or I/O; `make lint` checks that.

pub mod about;
pub mod analysis;
pub mod chain;
pub mod dsp;
pub mod effects;
pub mod engine;
pub mod eq;
pub mod factory;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
pub mod gain;
pub mod i18n;
pub mod params;
pub mod preset;
pub mod random;
pub mod reverb;
