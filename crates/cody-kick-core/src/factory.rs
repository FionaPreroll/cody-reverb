//! The factory presets: a starting point for each style of kick, built from the defaults with the
//! values that make each of them.
//!
//! ```
//! use cody_kick_core::factory;
//! use cody_kick_core::i18n::{Factory, Lang, Param};
//!
//! let raw = factory::preset(Factory::Rawstyle, Lang::En);
//! assert_eq!(raw.name(), "Rawstyle");
//! assert_eq!(raw.value(Param::Stage3.index()), Some(1.0));
//! ```

use cody_model::preset::Preset;

use crate::i18n::{Factory, Lang, Param};
use crate::model::MODEL;

/// The values in which a factory preset differs from the defaults.
#[must_use]
pub fn values(factory: Factory) -> &'static [(Param, f32)] {
    use Param::{
        Attack, Decay, DecayBend, Hold, PitchStart, Point1Pitch, Point1Time, Point2Pitch,
        Point2Time, Point3Pitch, Point3Time, Point4Time, Point5Time, Punch, PunchDecay,
        PunchDistorted, PunchLevel, PunchTone, Reverse, ReverseLength, ReverseLevel, Stage1,
        Stage1Drive, Stage1Hardness, Stage2, Stage2Drive, Stage2Hardness, Stage2LowCut, Stage3,
        Stage3Drive, Stage3HighCut, Stage4, Stage4Drive, Stage4LowCut, Wave,
    };
    match factory {
        Factory::Default => &[],
        Factory::Euphoric => &[
            (Hold, 250.0),
            (Decay, 700.0),
            (DecayBend, 0.1),
            (Stage1Drive, 14.0),
            (Stage1Hardness, 0.15),
            (Reverse, 1.0),
            (ReverseLevel, 0.6),
            (ReverseLength, 0.5),
        ],
        Factory::Rawstyle => &[
            (PitchStart, 54.0),
            (Point1Time, 2.0),
            (Point1Pitch, 34.0),
            (Hold, 200.0),
            (Decay, 500.0),
            (Stage1Drive, 24.0),
            (Stage1Hardness, 0.6),
            (Stage2, 1.0),
            (Stage2Drive, 18.0),
            (Stage2LowCut, 120.0),
            (Stage3, 1.0),
            (Stage3Drive, 20.0),
            (Stage3HighCut, 9_000.0),
            (Stage4, 1.0),
            (Stage4Drive, 12.0),
            (Stage4LowCut, 60.0),
            (PunchDistorted, 1.0),
        ],
        Factory::Gabber => &[
            (Wave, 3.0),
            (PitchStart, 40.0),
            (Point2Time, 8.0),
            (Point3Time, 20.0),
            (Point4Time, 40.0),
            (Point5Time, 60.0),
            (Hold, 60.0),
            (Decay, 220.0),
            (Stage1Drive, 30.0),
            (Stage1Hardness, 1.0),
            (Stage2, 1.0),
            (Stage2Drive, 24.0),
            (Stage2Hardness, 0.8),
        ],
        Factory::HardTechno => &[
            (PitchStart, 36.0),
            (Point5Time, 80.0),
            (Hold, 40.0),
            (Decay, 260.0),
            (DecayBend, 0.6),
            (Punch, 1.0),
            (PunchLevel, 0.5),
            (PunchDecay, 25.0),
            (PunchTone, 5_000.0),
            (Stage1Drive, 12.0),
        ],
        Factory::DrumAndBass => &[
            (PitchStart, 36.0),
            (Point1Time, 1.5),
            (Point1Pitch, 24.0),
            (Point2Time, 6.0),
            (Point2Pitch, 12.0),
            (Point3Time, 15.0),
            (Point3Pitch, 5.0),
            (Point4Time, 25.0),
            (Point5Time, 40.0),
            (Hold, 30.0),
            (Decay, 180.0),
            (PunchLevel, 0.6),
            (PunchDecay, 6.0),
            (PunchTone, 6_000.0),
            (Stage1, 0.0),
        ],
        Factory::Boom => &[
            (Attack, 1.0),
            (PitchStart, 12.0),
            (Point1Time, 10.0),
            (Point1Pitch, 7.0),
            (Point2Time, 30.0),
            (Point2Pitch, 3.0),
            (Point3Time, 80.0),
            (Point3Pitch, 1.0),
            (Hold, 300.0),
            (Decay, 1_800.0),
            (DecayBend, 0.5),
            (PunchLevel, 0.15),
            (Stage1Drive, 6.0),
            (Stage1Hardness, 0.0),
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
            preset(Factory::Gabber, Lang::En).value(Param::Wave.index()),
            Some(3.0)
        );
    }
}
