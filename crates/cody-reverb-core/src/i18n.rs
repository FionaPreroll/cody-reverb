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
    /// The share of the processed signal against the input, after the effects.
    DryWet,
    /// The level of the processed signal, in dB.
    WetGain,
    /// The order of the reverb and the effects in the chain.
    Order,
    /// Switches the degrade on.
    DegradeOn,
    /// The share of the degraded signal.
    DegradeMix,
    /// The sample rate the degrade holds the signal at.
    DegradeRate,
    /// The bits the degrade rounds the signal to.
    DegradeBits,
    /// Switches the flanger on.
    FlangerOn,
    /// The share of the flanger's delayed signal.
    FlangerMix,
    /// How fast the flanger sweeps.
    FlangerRate,
    /// How far the flanger sweeps.
    FlangerDepth,
    /// How much of the flanger's delayed signal feeds back.
    FlangerFeedback,
    /// Switches the chorus on.
    ChorusOn,
    /// The share of the chorus's voices.
    ChorusMix,
    /// How fast the chorus's voices drift.
    ChorusRate,
    /// How far the chorus's voices drift.
    ChorusDepth,
    /// Switches the distortion on.
    DistortionOn,
    /// The share of the distorted signal.
    DistortionMix,
    /// The gain into the distortion's shape.
    DistortionDrive,
    /// From a soft to a hard distortion.
    DistortionHardness,
    /// The highpass before the distortion.
    DistortionLowCut,
    /// The lowpass after the distortion.
    DistortionHighCut,
    /// Switches the EQ before the effects on.
    PreEqOn,
    /// The low cut of the EQ before the effects.
    PreLowCut,
    /// The frequency of the bass shelf of the EQ before the effects.
    PreBassFrequency,
    /// The gain of the bass shelf of the EQ before the effects.
    PreBass,
    /// The frequency of the treble shelf of the EQ before the effects.
    PreTrebleFrequency,
    /// The gain of the treble shelf of the EQ before the effects.
    PreTreble,
    /// The high cut of the EQ before the effects.
    PreHighCut,
    /// Switches the EQ after the effects on.
    PostEqOn,
    /// The low cut of the EQ after the effects.
    PostLowCut,
    /// The frequency of the bass shelf of the EQ after the effects.
    PostBassFrequency,
    /// The gain of the bass shelf of the EQ after the effects.
    PostBass,
    /// The frequency of the treble shelf of the EQ after the effects.
    PostTrebleFrequency,
    /// The gain of the treble shelf of the EQ after the effects.
    PostTreble,
    /// The high cut of the EQ after the effects.
    PostHighCut,
}

