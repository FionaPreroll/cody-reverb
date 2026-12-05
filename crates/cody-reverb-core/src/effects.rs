//! The four effects of the chain, from `cody-dsp`, and their settings from the parameters.

pub use cody_dsp::effects::{Effect, FADE_SECONDS, Switch, chorus, degrade, distortion, flanger};

use crate::i18n::Param;

/// Settings of a block of `cody-dsp` from the parameters' values, each clamped to its range.
pub trait FromParams {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    fn from_params(value: &dyn Fn(Param) -> f32) -> Self;
}

/// A parameter's value, clamped to its range.
fn get(value: &dyn Fn(Param) -> f32, param: Param) -> f32 {
    param.spec().clamp(value(param))
}

impl FromParams for degrade::Settings {
    fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            on: get(value, Param::DegradeOn) >= 0.5,
            mix: get(value, Param::DegradeMix),
            rate: get(value, Param::DegradeRate),
            bits: get(value, Param::DegradeBits),
        }
    }
}

impl FromParams for flanger::Settings {
    fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            on: get(value, Param::FlangerOn) >= 0.5,
            mix: get(value, Param::FlangerMix),
            rate: get(value, Param::FlangerRate),
            depth: get(value, Param::FlangerDepth),
            feedback: get(value, Param::FlangerFeedback),
        }
    }
}

impl FromParams for chorus::Settings {
    fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            on: get(value, Param::ChorusOn) >= 0.5,
            mix: get(value, Param::ChorusMix),
            rate: get(value, Param::ChorusRate),
            depth: get(value, Param::ChorusDepth),
        }
    }
}

impl FromParams for distortion::Settings {
    fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            on: get(value, Param::DistortionOn) >= 0.5,
            mix: get(value, Param::DistortionMix),
            drive: get(value, Param::DistortionDrive),
            hardness: get(value, Param::DistortionHardness),
            low_cut: get(value, Param::DistortionLowCut),
            high_cut: get(value, Param::DistortionHighCut),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FromParams, chorus, degrade, distortion, flanger};
    use crate::i18n::Param;

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "values within their ranges pass unchanged"
    )]
    fn settings_come_from_their_parameters_clamped() {
        let value = |param: Param| match param {
            Param::DegradeOn | Param::FlangerOn | Param::ChorusOn | Param::DistortionOn => 1.0,
            Param::DegradeBits => 99.0,
            Param::DistortionDrive => 6.0,
            _ => param.spec().default,
        };
        let degrade = degrade::Settings::from_params(&value);
        assert!(degrade.on);
        assert_eq!(degrade.bits, Param::DegradeBits.spec().max);
        assert!(flanger::Settings::from_params(&value).on);
        assert!(chorus::Settings::from_params(&value).on);
        let distortion = distortion::Settings::from_params(&value);
        assert!(distortion.on);
        assert_eq!(distortion.drive, 6.0);
        let off = distortion::Settings::from_params(&|param| param.spec().default);
        assert!(!off.on);
    }
}
