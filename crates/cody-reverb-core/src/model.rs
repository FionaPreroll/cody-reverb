//! Cody Reverb as the shared code of `cody-model` and the shared window see it: its name, each
//! parameter by its index in [`Param::ALL`], and its presets.

use std::collections::BTreeMap;

use cody_model::model::Model;
use cody_model::preset::Preset;
use cody_model::spec::Spec;

use crate::factory;
use crate::i18n::{Factory, Lang, Param};
use crate::preset::{FORMAT, VERSION, in_presets};
use crate::random::range;

/// The plugin's name, as hosts and texts name it.
pub const NAME: &str = "Cody Reverb";

/// Cody Reverb, as a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReverbModel;

/// Cody Reverb's model, for the shared code.
pub const MODEL: &dyn Model = &ReverbModel;

impl Model for ReverbModel {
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
            .map(|preset| factory::preset(*preset, lang).into_shared())
            .collect()
    }

    fn random_range(&self, index: usize) -> Option<(f32, f32)> {
        Param::from_index(index).and_then(range)
    }
}

#[cfg(test)]
mod tests {
    use super::MODEL;
    use crate::factory;
    use crate::i18n::{Factory, Lang, Param};
    use crate::preset::Preset;

    #[test]
    fn the_model_has_every_parameter_by_its_index() {
        assert_eq!(MODEL.count(), Param::ALL.len());
        for param in Param::ALL {
            assert_eq!(MODEL.spec(param.index()), Some(param.spec()));
        }
        assert_eq!(MODEL.spec(Param::ALL.len()), None);
        assert!(!MODEL.in_presets(Param::Bypass.index()));
        assert!(MODEL.in_presets(Param::Time.index()));
        assert!(!MODEL.in_presets(Param::ALL.len()));
        assert_eq!(MODEL.random_range(Param::Output.index()), None);
        assert_eq!(MODEL.random_range(Param::Time.index()), Some((0.3, 8.0)));
        assert_eq!(MODEL.name(), "Cody Reverb");
    }

    #[test]
    fn the_model_lists_the_factory_presets_in_their_order() {
        for lang in Lang::ALL {
            let presets = MODEL.factory(lang);
            assert_eq!(presets.len(), Factory::ALL.len());
            // The first is the defaults', whose name a new instance shows.
            let defaults =
                Preset::capture(Factory::Default.name(lang), &|param| param.spec().default);
            assert_eq!(presets.first(), Some(&defaults.into_shared()));
            for (shared, preset) in presets.into_iter().zip(Factory::ALL) {
                assert_eq!(shared, factory::preset(preset, lang).into_shared());
                assert_eq!(shared.name(), preset.name(lang));
            }
        }
    }
}
