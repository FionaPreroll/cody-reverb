//! nice-plug's host parameters for the parameters of a plugin's model: a continuous one, a switch
//! or a choice, each made from the parameter's spec, with its name and its values as text in a
//! language.

use std::sync::Arc;

use cody_model::i18n::Lang;
use cody_model::spec::{Scale, Spec};
use nice_plug::prelude::{BoolParam, FloatParam, FloatRange, IntParam, IntRange};

/// A host parameter of nice-plug for a parameter of a plugin's model: how it is made from the
/// parameter's spec, and how the window and the engine read it.
pub trait HostParam: Sized {
    /// The host parameter for a spec, with a name, and its values as text in a language.
    fn build(name: &str, spec: Spec, lang: Lang) -> Self;

    /// The current value, in the units of the model: 0 or 1 for a switch, the index of a choice.
    fn plain(&self) -> f32;

    /// The host parameter as a continuous one, if it is one.
    fn as_float(&self) -> Option<&FloatParam> {
        None
    }

    /// The host parameter as a switch, if it is one.
    fn as_switch(&self) -> Option<&BoolParam> {
        None
    }

    /// The host parameter as a choice, if it is one.
    fn as_choice(&self) -> Option<&IntParam> {
        None
    }

    /// The host parameter as the plugin's bypass, which hosts show as theirs; only a switch can be
    /// one.
    #[must_use]
    fn into_bypass(self) -> Self {
        self
    }
}

impl HostParam for FloatParam {
    /// A continuous parameter: its range, scale, default and name, and its values as text.
    fn build(name: &str, spec: Spec, lang: Lang) -> Self {
        let range = match spec.scale {
            Scale::Linear => FloatRange::Linear {
                min: spec.min,
                max: spec.max,
            },
            Scale::Logarithmic => FloatRange::Skewed {
                min: spec.min,
                max: spec.max,
                factor: spec.skew(),
            },
        };
        Self::new(name, spec.default, range)
            .with_value_to_string(Arc::new(move |value| spec.format(value, lang)))
            .with_string_to_value(Arc::new(move |text| spec.parse(text)))
    }

    fn plain(&self) -> f32 {
        self.value()
    }

    fn as_float(&self) -> Option<&FloatParam> {
        Some(self)
    }
}

impl HostParam for BoolParam {
    /// A switch, on if its default is.
    fn build(name: &str, spec: Spec, lang: Lang) -> Self {
        Self::new(name, spec.default >= 0.5)
            .with_value_to_string(Arc::new(move |on| {
                spec.format(if on { 1.0 } else { 0.0 }, lang)
            }))
            .with_string_to_value(Arc::new(move |text| spec.parse(text).map(|v| v >= 0.5)))
    }

    fn plain(&self) -> f32 {
        f32::from(u8::from(self.value()))
    }

    fn as_switch(&self) -> Option<&BoolParam> {
        Some(self)
    }

    fn into_bypass(self) -> Self {
        self.make_bypass()
    }
}

impl HostParam for IntParam {
    /// A choice, e.g. the order of a chain, as an index.
    fn build(name: &str, spec: Spec, lang: Lang) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the range of a choice is a few hundred whole numbers"
        )]
        let (min, max, default) = (spec.min as i32, spec.max as i32, spec.default as i32);
        Self::new(name, default, IntRange::Linear { min, max })
            .with_value_to_string(Arc::new(move |value| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "the index of a choice, far below 2^24"
                )]
                let value = value as f32;
                spec.format(value, lang)
            }))
            .with_string_to_value(Arc::new(move |text| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "parsed values are clamped to the range"
                )]
                spec.parse(text).map(|value| value as i32)
            }))
    }

    fn plain(&self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "the index of a choice, far below 2^24"
        )]
        let value = self.value() as f32;
        value
    }

    fn as_choice(&self) -> Option<&IntParam> {
        Some(self)
    }
}

/// The host parameter of a kind for a parameter of a plugin's model, the plugin's bypass if it is
/// one, for [`crate::params!`].
#[must_use]
pub fn host_param<P: HostParam>(name: &str, spec: Spec, lang: Lang, bypass: bool) -> P {
    let param = P::build(name, spec, lang);
    if bypass { param.into_bypass() } else { param }
}
