//! Cody Reverb's presets: a name and the values of the parameters, by their IDs, as a JSON file
//! that users can read, write and share, in the shared format of `cody_model::preset`:
//!
//! ```json
//! { "format": "cody-reverb-preset", "version": 1, "name": "Hall",
//!   "values": { "rev_time": 2.5, "rev_size": 0.7 } }
//! ```
//!
//! Reading a file never trusts it: files larger than [`MAX_BYTES`] are refused, values are clamped
//! to their ranges, parameters a file doesn't name keep their defaults, and IDs this version
//! doesn't know are left out, as a newer version may have added them. The version of the format
//! says how to read it: a file of a version this one doesn't know is refused, and one of an older
//! version is brought up to this one first (see [`crate::model::ReverbModel`]). Version 1 is the
//! first.
//!
//! ```
//! use cody_reverb_core::i18n::Param;
//! use cody_reverb_core::preset::Preset;
//!
//! let preset = Preset::from_json(r#"{"format":"cody-reverb-preset","version":1,
//!     "name":"Long","values":{"rev_time":12.0,"rev_mix":7.0}}"#)?;
//! assert_eq!(preset.name(), "Long");
//! assert_eq!(preset.value(Param::Time), 12.0);
//! assert_eq!(preset.value(Param::Mix), 1.0); // clamped
//! assert_eq!(preset.value(Param::Size), Param::Size.spec().default);
//! # Ok::<(), cody_reverb_core::preset::PresetError>(())
//! ```

pub use cody_model::preset::{EXTENSION, MAX_BYTES, MAX_NAME, PresetError};

use crate::i18n::{Message, Param};
use crate::model::MODEL;

/// What the field `format` of a preset file says.
pub const FORMAT: &str = "cody-reverb-preset";
/// The version of the format this version of the plugin writes.
pub const VERSION: u32 = 1;

/// What the window says of an error.
#[must_use]
pub fn message(error: PresetError) -> Message {
    match error {
        PresetError::TooLarge => Message::TooLarge,
        PresetError::Invalid => Message::Invalid,
        PresetError::NotAPreset => Message::NotAPreset,
        PresetError::Newer(_) => Message::Newer,
    }
}

/// Whether a parameter belongs in a preset: all but the bypass, which is the host's.
#[must_use]
pub fn in_presets(param: Param) -> bool {
    param != Param::Bypass
}

/// A preset: a name and a value for each parameter in presets, in its range.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset(cody_model::preset::Preset);

impl Preset {
    /// A preset of the parameters' values, each clamped to its range.
    #[must_use]
    pub fn capture(name: &str, value: &dyn Fn(Param) -> f32) -> Self {
        Self(cody_model::preset::Preset::capture(MODEL, name, &|index| {
            Param::from_index(index).map_or(0.0, value)
        }))
    }

    /// A preset of Cody Reverb from one of the shared code.
    pub(crate) fn from_shared(preset: cody_model::preset::Preset) -> Self {
        Self(preset)
    }

    /// The preset's name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.name()
    }

    /// The preset's value of a parameter; the default for the bypass, which presets leave alone.
    #[must_use]
    pub fn value(&self, param: Param) -> f32 {
        self.0.value(param.index()).unwrap_or(param.spec().default)
    }

    /// The parameters a preset sets, with their values, e.g. for the window to set them.
    pub fn values(&self) -> impl Iterator<Item = (Param, f32)> + '_ {
        self.0
            .values(MODEL)
            .filter_map(|(index, value)| Some((Param::from_index(index)?, value)))
    }

    /// The preset as the JSON of a preset file.
    #[must_use]
    pub fn to_json(&self) -> String {
        self.0.to_json(MODEL)
    }

    /// A preset from the JSON of a preset file.
    ///
    /// # Errors
    ///
    /// The text is larger than [`MAX_BYTES`], not a preset, or of a newer version of the format.
    pub fn from_json(text: &str) -> Result<Self, PresetError> {
        cody_model::preset::Preset::from_json(MODEL, text).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::{FORMAT, MAX_BYTES, MAX_NAME, Preset, PresetError, VERSION, in_presets, message};
    use crate::i18n::{Message, Param};

    fn changed() -> Preset {
        Preset::capture("My hall", &|param| match param {
            Param::Time => 7.5,
            Param::Order => 33.0,
            Param::FlangerOn | Param::Bypass => 1.0,
            _ => param.spec().default,
        })
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "values written and read back must be the very same"
    )]
    fn a_preset_reads_back_as_written() {
        let preset = changed();
        let back = Preset::from_json(&preset.to_json()).unwrap();
        assert_eq!(back, preset);
        assert_eq!(back.value(Param::Time), 7.5);
        assert_eq!(back.value(Param::Order), 33.0);
        // The bypass is the host's: presets leave it alone.
        assert_eq!(back.value(Param::Bypass), 0.0);
        assert!(!preset.to_json().contains("\"bypass\""));
        assert_eq!(preset.values().count(), Param::ALL.len() - 1);
        assert!(!in_presets(Param::Bypass) && in_presets(Param::Output));
    }

    #[test]
    fn what_isnt_a_preset_is_refused() {
        assert_eq!(Preset::from_json("not json"), Err(PresetError::Invalid));
        assert_eq!(Preset::from_json("{}"), Err(PresetError::Invalid));
        assert_eq!(
            Preset::from_json(r#"{"format":"something else","version":1}"#),
            Err(PresetError::NotAPreset)
        );
        let newer = format!(r#"{{"format":"{FORMAT}","version":{}}}"#, VERSION + 1);
        assert_eq!(
            Preset::from_json(&newer),
            Err(PresetError::Newer(VERSION + 1))
        );
        let zero = format!(r#"{{"format":"{FORMAT}","version":0}}"#);
        assert_eq!(Preset::from_json(&zero), Err(PresetError::Invalid));
        let large = format!(
            r#"{{"format":"{FORMAT}","version":1,"name":"{}"}}"#,
            "a".repeat(MAX_BYTES)
        );
        assert_eq!(Preset::from_json(&large), Err(PresetError::TooLarge));
        for (error, text) in [
            (PresetError::TooLarge, Message::TooLarge),
            (PresetError::Invalid, Message::Invalid),
            (PresetError::NotAPreset, Message::NotAPreset),
            (PresetError::Newer(3), Message::Newer),
        ] {
            assert_eq!(message(error), text);
        }
    }

    #[test]
    fn files_are_read_with_care() {
        let text = format!(
            r#"{{"format":"{FORMAT}","version":1,"name":"  Odd\u0007 name {}  ",
                "values":{{"rev_time":1e30,"rev_mix":-4,"no_such_param":3,"bypass":1}},
                "a_field_of_a_newer_version":true}}"#,
            "x".repeat(100)
        );
        let preset = Preset::from_json(&text).unwrap();
        assert_eq!(preset.name().chars().count(), MAX_NAME);
        assert!(preset.name().starts_with("Odd name"));
        assert!((preset.value(Param::Time) - Param::Time.spec().max).abs() < f32::EPSILON);
        assert!(preset.value(Param::Mix).abs() < f32::EPSILON);
        assert!(preset.value(Param::Bypass).abs() < f32::EPSILON);
        // Without a name or values: a preset of the defaults.
        let bare = Preset::from_json(&format!(r#"{{"format":"{FORMAT}","version":1}}"#)).unwrap();
        assert_eq!(bare, Preset::capture("", &|param| param.spec().default));
    }
}
