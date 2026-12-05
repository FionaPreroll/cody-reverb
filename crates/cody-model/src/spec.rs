//! What the suite knows of a parameter: its ID, which hosts save projects by and which never
//! changes, its range, default, unit and scale, and how its values read as text. Each plugin's
//! core describes its parameters with it, the plugin builds its host parameters from it, and the
//! core clamps what it gets to these ranges.
//!
//! ```
//! use cody_model::i18n::Lang;
//! use cody_model::spec::{Scale, Spec, Unit};
//!
//! let time = Spec::new("rev_time", 0.1, 30.0, 2.5, Unit::Seconds, Scale::Logarithmic);
//! assert!((time.clamp(100.0) - time.max).abs() < f32::EPSILON);
//! assert_eq!(time.format(2.5, Lang::De), "2,50 s");
//! assert_eq!(time.parse("1.5 s"), Some(1.5));
//! ```

use crate::i18n::{Lang, Switch};

/// The names of the values of a parameter whose values are choices, numbered from 0, e.g. the
/// orders of a chain of effects. The plugin that has such a parameter names them.
pub trait Choices: Sync + core::fmt::Debug {
    /// The name of a value in a language.
    fn name(&self, value: f32, lang: Lang) -> String;
    /// The value that a name, in either language, stands for, or None if it isn't one of the
    /// names.
    fn value(&self, name: &str) -> Option<f32>;
}

/// The unit a parameter shows its value in.
#[derive(Debug, Clone, Copy)]
pub enum Unit {
    /// A share from 0 to 1, shown as a percentage.
    Percent,
    /// Seconds.
    Seconds,
    /// Milliseconds.
    Milliseconds,
    /// Hertz.
    Hertz,
    /// Decibels, a level or a change of level.
    Decibels,
    /// A factor, shown with "×".
    Factor,
    /// On or off.
    Toggle,
    /// Bits of a sample.
    Bits,
    /// Semitones, e.g. of a pitch.
    Semitones,
    /// A whole number without a unit, e.g. of repeats or a seed.
    Count,
    /// Choices, whole numbers from 0, shown by their names.
    Choice(&'static dyn Choices),
}

impl PartialEq for Unit {
    /// The same unit; choices only with the very same names.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Choice(a), Self::Choice(b)) => core::ptr::addr_eq(*a, *b),
            _ => core::mem::discriminant(self) == core::mem::discriminant(other),
        }
    }
}

impl Eq for Unit {}

/// How a parameter's range spreads over its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scale {
    /// Even steps.
    Linear,
    /// Even ratios, e.g. for times and frequencies.
    Logarithmic,
}

/// A parameter's ID, range, default, unit and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// The ID hosts save projects by; it never changes.
    pub id: &'static str,
    /// The lowest value.
    pub min: f32,
    /// The highest value.
    pub max: f32,
    /// The value of a new instance.
    pub default: f32,
    /// The unit the value is shown in.
    pub unit: Unit,
    /// How the range spreads over the control.
    pub scale: Scale,
}

impl Spec {
    /// A spec, for the tables of the plugins' parameters.
    #[must_use]
    pub const fn new(
        id: &'static str,
        min: f32,
        max: f32,
        default: f32,
        unit: Unit,
        scale: Scale,
    ) -> Self {
        Self {
            id,
            min,
            max,
            default,
            unit,
            scale,
        }
    }

    /// A value clamped to the range, and the default for NaN.
    #[must_use]
    pub fn clamp(&self, value: f32) -> f32 {
        if value.is_nan() {
            self.default
        } else {
            value.clamp(self.min, self.max)
        }
    }

    /// The exponent of a skewed range, `((value − min) / (max − min))^skew`, that puts the
    /// geometric mean of the range in the middle of the control, for a logarithmic scale; 1 for a
    /// linear one.
    #[must_use]
    pub fn skew(&self) -> f32 {
        match self.scale {
            Scale::Linear => 1.0,
            Scale::Logarithmic => {
                let middle = (self.min * self.max).sqrt();
                let share = (middle - self.min) / (self.max - self.min);
                -core::f32::consts::LN_2 / share.ln()
            }
        }
    }

