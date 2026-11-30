//! The parameter model: for each parameter its ID, which hosts save projects by and which never
//! changes, its range, default, unit and scale, and how its values read as text. The plugin builds
//! its host parameters from it, and the core clamps what it gets to these ranges.
//!
//! ```
//! use cody_reverb_core::i18n::{Lang, Param};
//!
//! let time = Param::Time.spec();
//! assert_eq!(time.id, "rev_time");
//! assert!((time.clamp(100.0) - time.max).abs() < f32::EPSILON);
//! assert_eq!(time.format(2.5, Lang::De), "2,50 s");
//! assert_eq!(time.parse("1.5 s"), Some(1.5));
//! ```

use crate::chain::Order;
use crate::i18n::{Lang, Param, Slot, Switch};

/// The unit a parameter shows its value in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// The order of the chain, as the index of a permutation, see [`crate::chain::Order`].
    Order,
}

/// How a parameter's range spreads over its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scale {
    /// Even steps.
    Linear,
    /// Even ratios, e.g. for times and frequencies.
    Logarithmic,
}

/// A parameter's range, default, unit and scale.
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
            Unit::Order => {
                let names = Order::from_value(value).slots().map(|slot| slot.name(lang));
                return names.join(" \u{2192} ");
            }
        };
        let number = match lang {
            Lang::En => number,
            Lang::De => number.replace('.', ","),
        };
        format!("{number}{unit}")
    }

    /// A value from text as users type it, in either language, with or without its unit, e.g.
    /// "2,5", "250 ms" for seconds, "4k" for Hz, "35" or "35 %" for a share; clamped to the range.
    /// None for text that isn't a value.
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
        if self.unit == Unit::Order
            && let Some(order) = parse_order(text)
        {
            #[expect(clippy::cast_precision_loss, reason = "an index below 120")]
            return Some(order.index() as f32);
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
            | (Unit::Toggle | Unit::Order, "") => 1.0,
            _ => return None,
        };
        let value = number * factor;
        value.is_finite().then(|| self.clamp(value))
    }
}

/// An order written as [`Spec::format`] writes it: the names of the places, in either language,
/// between arrows.
fn parse_order(text: &str) -> Option<Order> {
    let mut slots = Slot::ALL;
    let mut names = text.split('\u{2192}');
    for slot in &mut slots {
        let name = names.next()?.trim();
        *slot = Slot::ALL.into_iter().find(|candidate| {
            Lang::ALL
                .iter()
                .any(|lang| candidate.name(*lang).eq_ignore_ascii_case(name))
        })?;
    }
    if names.next().is_some() {
        return None;
    }
    Order::from_slots(slots)
}

const fn spec(
    id: &'static str,
    min: f32,
    max: f32,
    default: f32,
    unit: Unit,
    scale: Scale,
) -> Spec {
    Spec {
        id,
        min,
        max,
        default,
        unit,
        scale,
    }
}

