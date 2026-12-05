//! The logic of Cody Kick, a kick drum synthesizer for hardstyle, rawstyle, techno and drum and
//! bass: a kick struck by MIDI notes, with its pitch along a curve of five points into a tail in
//! the key struck, a punch, up to four stages of distortion, and a reverse bass that swells into
//! the next beat in the host's tempo; the punch may be a sample, decoded from a WAV file's bytes.
//! Its texts are in English and German.
//!
//! The crate knows nothing of plugin APIs, GUIs or files, so its tests need no host. The building
//! blocks of the signal processing, which the plugins of the suite share, are in `cody-dsp`, and
//! the languages, the specs of parameters, the presets and the randomizer in `cody-model`; this
//! crate builds the kick from them and binds them to its parameters. The dependencies of this
//! crate are only crates without plugin APIs, GUI or I/O; `make lint` checks that.

pub mod about;
pub mod engine;
pub mod factory;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
pub mod i18n;
pub mod model;
pub mod params;
pub mod random;
pub mod sample;
