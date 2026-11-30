//! The languages of Cody Reverb's texts: English and German.
//!
//! Every text that users see is a typed text: an enum with a variant for each text, and one
//! function per language with an exhaustive `match`. A text without a translation doesn't compile,
//! nothing is parsed at run time, and the tests reach every text in every language:
//!
//! ```
//! use cody_reverb_core::i18n::{Lang, Param};
//!
//! assert_eq!(Param::Output.name(Lang::from_locale("de-AT")), "Ausgang");
//! assert_eq!(Param::Output.name(Lang::from_locale("en-GB")), "Output");
//! ```

/// A language of Cody Reverb's texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    /// English, also for every language that Cody Reverb doesn't speak.
    En,
    /// German.
    De,
}

impl Lang {
    /// All languages, e.g. for tests that every text exists in each of them.
    pub const ALL: [Self; 2] = [Self::En, Self::De];

    /// The language for a locale, e.g. `de-DE` as the operating system reports it, or a tag like
    /// `de_CH.UTF-8`: German for German locales, English for all others.
    #[must_use]
    pub fn from_locale(locale: &str) -> Self {
        match locale.split(['-', '_', '.']).next() {
            Some(language) if language.eq_ignore_ascii_case("de") => Self::De,
            _ => Self::En,
        }
    }
}

/// The plugin's parameters, with their names as hosts show them, e.g. in automation lanes. Their
/// IDs, ranges and units are in [`crate::params`].
///
/// Hosts store parameters by their IDs, which never change, not by these names: a project saved
/// in one language opens in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Param {
    /// The output level, in dB.
    Output,
    /// Passes the signal through unchanged.
    Bypass,
    /// The share of the reverb in the output.
    Mix,
    /// The size of the room: the lengths of the delay lines.
    Size,
    /// The reverberation time of the middle band, T60.
    Time,
    /// The reverberation time below the low crossover, as a factor of the time.
    Bass,
    /// How much faster the band above the high crossover dies away.
    Damping,
    /// The crossover between the low and the middle band.
    LowCrossover,
    /// The crossover between the middle and the high band.
    HighCrossover,
    /// How fast the echoes grow dense.
    Diffusion,
    /// How far the delay lines drift.
    ModDepth,
    /// How fast the delay lines drift.
    ModRate,
    /// The delay before the reverb.
    PreDelay,
    /// The feedback of the pre-delay, for echoes.
    EchoFeedback,
    /// The share of the echoes in the output, beside the reverb.
    EchoMix,
    /// How much the reverb is lowered while the input is loud.
    DuckAmount,
    /// The level of the input above which the reverb is lowered.
    DuckThreshold,
    /// How fast the reverb comes back after the input got quieter.
    DuckRelease,
    /// The stereo width of the reverb.
    Width,
    /// Holds the reverb forever and takes no new input.
    Freeze,
}

impl Param {
    /// All parameters, in the order the plugin lists them.
    pub const ALL: [Self; 20] = [
        Self::Output,
        Self::Bypass,
        Self::Mix,
        Self::Size,
        Self::Time,
        Self::Bass,
        Self::Damping,
        Self::LowCrossover,
        Self::HighCrossover,
        Self::Diffusion,
        Self::ModDepth,
        Self::ModRate,
        Self::PreDelay,
        Self::EchoFeedback,
        Self::EchoMix,
        Self::DuckAmount,
        Self::DuckThreshold,
        Self::DuckRelease,
        Self::Width,
        Self::Freeze,
    ];

    /// The parameter's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en(),
            Lang::De => self.de(),
        }
    }

    fn en(self) -> &'static str {
        match self {
            Self::Output => "Output",
            Self::Bypass => "Bypass",
            Self::Mix => "Mix",
            Self::Size => "Size",
            Self::Time => "Time",
            Self::Bass => "Bass",
            Self::Damping => "Damping",
            Self::LowCrossover => "Low crossover",
            Self::HighCrossover => "High crossover",
            Self::Diffusion => "Diffusion",
            Self::ModDepth => "Mod depth",
            Self::ModRate => "Mod rate",
            Self::PreDelay => "Pre-delay",
            Self::EchoFeedback => "Echo feedback",
            Self::EchoMix => "Echo mix",
            Self::DuckAmount => "Ducking",
            Self::DuckThreshold => "Ducking threshold",
            Self::DuckRelease => "Ducking release",
            Self::Width => "Width",
            Self::Freeze => "Freeze",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Output => "Ausgang",
            Self::Bypass => "Umgehen",
            Self::Mix => "Mischung",
            Self::Size => "Größe",
            Self::Time => "Zeit",
            Self::Bass => "Bass",
            Self::Damping => "Dämpfung",
            Self::LowCrossover => "Übergang tief",
            Self::HighCrossover => "Übergang hoch",
            Self::Diffusion => "Diffusion",
            Self::ModDepth => "Modulationstiefe",
            Self::ModRate => "Modulationsrate",
            Self::PreDelay => "Vorverzögerung",
            Self::EchoFeedback => "Echo-Rückkopplung",
            Self::EchoMix => "Echo-Anteil",
            Self::DuckAmount => "Ducking",
            Self::DuckThreshold => "Ducking-Schwelle",
            Self::DuckRelease => "Ducking-Freigabe",
            Self::Width => "Breite",
            Self::Freeze => "Einfrieren",
        }
    }
}

/// The two states of a switch, e.g. of the bypass, as hosts show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switch {
    /// Switched off.
    Off,
    /// Switched on.
    On,
}

impl Switch {
    /// Both states.
    pub const ALL: [Self; 2] = [Self::Off, Self::On];

    /// The state's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Off) => "Off",
            (Lang::En, Self::On) => "On",
            (Lang::De, Self::Off) => "Aus",
            (Lang::De, Self::On) => "An",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Lang, Param, Switch};
    use std::collections::HashSet;

    #[test]
    fn german_locales() {
        for locale in ["de", "DE", "de-AT", "de_CH", "de_DE.UTF-8", "de-DE-1996"] {
            assert_eq!(Lang::from_locale(locale), Lang::De, "{locale}");
        }
    }

    #[test]
    fn english_for_all_other_locales() {
        for locale in ["en", "en-US", "fr-FR", "dex", "", "-de", "C", "POSIX"] {
            assert_eq!(Lang::from_locale(locale), Lang::En, "{locale}");
        }
    }

    #[test]
    fn every_parameter_has_a_name_in_every_language() {
        for lang in Lang::ALL {
            for param in Param::ALL {
                assert!(!param.name(lang).is_empty(), "{param:?} in {lang:?}");
            }
        }
        assert_eq!(Param::Output.name(Lang::De), "Ausgang");
        assert_eq!(Param::Bypass.name(Lang::En), "Bypass");
    }

    #[test]
    fn switches_have_names_in_every_language() {
        for lang in Lang::ALL {
            assert_ne!(Switch::Off.name(lang), Switch::On.name(lang));
        }
        assert_eq!(Switch::On.name(Lang::De), "An");
        assert_eq!(Switch::ALL.len(), 2);
    }

    #[test]
    fn names_differ_between_parameters() {
        for lang in Lang::ALL {
            let names: HashSet<&str> = Param::ALL.iter().map(|p| p.name(lang)).collect();
            assert_eq!(names.len(), Param::ALL.len(), "{lang:?}");
        }
    }
}
