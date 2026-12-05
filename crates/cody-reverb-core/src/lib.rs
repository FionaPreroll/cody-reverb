//! The logic of Cody Reverb, an algorithmic stereo reverb: its signal processing and the texts it
//! shows, in English and German.
//!
//! The crate knows nothing of plugin APIs, GUIs or files, so its tests need no host. The plugin,
//! `crates/cody-reverb`, connects it to the hosts through nice-plug. The building blocks of the
//! signal processing, which the plugins of the suite share, are in `cody-dsp`, and the languages,
//! the specs of parameters, the presets and the randomizer in `cody-model`; this crate builds the
//! reverb from them and binds them to its parameters. The dependencies of this crate are only
//! crates without plugin APIs, GUI or I/O; `make lint` checks that.

pub mod about;
pub mod analysis;
pub mod chain;
pub mod effects;
pub mod engine;
pub mod eq;
pub mod factory;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
pub mod i18n;
pub mod model;
pub mod params;
pub mod preset;
pub mod random;
pub mod reverb;
