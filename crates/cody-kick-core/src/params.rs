//! The parameters of Cody Kick: for each its spec (`cody_model::spec`), with its ID, which hosts
//! save projects by and which never changes, its range, default, unit and scale. The plugin builds
//! its host parameters from it, and the core clamps what it gets to these ranges.
//!
//! ```
//! use cody_kick_core::i18n::{Lang, Param};
//!
//! let wave = Param::Wave.spec();
//! assert_eq!(wave.id, "wave");
//! assert_eq!(wave.format(2.0, Lang::De), "Sägezahn");
//! assert_eq!(Param::Punch.spec().parse("noise"), Some(1.0));
//! ```

use core::marker::PhantomData;

pub use cody_model::spec::{Choices, Scale, Spec, Unit};

use crate::i18n::{Choice, Lang, Param, PunchKind, Wave};

/// The names of the values of a choice, for its spec.
#[derive(Debug)]
pub struct Names<T>(PhantomData<T>);

impl<T: Choice + core::fmt::Debug + Sync> Choices for Names<T> {
    fn name(&self, value: f32, lang: Lang) -> String {
        T::from_value(value).name(lang).to_owned()
    }

    fn value(&self, name: &str) -> Option<f32> {
        let name = name.trim();
        let index = T::ALL.iter().position(|value| {
            Lang::ALL
                .iter()
                .any(|lang| value.name(*lang).eq_ignore_ascii_case(name))
        })?;
        #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
        Some(index as f32)
    }
}

/// The unit of [`Param::Wave`].
pub const WAVE: Unit = Unit::Choice(&Names::<Wave>(PhantomData));
/// The unit of [`Param::Punch`].
pub const PUNCH: Unit = Unit::Choice(&Names::<PunchKind>(PhantomData));

/// The highest number of a choice.
const fn last<T: Choice>() -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
    let last = T::ALL.len().saturating_sub(1) as f32;
    last
}

const fn spec(
    id: &'static str,
    min: f32,
    max: f32,
    default: f32,
    unit: Unit,
    scale: Scale,
) -> Spec {
    Spec::new(id, min, max, default, unit, scale)
}

/// The spec of a bend of a curve, from −100 to 100 %, see `cody_dsp::curve::Point::bend`.
const fn bend(id: &'static str, default: f32) -> Spec {
    spec(id, -1.0, 1.0, default, Unit::Percent, Scale::Linear)
}

