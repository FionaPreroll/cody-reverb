//! The factory presets: a starting point for each style of kick, built from the defaults with the
//! values that make each of them, and its pitch and level curves.
//!
//! ```
//! use cody_kick_core::factory;
//! use cody_kick_core::i18n::{Factory, Lang, Param};
//!
//! let raw = factory::preset(Factory::Rawstyle, Lang::En);
//! assert_eq!(raw.name(), "Rawstyle");
//! assert_eq!(raw.value(Param::Stage3.index()), Some(1.0));
//! ```

use cody_dsp::curve::{Curve, Point};
use cody_model::preset::Preset;

use crate::i18n::{Factory, Lang, Param};
use crate::model::MODEL;
use crate::params::Shape;

/// The values in which a factory preset differs from the defaults.
#[must_use]
pub fn values(factory: Factory) -> &'static [(Param, f32)] {
    use Param::{
        Punch, PunchDecay, PunchDistorted, PunchLevel, PunchTone, Reverse, ReverseLength,
        ReverseLevel, Stage1, Stage1Drive, Stage1Hardness, Stage2, Stage2Drive, Stage2Hardness,
        Stage2LowCut, Stage3, Stage3Drive, Stage3HighCut, Stage4, Stage4Drive, Stage4LowCut, Wave,
    };
    match factory {
        Factory::Default => &[],
        Factory::Euphoric => &[
            (Stage1Drive, 14.0),
            (Stage1Hardness, 0.15),
            (Reverse, 1.0),
            (ReverseLevel, 0.6),
            (ReverseLength, 0.5),
        ],
        Factory::Rawstyle => &[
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
            (Stage1Drive, 30.0),
            (Stage1Hardness, 1.0),
            (Stage2, 1.0),
            (Stage2Drive, 24.0),
            (Stage2Hardness, 0.8),
        ],
        Factory::HardTechno => &[
            (Punch, 1.0),
            (PunchLevel, 0.5),
            (PunchDecay, 25.0),
            (PunchTone, 5_000.0),
            (Stage1Drive, 12.0),
        ],
        Factory::DrumAndBass => &[
            (PunchLevel, 0.6),
            (PunchDecay, 6.0),
            (PunchTone, 6_000.0),
            (Stage1, 0.0),
        ],
        Factory::Boom => &[
            (PunchLevel, 0.15),
            (Stage1Drive, 6.0),
            (Stage1Hardness, 0.0),
        ],
    }
}

/// The bends of the five points of the factory presets' pitch curves.
const BENDS: [f32; 5] = [0.5, 0.4, 0.3, 0.2, 0.2];

/// A pitch curve from its start and its five points' times in milliseconds and pitches.
fn pitch(start: f32, times: [f32; 5], pitches: [f32; 5]) -> Curve {
    let mut points = [Point {
        seconds: 0.0,
        value: 0.0,
        bend: 0.0,
    }; 5];
    for (((point, ms), pitch), bend) in points.iter_mut().zip(times).zip(pitches).zip(BENDS) {
        *point = Point {
            seconds: ms / 1_000.0,
            value: pitch,
            bend,
        };
    }
    Curve::new(start, &points)
}

/// A level curve: up in the attack, held, and down to silence in the decay, along its bend, with
/// times in milliseconds.
fn level(attack: f32, hold: f32, decay: f32, bend: f32) -> Curve {
    Curve::new(
        0.0,
        &[
            Point {
                seconds: attack / 1_000.0,
                value: 1.0,
                bend: 0.0,
            },
            Point {
                seconds: hold / 1_000.0,
                value: 1.0,
                bend: 0.0,
            },
            Point {
                seconds: decay / 1_000.0,
                value: 0.0,
                bend,
            },
        ],
    )
}

/// A factory preset's curves, by their indices: its pitch and its level.
#[must_use]
pub fn curves(factory: Factory) -> [Curve; 2] {
    const TIMES: [f32; 5] = [3.0, 12.0, 30.0, 60.0, 120.0];
    const PITCHES: [f32; 5] = [30.0, 18.0, 9.0, 3.0, 0.0];
    match factory {
        Factory::Default => [
            Shape::Pitch.spec().default_curve(),
            Shape::Level.spec().default_curve(),
        ],
        Factory::Euphoric => [pitch(48.0, TIMES, PITCHES), level(0.5, 250.0, 700.0, 0.1)],
        Factory::Rawstyle => [
            pitch(
                54.0,
                [2.0, 12.0, 30.0, 60.0, 120.0],
                [34.0, 18.0, 9.0, 3.0, 0.0],
            ),
            level(0.5, 200.0, 500.0, 0.3),
        ],
        Factory::Gabber => [
            pitch(40.0, [3.0, 8.0, 20.0, 40.0, 60.0], PITCHES),
            level(0.5, 60.0, 220.0, 0.3),
        ],
        Factory::HardTechno => [
            pitch(36.0, [3.0, 12.0, 30.0, 60.0, 80.0], PITCHES),
            level(0.5, 40.0, 260.0, 0.6),
        ],
        Factory::DrumAndBass => [
            pitch(
                36.0,
                [1.5, 6.0, 15.0, 25.0, 40.0],
                [24.0, 12.0, 5.0, 3.0, 0.0],
            ),
            level(0.5, 30.0, 180.0, 0.3),
        ],
        Factory::Boom => [
            pitch(
                12.0,
                [10.0, 30.0, 80.0, 60.0, 120.0],
                [7.0, 3.0, 1.0, 3.0, 0.0],
            ),
            level(1.0, 300.0, 1_800.0, 0.5),
        ],
    }
}

/// A factory preset, with its name in a language.
#[must_use]
pub fn preset(factory: Factory, lang: Lang) -> Preset {
    let values = values(factory);
    let curves = curves(factory);
    Preset::capture(MODEL, factory.name(lang), &|index| {
        Param::from_index(index).map_or(0.0, |param| {
            values
                .iter()
                .find(|(p, _)| *p == param)
                .map_or(param.spec().default, |(_, value)| *value)
        })
    })
    .with_curves(MODEL, &|index| {
        curves.get(index).copied().unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::{curves, preset, values};
    use crate::i18n::{Factory, Lang, Param};
    use crate::model::MODEL;
    use crate::params::CURVES;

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
            // The curves lie within their specs: the presets hold them as they are.
            let preset = preset(factory, Lang::De);
            for ((spec, curve), held) in CURVES.iter().zip(curves(factory)).zip(preset.curves()) {
                assert_eq!(spec.clamp(&curve), curve, "{factory:?}: {}", spec.id);
                assert_eq!(held, &curve);
            }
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
