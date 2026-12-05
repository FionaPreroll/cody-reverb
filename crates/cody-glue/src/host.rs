//! What the shared window needs of a plugin's host parameters: the trait [`Host`], which
//! [`crate::params!`] implements for each plugin.

use std::sync::RwLock;

use cody_dsp::curve::Curve;
use cody_model::i18n::Lang;
use cody_model::model::Model;
use cody_model::random::Locks;
use nice_plug::prelude::{BoolParam, FloatParam, IntParam, Param as _};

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

    /// The curve of the model at an index, see `cody_model::curve`; the default curve past the
    /// last one.
    fn curve(&self, index: usize) -> Curve;

    /// Sets the curve of the model at an index, within its spec; nothing past the last one. The
    /// window tells the host that the project changed, as for no parameter.
    fn set_curve(&self, index: usize, curve: &Curve);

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
