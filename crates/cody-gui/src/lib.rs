//! The parts of the window that the plugins of the suite share, drawn with egui through
//! nih-plug's adapter: the look (`theme`); the frame of the window with the header, the tabs, the
//! presets and the about window (`window`); the presets with the dialog for their files
//! (`presets`, `browse`); the about window (`about`); and the rows of parameters with their locks
//! and the curves of EQs (`widgets`).
//!
//! A plugin hands its parameters over through the trait [`Host`], by their indices in its model
//! (`cody_model::model::Model`), and draws its tabs itself. The crate knows no plugin's core: of
//! the workspace it depends only on the shared crates, `make lint` checks it.
//!
//! Like the plugins, it only shows and sets parameters: the sliders are nih-plug's, which tell the
//! host where an automation gesture starts and ends, reset on a double click, and take typed values
//! in the language of the window. Its tests can't build nih-plug's `ParamSetter` without a host,
//! so coverage leaves the crate out; what can be tested without one lives in `cody-model`.

use std::sync::RwLock;

use cody_model::i18n::Lang;
use cody_model::model::Model;
use cody_model::random::Locks;
use nih_plug::prelude::{BoolParam, FloatParam, IntParam, Param as _};

pub mod about;
pub mod browse;
pub mod presets;
pub mod theme;
pub mod widgets;
pub mod window;

/// What the shared parts of the window need of a plugin: its model, its host parameters by their
/// indices in the model, the locks of its randomizer and the name of its last preset.
pub trait Host: Sync {
    /// The plugin's model: its name, its parameters and its presets.
    fn model(&self) -> &'static dyn Model;

    /// The language of the names, the values and the texts.
    fn lang(&self) -> Lang;

    /// The host parameter of the parameter at an index, if it is a continuous one.
    fn float(&self, index: usize) -> Option<&FloatParam>;

    /// The host parameter of the parameter at an index, if it is a switch.
    fn switch(&self, index: usize) -> Option<&BoolParam>;

    /// The host parameter of the parameter at an index, if it is a choice.
    fn choice(&self, index: usize) -> Option<&IntParam>;

    /// The bypass, which the header shows, if the plugin has one.
    fn bypass(&self) -> Option<&BoolParam>;

    /// Whether the randomizer leaves the parameter at an index alone.
    fn is_locked(&self, index: usize) -> bool;

    /// Locks or unlocks the parameter at an index.
    fn set_locked(&self, index: usize, locked: bool);

    /// The locks, for the randomizer.
    fn locks(&self) -> Locks;

    /// The name of the preset last loaded, saved or randomized, which the window shows and the
    /// project saves.
    fn preset_name(&self) -> &RwLock<String>;

    /// The current value of the parameter at an index, in the units of the model; 0 or 1 for a
    /// switch, the index of a choice.
    fn value(&self, index: usize) -> f32 {
        if let Some(float) = self.float(index) {
            float.value()
        } else if let Some(on) = self.switch(index) {
            f32::from(u8::from(on.value()))
        } else if let Some(choice) = self.choice(index) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the index of a choice, far below 2^24"
            )]
            let value = choice.value() as f32;
            value
        } else {
            0.0
        }
    }

    /// The name of the parameter at an index, as the host shows it, in the language of the window.
    fn name(&self, index: usize) -> &str {
        if let Some(float) = self.float(index) {
            float.name()
        } else if let Some(on) = self.switch(index) {
            on.name()
        } else if let Some(choice) = self.choice(index) {
            choice.name()
        } else {
            ""
        }
    }
}
