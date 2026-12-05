//! The factory presets: a starting point for each style and for the effects, built from the
//! defaults with the values that make each of them.
//!
//! ```
//! use cody_cut_core::factory;
//! use cody_cut_core::i18n::{Factory, Lang, Param};
//!
//! let jungle = factory::preset(Factory::Jungle, Lang::En);
//! assert_eq!(jungle.name(), "Jungle");
//! assert!(jungle.value(Param::Density.index()) > Some(0.6));
//! ```

use cody_model::preset::Preset;

use crate::i18n::{Factory, Lang, Param};
use crate::model::MODEL;

/// The values in which a factory preset differs from the defaults.
#[must_use]
pub fn values(factory: Factory) -> &'static [(Param, f32)] {
    use Param::{
        Accel, Chaos, Crush, Density, Fade, Filter, Gate, Grid, Phrase, Pitch, PitchRange, Repeats,
        Reverse, RollChance, RollLength, RollSpeed, Style, TapeStop,
    };
    match factory {
        Factory::Default => &[],
        Factory::Jungle => &[
            (Density, 0.75),
            (Repeats, 3.0),
            (Chaos, 0.6),
            (RollChance, 0.5),
            (Reverse, 0.05),
            (Pitch, 0.0),
            (Filter, 0.05),
        ],
        Factory::WarpDrill => &[
            (Style, 1.0),
            (Density, 0.8),
            (Accel, 0.75),
            (RollSpeed, 4.0),
            (Grid, 1.0),
            (Fade, 1.0),
        ],
        Factory::Bells => &[
            (Style, 2.0),
            (Density, 0.9),
            (Chaos, 0.3),
            (Phrase, 2.0),
            (RollChance, 0.0),
            (Reverse, 0.0),
            (Pitch, 0.0),
        ],
        Factory::Breakcore => &[
            (Grid, 2.0),
            (Density, 1.0),
            (Repeats, 4.0),
            (Chaos, 0.9),
            (RollChance, 0.8),
            (RollLength, 1.0),
            (RollSpeed, 4.0),
            (Reverse, 0.3),
            (Pitch, 0.3),
            (PitchRange, 24.0),
            (TapeStop, 0.1),
            (Gate, 0.3),
            (Crush, 0.3),
            (Filter, 0.3),
        ],
        Factory::Subtle => &[
            (Density, 0.25),
            (Repeats, 2.0),
            (Chaos, 0.2),
            (RollChance, 0.15),
            (RollLength, 0.25),
            (Reverse, 0.0),
            (Pitch, 0.0),
            (TapeStop, 0.0),
            (Crush, 0.0),
            (Filter, 0.0),
            (Gate, 0.05),
        ],
        Factory::TapeAndReverse => &[
            (Density, 0.7),
            (Reverse, 0.5),
            (TapeStop, 0.3),
            (Pitch, 0.15),
            (PitchRange, 7.0),
            (RollChance, 0.2),
        ],
    }
}

/// A factory preset, with its name in a language.
#[must_use]
pub fn preset(factory: Factory, lang: Lang) -> Preset {
    let values = values(factory);
    Preset::capture(MODEL, factory.name(lang), &|index| {
        Param::from_index(index).map_or(0.0, |param| {
            values
                .iter()
                .find(|(p, _)| *p == param)
                .map_or(param.spec().default, |(_, value)| *value)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{preset, values};
    use crate::i18n::{Factory, Lang, Param};
    use crate::model::MODEL;

    #[test]
    fn every_value_lies_in_its_range_and_each_preset_differs() {
        let mut seen = Vec::new();
        for factory in Factory::ALL {
            for (param, value) in values(factory) {
                let spec = param.spec();
                assert!(
                    (spec.min..=spec.max).contains(value),
                    "{factory:?}: {}",
                    spec.id
                );
            }
            let preset = preset(factory, Lang::De);
            assert_eq!(preset.name(), factory.name(Lang::De));
            let json = preset.to_json(MODEL);
            assert!(!seen.contains(&json), "{factory:?}");
            seen.push(json);
        }
        assert_eq!(values(Factory::Default), &[] as &[(Param, f32)]);
        assert_eq!(
            preset(Factory::Bells, Lang::En).value(Param::Style.index()),
            Some(2.0)
        );
    }
}