impl Param {
    /// The parameter with an ID, e.g. of a saved project or a preset.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|param| param.spec().id == id)
    }

    /// The parameter's index in [`Param::ALL`], by which the shared presets and the randomizer
    /// know it, see [`crate::model`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The parameter at an index of [`Param::ALL`].
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// The parameter's spec: its ID, range, default, unit and scale.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "a line or two for each of 56 parameters"
    )]
    pub const fn spec(self) -> Spec {
        use Scale::{Linear, Logarithmic};
        match self {
            Self::Output => spec("output", -24.0, 12.0, 0.0, Unit::Decibels, Linear),
            Self::Bypass => spec("bypass", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Tune => spec("tune", -24.0, 24.0, 0.0, Unit::Semitones, Linear),
            Self::Velocity => spec("velocity", 0.0, 1.0, 0.5, Unit::Percent, Linear),
            Self::Wave => spec("wave", 0.0, last::<Wave>(), 0.0, WAVE, Linear),
            Self::PitchStart => spec("pitch_start", 0.0, 72.0, 48.0, Unit::Semitones, Linear),
            Self::Point1Time => spec(
                "pitch_1_time",
                0.1,
                2_000.0,
                3.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Point1Pitch => spec("pitch_1_value", -12.0, 72.0, 30.0, Unit::Semitones, Linear),
            Self::Point1Bend => bend("pitch_1_bend", 0.5),
            Self::Point2Time => spec(
                "pitch_2_time",
                0.1,
                2_000.0,
                12.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Point2Pitch => spec("pitch_2_value", -12.0, 72.0, 18.0, Unit::Semitones, Linear),
            Self::Point2Bend => bend("pitch_2_bend", 0.4),
            Self::Point3Time => spec(
                "pitch_3_time",
                0.1,
                2_000.0,
                30.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Point3Pitch => spec("pitch_3_value", -12.0, 72.0, 9.0, Unit::Semitones, Linear),
            Self::Point3Bend => bend("pitch_3_bend", 0.3),
            Self::Point4Time => spec(
                "pitch_4_time",
                0.1,
                2_000.0,
                60.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Point4Pitch => spec("pitch_4_value", -12.0, 72.0, 3.0, Unit::Semitones, Linear),
            Self::Point4Bend => bend("pitch_4_bend", 0.2),
            Self::Point5Time => spec(
                "pitch_5_time",
                0.1,
                2_000.0,
                120.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Point5Pitch => spec("pitch_5_value", -12.0, 72.0, 0.0, Unit::Semitones, Linear),
            Self::Point5Bend => bend("pitch_5_bend", 0.2),
            Self::Attack => spec(
                "amp_attack",
                0.05,
                50.0,
                0.5,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::Hold => spec("amp_hold", 0.0, 2_000.0, 150.0, Unit::Milliseconds, Linear),
            Self::Decay => spec(
                "amp_decay",
                10.0,
                5_000.0,
                400.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::DecayBend => bend("amp_bend", 0.3),
            Self::Punch => spec("punch", 0.0, last::<PunchKind>(), 0.0, PUNCH, Linear),
            Self::PunchLevel => spec("punch_level", 0.0, 1.0, 0.4, Unit::Percent, Linear),
            Self::PunchDecay => spec(
                "punch_decay",
                1.0,
                100.0,
                12.0,
                Unit::Milliseconds,
                Logarithmic,
            ),
            Self::PunchTone => spec(
                "punch_tone",
                200.0,
                16_000.0,
                3_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::PunchDistorted => spec("punch_distort", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Stage1 => spec("dist_1_on", 0.0, 1.0, 1.0, Unit::Toggle, Linear),
            Self::Stage1Drive => spec("dist_1_drive", 0.0, 36.0, 18.0, Unit::Decibels, Linear),
            Self::Stage1Hardness => spec("dist_1_hardness", 0.0, 1.0, 0.3, Unit::Percent, Linear),
            Self::Stage1LowCut => spec(
                "dist_1_low_cut",
                20.0,
                2_000.0,
                20.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage1HighCut => spec(
                "dist_1_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage2 => spec("dist_2_on", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Stage2Drive => spec("dist_2_drive", 0.0, 36.0, 12.0, Unit::Decibels, Linear),
            Self::Stage2Hardness => spec("dist_2_hardness", 0.0, 1.0, 0.5, Unit::Percent, Linear),
            Self::Stage2LowCut => spec(
                "dist_2_low_cut",
                20.0,
                2_000.0,
                20.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage2HighCut => spec(
                "dist_2_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage3 => spec("dist_3_on", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Stage3Drive => spec("dist_3_drive", 0.0, 36.0, 12.0, Unit::Decibels, Linear),
            Self::Stage3Hardness => spec("dist_3_hardness", 0.0, 1.0, 0.5, Unit::Percent, Linear),
            Self::Stage3LowCut => spec(
                "dist_3_low_cut",
                20.0,
                2_000.0,
                20.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage3HighCut => spec(
                "dist_3_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage4 => spec("dist_4_on", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Stage4Drive => spec("dist_4_drive", 0.0, 36.0, 12.0, Unit::Decibels, Linear),
            Self::Stage4Hardness => spec("dist_4_hardness", 0.0, 1.0, 0.5, Unit::Percent, Linear),
            Self::Stage4LowCut => spec(
                "dist_4_low_cut",
                20.0,
                2_000.0,
                20.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Stage4HighCut => spec(
                "dist_4_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Reverse => spec("rb_on", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::ReverseLevel => spec("rb_level", 0.0, 1.0, 0.7, Unit::Percent, Linear),
            Self::ReverseLength => spec("rb_length", 0.125, 0.75, 0.5, Unit::Percent, Linear),
            Self::ReversePitch => spec("rb_pitch", -24.0, 24.0, 0.0, Unit::Semitones, Linear),
            Self::ReverseBend => bend("rb_bend", -0.5),
            Self::ReverseDuck => spec("rb_duck", 0.0, 1.0, 1.0, Unit::Percent, Linear),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{PUNCH, Param, Scale, Unit, WAVE};
    use crate::i18n::{Choice, Lang, PunchKind, Wave};

    #[test]
    fn ids_are_unique_and_defaults_lie_in_the_ranges() {
        let ids: HashSet<&str> = Param::ALL.iter().map(|param| param.spec().id).collect();
        assert_eq!(ids.len(), Param::ALL.len());
        for param in Param::ALL {
            let spec = param.spec();
            assert!(spec.min < spec.max, "{}", spec.id);
            assert!((spec.min..=spec.max).contains(&spec.default), "{}", spec.id);
            assert!(spec.scale == Scale::Linear || spec.min > 0.0, "{}", spec.id);
        }
    }

    #[test]
    fn parameters_by_their_ids_and_indices() {
        for (index, param) in Param::ALL.into_iter().enumerate() {
            assert_eq!(param.index(), index);
            assert_eq!(Param::from_index(index), Some(param));
            assert_eq!(Param::from_id(param.spec().id), Some(param));
        }
        assert_eq!(Param::from_index(Param::ALL.len()), None);
        assert_eq!(Param::from_id("nonsense"), None);
    }

    #[test]
    fn choices_read_as_their_names_both_ways() {
        for lang in Lang::ALL {
            for (index, wave) in Wave::ALL.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a few choices")]
                let value = index as f32;
                let name = Param::Wave.spec().format(value, lang);
                assert_eq!(name, wave.name(lang));
                assert_eq!(Param::Wave.spec().parse(&name), Some(value));
            }
            for (index, kind) in PunchKind::ALL.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a few choices")]
                let value = index as f32;
                let name = Param::Punch.spec().format(value, lang);
                assert_eq!(name, kind.name(lang));
                assert_eq!(Param::Punch.spec().parse(&name), Some(value));
            }
        }
        assert_eq!(Param::Wave.spec().parse(" dreieck "), Some(1.0));
        assert_eq!(Param::Wave.spec().parse("pulse"), None);
        assert!(format!("{WAVE:?}").contains("Names"));
        assert_eq!(Param::Punch.spec().unit, PUNCH);
        assert_ne!(WAVE, Unit::Count);
    }

    #[test]
    fn values_as_text_in_both_languages() {
        let cases = [
            (Param::PitchStart, 48.0, "48.0 st", "48,0 HT"),
            (Param::Point1Time, 3.0, "3.00 ms", "3,00 ms"),
            (Param::Point2Bend, -0.5, "-50%", "-50\u{a0}%"),
            (Param::Decay, 400.0, "400 ms", "400 ms"),
            (Param::PunchTone, 3_000.0, "3.00 kHz", "3,00 kHz"),
            (Param::Stage1Drive, 18.0, "18.0 dB", "18,0 dB"),
            (Param::Reverse, 1.0, "On", "An"),
        ];
        for (param, value, en, de) in cases {
            assert_eq!(param.spec().format(value, Lang::En), en);
            assert_eq!(param.spec().format(value, Lang::De), de);
        }
    }
}
