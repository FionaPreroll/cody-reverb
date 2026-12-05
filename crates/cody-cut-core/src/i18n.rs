//! Cody Cut's texts, in English and German; the languages and the texts that the plugins of the
//! suite share are in `cody_model::i18n`.
//!
//! Every text that users see is a typed text: an enum with a variant for each text, and one
//! function per language with an exhaustive `match`. A text without a translation doesn't compile,
//! nothing is parsed at run time, and the tests reach every text in every language:
//!
//! ```
//! use cody_cut_core::i18n::{Lang, Param};
//!
//! assert_eq!(Param::Density.name(Lang::from_locale("de-AT")), "Dichte");
//! assert_eq!(Param::Density.name(Lang::from_locale("en-GB")), "Density");
//! ```

pub use cody_model::i18n::{Lang, Message, Named, Switch, Window};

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
    /// The share of the cut signal against the input.
    Mix,
    /// Switches the cutting on; off, the input passes through.
    Cutting,
    /// How the phrases are cut, see [`Style`].
    Style,
    /// The smallest step of the cuts, see [`Grid`].
    Grid,
    /// The length of a phrase, which the cuts fill, see [`Phrase`].
    Phrase,
    /// The chance that a block is cut rather than played as it came in.
    Density,
    /// The most times a cut plays in a row.
    Repeats,
    /// The chance that a cut plays from another place of the bar than its own.
    Chaos,
    /// The chance that a phrase ends with a roll.
    RollChance,
    /// The length of the roll at the end of a phrase, as a share of a bar.
    RollLength,
    /// How many cuts a roll plays per step of the grid.
    RollSpeed,
    /// How fast the accelerating rolls of the warp style speed up.
    Accel,
    /// The number that the cuts follow: the same seed cuts the same phrase the same.
    Seed,
    /// The crossfade at the edges of the cuts.
    Fade,
    /// Whether cuts begin on the transients of what they play, e.g. the hit of a drum.
    Snap,
    /// How far a cut's beginning moves, at most, to a transient.
    SnapRange,
    /// How readily transients are found: higher finds softer ones.
    Sensitivity,
    /// The chance that a cut plays backwards.
    Reverse,
    /// The chance that a cut plays higher or lower.
    Pitch,
    /// How far a cut plays higher or lower, at most, in semitones.
    PitchRange,
    /// The chance that a cut slows down to a stop, as a tape does.
    TapeStop,
    /// The chance that a cut stops early.
    Gate,
    /// How much of a cut that stops early plays.
    GateLength,
    /// The chance that a cut plays at a lower sample rate and with fewer bits.
    Crush,
    /// The bits of the crushed cuts.
    CrushBits,
    /// The sample rate of the crushed cuts.
    CrushRate,
    /// The chance that a cut plays through a low or high pass.
    Filter,
}

impl Param {
    /// All parameters, in the order the plugin lists them.
    pub const ALL: [Self; 29] = [
        Self::Output,
        Self::Bypass,
        Self::Mix,
        Self::Cutting,
        Self::Style,
        Self::Grid,
        Self::Phrase,
        Self::Density,
        Self::Repeats,
        Self::Chaos,
        Self::RollChance,
        Self::RollLength,
        Self::RollSpeed,
        Self::Accel,
        Self::Seed,
        Self::Fade,
        Self::Snap,
        Self::SnapRange,
        Self::Sensitivity,
        Self::Reverse,
        Self::Pitch,
        Self::PitchRange,
        Self::TapeStop,
        Self::Gate,
        Self::GateLength,
        Self::Crush,
        Self::CrushBits,
        Self::CrushRate,
        Self::Filter,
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
            Self::Cutting => "Cutting",
            Self::Style => "Style",
            Self::Grid => "Grid",
            Self::Phrase => "Phrase",
            Self::Density => "Density",
            Self::Repeats => "Repeats",
            Self::Chaos => "Chaos",
            Self::RollChance => "Roll chance",
            Self::RollLength => "Roll length",
            Self::RollSpeed => "Roll speed",
            Self::Accel => "Acceleration",
            Self::Seed => "Seed",
            Self::Fade => "Fade",
            Self::Snap => "Snap to transients",
            Self::SnapRange => "Snap range",
            Self::Sensitivity => "Sensitivity",
            Self::Reverse => "Reverse",
            Self::Pitch => "Pitch",
            Self::PitchRange => "Pitch range",
            Self::TapeStop => "Tape stop",
            Self::Gate => "Gate",
            Self::GateLength => "Gate length",
            Self::Crush => "Crush",
            Self::CrushBits => "Crush bits",
            Self::CrushRate => "Crush rate",
            Self::Filter => "Filter",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Output => "Ausgang",
            Self::Bypass => "Umgehen",
            Self::Mix => "Mischung",
            Self::Cutting => "Schneiden",
            Self::Style => "Verfahren",
            Self::Grid => "Raster",
            Self::Phrase => "Phrase",
            Self::Density => "Dichte",
            Self::Repeats => "Wiederholungen",
            Self::Chaos => "Chaos",
            Self::RollChance => "Roll-Chance",
            Self::RollLength => "Roll-Länge",
            Self::RollSpeed => "Roll-Tempo",
            Self::Accel => "Beschleunigung",
            Self::Seed => "Seed",
            Self::Fade => "Überblendung",
            Self::Snap => "An Transienten einrasten",
            Self::SnapRange => "Einrastbereich",
            Self::Sensitivity => "Empfindlichkeit",
            Self::Reverse => "Rückwärts",
            Self::Pitch => "Tonhöhe",
            Self::PitchRange => "Tonhöhen-Bereich",
            Self::TapeStop => "Bandstopp",
            Self::Gate => "Gate",
            Self::GateLength => "Gate-Länge",
            Self::Crush => "Bitcrusher",
            Self::CrushBits => "Bitcrusher Bits",
            Self::CrushRate => "Bitcrusher Rate",
            Self::Filter => "Filter",
        }
    }
}