impl Param {
    /// The parameter with an ID, e.g. of a saved project or a preset.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|param| param.spec().id == id)
    }

    /// The parameter's range, default, unit and scale.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "one arm per parameter")]
    pub const fn spec(self) -> Spec {
        use Scale::{Linear, Logarithmic};
        use Unit::{Bits, Decibels, Factor, Hertz, Milliseconds, Percent, Seconds, Toggle};
        match self {
            Self::Output => spec("output", -24.0, 12.0, 0.0, Decibels, Linear),
            Self::Bypass => spec("bypass", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::Mix => spec("rev_mix", 0.0, 1.0, 0.35, Percent, Linear),
            Self::Size => spec("rev_size", 0.0, 1.0, 0.5, Percent, Linear),
            Self::Time => spec("rev_time", 0.1, 30.0, 2.5, Seconds, Logarithmic),
            Self::Bass => spec("rev_bass", 0.5, 2.0, 1.2, Factor, Logarithmic),
            Self::Damping => spec("rev_damping", 0.0, 1.0, 0.4, Percent, Linear),
            Self::LowCrossover => spec("rev_low_xover", 50.0, 1_000.0, 250.0, Hertz, Logarithmic),
            Self::HighCrossover => spec(
                "rev_high_xover",
                1_000.0,
                16_000.0,
                4_000.0,
                Hertz,
                Logarithmic,
            ),
            Self::Diffusion => spec("rev_diffusion", 0.0, 1.0, 0.7, Percent, Linear),
            Self::ModDepth => spec("rev_mod_depth", 0.0, 2.0, 0.5, Milliseconds, Linear),
            Self::ModRate => spec("rev_mod_rate", 0.05, 5.0, 0.7, Hertz, Logarithmic),
            Self::PreDelay => spec("rev_predelay", 0.0, 1_000.0, 20.0, Milliseconds, Linear),
            Self::EchoFeedback => spec("rev_echo_feedback", 0.0, 0.95, 0.0, Percent, Linear),
            Self::EchoMix => spec("rev_echo_mix", 0.0, 1.0, 0.0, Percent, Linear),
            Self::DuckAmount => spec("rev_duck_amount", 0.0, 30.0, 0.0, Decibels, Linear),
            Self::DuckThreshold => spec("rev_duck_threshold", -60.0, 0.0, -24.0, Decibels, Linear),
            Self::DuckRelease => spec(
                "rev_duck_release",
                20.0,
                2_000.0,
                250.0,
                Milliseconds,
                Logarithmic,
            ),
            Self::Width => spec("rev_width", 0.0, 2.0, 1.0, Percent, Linear),
            Self::Freeze => spec("rev_freeze", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::DryWet => spec("dry_wet", 0.0, 1.0, 1.0, Percent, Linear),
            Self::WetGain => spec("wet_gain", -24.0, 12.0, 0.0, Decibels, Linear),
            Self::Order => spec("fx_order", 0.0, 119.0, 0.0, Unit::Order, Linear),
            Self::DegradeOn => spec("deg_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::DegradeMix => spec("deg_mix", 0.0, 1.0, 1.0, Percent, Linear),
            Self::DegradeRate => spec("deg_rate", 500.0, 48_000.0, 11_025.0, Hertz, Logarithmic),
            Self::DegradeBits => spec("deg_bits", 2.0, 24.0, 8.0, Bits, Linear),
            Self::FlangerOn => spec("fl_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::FlangerMix => spec("fl_mix", 0.0, 1.0, 0.5, Percent, Linear),
            Self::FlangerRate => spec("fl_rate", 0.02, 5.0, 0.25, Hertz, Logarithmic),
            Self::FlangerDepth => spec("fl_depth", 0.0, 1.0, 0.6, Percent, Linear),
            Self::FlangerFeedback => spec("fl_feedback", -0.95, 0.95, 0.5, Percent, Linear),
            Self::ChorusOn => spec("ch_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::ChorusMix => spec("ch_mix", 0.0, 1.0, 0.5, Percent, Linear),
            Self::ChorusRate => spec("ch_rate", 0.05, 5.0, 0.6, Hertz, Logarithmic),
            Self::ChorusDepth => spec("ch_depth", 0.0, 10.0, 3.0, Milliseconds, Linear),
            Self::DistortionOn => spec("dist_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::DistortionMix => spec("dist_mix", 0.0, 1.0, 1.0, Percent, Linear),
            Self::DistortionDrive => spec("dist_drive", 0.0, 36.0, 12.0, Decibels, Linear),
            Self::DistortionHardness => spec("dist_hardness", 0.0, 1.0, 0.0, Percent, Linear),
            Self::DistortionLowCut => spec("dist_low_cut", 20.0, 2_000.0, 20.0, Hertz, Logarithmic),
            Self::DistortionHighCut => spec(
                "dist_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Hertz,
                Logarithmic,
            ),
            Self::PreEqOn => spec("pre_eq_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::PreLowCut => spec("pre_low_cut", 20.0, 2_000.0, 20.0, Hertz, Logarithmic),
            Self::PreBassFrequency => {
                spec("pre_bass_freq", 50.0, 1_000.0, 200.0, Hertz, Logarithmic)
            }
            Self::PreBass => spec("pre_bass", -18.0, 18.0, 0.0, Decibels, Linear),
            Self::PreTrebleFrequency => spec(
                "pre_treble_freq",
                1_000.0,
                16_000.0,
                5_000.0,
                Hertz,
                Logarithmic,
            ),
            Self::PreTreble => spec("pre_treble", -18.0, 18.0, 0.0, Decibels, Linear),
            Self::PreHighCut => spec(
                "pre_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Hertz,
                Logarithmic,
            ),
            Self::PostEqOn => spec("post_eq_on", 0.0, 1.0, 0.0, Toggle, Linear),
            Self::PostLowCut => spec("post_low_cut", 20.0, 2_000.0, 20.0, Hertz, Logarithmic),
            Self::PostBassFrequency => {
                spec("post_bass_freq", 50.0, 1_000.0, 200.0, Hertz, Logarithmic)
            }
            Self::PostBass => spec("post_bass", -18.0, 18.0, 0.0, Decibels, Linear),
            Self::PostTrebleFrequency => spec(
                "post_treble_freq",
                1_000.0,
                16_000.0,
                5_000.0,
                Hertz,
                Logarithmic,
            ),
            Self::PostTreble => spec("post_treble", -18.0, 18.0, 0.0, Decibels, Linear),
            Self::PostHighCut => spec(
                "post_high_cut",
                1_000.0,
                20_000.0,
                20_000.0,
                Hertz,
                Logarithmic,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Scale, Unit};
    use crate::i18n::{Lang, Param};
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_defaults_lie_in_the_ranges() {
        let mut ids = HashSet::new();
        for param in Param::ALL {
            let spec = param.spec();
            assert!(ids.insert(spec.id), "{} twice", spec.id);
            assert!(spec.min < spec.max, "{}", spec.id);
            assert!((spec.min..=spec.max).contains(&spec.default), "{}", spec.id);
            if spec.scale == Scale::Logarithmic {
                assert!(spec.min > 0.0, "{}", spec.id);
            }
            if spec.unit == Unit::Toggle {
                assert!(spec.min.abs() < f32::EPSILON && (spec.max - 1.0).abs() < f32::EPSILON);
            }
        }
    }

    #[test]
    fn parameters_by_their_ids() {
        for param in Param::ALL {
            assert_eq!(Param::from_id(param.spec().id), Some(param));
        }
        assert_eq!(Param::from_id("no such parameter"), None);
    }

    #[test]
    fn logarithmic_ranges_have_their_geometric_mean_in_the_middle() {
        for param in Param::ALL {
            let spec = param.spec();
            let skew = spec.skew();
            if spec.scale == Scale::Linear {
                assert!((skew - 1.0).abs() < f32::EPSILON);
            } else {
                let middle = (spec.min * spec.max).sqrt();
                let normalized = ((middle - spec.min) / (spec.max - spec.min)).powf(skew);
                assert!((normalized - 0.5).abs() < 1e-4, "{}", spec.id);
            }
        }
    }

    #[test]
    fn values_as_text_in_both_languages() {
        let cases = [
            (Param::Mix, 0.35, "35%", "35\u{a0}%"),
            (Param::Time, 2.5, "2.50 s", "2,50 s"),
            (Param::Time, 12.0, "12.0 s", "12,0 s"),
            (Param::PreDelay, 120.0, "120 ms", "120 ms"),
            (Param::ModDepth, 0.5, "0.50 ms", "0,50 ms"),
            (Param::LowCrossover, 250.0, "250 Hz", "250 Hz"),
            (Param::LowCrossover, 50.0, "50.0 Hz", "50,0 Hz"),
            (Param::HighCrossover, 4_000.0, "4.00 kHz", "4,00 kHz"),
            (Param::HighCrossover, 12_500.0, "12.5 kHz", "12,5 kHz"),
            (Param::ModRate, 0.7, "0.70 Hz", "0,70 Hz"),
            (Param::Output, -6.0, "-6.0 dB", "-6,0 dB"),
            (Param::Bass, 1.2, "1.20\u{d7}", "1,20\u{d7}"),
            (Param::Freeze, 1.0, "On", "An"),
            (Param::Bypass, 0.0, "Off", "Aus"),
            (Param::DegradeBits, 8.0, "8.0 bits", "8,0 Bit"),
            (Param::FlangerFeedback, -0.5, "-50%", "-50\u{a0}%"),
        ];
        for (param, value, en, de) in cases {
            let spec = param.spec();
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
    fn the_order_reads_as_the_names_of_its_places() {
        let order = Param::Order.spec();
        assert_eq!(
            order.format(0.0, Lang::En),
            "Reverb \u{2192} Degrade \u{2192} Flanger \u{2192} Chorus \u{2192} Distortion"
        );
        assert!(order.format(119.0, Lang::De).starts_with("Verzerrung"));
        assert_eq!(order.parse("7"), Some(7.0));
        // What is shown reads back, in either language, as the host's checks ask.
        for index in [0.0, 5.0, 64.0, 119.0] {
            for lang in Lang::ALL {
                assert_eq!(order.parse(&order.format(index, lang)), Some(index));
            }
        }
        for broken in [
            "Reverb \u{2192} Reverb \u{2192} Flanger \u{2192} Chorus \u{2192} Distortion",
            "Reverb \u{2192} Degrade",
            "Reverb \u{2192} Degrade \u{2192} Flanger \u{2192} Chorus \u{2192} Distortion \u{2192} Hall",
            "Reverb \u{2192} Echo \u{2192} Flanger \u{2192} Chorus \u{2192} Distortion",
        ] {
            assert_eq!(order.parse(broken), None, "{broken}");
        }
        assert_eq!(order.parse("500"), Some(119.0));
        assert_eq!(Param::DegradeBits.spec().parse("12 bits"), Some(12.0));
    }

    #[test]
    fn typed_values() {
        let time = Param::Time.spec();
        assert_eq!(time.parse("250 ms"), Some(0.25));
        assert_eq!(time.parse(" 3 "), Some(3.0));
        assert_eq!(time.parse("100"), Some(time.max));
        assert_eq!(time.parse("abc"), None);
        assert_eq!(time.parse("2 parsecs"), None);
        assert_eq!(time.parse("inf"), None);
        assert_eq!(time.parse(""), None);
        assert_eq!(Param::PreDelay.spec().parse("0.5 s"), Some(500.0));
        let crossover = Param::HighCrossover.spec();
        assert_eq!(crossover.parse("4k"), Some(4_000.0));
        assert_eq!(crossover.parse("2500 Hz"), Some(2_500.0));
        let mix = Param::Mix.spec();
        assert_eq!(mix.parse("50"), Some(0.5));
        assert_eq!(mix.parse("50%"), Some(0.5));
        assert_eq!(Param::Bass.spec().parse("1.5x"), Some(1.5));
        assert_eq!(Param::Output.spec().parse("-3 dB"), Some(-3.0));
        // A number too large for f32 isn't a value.
        assert_eq!(Param::Output.spec().parse("1".repeat(50).as_str()), None);
        let freeze = Param::Freeze.spec();
        assert_eq!(freeze.parse("an"), Some(1.0));
        assert_eq!(freeze.parse("OFF"), Some(0.0));
        assert_eq!(freeze.parse("1"), Some(1.0));
        assert_eq!(freeze.parse("maybe"), None);
    }

    #[test]
    fn clamping() {
        let spec = Param::Mix.spec();
        assert!((spec.clamp(2.0) - 1.0).abs() < f32::EPSILON);
        assert!(spec.clamp(-1.0).abs() < f32::EPSILON);
        assert!((spec.clamp(0.5) - 0.5).abs() < f32::EPSILON);
        assert!((spec.clamp(f32::NAN) - spec.default).abs() < f32::EPSILON);
    }
}
