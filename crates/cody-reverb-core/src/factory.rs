//! The factory presets: a starting point for each kind of space and for the effects, built from
//! the defaults with the values that make each of them.
//!
//! ```
//! use cody_reverb_core::factory;
//! use cody_reverb_core::i18n::{Factory, Lang, Param};
//!
//! let cathedral = factory::preset(Factory::Cathedral, Lang::En);
//! assert_eq!(cathedral.name(), "Cathedral");
//! assert!(cathedral.value(Param::Time) > 5.0);
//! ```

use crate::i18n::{Factory, Lang, Param};
use crate::preset::Preset;

/// The values in which a factory preset differs from the defaults.
#[must_use]
#[expect(clippy::too_many_lines, reason = "one list of values per preset")]
pub fn values(factory: Factory) -> &'static [(Param, f32)] {
    use Param::{
        Bass, ChorusMix, ChorusOn, Damping, DegradeBits, DegradeMix, DegradeOn, DegradeRate,
        Diffusion, DistortionDrive, DistortionHardness, DistortionMix, DistortionOn, DuckAmount,
        DuckRelease, DuckThreshold, EchoFeedback, EchoMix, FlangerDepth, FlangerFeedback,
        FlangerMix, FlangerOn, FlangerRate, HighCrossover, Mix, ModDepth, ModRate, Order, PostEqOn,
        PostHighCut, PostLowCut, PreDelay, Size, Time, Width,
    };
    match factory {
        Factory::Default => &[],
        Factory::SmallRoom => &[
            (Size, 0.25),
            (Time, 0.6),
            (Damping, 0.5),
            (Diffusion, 0.8),
            (PreDelay, 5.0),
            (Mix, 0.25),
        ],
        Factory::ConcertHall => &[
            (Size, 0.8),
            (Time, 2.8),
            (Bass, 1.3),
            (Damping, 0.45),
            (PreDelay, 30.0),
            (Mix, 0.3),
            (ModDepth, 0.6),
        ],
        Factory::Plate => &[
            (Size, 0.45),
            (Time, 1.8),
            (Bass, 0.8),
            (Damping, 0.2),
            (Diffusion, 1.0),
            (HighCrossover, 6_000.0),
            (PreDelay, 10.0),
            (Mix, 0.3),
        ],
        Factory::Cathedral => &[
            (Size, 1.0),
            (Time, 8.0),
            (Bass, 1.5),
            (Damping, 0.55),
            (Diffusion, 0.9),
            (PreDelay, 60.0),
            (Mix, 0.4),
        ],
        Factory::AmbientWash => &[
            (Size, 0.9),
            (Time, 15.0),
            (Damping, 0.6),
            (ModDepth, 1.5),
            (ModRate, 0.3),
            (PreDelay, 80.0),
            (Width, 1.4),
            (ChorusOn, 1.0),
            (ChorusMix, 0.4),
            (Mix, 0.6),
        ],
        Factory::EndlessPad => &[
            (Size, 1.0),
            (Time, 30.0),
            (Damping, 0.3),
            (ModDepth, 1.0),
            (ModRate, 0.2),
            (Mix, 0.7),
        ],
        Factory::Slapback => &[
            (Size, 0.3),
            (Time, 0.8),
            (PreDelay, 110.0),
            (EchoFeedback, 0.25),
            (EchoMix, 0.6),
            (Mix, 0.25),
        ],
        Factory::LoFiRoom => &[
            (Size, 0.35),
            (Time, 1.0),
            (DegradeOn, 1.0),
            (DegradeMix, 0.7),
            (DegradeRate, 8_000.0),
            (DegradeBits, 8.0),
            (PostEqOn, 1.0),
            (PostLowCut, 150.0),
            (PostHighCut, 6_000.0),
            (Mix, 0.5),
        ],
        // The distortion first, then the reverb: the order whose index is 96.
        Factory::DrivenChamber => &[
            (Size, 0.4),
            (Time, 1.2),
            (DistortionOn, 1.0),
            (DistortionDrive, 14.0),
            (DistortionHardness, 0.3),
            (DistortionMix, 0.6),
            (Order, 96.0),
            (Mix, 0.35),
        ],
        Factory::DuckedVocal => &[
            (Size, 0.6),
            (Time, 2.2),
            (PreDelay, 40.0),
            (DuckAmount, 12.0),
            (DuckThreshold, -30.0),
            (DuckRelease, 300.0),
            (Mix, 0.35),
        ],
        Factory::FlangedSpace => &[
            (Time, 2.0),
            (FlangerOn, 1.0),
            (FlangerMix, 0.5),
            (FlangerRate, 0.15),
            (FlangerDepth, 0.7),
            (FlangerFeedback, 0.6),
            (Mix, 0.4),
        ],
    }
}

/// A factory preset, with its name in a language.
#[must_use]
pub fn preset(factory: Factory, lang: Lang) -> Preset {
    let values = values(factory);
    Preset::capture(factory.name(lang), &|param| {
        values
            .iter()
            .find(|(p, _)| *p == param)
            .map_or(param.spec().default, |(_, value)| *value)
    })
}

#[cfg(test)]
mod tests {
    use super::{preset, values};
    use crate::chain::Order;
    use crate::i18n::{Factory, Lang, Param, Slot};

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
            assert!(!seen.contains(&preset.to_json()), "{factory:?}");
            seen.push(preset.to_json());
        }
        assert_eq!(values(Factory::Default), &[] as &[(Param, f32)]);
    }

    #[test]
    fn the_driven_chamber_distorts_before_the_reverb() {
        let chamber = preset(Factory::DrivenChamber, Lang::En);
        let order = Order::from_value(chamber.value(Param::Order));
        assert_eq!(order.slots()[..2], [Slot::Distortion, Slot::Reverb]);
    }
}
