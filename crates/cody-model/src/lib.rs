//! What the plugins of the suite share beyond their signal processing, as plain Rust: the
//! languages and the texts they share (`i18n`), the specs of parameters with their units and how
//! their values read as text (`spec`), the presets as JSON files (`preset`) and the randomizer with
//! its locks (`random`).
//!
//! The presets and the randomizer work on a plugin's parameters by their indices, through the
//! trait [`model::Model`], which each plugin's core implements once. The crate knows nothing of
//! plugin APIs, GUIs or files: reading and writing the files is the plugins' work.

#[cfg(any(test, fuzzing, feature = "fuzz"))]
pub mod fuzz;
pub mod i18n;
pub mod model;
pub mod preset;
pub mod random;
pub mod spec;