/// How the phrases are cut: the procedures, after the ideas of Nick Collins' `BBCut` library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    /// Blocks of a few steps, mostly odd numbers of them, each a cut that may repeat: the cutting
    /// of early 90s jungle.
    Classic,
    /// Blocks played whole, as even rolls, or as rolls that speed up until a pitch is heard.
    Warp,
    /// The blocks of each bar swap places as bells do in change ringing.
    Ringing,
}

/// The smallest step of the cuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grid {
    /// Eighth notes.
    Eighths,
    /// Sixteenth notes.
    Sixteenths,
    /// Thirty-second notes.
    ThirtySeconds,
    /// Eighth-note triplets.
    EighthTriplets,
    /// Sixteenth-note triplets.
    SixteenthTriplets,
}

/// The length of a phrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phrase {
    /// One bar.
    One,
    /// Two bars.
    Two,
    /// Four bars.
    Four,
}

/// Names the values of the choices: [`Style`], [`Grid`] and [`Phrase`].
pub trait Choice: Copy + Sized + 'static {
    /// The values, in the order of their numbers from 0.
    const ALL: &'static [Self];
    /// The value of the number 0.
    const FIRST: Self;

    /// The value's name in a language.
    fn name(self, lang: Lang) -> &'static str;

    /// The value of a number, as hosts and presets give it: the nearest one, the first for NaN.
    #[must_use]
    fn from_value(value: f32) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a handful of choices")]
        let last = Self::ALL.len().saturating_sub(1) as f32;
        let value = if value.is_nan() { 0.0 } else { value };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded and clamped to the numbers of the choices"
        )]
        let index = value.round().clamp(0.0, last) as usize;
        Self::ALL.get(index).copied().unwrap_or(Self::FIRST)
    }
}

impl Choice for Style {
    const ALL: &'static [Self] = &[Self::Classic, Self::Warp, Self::Ringing];
    const FIRST: Self = Self::Classic;

    fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Classic) => "Classic",
            (Lang::En, Self::Ringing) => "Change ringing",
            (Lang::De, Self::Classic) => "Klassisch",
            (_, Self::Warp) => "Warp",
            (Lang::De, Self::Ringing) => "Wechselläuten",
        }
    }
}

impl Choice for Grid {
    const ALL: &'static [Self] = &[
        Self::Eighths,
        Self::Sixteenths,
        Self::ThirtySeconds,
        Self::EighthTriplets,
        Self::SixteenthTriplets,
    ];
    const FIRST: Self = Self::Eighths;

    fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (_, Self::Eighths) => "1/8",
            (_, Self::Sixteenths) => "1/16",
            (_, Self::ThirtySeconds) => "1/32",
            (Lang::En, Self::EighthTriplets) => "1/8 triplets",
            (Lang::En, Self::SixteenthTriplets) => "1/16 triplets",
            (Lang::De, Self::EighthTriplets) => "1/8-Triolen",
            (Lang::De, Self::SixteenthTriplets) => "1/16-Triolen",
        }
    }
}

