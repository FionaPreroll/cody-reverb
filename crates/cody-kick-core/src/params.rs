//! The parameters of Cody Kick: for each its spec (`cody_model::spec`), with its ID, which hosts
//! save projects by and which never changes, its range, default, unit and scale. The plugin builds
//! its host parameters from it, and the core clamps what it gets to these ranges.
//!
//! Beside them, the kick's two curves, its pitch and its level ([`Shape`]), each with its spec
//! (`cody_model::curve`): no host parameters, but points that the window adds, moves and removes,
//! which the project and presets save.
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

use cody_dsp::curve::Point;
pub use cody_model::curve::CurveSpec;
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
        reason = "a line or two for each of 36 parameters"
    )]
    pub const fn spec(self) -> Spec {
        use Scale::{Linear, Logarithmic};
        match self {
            Self::Output => spec("output", -24.0, 12.0, 0.0, Unit::Decibels, Linear),
            Self::Bypass => spec("bypass", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Tune => spec("tune", -24.0, 24.0, 0.0, Unit::Semitones, Linear),
            Self::Velocity => spec("velocity", 0.0, 1.0, 0.5, Unit::Percent, Linear),
            Self::Wave => spec("wave", 0.0, last::<Wave>(), 0.0, WAVE, Linear),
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

/// A point of a curve's spec, in milliseconds.
const fn point(ms: f32, value: f32, bend: f32) -> Point {
    Point {
        seconds: ms / 1_000.0,
        value,
        bend,
    }
}

/// The default pitch curve's points: down from 48 semitones into the tail within 225 ms.
const PITCH_POINTS: [Point; 5] = [
    point(3.0, 30.0, 0.5),
    point(12.0, 18.0, 0.4),
    point(30.0, 9.0, 0.3),
    point(60.0, 3.0, 0.2),
    point(120.0, 0.0, 0.2),
];

/// The default level curve's points: an attack of 0.5 ms, a hold of 150 ms and a decay of 400 ms.
const LEVEL_POINTS: [Point; 3] = [
    point(0.5, 1.0, 0.0),
    point(150.0, 1.0, 0.0),
    point(400.0, 0.0, 0.3),
];

/// The kick's curves beside its parameters, by their index in [`CURVES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    /// The pitch, in semitones above the tail, whose note the key struck gives: from the start
    /// through the points into the tail, whose pitch is that of the last point.
    Pitch,
    /// The level, from 0 to 1: up from silence and down to silence, which ends the kick.
    Level,
}

impl Shape {
    /// All curves, in their order.
    pub const ALL: [Self; 2] = [Self::Pitch, Self::Level];

    /// The curve's index in [`CURVES`], by which the shared presets, the randomizer and the
    /// window know it.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The curve's spec: its ID, the ranges of its values and times, and its default.
    #[must_use]
    pub const fn spec(self) -> CurveSpec {
        match self {
            Self::Pitch => CurveSpec {
                id: "pitch",
                min: -12.0,
                max: 72.0,
                unit: Unit::Semitones,
                step: 12.0,
                fixed_start: None,
                fixed_end: None,
                min_seconds: 0.000_1,
                max_seconds: 2.0,
                min_points: 1,
                start: 48.0,
                points: &PITCH_POINTS,
            },
            Self::Level => CurveSpec {
                id: "level",
                min: 0.0,
                max: 1.0,
                unit: Unit::Percent,
                step: 0.25,
                fixed_start: Some(0.0),
                fixed_end: Some(0.0),
                min_seconds: 0.000_05,
                max_seconds: 5.0,
                min_points: 2,
                start: 0.0,
                points: &LEVEL_POINTS,
            },
        }
    }
}

/// The specs of the kick's curves, by their indices, see [`Shape`].
pub const CURVES: [CurveSpec; 2] = [Shape::Pitch.spec(), Shape::Level.spec()];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{CURVES, PUNCH, Param, Scale, Shape, Unit, WAVE};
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
            (Param::ReversePitch, 12.0, "12.0 st", "12,0 HT"),
            (Param::PunchDecay, 3.0, "3.00 ms", "3,00 ms"),
            (Param::ReverseBend, -0.5, "-50%", "-50\u{a0}%"),
            (Param::PunchDecay, 40.0, "40.0 ms", "40,0 ms"),
            (Param::PunchTone, 3_000.0, "3.00 kHz", "3,00 kHz"),
            (Param::Stage1Drive, 18.0, "18.0 dB", "18,0 dB"),
            (Param::Reverse, 1.0, "On", "An"),
        ];
        for (param, value, en, de) in cases {
            assert_eq!(param.spec().format(value, Lang::En), en);
            assert_eq!(param.spec().format(value, Lang::De), de);
        }
    }

    #[test]
    fn the_curves_start_within_their_specs() {
        // The points of the defaults are in milliseconds.
        assert!((super::point(2.0, 1.0, 0.0).seconds - 0.002).abs() < 1e-9);
        let ids: HashSet<&str> = CURVES.iter().map(|spec| spec.id).collect();
        assert_eq!(ids.len(), CURVES.len());
        for (index, shape) in Shape::ALL.into_iter().enumerate() {
            assert_eq!(shape.index(), index);
            let spec = shape.spec();
            assert_eq!(spec.clamp(&spec.default_curve()), spec.default_curve());
            assert_eq!(spec.default_curve().points().len(), spec.points.len());
        }
        // The level starts and ends in silence.
        let level = Shape::Level.spec().default_curve();
        assert!(level.value_at(0.0).abs() < 1e-6);
        assert!(level.value_at(level.length()).abs() < 1e-6);
    }
}
