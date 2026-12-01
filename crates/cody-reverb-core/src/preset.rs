//! Presets: a name and the values of the parameters, by their IDs, as a JSON file that users can
//! read, write and share.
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
//! version is brought up to this one first ([`migrate`]). Version 1 is the first.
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

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{Message, Param};

/// What the field `format` of a preset file says.
pub const FORMAT: &str = "cody-reverb-preset";
/// The version of the format this version of the plugin writes.
pub const VERSION: u32 = 1;
/// The largest preset file read, in bytes: a preset with every parameter takes about 3 KB.
pub const MAX_BYTES: usize = 65_536;
/// The most characters of a preset's name.
pub const MAX_NAME: usize = 64;
/// The extension of preset files.
pub const EXTENSION: &str = "json";

/// Why a text isn't a preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetError {
    /// Larger than [`MAX_BYTES`].
    TooLarge,
    /// Not JSON, or not of the shape of a preset.
    Invalid,
    /// JSON, but not a preset of Cody Reverb.
    NotAPreset,
    /// A preset of a version of the format that this version of the plugin doesn't know, made by
    /// a newer one.
    Newer(u32),
}

impl PresetError {
    /// What the window says of the error.
    #[must_use]
    pub fn message(self) -> Message {
        match self {
            Self::TooLarge => Message::TooLarge,
            Self::Invalid => Message::Invalid,
            Self::NotAPreset => Message::NotAPreset,
            Self::Newer(_) => Message::Newer,
        }
    }
}

impl core::fmt::Display for PresetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PresetError {}

/// A preset file as JSON.
#[derive(Debug, Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    values: BTreeMap<String, f32>,
}

/// Whether a parameter belongs in a preset: all but the bypass, which is the host's.
#[must_use]
pub fn in_presets(param: Param) -> bool {
    param != Param::Bypass
}

/// Brings the values of a preset of an older version of the format up to [`VERSION`]. The first
/// version is 1, so there is nothing to bring up yet; a new version adds its step here, e.g.
/// when the meaning of a parameter's value changes, and keeps the older ones.
///
/// # Errors
///
/// A version newer than [`VERSION`], or 0, which no version wrote.
pub fn migrate(version: u32, _values: &mut BTreeMap<String, f32>) -> Result<(), PresetError> {
    match version {
        VERSION => Ok(()),
        0 => Err(PresetError::Invalid),
        newer => Err(PresetError::Newer(newer)),
    }
}

/// A preset: a name and a value for each parameter in presets, in its range.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    name: String,
    values: [f32; Param::ALL.len()],
}

/// A name cleaned for a preset: without control characters, trimmed, and cut to [`MAX_NAME`]
/// characters.
fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    name.trim().chars().take(MAX_NAME).collect()
}

impl Preset {
    /// A preset of the parameters' values, each clamped to its range.
    #[must_use]
    pub fn capture(name: &str, value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            name: clean(name),
            values: Param::ALL.map(|param| {
                let spec = param.spec();
                if in_presets(param) {
                    spec.clamp(value(param))
                } else {
                    spec.default
                }
            }),
        }
    }

    /// The preset's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The preset's value of a parameter; the default for the bypass, which presets leave alone.
    #[must_use]
    pub fn value(&self, param: Param) -> f32 {
        Param::ALL
            .iter()
            .zip(self.values)
            .find(|(p, _)| **p == param)
            .map_or(param.spec().default, |(_, value)| value)
    }

    /// The parameters a preset sets, with their values, e.g. for the window to set them.
    pub fn values(&self) -> impl Iterator<Item = (Param, f32)> + '_ {
        Param::ALL
            .iter()
            .copied()
            .zip(self.values)
            .filter(|(param, _)| in_presets(*param))
    }

    /// The preset as the JSON of a preset file.
    #[must_use]
    pub fn to_json(&self) -> String {
        let file = File {
            format: FORMAT.to_owned(),
            version: VERSION,
            name: self.name.clone(),
            values: self
                .values()
                .map(|(param, value)| (param.spec().id.to_owned(), value))
                .collect(),
        };
        // A map of strings to numbers always serializes.
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// A preset from the JSON of a preset file.
    ///
    /// # Errors
    ///
    /// The text is larger than [`MAX_BYTES`], not a preset, or of a newer version of the format.
    pub fn from_json(text: &str) -> Result<Self, PresetError> {
        if text.len() > MAX_BYTES {
            return Err(PresetError::TooLarge);
        }
        let mut file: File = serde_json::from_str(text).map_err(|_| PresetError::Invalid)?;
        if file.format != FORMAT {
            return Err(PresetError::NotAPreset);
        }
        migrate(file.version, &mut file.values)?;
        let values = &file.values;
        Ok(Self::capture(&file.name, &|param| {
            values
                .get(param.spec().id)
                .copied()
                .unwrap_or(param.spec().default)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{FORMAT, MAX_BYTES, MAX_NAME, Preset, PresetError, VERSION, in_presets, migrate};
    use crate::i18n::{Message, Param};
    use std::collections::BTreeMap;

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
        assert_eq!(PresetError::Newer(2).to_string(), "Newer(2)");
        for (error, message) in [
            (PresetError::TooLarge, Message::TooLarge),
            (PresetError::Invalid, Message::Invalid),
            (PresetError::NotAPreset, Message::NotAPreset),
            (PresetError::Newer(3), Message::Newer),
        ] {
            assert_eq!(error.message(), message);
        }
        assert_eq!(migrate(VERSION, &mut BTreeMap::new()), Ok(()));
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