impl Param {
    /// All parameters, in the order the plugin lists them.
    pub const ALL: [Self; 56] = [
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
        Self::DryWet,
        Self::WetGain,
        Self::Order,
        Self::DegradeOn,
        Self::DegradeMix,
        Self::DegradeRate,
        Self::DegradeBits,
        Self::FlangerOn,
        Self::FlangerMix,
        Self::FlangerRate,
        Self::FlangerDepth,
        Self::FlangerFeedback,
        Self::ChorusOn,
        Self::ChorusMix,
        Self::ChorusRate,
        Self::ChorusDepth,
        Self::DistortionOn,
        Self::DistortionMix,
        Self::DistortionDrive,
        Self::DistortionHardness,
        Self::DistortionLowCut,
        Self::DistortionHighCut,
        Self::PreEqOn,
        Self::PreLowCut,
        Self::PreBassFrequency,
        Self::PreBass,
        Self::PreTrebleFrequency,
        Self::PreTreble,
        Self::PreHighCut,
        Self::PostEqOn,
        Self::PostLowCut,
        Self::PostBassFrequency,
        Self::PostBass,
        Self::PostTrebleFrequency,
        Self::PostTreble,
        Self::PostHighCut,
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
            Self::DryWet => "Dry/wet",
            Self::WetGain => "Wet level",
            Self::Order => "Effect order",
            Self::DegradeOn => "Degrade",
            Self::DegradeMix => "Degrade mix",
            Self::DegradeRate => "Degrade rate",
            Self::DegradeBits => "Degrade bits",
            Self::FlangerOn => "Flanger",
            Self::FlangerMix => "Flanger mix",
            Self::FlangerRate => "Flanger rate",
            Self::FlangerDepth => "Flanger depth",
            Self::FlangerFeedback => "Flanger feedback",
            Self::ChorusOn => "Chorus",
            Self::ChorusMix => "Chorus mix",
            Self::ChorusRate => "Chorus rate",
            Self::ChorusDepth => "Chorus depth",
            Self::DistortionOn => "Distortion",
            Self::DistortionMix => "Distortion mix",
            Self::DistortionDrive => "Distortion drive",
            Self::DistortionHardness => "Distortion hardness",
            Self::DistortionLowCut => "Distortion low cut",
            Self::DistortionHighCut => "Distortion high cut",
            Self::PreEqOn => "Pre-EQ",
            Self::PreLowCut => "Pre-EQ low cut",
            Self::PreBassFrequency => "Pre-EQ bass frequency",
            Self::PreBass => "Pre-EQ bass",
            Self::PreTrebleFrequency => "Pre-EQ treble frequency",
            Self::PreTreble => "Pre-EQ treble",
            Self::PreHighCut => "Pre-EQ high cut",
            Self::PostEqOn => "Post-EQ",
            Self::PostLowCut => "Post-EQ low cut",
            Self::PostBassFrequency => "Post-EQ bass frequency",
            Self::PostBass => "Post-EQ bass",
            Self::PostTrebleFrequency => "Post-EQ treble frequency",
            Self::PostTreble => "Post-EQ treble",
            Self::PostHighCut => "Post-EQ high cut",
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
            Self::DryWet => "Trocken/Nass",
            Self::WetGain => "Nass-Pegel",
            Self::Order => "Effektreihenfolge",
            Self::DegradeOn => "Bitcrusher",
            Self::DegradeMix => "Bitcrusher Mischung",
            Self::DegradeRate => "Bitcrusher Rate",
            Self::DegradeBits => "Bitcrusher Bits",
            Self::FlangerOn => "Flanger",
            Self::FlangerMix => "Flanger Mischung",
            Self::FlangerRate => "Flanger Rate",
            Self::FlangerDepth => "Flanger Tiefe",
            Self::FlangerFeedback => "Flanger Rückkopplung",
            Self::ChorusOn => "Chorus",
            Self::ChorusMix => "Chorus Mischung",
            Self::ChorusRate => "Chorus Rate",
            Self::ChorusDepth => "Chorus Tiefe",
            Self::DistortionOn => "Verzerrung",
            Self::DistortionMix => "Verzerrung Mischung",
            Self::DistortionDrive => "Verzerrung Stärke",
            Self::DistortionHardness => "Verzerrung Härte",
            Self::DistortionLowCut => "Verzerrung Hochpass",
            Self::DistortionHighCut => "Verzerrung Tiefpass",
            Self::PreEqOn => "Vor-EQ",
            Self::PreLowCut => "Vor-EQ Hochpass",
            Self::PreBassFrequency => "Vor-EQ Bass-Frequenz",
            Self::PreBass => "Vor-EQ Bass",
            Self::PreTrebleFrequency => "Vor-EQ Höhen-Frequenz",
            Self::PreTreble => "Vor-EQ Höhen",
            Self::PreHighCut => "Vor-EQ Tiefpass",
            Self::PostEqOn => "Nach-EQ",
            Self::PostLowCut => "Nach-EQ Hochpass",
            Self::PostBassFrequency => "Nach-EQ Bass-Frequenz",
            Self::PostBass => "Nach-EQ Bass",
            Self::PostTrebleFrequency => "Nach-EQ Höhen-Frequenz",
            Self::PostTreble => "Nach-EQ Höhen",
            Self::PostHighCut => "Nach-EQ Tiefpass",
        }
    }
}

/// The places of the chain: the reverb and the four effects, in an order of the user's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// The reverb.
    Reverb,
    /// The degrade.
    Degrade,
    /// The flanger.
    Flanger,
    /// The chorus.
    Chorus,
    /// The distortion.
    Distortion,
}

impl Slot {
    /// All places, in the chain's first order.
    pub const ALL: [Self; 5] = [
        Self::Reverb,
        Self::Degrade,
        Self::Flanger,
        Self::Chorus,
        Self::Distortion,
    ];

