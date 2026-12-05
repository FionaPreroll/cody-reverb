//! Cody Kick as the shared code of `cody-model` and the shared window see it: its name, each
//! parameter by its index in [`Param::ALL`], its curves by their index in
//! [`crate::params::CURVES`], and its presets, in the shared format of `cody_model::preset`, with
//! each curve's start and points (time from the point before in seconds, value, bend):
//!
//! ```json
//! { "format": "cody-kick-preset", "version": 1, "name": "Rawstyle",
//!   "values": { "dist_2_on": 1, "dist_2_drive": 24 },
//!   "curves": { "level": { "start": 0, "points": [[0.0005, 1, 0], [0.4, 0, 0.3]] } } }
//! ```
//!
//! ```
//! use cody_kick_core::i18n::Param;
//! use cody_kick_core::model::MODEL;
//! use cody_model::preset::Preset;
//!
//! let preset = Preset::from_json(MODEL, r#"{"format":"cody-kick-preset","version":1,
//!     "name":"Long","values":{"punch_decay":90,"punch_level":7.0}}"#)?;
//! assert_eq!(preset.value(Param::PunchDecay.index()), Some(90.0));
//! assert_eq!(preset.value(Param::PunchLevel.index()), Some(1.0)); // clamped
//! # Ok::<(), cody_model::preset::PresetError>(())
//! ```

use std::collections::BTreeMap;

use cody_dsp::curve::Curve;
use cody_dsp::lfo::Rng;
use cody_model::curve::CurveSpec;
use cody_model::model::Model;
use cody_model::preset::Preset;
use cody_model::spec::Spec;

use crate::factory;
use crate::i18n::{Factory, Lang, Param};
use crate::params::{CURVES, Shape};
use crate::random::{curve, range};

/// The plugin's name, as hosts and texts name it.
pub const NAME: &str = "Cody Kick";

/// What the field `format` of a preset file says.
pub const FORMAT: &str = "cody-kick-preset";
/// The version of the format this version of the plugin writes.
pub const VERSION: u32 = 1;

/// Whether a parameter belongs in a preset: all but the bypass, which is the host's.
#[must_use]
pub fn in_presets(param: Param) -> bool {
    param != Param::Bypass
}

/// Cody Kick, as a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KickModel;

/// Cody Kick's model, for the shared code.
pub const MODEL: &dyn Model = &KickModel;

impl Model for KickModel {
    fn name(&self) -> &'static str {
        NAME
    }

    fn count(&self) -> usize {
        Param::ALL.len()
    }

    fn spec(&self, index: usize) -> Option<Spec> {
        Param::from_index(index).map(Param::spec)
    }

    fn in_presets(&self, index: usize) -> bool {
        Param::from_index(index).is_some_and(in_presets)
    }

    fn preset_format(&self) -> &'static str {
        FORMAT
    }

    fn preset_version(&self) -> u32 {
        VERSION
    }

    /// Version 1 is the first, so there is nothing to bring up yet; a new version adds its step
    /// here, e.g. when the meaning of a parameter's value changes, and keeps the older ones.
    fn migrate(&self, _version: u32, _values: &mut BTreeMap<String, f32>) {}

    fn factory(&self, lang: Lang) -> Vec<Preset> {
        Factory::ALL
            .iter()
            .map(|preset| factory::preset(*preset, lang))
            .collect()
    }

    fn random_range(&self, index: usize) -> Option<(f32, f32)> {
        Param::from_index(index).and_then(range)
    }

    fn curves(&self) -> &'static [CurveSpec] {
        &CURVES
    }

    fn random_curve(&self, index: usize, rng: &mut Rng) -> Option<Curve> {
        Shape::ALL.get(index).map(|shape| curve(*shape, rng))
    }
}

#[cfg(test)]
mod tests {
    use cody_model::preset::Preset;

    use super::MODEL;
    use crate::factory;
    use crate::i18n::{Factory, Lang, Param};

    #[test]
    fn the_model_has_every_parameter_by_its_index() {
        assert_eq!(MODEL.count(), Param::ALL.len());
        for param in Param::ALL {
            assert_eq!(MODEL.spec(param.index()), Some(param.spec()));
        }
        assert_eq!(MODEL.spec(Param::ALL.len()), None);
        assert!(!MODEL.in_presets(Param::Bypass.index()));
        assert!(MODEL.in_presets(Param::PunchDecay.index()));
        assert!(!MODEL.in_presets(Param::ALL.len()));
        assert_eq!(MODEL.random_range(Param::Output.index()), None);
        assert_eq!(
            MODEL.random_range(Param::PunchDecay.index()),
            Some((3.0, 40.0))
        );
        assert_eq!(MODEL.curves().len(), 2);
        let mut rng = cody_dsp::lfo::Rng::new(1);
        assert!(MODEL.random_curve(1, &mut rng).is_some());
        assert!(MODEL.random_curve(2, &mut rng).is_none());
        assert_eq!(MODEL.name(), "Cody Kick");
        assert_eq!(MODEL.preset_format(), "cody-kick-preset");
        assert_eq!(MODEL.preset_version(), 1);
        let mut values = std::collections::BTreeMap::new();
        MODEL.migrate(1, &mut values);
        assert!(values.is_empty());
    }

    #[test]
    fn the_model_lists_the_factory_presets_in_their_order() {
        for lang in Lang::ALL {
            let presets = MODEL.factory(lang);
            assert_eq!(presets.len(), Factory::ALL.len());
            // The first is the defaults', whose name a new instance shows.
            let defaults = Preset::capture(MODEL, Factory::Default.name(lang), &|index| {
                Param::from_index(index).map_or(0.0, |param| param.spec().default)
            });
            // Its curves are the defaults as well.
            assert_eq!(presets.first().map(Preset::curves), Some(defaults.curves()));
            assert_eq!(presets.first(), Some(&defaults));
            for (shared, preset) in presets.into_iter().zip(Factory::ALL) {
                assert_eq!(shared, factory::preset(preset, lang));
            }
        }
    }
}