impl Choice for Phrase {
    const ALL: &'static [Self] = &[Self::One, Self::Two, Self::Four];
    const FIRST: Self = Self::One;

    fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::One) => "1 bar",
            (Lang::En, Self::Two) => "2 bars",
            (Lang::En, Self::Four) => "4 bars",
            (Lang::De, Self::One) => "1 Takt",
            (Lang::De, Self::Two) => "2 Takte",
            (Lang::De, Self::Four) => "4 Takte",
        }
    }
}

/// The texts of the window besides the parameters' names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    /// The tab with the cutting.
    Cuts,
    /// The tab, and the section, of the effects of single cuts.
    Effects,
    /// The section that shows the plan of the phrase.
    Plan,
    /// The section of how the phrase is cut.
    Pattern,
    /// The section of the rolls.
    Rolls,
    /// The section of the snapping to transients.
    Transients,
    /// The section of the mix and the levels.
    Levels,
    /// The section of the MIDI keys.
    Keys,
    /// What the MIDI keys do.
    KeysHint,
    /// What the plan shows while the host doesn't play.
    Stopped,
    /// The word before the number of the phrase that plays.
    Phrase,
    /// What the number in a cut means.
    SourceHint,
    /// A cut that plays the input as it came in.
    Straight,
    /// A cut from another place.
    Cut,
    /// A cut that plays again.
    Repeat,
    /// A cut of a roll.
    Roll,
    /// The mark of a cut that plays backwards.
    MarkReverse,
    /// The mark of a cut that stops like tape.
    MarkTape,
    /// The mark of a gated cut.
    MarkGate,
    /// The mark of a crushed cut.
    MarkCrush,
    /// The mark of a cut through a low-pass filter.
    MarkLowPass,
    /// The mark of a cut through a high-pass filter.
    MarkHighPass,
    /// What the plugin is, in the about window.
    Description,
}

impl Text {
    /// All texts.
    pub const ALL: [Self; 23] = [
        Self::Cuts,
        Self::Effects,
        Self::Plan,
        Self::Pattern,
        Self::Rolls,
        Self::Transients,
        Self::Levels,
        Self::Keys,
        Self::KeysHint,
        Self::Stopped,
        Self::Phrase,
        Self::SourceHint,
        Self::Straight,
        Self::Cut,
        Self::Repeat,
        Self::Roll,
        Self::MarkReverse,
        Self::MarkTape,
        Self::MarkGate,
        Self::MarkCrush,
        Self::MarkLowPass,
        Self::MarkHighPass,
        Self::Description,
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
            Self::Cuts => "Cuts",
            Self::Effects => "Effects",
            Self::Plan => "Cut plan",
            Self::Pattern => "Pattern",
            Self::Rolls => "Rolls",
            Self::Transients => "Transients",
            Self::Levels => "Mix and levels",
            Self::Keys => "MIDI keys",
            Self::KeysHint => {
                "C1 cuts while held, even with the cutting off. D1 rolls the step where it was \
                 struck. E1 plays the cuts that start while it is held backwards."
            }
            Self::Stopped => "Cody Cut cuts while the host plays.",
            Self::Phrase => "Phrase",
            Self::SourceHint => "The number in a cut is the step of a bar it plays from.",
            Self::Straight => "As played",
            Self::Cut => "Cut",
            Self::Repeat => "Repeat",
            Self::Roll => "Roll",
            Self::MarkReverse => "Rev",
            Self::MarkTape => "Tape",
            Self::MarkGate => "Gate",
            Self::MarkCrush => "Crush",
            Self::MarkLowPass => "LP",
            Self::MarkHighPass => "HP",
            Self::Description => {
                "A breakbeat cutter: cuts, repeats and rolls the last bars in the host's tempo, \
                 with effects on single cuts."
            }
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Cuts => "Schnitte",
            Self::Effects => "Effekte",
            Self::Plan => "Schnittplan",
            Self::Pattern => "Muster",
            Self::Rolls => "Rolls",
            Self::Transients => "Transienten",
            Self::Levels => "Mischung und Pegel",
            Self::Keys => "MIDI-Tasten",
            Self::KeysHint => {
                "C1 schneidet, solange sie gehalten wird, auch bei ausgeschaltetem Schneiden. D1 \
                 rollt den Schritt, auf dem sie angeschlagen wurde. E1 spielt die Schnitte, die \
                 beginnen, während sie gehalten wird, rückwärts."
            }
            Self::Stopped => "Cody Cut schneidet, während der Host spielt.",
            Self::Phrase => "Phrase",
            Self::SourceHint => {
                "Die Zahl in einem Schnitt ist der Schritt eines Takts, aus dem er spielt."
            }
            Self::Straight => "Wie gespielt",
            Self::Cut => "Schnitt",
            Self::Repeat => "Wiederholung",
            Self::Roll => "Roll",
            Self::MarkReverse => "Rück",
            Self::MarkTape => "Band",
            Self::MarkGate => "Gate",
            Self::MarkCrush => "Crush",
            Self::MarkLowPass => "TP",
            Self::MarkHighPass => "HP",
            Self::Description => {
                "Ein Breakbeat-Cutter: schneidet, wiederholt und rollt die letzten Takte im Tempo \
                 des Hosts, mit Effekten auf einzelnen Schnitten."
            }
        }
    }
}

