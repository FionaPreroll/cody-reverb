//! Cody Reverb's parameters and presets as the shared presets and randomizer of `cody-model` see
//! them: each parameter by its index in [`Param::ALL`].

use std::collections::BTreeMap;

use cody_model::model::Model;
use cody_model::spec::Spec;

use crate::i18n::Param;
use crate::preset::{FORMAT, VERSION, in_presets};
use crate::random::range;

/// Cody Reverb, as a [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReverbModel;

/// Cody Reverb's model, for the shared code.
pub const MODEL: &dyn Model = &ReverbModel;

impl Model for ReverbModel {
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

    fn random_range(&self, index: usize) -> Option<(f32, f32)> {
        Param::from_index(index).and_then(range)
    }
}

#[cfg(test)]
mod tests {
    use super::MODEL;
    use crate::i18n::Param;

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
    }
}
