//! The parameters of Cody Cut: for each its spec (`cody_model::spec`), with its ID, which hosts save
//! projects by and which never changes, its range, default, unit and scale. The plugin builds its
//! host parameters from it, and the core clamps what it gets to these ranges.
//!
//! ```
//! use cody_cut_core::i18n::{Lang, Param};
//!
//! let grid = Param::Grid.spec();
//! assert_eq!(grid.id, "grid");
//! assert_eq!(grid.format(1.0, Lang::De), "1/16");
//! assert_eq!(Param::Style.spec().parse("Warp"), Some(1.0));
//! ```

use core::marker::PhantomData;

pub use cody_model::spec::{Choices, Scale, Spec, Unit};

use crate::i18n::{Choice, Grid, Lang, Param, Phrase, Style};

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

/// The unit of [`Param::Style`].
pub const STYLE: Unit = Unit::Choice(&Names::<Style>(PhantomData));
/// The unit of [`Param::Grid`].
pub const GRID: Unit = Unit::Choice(&Names::<Grid>(PhantomData));
/// The unit of [`Param::Phrase`].
pub const PHRASE: Unit = Unit::Choice(&Names::<Phrase>(PhantomData));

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

/// The spec of a chance from 0 to 1.
const fn chance(id: &'static str, default: f32) -> Spec {
    spec(id, 0.0, 1.0, default, Unit::Percent, Scale::Linear)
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
    pub const fn spec(self) -> Spec {
        use Scale::{Linear, Logarithmic};
        match self {
            Self::Output => spec("output", -24.0, 12.0, 0.0, Unit::Decibels, Linear),
            Self::Bypass => spec("bypass", 0.0, 1.0, 0.0, Unit::Toggle, Linear),
            Self::Mix => spec("mix", 0.0, 1.0, 1.0, Unit::Percent, Linear),
            Self::Cutting => spec("cut_on", 0.0, 1.0, 1.0, Unit::Toggle, Linear),
            Self::Style => spec("style", 0.0, last::<Style>(), 0.0, STYLE, Linear),
            Self::Grid => spec("grid", 0.0, last::<Grid>(), 1.0, GRID, Linear),
            Self::Phrase => spec("phrase", 0.0, last::<Phrase>(), 1.0, PHRASE, Linear),
            Self::Density => chance("density", 0.6),
            Self::Repeats => spec("repeats", 1.0, 4.0, 2.0, Unit::Count, Linear),
            Self::Chaos => chance("chaos", 0.5),
            Self::RollChance => chance("roll_chance", 0.3),
            Self::RollLength => spec("roll_length", 0.125, 1.0, 0.5, Unit::Percent, Linear),
            Self::RollSpeed => spec("roll_speed", 1.0, 4.0, 2.0, Unit::Count, Linear),
            Self::Accel => spec("accel", 0.5, 0.95, 0.8, Unit::Factor, Linear),
            Self::Seed => spec("seed", 0.0, 999.0, 1.0, Unit::Count, Linear),
            Self::Fade => spec("fade", 0.5, 20.0, 3.0, Unit::Milliseconds, Logarithmic),
            Self::Snap => spec("snap", 0.0, 1.0, 1.0, Unit::Toggle, Linear),
            Self::SnapRange => spec("snap_range", 1.0, 50.0, 20.0, Unit::Milliseconds, Linear),
            Self::Sensitivity => chance("snap_sensitivity", 0.5),
            Self::Reverse => chance("fx_reverse", 0.1),
            Self::Pitch => chance("fx_pitch", 0.1),
            Self::PitchRange => spec("fx_pitch_range", 1.0, 24.0, 12.0, Unit::Semitones, Linear),
            Self::TapeStop => chance("fx_tape", 0.05),
            Self::Gate => chance("fx_gate", 0.1),
            Self::GateLength => spec("fx_gate_length", 0.1, 0.9, 0.5, Unit::Percent, Linear),
            Self::Crush => chance("fx_crush", 0.05),
            Self::CrushBits => spec("fx_crush_bits", 2.0, 16.0, 6.0, Unit::Bits, Linear),
            Self::CrushRate => spec(
                "fx_crush_rate",
                1_000.0,
                22_050.0,
                8_000.0,
                Unit::Hertz,
                Logarithmic,
            ),
            Self::Filter => chance("fx_filter", 0.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{GRID, Param, Scale, Unit};
    use crate::i18n::{Choice, Grid, Lang, Phrase, Style};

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
            for (index, style) in Style::ALL.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a few choices")]
                let value = index as f32;
                let name = Param::Style.spec().format(value, lang);
                assert_eq!(name, style.name(lang));
                assert_eq!(Param::Style.spec().parse(&name), Some(value));
            }
            for (index, grid) in Grid::ALL.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a few choices")]
                let value = index as f32;
                assert_eq!(Param::Grid.spec().format(value, lang), grid.name(lang));
            }
            for (index, phrase) in Phrase::ALL.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a few choices")]
                let value = index as f32;
                let name = Param::Phrase.spec().format(value, lang);
                assert_eq!(Param::Phrase.spec().parse(&name), Some(value));
                assert_eq!(name, phrase.name(lang));
            }
        }
        assert_eq!(Param::Grid.spec().parse(" 1/8-triolen "), Some(3.0));
        assert_eq!(Param::Grid.spec().parse("1/64"), None);
        // Out of range, the nearest choice.
        assert_eq!(Param::Grid.spec().format(9.0, Lang::En), "1/16 triplets");
        assert_eq!(Param::Grid.spec().format(f32::NAN, Lang::En), "1/8");
        assert!(format!("{GRID:?}").contains("Names"));
        assert_eq!(Param::Grid.spec().unit, GRID);
        assert_ne!(GRID, Unit::Count);
    }

    #[test]
    fn values_as_text_in_both_languages() {
        let cases = [
            (Param::Density, 0.6, "60%", "60\u{a0}%"),
            (Param::Repeats, 3.0, "3", "3"),
            (Param::PitchRange, 12.0, "12.0 st", "12,0 HT"),
            (Param::Fade, 3.0, "3.00 ms", "3,00 ms"),
            (Param::SnapRange, 20.0, "20.0 ms", "20,0 ms"),
            (Param::CrushRate, 8_000.0, "8.00 kHz", "8,00 kHz"),
            (Param::Cutting, 1.0, "On", "An"),
        ];
        for (param, value, en, de) in cases {
            assert_eq!(param.spec().format(value, Lang::En), en);
            assert_eq!(param.spec().format(value, Lang::De), de);
        }
    }
}