    /// The place's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Reverb) => "Reverb",
            (Lang::De, Self::Reverb) => "Hall",
            (Lang::En, Self::Degrade) => "Degrade",
            (Lang::De, Self::Degrade) => "Bitcrusher",
            (_, Self::Flanger) => "Flanger",
            (_, Self::Chorus) => "Chorus",
            (Lang::En, Self::Distortion) => "Distortion",
            (Lang::De, Self::Distortion) => "Verzerrung",
        }
    }
}

/// The texts of the window, apart from the names of the parameters and the places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    /// The tab with the main controls.
    Main,
    /// The tab with all parameters of the reverb and the effects.
    Details,
    /// The tab with the EQs and their curves.
    Eq,
    /// The button that opens the about window.
    About,
    /// The section of the reverb.
    Reverb,
    /// The section of the modulation.
    Modulation,
    /// The section of the pre-delay and its echoes.
    Echoes,
    /// The section of the ducking.
    Ducking,
    /// The section of the effects.
    Effects,
    /// The section of the mix and the levels.
    Levels,
    /// The section of the order of the chain.
    Order,
    /// The tooltip of the button that moves a place of the chain earlier.
    MoveEarlier,
    /// The tooltip of the button that moves a place of the chain later.
    MoveLater,
    /// The title of the about window.
    AboutTitle,
    /// What the plugin is, in the about window.
    Description,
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
    /// The name of the preset files in the dialog.
    PresetFiles,
}

impl Text {
    /// All texts.
    pub const ALL: [Self; 28] = [
        Self::Main,
        Self::Details,
        Self::Eq,
        Self::About,
        Self::Reverb,
        Self::Modulation,
        Self::Echoes,
        Self::Ducking,
        Self::Effects,
        Self::Levels,
        Self::Order,
        Self::MoveEarlier,
        Self::MoveLater,
        Self::AboutTitle,
        Self::Description,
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
        Self::PresetFiles,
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
            Self::Main => "Main",
            Self::Details => "Details",
            Self::Eq => "EQ",
            Self::About => "About",
            Self::Reverb => "Reverb",
            Self::Modulation => "Modulation",
            Self::Echoes => "Pre-delay and echoes",
            Self::Ducking => "Ducking",
            Self::Effects => "Effects",
            Self::Levels => "Mix and levels",
            Self::Order => "Order",
            Self::MoveEarlier => "Move earlier",
            Self::MoveLater => "Move later",
            Self::AboutTitle => "About Cody Reverb",
            Self::Description => "An algorithmic stereo reverb with four effects and two EQs.",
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
            Self::PresetFiles => "Cody Reverb presets",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Main => "Übersicht",
            Self::Details => "Details",
            Self::Eq => "EQ",
            Self::About => "Über",
            Self::Reverb => "Hall",
            Self::Modulation => "Modulation",
            Self::Echoes => "Vorverzögerung und Echos",
            Self::Ducking => "Ducking",
            Self::Effects => "Effekte",
            Self::Levels => "Mischung und Pegel",
            Self::Order => "Reihenfolge",
            Self::MoveEarlier => "Nach vorn",
            Self::MoveLater => "Nach hinten",
            Self::AboutTitle => "Über Cody Reverb",
            Self::Description => "Ein algorithmischer Stereo-Hall mit vier Effekten und zwei EQs.",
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
            Self::PresetFiles => "Cody-Reverb-Presets",
        }
    }
}

/// The names of the factory presets, see [`crate::factory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Factory {
    /// The factory preset "Default".
    Default,
    /// The factory preset "Small room".
    SmallRoom,
    /// The factory preset "Concert hall".
    ConcertHall,
    /// The factory preset "Plate".
    Plate,
    /// The factory preset "Cathedral".
    Cathedral,
    /// The factory preset "Ambient wash".
    AmbientWash,
    /// The factory preset "Endless pad".
    EndlessPad,
    /// The factory preset "Slapback echo".
    Slapback,
    /// The factory preset "Lo-fi room".
    LoFiRoom,
    /// The factory preset "Driven chamber".
    DrivenChamber,
    /// The factory preset "Ducked vocal".
    DuckedVocal,
    /// The factory preset "Flanged space".
    FlangedSpace,
}