/// The factory presets, with their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Factory {
    /// The defaults.
    Default,
    /// Classic jungle edits of a break.
    Jungle,
    /// Rolls that speed up until they sing.
    WarpDrill,
    /// The beats of each bar swapping places.
    Bells,
    /// Everything at once, often.
    Breakcore,
    /// Now and then a small edit.
    Subtle,
    /// Backwards cuts and tape stops.
    TapeAndReverse,
}

impl Factory {
    /// All factory presets, in the order the window lists them; the defaults first.
    pub const ALL: [Self; 7] = [
        Self::Default,
        Self::Jungle,
        Self::WarpDrill,
        Self::Bells,
        Self::Breakcore,
        Self::Subtle,
        Self::TapeAndReverse,
    ];

    /// The preset's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Default) => "Default",
            (Lang::En, Self::WarpDrill) => "Warp drill",
            (Lang::En, Self::Bells) => "Bells",
            (Lang::En, Self::Subtle) => "Subtle edits",
            (Lang::En, Self::TapeAndReverse) => "Tape and reverse",
            (Lang::De, Self::Default) => "Standard",
            (_, Self::Jungle) => "Jungle",
            (Lang::De, Self::WarpDrill) => "Warp-Drill",
            (Lang::De, Self::Bells) => "Glocken",
            (_, Self::Breakcore) => "Breakcore",
            (Lang::De, Self::Subtle) => "Dezente Edits",
            (Lang::De, Self::TapeAndReverse) => "Band und rückwärts",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Choice, Factory, Grid, Lang, Param, Phrase, Style, Text};

    /// Every name of a list is there and differs from the others, in each language.
    fn distinct(names: &[&str]) {
        let unique: HashSet<&&str> = names.iter().collect();
        assert_eq!(unique.len(), names.len(), "{names:?}");
        assert!(names.iter().all(|name| !name.is_empty()));
    }

    #[test]
    fn every_text_exists_in_every_language_and_names_differ() {
        for lang in Lang::ALL {
            distinct(&Param::ALL.map(|param| param.name(lang)));
            distinct(&Factory::ALL.map(|preset| preset.name(lang)));
            for names in [
                Style::ALL.iter().map(|v| v.name(lang)).collect::<Vec<_>>(),
                Grid::ALL.iter().map(|v| v.name(lang)).collect(),
                Phrase::ALL.iter().map(|v| v.name(lang)).collect(),
            ] {
                distinct(&names);
            }
        }
        assert_eq!(Param::Density.name(Lang::De), "Dichte");
        assert_eq!(Style::Ringing.name(Lang::De), "Wechselläuten");
        assert_eq!(Grid::SixteenthTriplets.name(Lang::En), "1/16 triplets");
        assert_eq!(Phrase::Four.name(Lang::De), "4 Takte");
        assert_eq!(Factory::Default.name(Lang::De), "Standard");
    }

    #[test]
    fn every_text_of_the_window_is_in_every_language() {
        for lang in Lang::ALL {
            for text in Text::ALL {
                assert!(!text.get(lang).is_empty(), "{text:?} in {lang:?}");
            }
        }
        assert_eq!(Text::Plan.get(Lang::De), "Schnittplan");
        assert_eq!(Text::MarkLowPass.get(Lang::De), "TP");
    }
}
