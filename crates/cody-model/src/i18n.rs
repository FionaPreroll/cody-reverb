//! The languages of the suite's texts, English and German, and the texts that all its plugins
//! share.
//!
//! Every text that users see is a typed text: an enum with a variant for each text, and one
//! function per language with an exhaustive `match`. A text without a translation doesn't compile,
//! nothing is parsed at run time, and the tests reach every text in every language. Each plugin's
//! core keeps its own texts the same way.
//!
//! ```
//! use cody_model::i18n::{Lang, Switch};
//!
//! assert_eq!(Switch::On.name(Lang::from_locale("de-AT")), "An");
//! assert_eq!(Switch::On.name(Lang::from_locale("en-GB")), "On");
//! ```

/// A language of the suite's texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    /// English, also for every language that the suite doesn't speak.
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

/// The two states of a switch, e.g. of a bypass, as hosts show them.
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
    use super::{Lang, Switch};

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
    fn switches_have_names_in_every_language() {
        for lang in Lang::ALL {
            assert_ne!(Switch::Off.name(lang), Switch::On.name(lang));
        }
        assert_eq!(Switch::On.name(Lang::De), "An");
        assert_eq!(Switch::ALL.len(), 2);
    }
}
