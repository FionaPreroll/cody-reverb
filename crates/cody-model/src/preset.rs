//! Presets: a name and the values of a plugin's parameters, by their IDs, and its curves, if it has
//! any, as a JSON file that users can read, write and share. Each plugin names its own format and
//! version, see [`Model`]:
//!
//! ```json
//! { "format": "cody-reverb-preset", "version": 1, "name": "Hall",
//!   "values": { "rev_time": 2.5, "rev_size": 0.7 } }
//! ```
//!
//! Reading a file never trusts it: files larger than [`MAX_BYTES`] are refused, values are clamped
//! to their ranges, parameters a file doesn't name keep their defaults, and IDs the plugin doesn't
//! know are left out, as a newer version may have added them; curves are kept within their specs
//! ([`crate::curve::read`]), the same way. The version of the format says how
//! to read it: a file of a version the plugin doesn't know is refused, and one of an older version
//! is brought up to the plugin's first ([`Model::migrate`]).

use std::collections::BTreeMap;

use cody_dsp::curve::Curve;
use serde::{Deserialize, Serialize};

use crate::curve::{self, SavedCurves};
use crate::i18n::Message;
use crate::model::Model;

/// The largest preset file read, in bytes: a preset with every parameter of Cody Reverb takes
/// about 3 KB.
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
    /// JSON, but not a preset of the plugin.
    NotAPreset,
    /// A preset of a version of the format that this version of the plugin doesn't know, made by
    /// a newer one.
    Newer(u32),
}

impl PresetError {
    /// What the window says of the error.
    #[must_use]
    pub const fn message(self) -> Message {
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    curves: SavedCurves,
}

/// A preset: a name and a value for each parameter of a plugin, by its index, in its range, the
/// default for the parameters that aren't in presets; and each of its curves, within its spec.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    name: String,
    values: Vec<f32>,
    curves: Vec<Curve>,
}

/// A name cleaned for a preset: without control characters, trimmed, and cut to [`MAX_NAME`]
/// characters.
fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    name.trim().chars().take(MAX_NAME).collect()
}

impl Preset {
    /// A preset of the parameters' values, by their indices, each clamped to its range.
    #[must_use]
    pub fn capture(model: &dyn Model, name: &str, value: &dyn Fn(usize) -> f32) -> Self {
        Self {
            name: clean(name),
            values: (0..model.count())
                .filter_map(|index| {
                    let spec = model.spec(index)?;
                    Some(if model.in_presets(index) {
                        spec.clamp(value(index))
                    } else {
                        spec.default
                    })
                })
                .collect(),
            curves: model
                .curves()
                .iter()
                .map(curve::CurveSpec::default_curve)
                .collect(),
        }
    }

    /// The preset with the plugin's curves, by their indices, each within its spec.
    #[must_use]
    pub fn with_curves(mut self, model: &dyn Model, curve: &dyn Fn(usize) -> Curve) -> Self {
        self.curves = model
            .curves()
            .iter()
            .enumerate()
            .map(|(index, spec)| spec.clamp(&curve(index)))
            .collect();
        self
    }

    /// The preset's curve at an index, or None past the last one.
    #[must_use]
    pub fn curve(&self, index: usize) -> Option<&Curve> {
        self.curves.get(index)
    }

    /// The preset's curves, by their indices.
    #[must_use]
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    /// The preset's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The preset's value of the parameter at an index, the default for one that isn't in
    /// presets, or None past the last parameter.
    #[must_use]
    pub fn value(&self, index: usize) -> Option<f32> {
        self.values.get(index).copied()
    }

    /// The parameters a preset sets, by their indices, with their values, e.g. for the window to
    /// set them.
    pub fn values<'a>(&'a self, model: &'a dyn Model) -> impl Iterator<Item = (usize, f32)> + 'a {
        self.values
            .iter()
            .copied()
            .enumerate()
            .filter(|(index, _)| model.in_presets(*index))
    }

    /// The preset as the JSON of a preset file of the plugin.
    #[must_use]
    pub fn to_json(&self, model: &dyn Model) -> String {
        let file = File {
            format: model.preset_format().to_owned(),
            version: model.preset_version(),
            name: self.name.clone(),
            values: self
                .values(model)
                .filter_map(|(index, value)| Some((model.spec(index)?.id.to_owned(), value)))
                .collect(),
            curves: curve::save(model.curves(), &self.curves),
        };
        // A map of strings to numbers always serializes.
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// A preset from the JSON of a preset file of the plugin.
    ///
    /// # Errors
    ///
    /// The text is larger than [`MAX_BYTES`], not a preset of the plugin, or of a newer version
    /// of its format.
    pub fn from_json(model: &dyn Model, text: &str) -> Result<Self, PresetError> {
        if text.len() > MAX_BYTES {
            return Err(PresetError::TooLarge);
        }
        let mut file: File = serde_json::from_str(text).map_err(|_| PresetError::Invalid)?;
        if file.format != model.preset_format() {
            return Err(PresetError::NotAPreset);
        }
        match file.version {
            0 => return Err(PresetError::Invalid),
            newer if newer > model.preset_version() => return Err(PresetError::Newer(newer)),
            older => model.migrate(older, &mut file.values),
        }
        let values = &file.values;
        let mut preset = Self::capture(model, &file.name, &|index| {
            model.spec(index).map_or(0.0, |spec| {
                values.get(spec.id).copied().unwrap_or(spec.default)
            })
        });
        preset.curves = curve::read(model.curves(), &file.curves);
        Ok(preset)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, MAX_NAME, Preset, PresetError};
    use crate::i18n::Message;
    use crate::model::tests::{BYPASS, LEVEL, MODEL, ON, SHAPE_INDEX, TIME};

    fn changed() -> Preset {
        Preset::capture(MODEL, "My hall", &|index| match index {
            TIME => 7.5,
            SHAPE_INDEX => 2.0,
            ON | BYPASS => 1.0,
            _ => -3.0,
        })
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "values written and read back must be the very same"
    )]
    fn a_preset_reads_back_as_written() {
        let preset = changed();
        let back = Preset::from_json(MODEL, &preset.to_json(MODEL)).unwrap();
        assert_eq!(back, preset);
        assert_eq!(back.name(), "My hall");
        assert_eq!(back.value(TIME), Some(7.5));
        assert_eq!(back.value(LEVEL), Some(-3.0));
        assert_eq!(back.value(SHAPE_INDEX), Some(2.0));
        assert_eq!(back.value(99), None);
        // The bypass is the host's: presets leave it alone.
        assert_eq!(back.value(BYPASS), Some(0.0));
        assert!(!preset.to_json(MODEL).contains("\"bypass\""));
        assert!(
            preset
                .to_json(MODEL)
                .contains("\"format\": \"test-preset\"")
        );
        assert_eq!(preset.values(MODEL).count(), 4);
    }

