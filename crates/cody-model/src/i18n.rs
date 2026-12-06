//! The languages of the suite's texts, English and German, and the texts that all its plugins
//! share: the states of switches, and the texts and messages of the shared parts of the window.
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

/// The texts of the parts of the window that all plugins share: the header, the presets and the
/// about window. Those that name the plugin are [`Named`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Window {
    /// The button that opens the about window.
    About,
    /// The label of the version.
    Version,
    /// The license, in the about window.
    License,
    /// The link to the source code.
    Repository,
    /// The heading of the libraries the plugin is built with.
    BuiltWith,
    /// The heading of the research the signal processing rests on.
    BasedOn,
    /// The button that closes a window.
    Close,
    /// The label of the list of presets.
    Presets,
    /// The button that loads a preset file.
    LoadPreset,
    /// The button that saves a preset file.
    SavePreset,
    /// The button that sets the parameters that aren't locked to random values.
    Randomize,
    /// The name of a preset of random values.
    RandomName,
    /// The tooltip of a parameter's lock.
    LockHint,
    /// The entry of a curve's menu that sets it back to its default.
    ResetCurve,
}

impl Window {
    /// All texts.
    pub const ALL: [Self; 14] = [
        Self::About,
        Self::Version,
        Self::License,
        Self::Repository,
        Self::BuiltWith,
        Self::BasedOn,
        Self::Close,
        Self::Presets,
        Self::LoadPreset,
        Self::SavePreset,
        Self::Randomize,
        Self::RandomName,
        Self::LockHint,
        Self::ResetCurve,
    ];

    /// The text in a language.
    #[must_use]
    pub fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en(),
            Lang::De => self.de(),
        }
    }

    fn en(self) -> &'static str {
        match self {
            Self::About => "About",
            Self::Version => "Version",
            Self::License => "Free software under the GNU General Public License v3.0 only.",
            Self::Repository => "Source code and issues",
            Self::BuiltWith => "Built with",
            Self::BasedOn => "Based on",
            Self::Close => "Close",
            Self::Presets => "Preset",
            Self::LoadPreset => "Load…",
            Self::SavePreset => "Save…",
            Self::Randomize => "Randomize",
            Self::RandomName => "Random",
            Self::LockHint => "Locked: randomizing keeps it",
            Self::ResetCurve => "Reset curve",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::About => "Über",
            Self::Version => "Version",
            Self::License => {
                "Freie Software unter der GNU General Public License, nur Version 3.0."
            }
            Self::Repository => "Quellcode und Fehlermeldungen",
            Self::BuiltWith => "Gebaut mit",
            Self::BasedOn => "Beruht auf",
            Self::Close => "Schließen",
            Self::Presets => "Preset",
            Self::LoadPreset => "Laden…",
            Self::SavePreset => "Speichern…",
            Self::Randomize => "Würfeln",
            Self::RandomName => "Zufall",
            Self::LockHint => "Gesperrt: Würfeln behält ihn",
            Self::ResetCurve => "Kurve zurücksetzen",
        }
    }
}

/// The texts of the window that name the plugin, e.g. "About Cody Reverb".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Named {
    /// The title of the about window.
    AboutTitle,
    /// The name of the preset files in the dialog.
    PresetFiles,
}

impl Named {
    /// All texts.
    pub const ALL: [Self; 2] = [Self::AboutTitle, Self::PresetFiles];

    /// The text in a language, for a plugin's name, e.g. "Cody Reverb".
    #[must_use]
    pub fn get(self, lang: Lang, plugin: &str) -> String {
        match (lang, self) {
            (Lang::En, Self::AboutTitle) => format!("About {plugin}"),
            (Lang::De, Self::AboutTitle) => format!("Über {plugin}"),
            (Lang::En, Self::PresetFiles) => format!("{plugin} presets"),
            // A compound with a name of several words takes hyphens: "Cody-Reverb-Presets".
            (Lang::De, Self::PresetFiles) => format!("{}-Presets", plugin.replace(' ', "-")),
        }
    }
}

/// The messages of the window about preset files; two of them name the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Message {
    /// "The file is larger than 64 KB, too large for a preset."
    TooLarge,
    /// "The file isn't a preset."
    Invalid,
    /// "The file isn't a preset of Cody Reverb."
    NotAPreset,
    /// "The preset was made by a newer version of Cody Reverb."
    Newer,
    /// "The file couldn't be read."
    ReadFailed,
    /// "The file couldn't be written."
    WriteFailed,
    /// "Saved."
    Saved,
}

impl Message {
    /// All messages.
    pub const ALL: [Self; 7] = [
        Self::TooLarge,
        Self::Invalid,
        Self::NotAPreset,
        Self::Newer,
        Self::ReadFailed,
        Self::WriteFailed,
        Self::Saved,
    ];

    /// The message in a language, for a plugin's name, e.g. "Cody Reverb".
    #[must_use]
    pub fn get(self, lang: Lang, plugin: &str) -> String {
        match lang {
            Lang::En => self.en(plugin),
            Lang::De => self.de(plugin),
        }
    }

    fn en(self, plugin: &str) -> String {
        match self {
            Self::TooLarge => {
                String::from("The file is larger than 64 KB, too large for a preset.")
            }
            Self::Invalid => String::from("The file isn't a preset."),
            Self::NotAPreset => format!("The file isn't a preset of {plugin}."),
            Self::Newer => format!("The preset was made by a newer version of {plugin}."),
            Self::ReadFailed => String::from("The file couldn't be read."),
            Self::WriteFailed => String::from("The file couldn't be written."),
            Self::Saved => String::from("Saved."),
        }
    }

    fn de(self, plugin: &str) -> String {
        match self {
            Self::TooLarge => {
                String::from("Die Datei ist größer als 64 KB, zu groß für ein Preset.")
            }
            Self::Invalid => String::from("Die Datei ist kein Preset."),
            Self::NotAPreset => format!("Die Datei ist kein Preset von {plugin}."),
            Self::Newer => format!("Das Preset stammt von einer neueren Version von {plugin}."),
            Self::ReadFailed => String::from("Die Datei ließ sich nicht lesen."),
            Self::WriteFailed => String::from("Die Datei ließ sich nicht schreiben."),
            Self::Saved => String::from("Gespeichert."),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Lang, Message, Named, Switch, Window};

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

    #[test]
    fn the_shared_texts_of_the_window_are_in_every_language() {
        for lang in Lang::ALL {
            let texts: HashSet<&str> = Window::ALL.iter().map(|text| text.get(lang)).collect();
            // No two texts read the same in a language.
            assert_eq!(texts.len(), Window::ALL.len(), "{lang:?}");
            for text in Named::ALL {
                assert!(text.get(lang, "Cody Reverb").contains("Cody"), "{text:?}");
            }
            let messages: HashSet<String> = Message::ALL
                .iter()
                .map(|message| message.get(lang, "Cody Reverb"))
                .collect();
            assert_eq!(messages.len(), Message::ALL.len(), "{lang:?}");
        }
        assert_eq!(Window::Close.get(Lang::De), "Schließen");
        assert_eq!(
            Named::AboutTitle.get(Lang::En, "Cody Reverb"),
            "About Cody Reverb"
        );
        assert_eq!(
            Named::PresetFiles.get(Lang::De, "Cody Reverb"),
            "Cody-Reverb-Presets"
        );
        assert_eq!(
            Message::Newer.get(Lang::De, "Cody Reverb"),
            "Das Preset stammt von einer neueren Version von Cody Reverb."
        );
    }
}
