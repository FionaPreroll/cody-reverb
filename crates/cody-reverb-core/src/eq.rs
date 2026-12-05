//! The EQs before and after the effects, from `cody-dsp`, and their settings from the parameters.

pub use cody_dsp::eq::{Eq, HIGH_CUT_OFF, LOW_CUT_OFF, Settings, cut_share, response_db};

use crate::i18n::Param;

/// Which of the two EQs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Before the effects.
    Pre,
    /// After the effects.
    Post,
}

/// The settings of an EQ from the parameters' values, each clamped to its range.
#[must_use]
pub fn settings(place: Place, value: &dyn Fn(Param) -> f32) -> Settings {
    let get = |param: Param| param.spec().clamp(value(param));
    let params = match place {
        Place::Pre => [
            Param::PreEqOn,
            Param::PreLowCut,
            Param::PreBassFrequency,
            Param::PreBass,
            Param::PreTrebleFrequency,
            Param::PreTreble,
            Param::PreHighCut,
        ],
        Place::Post => [
            Param::PostEqOn,
            Param::PostLowCut,
            Param::PostBassFrequency,
            Param::PostBass,
            Param::PostTrebleFrequency,
            Param::PostTreble,
            Param::PostHighCut,
        ],
    };
    let [
        on,
        low_cut,
        bass_frequency,
        bass,
        treble_frequency,
        treble,
        high_cut,
    ] = params.map(get);
    Settings {
        on: on >= 0.5,
        low_cut,
        bass_frequency,
        bass,
        treble_frequency,
        treble,
        high_cut,
    }
}

#[cfg(test)]
mod tests {
    use super::{HIGH_CUT_OFF, LOW_CUT_OFF, Place, settings};
    use crate::i18n::Param;

    #[test]
    fn the_cuts_are_off_at_the_ends_of_their_ranges() {
        for param in [Param::PreLowCut, Param::PostLowCut, Param::DistortionLowCut] {
            assert!((param.spec().min - LOW_CUT_OFF).abs() < f32::EPSILON);
        }
        for param in [
            Param::PreHighCut,
            Param::PostHighCut,
            Param::DistortionHighCut,
        ] {
            assert!((param.spec().max - HIGH_CUT_OFF).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn both_places_take_their_own_parameters() {
        let value = |param: Param| match param {
            Param::PreEqOn => 1.0,
            Param::PostBass => 6.0,
            Param::PreTreble => 99.0,
            _ => param.spec().default,
        };
        let pre = settings(Place::Pre, &value);
        assert!(pre.on);
        assert!(pre.bass.abs() < f32::EPSILON);
        assert!((pre.treble - Param::PreTreble.spec().max).abs() < f32::EPSILON);
        let post = settings(Place::Post, &value);
        assert!(!post.on);
        assert!((post.bass - 6.0).abs() < f32::EPSILON);
    }
}