    /// A value as text in a language, with its unit, e.g. "2.50 s", "4.00 kHz" or "35%".
    #[must_use]
    pub fn format(&self, value: f32, lang: Lang) -> String {
        // Three digits: two decimals below 10, one below 100, none above.
        let decimals =
            |value: f32| 2 - usize::from(value.abs() >= 10.0) - usize::from(value.abs() >= 100.0);
        let (number, unit) = match self.unit {
            Unit::Percent => {
                let unit = match lang {
                    Lang::En => "%",
                    Lang::De => "\u{a0}%",
                };
                (format!("{:.0}", value * 100.0), unit)
            }
            Unit::Seconds => (format!("{value:.*}", decimals(value)), " s"),
            Unit::Milliseconds => (format!("{value:.*}", decimals(value)), " ms"),
            Unit::Hertz if value >= 1_000.0 => {
                let khz = value / 1_000.0;
                (format!("{khz:.*}", decimals(khz)), " kHz")
            }
            Unit::Hertz => (format!("{value:.*}", decimals(value)), " Hz"),
            Unit::Decibels => (format!("{value:.1}"), " dB"),
            Unit::Factor => (format!("{value:.2}"), "\u{d7}"),
            Unit::Toggle => {
                let switch = if value >= 0.5 {
                    Switch::On
                } else {
                    Switch::Off
                };
                return switch.name(lang).to_owned();
            }
            Unit::Bits => (
                format!("{value:.1}"),
                match lang {
                    Lang::En => " bits",
                    Lang::De => " Bit",
                },
            ),
            Unit::Semitones => (
                format!("{value:.1}"),
                match lang {
                    Lang::En => " st",
                    Lang::De => " HT",
                },
            ),
            Unit::Count => (format!("{value:.0}"), ""),
            Unit::Choice(choices) => return choices.name(value, lang),
        };
        let number = match lang {
            Lang::En => number,
            Lang::De => number.replace('.', ","),
        };
        format!("{number}{unit}")
    }

    /// A value from text as users type it, in either language, with or without its unit, e.g.
    /// "2,5", "250 ms" for seconds, "4k" for Hz, "35" or "35 %" for a share, the name of a choice
    /// or its number; clamped to the range. None for text that isn't a value.
    #[must_use]
    pub fn parse(&self, text: &str) -> Option<f32> {
        let text = text.trim();
        if self.unit == Unit::Toggle {
            let named = |switch: Switch| {
                Lang::ALL
                    .iter()
                    .any(|lang| text.eq_ignore_ascii_case(switch.name(*lang)))
            };
            if named(Switch::On) {
                return Some(1.0);
            }
            if named(Switch::Off) {
                return Some(0.0);
            }
        }
        if let Unit::Choice(choices) = self.unit
            && let Some(value) = choices.value(text)
        {
            return Some(value);
        }
        let split = text
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')))
            .unwrap_or(text.len());
        let (number, suffix) = text.split_at(split);
        let number: f32 = number.replace(',', ".").parse().ok()?;
        let suffix = suffix.trim().to_ascii_lowercase();
        let factor = match (self.unit, suffix.as_str()) {
            (Unit::Percent, "" | "%") => 0.01,
            (Unit::Seconds, "ms") => 0.001,
            (Unit::Milliseconds, "s") | (Unit::Hertz, "k" | "khz") => 1_000.0,
            (Unit::Seconds, "" | "s")
            | (Unit::Milliseconds, "" | "ms")
            | (Unit::Hertz, "" | "hz")
            | (Unit::Decibels, "" | "db")
            | (Unit::Factor, "" | "x" | "\u{d7}")
            | (Unit::Bits, "" | "bit" | "bits")
            | (Unit::Semitones, "" | "st" | "ht")
            | (Unit::Toggle | Unit::Count | Unit::Choice(_), "") => 1.0,
            _ => return None,
        };
        let value = number * factor;
        value.is_finite().then(|| self.clamp(value))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Choices, Scale, Spec, Unit};
    use crate::i18n::Lang;

    /// Three shapes, for the tests of choices.
    #[derive(Debug)]
    pub(crate) struct Shapes;

    /// The names of [`Shapes`], in English and German.
    const SHAPES: [[&str; 2]; 3] = [["Sine", "Sinus"], ["Square", "Rechteck"], ["Saw", "Säge"]];