    #[test]
    fn what_isnt_a_preset_is_refused() {
        assert_eq!(
            Preset::from_json(MODEL, "not json"),
            Err(PresetError::Invalid)
        );
        assert_eq!(Preset::from_json(MODEL, "{}"), Err(PresetError::Invalid));
        assert_eq!(
            Preset::from_json(MODEL, r#"{"format":"something else","version":1}"#),
            Err(PresetError::NotAPreset)
        );
        assert_eq!(
            Preset::from_json(MODEL, r#"{"format":"test-preset","version":3}"#),
            Err(PresetError::Newer(3))
        );
        assert_eq!(
            Preset::from_json(MODEL, r#"{"format":"test-preset","version":0}"#),
            Err(PresetError::Invalid)
        );
        let large = format!(
            r#"{{"format":"test-preset","version":2,"name":"{}"}}"#,
            "a".repeat(MAX_BYTES)
        );
        assert_eq!(Preset::from_json(MODEL, &large), Err(PresetError::TooLarge));
        assert_eq!(PresetError::Newer(2).to_string(), "Newer(2)");
        for (error, message) in [
            (PresetError::TooLarge, Message::TooLarge),
            (PresetError::Invalid, Message::Invalid),
            (PresetError::NotAPreset, Message::NotAPreset),
            (PresetError::Newer(3), Message::Newer),
        ] {
            assert_eq!(error.message(), message);
        }
    }

    #[test]
    fn files_are_read_with_care() {
        let text = format!(
            r#"{{"format":"test-preset","version":2,"name":"  Odd\u0007 name {}  ",
                "values":{{"time":1e30,"level":-400,"no_such_param":3,"bypass":1}},
                "a_field_of_a_newer_version":true}}"#,
            "x".repeat(100)
        );
        let preset = Preset::from_json(MODEL, &text).unwrap();
        assert_eq!(preset.name().chars().count(), MAX_NAME);
        assert!(preset.name().starts_with("Odd name"));
        assert_eq!(preset.value(TIME), Some(30.0));
        assert_eq!(preset.value(LEVEL), Some(-24.0));
        assert_eq!(preset.value(BYPASS), Some(0.0));
        // Without a name or values: a preset of the defaults.
        let bare = Preset::from_json(MODEL, r#"{"format":"test-preset","version":2}"#).unwrap();
        assert_eq!(
            bare,
            Preset::capture(MODEL, "", &|index| {
                crate::model::Model::spec(&crate::model::tests::TestModel, index)
                    .map_or(0.0, |spec| spec.default)
            })
        );
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "curves written and read back must be the very same"
    )]
    fn presets_hold_the_curves() {
        use cody_dsp::curve::{Curve, Point};

        use crate::curve::tests::SPECS;
        use crate::model::tests::{LEVEL_CURVE, PITCH};

        let pitch = Curve::new(
            36.0,
            &[Point {
                seconds: 0.02,
                value: 5.0,
                bend: 0.4,
            }],
        );
        let preset = changed().with_curves(MODEL, &|index| {
            if index == PITCH {
                pitch
            } else {
                Curve::new(0.5, &[])
            }
        });
        assert_eq!(preset.curve(PITCH), Some(&pitch));
        // Within its spec: too few points make the default.
        assert_eq!(preset.curve(LEVEL_CURVE), Some(&SPECS[1].default_curve()));
        assert_eq!(preset.curve(2), None);
        assert_eq!(preset.curves().len(), 2);
        let json = preset.to_json(MODEL);
        assert!(json.contains("\"curves\""));
        assert_eq!(Preset::from_json(MODEL, &json), Ok(preset));
        // A preset of the defaults has the default curves; a file without curves too.
        let bare = Preset::from_json(MODEL, r#"{"format":"test-preset","version":2}"#).unwrap();
        assert_eq!(bare.curve(PITCH), Some(&SPECS[0].default_curve()));
        // Odd curves in a file are kept within their specs.
        let odd = r#"{"format":"test-preset","version":2,
            "curves":{"pitch":{"start":500,"points":[[-1,0,9]]},"what":{"start":0,"points":[]}}}"#;
        let read = Preset::from_json(MODEL, odd).unwrap();
        let pitch = read.curve(PITCH).unwrap();
        assert_eq!(pitch.start, 72.0);
        assert_eq!(pitch.points().first().map(|point| point.bend), Some(1.0));
    }

    #[test]
    fn older_versions_are_brought_up() {
        let old = r#"{"format":"test-preset","version":1,"values":{"old_time":1500}}"#;
        let preset = Preset::from_json(MODEL, old).unwrap();
        assert_eq!(preset.value(TIME), Some(1.5));
    }
}