impl Factory {
    /// All factory presets, in the order of the list.
    pub const ALL: [Self; 12] = [
        Self::Default,
        Self::SmallRoom,
        Self::ConcertHall,
        Self::Plate,
        Self::Cathedral,
        Self::AmbientWash,
        Self::EndlessPad,
        Self::Slapback,
        Self::LoFiRoom,
        Self::DrivenChamber,
        Self::DuckedVocal,
        Self::FlangedSpace,
    ];

    /// The preset's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Default) => "Default",
            (Lang::De, Self::Default) => "Standard",
            (Lang::En, Self::SmallRoom) => "Small room",
            (Lang::De, Self::SmallRoom) => "Kleiner Raum",
            (Lang::En, Self::ConcertHall) => "Concert hall",
            (Lang::De, Self::ConcertHall) => "Konzertsaal",
            (Lang::En, Self::Plate) => "Plate",
            (Lang::De, Self::Plate) => "Platte",
            (Lang::En, Self::Cathedral) => "Cathedral",
            (Lang::De, Self::Cathedral) => "Kathedrale",
            (Lang::En, Self::AmbientWash) => "Ambient wash",
            (Lang::De, Self::AmbientWash) => "Ambient-Fläche",
            (Lang::En, Self::EndlessPad) => "Endless pad",
            (Lang::De, Self::EndlessPad) => "Endlose Fläche",
            (Lang::En, Self::Slapback) => "Slapback echo",
            (Lang::De, Self::Slapback) => "Slapback-Echo",
            (Lang::En, Self::LoFiRoom) => "Lo-fi room",
            (Lang::De, Self::LoFiRoom) => "Lo-Fi-Raum",
            (Lang::En, Self::DrivenChamber) => "Driven chamber",
            (Lang::De, Self::DrivenChamber) => "Verzerrte Kammer",
            (Lang::En, Self::DuckedVocal) => "Ducked vocal",
            (Lang::De, Self::DuckedVocal) => "Gesang mit Ducking",
            (Lang::En, Self::FlangedSpace) => "Flanged space",
            (Lang::De, Self::FlangedSpace) => "Flanger-Raum",
        }
    }
}

/// The messages of the window about preset files.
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

    /// The message in a language.
    #[must_use]
    pub fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en(),
            Lang::De => self.de(),
        }
    }

    fn en(self) -> &'static str {
        match self {
            Self::TooLarge => "The file is larger than 64 KB, too large for a preset.",
            Self::Invalid => "The file isn't a preset.",
            Self::NotAPreset => "The file isn't a preset of Cody Reverb.",
            Self::Newer => "The preset was made by a newer version of Cody Reverb.",
            Self::ReadFailed => "The file couldn't be read.",
            Self::WriteFailed => "The file couldn't be written.",
            Self::Saved => "Saved.",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::TooLarge => "Die Datei ist größer als 64 KB, zu groß für ein Preset.",
            Self::Invalid => "Die Datei ist kein Preset.",
            Self::NotAPreset => "Die Datei ist kein Preset von Cody Reverb.",
            Self::Newer => "Das Preset stammt von einer neueren Version von Cody Reverb.",
            Self::ReadFailed => "Die Datei ließ sich nicht lesen.",
            Self::WriteFailed => "Die Datei ließ sich nicht schreiben.",
            Self::Saved => "Gespeichert.",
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
    use super::{Factory, Lang, Message, Param, Slot, Switch, Text};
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
    fn every_text_of_the_window_is_in_every_language() {
        for lang in Lang::ALL {
            for text in Text::ALL {
                assert!(!text.get(lang).is_empty(), "{text:?} in {lang:?}");
            }
        }
        assert_eq!(Text::Close.get(Lang::De), "Schließen");
    }

    #[test]
    fn factory_presets_and_messages_are_in_every_language() {
        for lang in Lang::ALL {
            let names: HashSet<&str> = Factory::ALL.iter().map(|f| f.name(lang)).collect();
            assert_eq!(names.len(), Factory::ALL.len());
            for message in Message::ALL {
                assert_ne!(message.get(lang), "");
            }
        }
        assert_eq!(Factory::Plate.name(Lang::De), "Platte");
    }

    #[test]
    fn places_have_names_in_every_language() {
        for lang in Lang::ALL {
            let names: HashSet<&str> = Slot::ALL.iter().map(|slot| slot.name(lang)).collect();
            assert_eq!(names.len(), Slot::ALL.len());
        }
        assert_eq!(Slot::Reverb.name(Lang::De), "Hall");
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