    impl Choices for Shapes {
        fn name(&self, value: f32, lang: Lang) -> String {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "0 to 2"
            )]
            let index = value.round().clamp(0.0, 2.0) as usize;
            let names = SHAPES.get(index).copied().unwrap_or_default();
            String::from(match lang {
                Lang::En => names[0],
                Lang::De => names[1],
            })
        }

        fn value(&self, name: &str) -> Option<f32> {
            #[expect(clippy::cast_precision_loss, reason = "0 to 2")]
            SHAPES
                .iter()
                .position(|names| names.iter().any(|n| n.eq_ignore_ascii_case(name)))
                .map(|index| index as f32)
        }
    }

    /// The choices of [`Shapes`].
    pub(crate) const SHAPE: Unit = Unit::Choice(&Shapes);

    fn spec(unit: Unit, scale: Scale, min: f32, max: f32, default: f32) -> Spec {
        Spec::new("test", min, max, default, unit, scale)
    }

    #[test]
    fn logarithmic_ranges_have_their_geometric_mean_in_the_middle() {
        let linear = spec(Unit::Percent, Scale::Linear, 0.0, 1.0, 0.5);
        assert!((linear.skew() - 1.0).abs() < f32::EPSILON);
        let log = spec(Unit::Hertz, Scale::Logarithmic, 50.0, 1_000.0, 250.0);
        let middle = (log.min * log.max).sqrt();
        let normalized = ((middle - log.min) / (log.max - log.min)).powf(log.skew());
        assert!((normalized - 0.5).abs() < 1e-4);
    }

    #[test]
    fn values_as_text_in_both_languages() {
        let percent = spec(Unit::Percent, Scale::Linear, -1.0, 1.0, 0.0);
        let seconds = spec(Unit::Seconds, Scale::Logarithmic, 0.1, 30.0, 2.5);
        let ms = spec(Unit::Milliseconds, Scale::Linear, 0.0, 1_000.0, 20.0);
        let hz = spec(Unit::Hertz, Scale::Logarithmic, 0.1, 16_000.0, 250.0);
        let db = spec(Unit::Decibels, Scale::Linear, -24.0, 12.0, 0.0);
        let factor = spec(Unit::Factor, Scale::Logarithmic, 0.5, 2.0, 1.0);
        let toggle = spec(Unit::Toggle, Scale::Linear, 0.0, 1.0, 0.0);
        let bits = spec(Unit::Bits, Scale::Linear, 1.0, 24.0, 16.0);
        let shape = spec(SHAPE, Scale::Linear, 0.0, 2.0, 0.0);
        let semitones = spec(Unit::Semitones, Scale::Linear, -24.0, 24.0, 0.0);
        let count = spec(Unit::Count, Scale::Linear, 0.0, 999.0, 1.0);
        let cases = [
            (percent, 0.35, "35%", "35\u{a0}%"),
            (percent, -0.5, "-50%", "-50\u{a0}%"),
            (seconds, 2.5, "2.50 s", "2,50 s"),
            (seconds, 12.0, "12.0 s", "12,0 s"),
            (ms, 120.0, "120 ms", "120 ms"),
            (ms, 0.5, "0.50 ms", "0,50 ms"),
            (hz, 250.0, "250 Hz", "250 Hz"),
            (hz, 50.0, "50.0 Hz", "50,0 Hz"),
            (hz, 4_000.0, "4.00 kHz", "4,00 kHz"),
            (hz, 12_500.0, "12.5 kHz", "12,5 kHz"),
            (hz, 0.7, "0.70 Hz", "0,70 Hz"),
            (db, -6.0, "-6.0 dB", "-6,0 dB"),
            (factor, 1.2, "1.20\u{d7}", "1,20\u{d7}"),
            (toggle, 1.0, "On", "An"),
            (toggle, 0.0, "Off", "Aus"),
            (bits, 8.0, "8.0 bits", "8,0 Bit"),
            (shape, 1.0, "Square", "Rechteck"),
            (semitones, -7.0, "-7.0 st", "-7,0 HT"),
            (count, 42.0, "42", "42"),
        ];
        for (spec, value, en, de) in cases {
            assert_eq!(spec.format(value, Lang::En), en);
            assert_eq!(spec.format(value, Lang::De), de);
            // What is shown reads back as about the same value.
            for text in [en, de] {
                let back = spec.parse(text).unwrap();
                assert!(
                    (back - value).abs() <= 0.01 * value.abs().max(1.0),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn typed_values() {
        let time = spec(Unit::Seconds, Scale::Logarithmic, 0.1, 30.0, 2.5);
        assert_eq!(time.parse("250 ms"), Some(0.25));
        assert_eq!(time.parse(" 3 "), Some(3.0));
        assert_eq!(time.parse("100"), Some(time.max));
        assert_eq!(time.parse("abc"), None);
        assert_eq!(time.parse("2 parsecs"), None);
        assert_eq!(time.parse("inf"), None);
        assert_eq!(time.parse(""), None);
        let ms = spec(Unit::Milliseconds, Scale::Linear, 0.0, 1_000.0, 20.0);
        assert_eq!(ms.parse("0.5 s"), Some(500.0));
        let hz = spec(Unit::Hertz, Scale::Logarithmic, 1_000.0, 16_000.0, 4_000.0);
        assert_eq!(hz.parse("4k"), Some(4_000.0));
        assert_eq!(hz.parse("2500 Hz"), Some(2_500.0));
        let mix = spec(Unit::Percent, Scale::Linear, 0.0, 1.0, 0.35);
        assert_eq!(mix.parse("50"), Some(0.5));
        assert_eq!(mix.parse("50%"), Some(0.5));
        let factor = spec(Unit::Factor, Scale::Logarithmic, 0.5, 2.0, 1.0);
        assert_eq!(factor.parse("1.5x"), Some(1.5));
        let db = spec(Unit::Decibels, Scale::Linear, -24.0, 12.0, 0.0);
        assert_eq!(db.parse("-3 dB"), Some(-3.0));
        // A number too large for f32 isn't a value.
        assert_eq!(db.parse("1".repeat(50).as_str()), None);
        let toggle = spec(Unit::Toggle, Scale::Linear, 0.0, 1.0, 0.0);
        assert_eq!(toggle.parse("an"), Some(1.0));
        assert_eq!(toggle.parse("OFF"), Some(0.0));
        assert_eq!(toggle.parse("1"), Some(1.0));
        assert_eq!(toggle.parse("maybe"), None);
        let bits = spec(Unit::Bits, Scale::Linear, 1.0, 24.0, 16.0);
        assert_eq!(bits.parse("12 bits"), Some(12.0));
        let shape = spec(SHAPE, Scale::Linear, 0.0, 2.0, 0.0);
        assert_eq!(shape.parse("säge"), Some(2.0));
        assert_eq!(shape.parse("1"), Some(1.0));
        assert_eq!(shape.parse("7"), Some(2.0));
        assert_eq!(shape.parse("Triangle"), None);
        let semitones = spec(Unit::Semitones, Scale::Linear, -24.0, 24.0, 0.0);
        assert_eq!(semitones.parse("12 HT"), Some(12.0));
        assert_eq!(semitones.parse("-3st"), Some(-3.0));
        let count = spec(Unit::Count, Scale::Linear, 0.0, 999.0, 1.0);
        assert_eq!(count.parse("17"), Some(17.0));
        assert_eq!(count.parse("17 st"), None);
    }

    #[test]
    fn units_compare_choices_by_their_names() {
        assert_eq!(Unit::Toggle, Unit::Toggle);
        assert_ne!(Unit::Toggle, Unit::Bits);
        assert_eq!(SHAPE, SHAPE);
        assert_ne!(SHAPE, Unit::Toggle);
        assert!(format!("{SHAPE:?}").contains("Shapes"));
    }

    #[test]
    fn clamping() {
        let mix = spec(Unit::Percent, Scale::Linear, 0.0, 1.0, 0.35);
        assert!((mix.clamp(2.0) - 1.0).abs() < f32::EPSILON);
        assert!(mix.clamp(-1.0).abs() < f32::EPSILON);
        assert!((mix.clamp(0.5) - 0.5).abs() < f32::EPSILON);
        assert!((mix.clamp(f32::NAN) - mix.default).abs() < f32::EPSILON);
    }
}
