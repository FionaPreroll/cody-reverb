//! Cody Cut as the shared code of `cody-model` and the shared window see it: its name, each
//! parameter by its index in [`Param::ALL`], and its presets, in the shared format of
//! `cody_model::preset`:
//!
//! ```json
//! { "format": "cody-cut-preset", "version": 1, "name": "Jungle",
//!   "values": { "density": 0.8, "repeats": 3 } }
//! ```
//!
//! ```
//! use cody_cut_core::i18n::Param;
//! use cody_cut_core::model::MODEL;
//! use cody_model::preset::Preset;
//!
//! let preset = Preset::from_json(MODEL, r#"{"format":"cody-cut-preset","version":1,
//!     "name":"Dense","values":{"density":0.9,"chaos":7.0}}"#)?;
//! assert_eq!(preset.value(Param::Density.index()), Some(0.9));
//! assert_eq!(preset.value(Param::Chaos.index()), Some(1.0)); // clamped
//! # Ok::<(), cody_model::preset::PresetError>(())
//! ```

use std::collections::BTreeMap;

use cody_model::model::Model;
use cody_model::preset::Preset;
use cody_model::spec::Spec;

use crate::factory;
use crate::i18n::{Factory, Lang, Param};
use crate::random::range;

/// The plugin's name, as hosts and texts name it.
pub const NAME: &str = "Cody Cut";

/// What the field `format` of a preset file says.
pub const FORMAT: &str = "cody-cut-preset";
/// The version of the format this version of the plugin writes.
pub const VERSION: u32 = 1;

/// Whether a parameter belongs in a preset: all but the bypass, which is the host's.
#[must_use]
pub fn in_presets(param: Param) -> bool {
    param != Param::Bypass
}

/// Cody Cut, as a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CutModel;

/// Cody Cut's model, for the shared code.
pub const MODEL: &dyn Model = &CutModel;

impl Model for CutModel {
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
        assert!(MODEL.in_presets(Param::Density.index()));
        assert!(!MODEL.in_presets(Param::ALL.len()));
        assert_eq!(MODEL.random_range(Param::Output.index()), None);
        assert_eq!(MODEL.random_range(Param::Density.index()), Some((0.3, 1.0)));
        assert_eq!(MODEL.name(), "Cody Cut");
        assert_eq!(MODEL.preset_format(), "cody-cut-preset");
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
            assert_eq!(presets.first(), Some(&defaults));
            for (shared, preset) in presets.into_iter().zip(Factory::ALL) {
                assert_eq!(shared, factory::preset(preset, lang));
            }
        }
    }
}
