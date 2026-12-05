//! The logic of Cody Cut, a breakbeat cutter: it records the input and, in the host's tempo, plays
//! the last bars again in new cuts, repeats and rolls, with effects on single cuts, each cut
//! beginning on the transient nearest to its place. Its texts are in English and German.
//!
//! The crate knows nothing of plugin APIs, GUIs or files, so its tests need no host. The plugin,
//! `crates/cody-cut`, connects it to the hosts through nice-plug. The building blocks of the signal
//! processing, which the plugins of the suite share, are in `cody-dsp`, and the languages, the
//! specs of parameters, the presets and the randomizer in `cody-model`; this crate builds the
//! cutter from them and binds them to its parameters. The dependencies of this crate are only
//! crates without plugin APIs, GUI or I/O; `make lint` checks that.

pub mod about;
pub mod engine;
pub mod factory;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
pub mod i18n;
pub mod model;
pub mod params;
pub mod plan;
pub mod random;
pub mod view;
