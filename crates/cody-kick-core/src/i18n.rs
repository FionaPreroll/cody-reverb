//! Cody Kick's texts, in English and German; the languages and the texts that the plugins of the
//! suite share are in `cody_model::i18n`.
//!
//! Every text that users see is a typed text: an enum with a variant for each text, and one
//! function per language with an exhaustive `match`. A text without a translation doesn't compile,
//! nothing is parsed at run time, and the tests reach every text in every language:
//!
//! ```
//! use cody_kick_core::i18n::{Lang, Param};
//!
//! assert_eq!(Param::Decay.name(Lang::from_locale("de-AT")), "Abklingen");
//! assert_eq!(Param::Decay.name(Lang::from_locale("en-GB")), "Decay");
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
    /// Silences the plugin.
    Bypass,
    /// Moves the note of the tail, which the MIDI key gives, by semitones.
    Tune,
    /// How much softer a softly struck key plays.
    Velocity,
    /// The wave of the oscillator, see [`Wave`].
    Wave,
    /// The pitch the kick starts at, in semitones above the tail.
    PitchStart,
    /// The time from the point before to point 1 of the pitch curve.
    Point1Time,
    /// The pitch at point 1 of the pitch curve, in semitones above the tail.
    Point1Pitch,
    /// The bend of the way to point 1 of the pitch curve.
    Point1Bend,
    /// The time from the point before to point 2 of the pitch curve.
    Point2Time,
    /// The pitch at point 2 of the pitch curve, in semitones above the tail.
    Point2Pitch,
    /// The bend of the way to point 2 of the pitch curve.
    Point2Bend,
    /// The time from the point before to point 3 of the pitch curve.
    Point3Time,
    /// The pitch at point 3 of the pitch curve, in semitones above the tail.
    Point3Pitch,
    /// The bend of the way to point 3 of the pitch curve.
    Point3Bend,
    /// The time from the point before to point 4 of the pitch curve.
    Point4Time,
    /// The pitch at point 4 of the pitch curve, in semitones above the tail.
    Point4Pitch,
    /// The bend of the way to point 4 of the pitch curve.
    Point4Bend,
    /// The time from the point before to point 5 of the pitch curve.
    Point5Time,
    /// The pitch at point 5 of the pitch curve, in semitones above the tail.
    Point5Pitch,
    /// The bend of the way to point 5 of the pitch curve.
    Point5Bend,
    /// The time the kick takes to rise to its full level.
    Attack,
    /// The time the kick stays at its full level.
    Hold,
    /// The time the kick takes from its full level to silence.
    Decay,
    /// The bend of the decay.
    DecayBend,
    /// What the punch at the start of the kick is, see [`PunchKind`].
    Punch,
    /// The level of the punch.
    PunchLevel,
    /// The time the punch takes to fall silent.
    PunchDecay,
    /// The frequency of the click, or the middle of the noise's band.
    PunchTone,
    /// Whether the punch goes through the distortion, or past it.
    PunchDistorted,
    /// Switches stage 1 of the distortion on.
    Stage1,
    /// The gain into stage 1 of the distortion.
    Stage1Drive,
    /// The shape of stage 1 of the distortion, from soft to hard.
    Stage1Hardness,
    /// The highpass before stage 1 of the distortion.
    Stage1LowCut,
    /// The lowpass after stage 1 of the distortion.
    Stage1HighCut,
    /// Switches stage 2 of the distortion on.
    Stage2,
    /// The gain into stage 2 of the distortion.
    Stage2Drive,
    /// The shape of stage 2 of the distortion, from soft to hard.
    Stage2Hardness,
    /// The highpass before stage 2 of the distortion.
    Stage2LowCut,
    /// The lowpass after stage 2 of the distortion.
    Stage2HighCut,
    /// Switches stage 3 of the distortion on.
    Stage3,
    /// The gain into stage 3 of the distortion.
    Stage3Drive,
    /// The shape of stage 3 of the distortion, from soft to hard.
    Stage3Hardness,
    /// The highpass before stage 3 of the distortion.
    Stage3LowCut,
    /// The lowpass after stage 3 of the distortion.
    Stage3HighCut,
    /// Switches stage 4 of the distortion on.
    Stage4,
    /// The gain into stage 4 of the distortion.
    Stage4Drive,
    /// The shape of stage 4 of the distortion, from soft to hard.
    Stage4Hardness,
    /// The highpass before stage 4 of the distortion.
    Stage4LowCut,
    /// The lowpass after stage 4 of the distortion.
    Stage4HighCut,
    /// Switches the reverse bass on, which swells into the beat after each kick.
    Reverse,
    /// The level of the reverse bass.
    ReverseLevel,
    /// How long the reverse bass swells, as a share of a beat.
    ReverseLength,
    /// The pitch of the reverse bass, in semitones from the tail.
    ReversePitch,
    /// The bend of the swell of the reverse bass.
    ReverseBend,
    /// How much the kick lowers the reverse bass while it sounds.
    ReverseDuck,
}

impl Param {
    /// All parameters, in the order the plugin lists them.
    pub const ALL: [Self; 56] = [
        Self::Output,
        Self::Bypass,
        Self::Tune,
        Self::Velocity,
        Self::Wave,
        Self::PitchStart,
        Self::Point1Time,
        Self::Point1Pitch,
        Self::Point1Bend,
        Self::Point2Time,
        Self::Point2Pitch,
        Self::Point2Bend,
        Self::Point3Time,
        Self::Point3Pitch,
        Self::Point3Bend,
        Self::Point4Time,
        Self::Point4Pitch,
        Self::Point4Bend,
        Self::Point5Time,
        Self::Point5Pitch,
        Self::Point5Bend,
        Self::Attack,
        Self::Hold,
        Self::Decay,
        Self::DecayBend,
        Self::Punch,
        Self::PunchLevel,
        Self::PunchDecay,
        Self::PunchTone,
        Self::PunchDistorted,
        Self::Stage1,
        Self::Stage1Drive,
        Self::Stage1Hardness,
        Self::Stage1LowCut,
        Self::Stage1HighCut,
        Self::Stage2,
        Self::Stage2Drive,
        Self::Stage2Hardness,
        Self::Stage2LowCut,
        Self::Stage2HighCut,
        Self::Stage3,
        Self::Stage3Drive,
        Self::Stage3Hardness,
        Self::Stage3LowCut,
        Self::Stage3HighCut,
        Self::Stage4,
        Self::Stage4Drive,
        Self::Stage4Hardness,
        Self::Stage4LowCut,
        Self::Stage4HighCut,
        Self::Reverse,
        Self::ReverseLevel,
        Self::ReverseLength,
        Self::ReversePitch,
        Self::ReverseBend,
        Self::ReverseDuck,
    ];

    /// The points of the pitch curve, each by its time, pitch and bend.
    pub const POINTS: [[Self; 3]; 5] = [
        [Self::Point1Time, Self::Point1Pitch, Self::Point1Bend],
        [Self::Point2Time, Self::Point2Pitch, Self::Point2Bend],
        [Self::Point3Time, Self::Point3Pitch, Self::Point3Bend],
        [Self::Point4Time, Self::Point4Pitch, Self::Point4Bend],
        [Self::Point5Time, Self::Point5Pitch, Self::Point5Bend],
    ];

    /// The stages of the distortion, each by its switch, drive, hardness, low cut and high cut.
    pub const STAGES: [[Self; 5]; 4] = [
        [
            Self::Stage1,
            Self::Stage1Drive,
            Self::Stage1Hardness,
            Self::Stage1LowCut,
            Self::Stage1HighCut,
        ],
        [
            Self::Stage2,
            Self::Stage2Drive,
            Self::Stage2Hardness,
            Self::Stage2LowCut,
            Self::Stage2HighCut,
        ],
        [
            Self::Stage3,
            Self::Stage3Drive,
            Self::Stage3Hardness,
            Self::Stage3LowCut,
            Self::Stage3HighCut,
        ],
        [
            Self::Stage4,
            Self::Stage4Drive,
            Self::Stage4Hardness,
            Self::Stage4LowCut,
            Self::Stage4HighCut,
        ],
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
            Self::Tune => "Tune",
            Self::Velocity => "Velocity",
            Self::Wave => "Wave",
            Self::PitchStart => "Start pitch",
            Self::Point1Time => "Point 1 time",
            Self::Point1Pitch => "Point 1 pitch",
            Self::Point1Bend => "Point 1 bend",
            Self::Point2Time => "Point 2 time",
            Self::Point2Pitch => "Point 2 pitch",
            Self::Point2Bend => "Point 2 bend",
            Self::Point3Time => "Point 3 time",
            Self::Point3Pitch => "Point 3 pitch",
            Self::Point3Bend => "Point 3 bend",
            Self::Point4Time => "Point 4 time",
            Self::Point4Pitch => "Point 4 pitch",
            Self::Point4Bend => "Point 4 bend",
            Self::Point5Time => "Point 5 time",
            Self::Point5Pitch => "Point 5 pitch",
            Self::Point5Bend => "Point 5 bend",
            Self::Attack => "Attack",
            Self::Hold => "Hold",
            Self::Decay => "Decay",
            Self::DecayBend => "Decay bend",
            Self::Punch => "Punch",
            Self::PunchLevel => "Punch level",
            Self::PunchDecay => "Punch decay",
            Self::PunchTone => "Punch tone",
            Self::PunchDistorted => "Punch distorted",
            Self::Stage1 => "Stage 1",
            Self::Stage1Drive => "Stage 1 drive",
            Self::Stage1Hardness => "Stage 1 hardness",
            Self::Stage1LowCut => "Stage 1 low cut",
            Self::Stage1HighCut => "Stage 1 high cut",
            Self::Stage2 => "Stage 2",
            Self::Stage2Drive => "Stage 2 drive",
            Self::Stage2Hardness => "Stage 2 hardness",
            Self::Stage2LowCut => "Stage 2 low cut",
            Self::Stage2HighCut => "Stage 2 high cut",
            Self::Stage3 => "Stage 3",
            Self::Stage3Drive => "Stage 3 drive",
            Self::Stage3Hardness => "Stage 3 hardness",
            Self::Stage3LowCut => "Stage 3 low cut",
            Self::Stage3HighCut => "Stage 3 high cut",
            Self::Stage4 => "Stage 4",
            Self::Stage4Drive => "Stage 4 drive",
            Self::Stage4Hardness => "Stage 4 hardness",
            Self::Stage4LowCut => "Stage 4 low cut",
            Self::Stage4HighCut => "Stage 4 high cut",
            Self::Reverse => "Reverse bass",
            Self::ReverseLevel => "Reverse bass level",
            Self::ReverseLength => "Reverse bass length",
            Self::ReversePitch => "Reverse bass pitch",
            Self::ReverseBend => "Reverse bass bend",
            Self::ReverseDuck => "Reverse bass ducking",
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Output => "Ausgang",
            Self::Bypass => "Umgehen",
            Self::Tune => "Stimmung",
            Self::Velocity => "Anschlag",
            Self::Wave => "Wellenform",
            Self::PitchStart => "Starttonhöhe",
            Self::Point1Time => "Punkt 1 Zeit",
            Self::Point1Pitch => "Punkt 1 Tonhöhe",
            Self::Point1Bend => "Punkt 1 Biegung",
            Self::Point2Time => "Punkt 2 Zeit",
            Self::Point2Pitch => "Punkt 2 Tonhöhe",
            Self::Point2Bend => "Punkt 2 Biegung",
            Self::Point3Time => "Punkt 3 Zeit",
            Self::Point3Pitch => "Punkt 3 Tonhöhe",
            Self::Point3Bend => "Punkt 3 Biegung",
            Self::Point4Time => "Punkt 4 Zeit",
            Self::Point4Pitch => "Punkt 4 Tonhöhe",
            Self::Point4Bend => "Punkt 4 Biegung",
            Self::Point5Time => "Punkt 5 Zeit",
            Self::Point5Pitch => "Punkt 5 Tonhöhe",
            Self::Point5Bend => "Punkt 5 Biegung",
            Self::Attack => "Anstieg",
            Self::Hold => "Halten",
            Self::Decay => "Abklingen",
            Self::DecayBend => "Abkling-Biegung",
            Self::Punch => "Punch",
            Self::PunchLevel => "Punch-Pegel",
            Self::PunchDecay => "Punch-Abklingen",
            Self::PunchTone => "Punch-Klang",
            Self::PunchDistorted => "Punch verzerrt",
            Self::Stage1 => "Stufe 1",
            Self::Stage1Drive => "Stufe 1 Stärke",
            Self::Stage1Hardness => "Stufe 1 Härte",
            Self::Stage1LowCut => "Stufe 1 Hochpass",
            Self::Stage1HighCut => "Stufe 1 Tiefpass",
            Self::Stage2 => "Stufe 2",
            Self::Stage2Drive => "Stufe 2 Stärke",
            Self::Stage2Hardness => "Stufe 2 Härte",
            Self::Stage2LowCut => "Stufe 2 Hochpass",
            Self::Stage2HighCut => "Stufe 2 Tiefpass",
            Self::Stage3 => "Stufe 3",
            Self::Stage3Drive => "Stufe 3 Stärke",
            Self::Stage3Hardness => "Stufe 3 Härte",
            Self::Stage3LowCut => "Stufe 3 Hochpass",
            Self::Stage3HighCut => "Stufe 3 Tiefpass",
            Self::Stage4 => "Stufe 4",
            Self::Stage4Drive => "Stufe 4 Stärke",
            Self::Stage4Hardness => "Stufe 4 Härte",
            Self::Stage4LowCut => "Stufe 4 Hochpass",
            Self::Stage4HighCut => "Stufe 4 Tiefpass",
            Self::Reverse => "Reverse Bass",
            Self::ReverseLevel => "Reverse-Bass-Pegel",
            Self::ReverseLength => "Reverse-Bass-Länge",
            Self::ReversePitch => "Reverse-Bass-Tonhöhe",
            Self::ReverseBend => "Reverse-Bass-Biegung",
            Self::ReverseDuck => "Reverse-Bass-Ducking",
        }
    }
}

/// The wave of the oscillator that sounds the body and the tail of the kick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wave {
    /// A sine: the clean kick, whose distortion makes the harmonics.
    Sine,
    /// A triangle: a few odd harmonics more.
    Triangle,
    /// A saw: every harmonic, bright.
    Saw,
    /// A square: the odd harmonics, hollow and hard.
    Square,
}

/// What the punch at the start of the kick is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PunchKind {
    /// A short tone at the punch's frequency: a click.
    Click,
    /// Noise in a band around the punch's frequency.
    Noise,
    /// A sample (`crate::sample`), played from its start at its own rate; nothing until one is
    /// loaded.
    Sample,
}

/// Names the values of the choices: [`Wave`] and [`PunchKind`].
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

impl Choice for Wave {
    const ALL: &'static [Self] = &[Self::Sine, Self::Triangle, Self::Saw, Self::Square];
    const FIRST: Self = Self::Sine;

    fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Sine) => "Sine",
            (Lang::En, Self::Triangle) => "Triangle",
            (Lang::En, Self::Saw) => "Saw",
            (Lang::En, Self::Square) => "Square",
            (Lang::De, Self::Sine) => "Sinus",
            (Lang::De, Self::Triangle) => "Dreieck",
            (Lang::De, Self::Saw) => "Sägezahn",
            (Lang::De, Self::Square) => "Rechteck",
        }
    }
}

impl Choice for PunchKind {
    const ALL: &'static [Self] = &[Self::Click, Self::Noise, Self::Sample];
    const FIRST: Self = Self::Click;

    fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Click) => "Click",
            (Lang::En, Self::Noise) => "Noise",
            (Lang::De, Self::Click) => "Klick",
            (Lang::De, Self::Noise) => "Rauschen",
            (_, Self::Sample) => "Sample",
        }
    }
}

/// The texts of the window besides the parameters' names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    /// The tab with the curve, the tone, the level, the punch and the reverse bass.
    Kick,
    /// The tab with the stages of the distortion.
    Distortion,
    /// The tab with the points of the pitch curve.
    Curve,
    /// The section of the tone: the tuning, the wave, the velocity and the output.
    Tone,
    /// The section of the level, and the level's curve in the legend.
    Level,
    /// The section of the punch.
    Punch,
    /// The section of the reverse bass.
    ReverseBass,
    /// The section of the pitch curve, and its curve in the legend.
    PitchCurve,
    /// The word before the number of a point of the pitch curve.
    Point,
    /// The row of the pitch curve's start in the table of its points.
    Start,
    /// The column of the points' times.
    Time,
    /// The column of the points' pitches.
    Pitch,
    /// The column of the bends of the ways to the points.
    Bend,
    /// The button that loads a sample for the punch.
    LoadSample,
    /// The title of the dialog that loads a sample.
    LoadSampleTitle,
    /// The filter of the dialog: WAV files.
    SampleFiles,
    /// Where the name of the sample goes, while none is loaded.
    NoSample,
    /// What the sample does, on hovering its name.
    SampleHint,
    /// How the curve is edited.
    CurveHint,
    /// What the keys do.
    KeysHint,
    /// What the plugin is, in the about window.
    Description,
}

impl Text {
    /// All texts.
    pub const ALL: [Self; 21] = [
        Self::Kick,
        Self::Distortion,
        Self::Curve,
        Self::Tone,
        Self::Level,
        Self::Punch,
        Self::ReverseBass,
        Self::PitchCurve,
        Self::Point,
        Self::Start,
        Self::Time,
        Self::Pitch,
        Self::Bend,
        Self::LoadSample,
        Self::LoadSampleTitle,
        Self::SampleFiles,
        Self::NoSample,
        Self::SampleHint,
        Self::CurveHint,
        Self::KeysHint,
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
            Self::Kick => "Kick",
            Self::Distortion => "Distortion",
            Self::Curve => "Curve",
            Self::Tone => "Tone",
            Self::Level => "Level",
            Self::Punch => "Punch",
            Self::ReverseBass => "Reverse bass",
            Self::PitchCurve => "Pitch curve",
            Self::Point => "Point",
            Self::Start => "Start",
            Self::Time => "Time",
            Self::Pitch => "Pitch",
            Self::Bend => "Bend",
            Self::LoadSample => "Load sample…",
            Self::LoadSampleTitle => "Load a sample for the punch",
            Self::SampleFiles => "WAV files",
            Self::NoSample => "No sample",
            Self::SampleHint => {
                "With the punch set to Sample, the sample plays at its own pitch and length, at \
                 the punch's level; the project remembers where the file is."
            }
            Self::CurveHint => {
                "Drag a circle to move a point of the pitch curve, a diamond to bend the way to \
                 it. A double click resets it."
            }
            Self::KeysHint => {
                "The key struck is the note of the tail; the tuning moves it. The pitch curve \
                 counts in semitones above it."
            }
            Self::Description => {
                "A kick drum synthesizer: a pitch curve into a tail in the key struck, a punch, up \
                 to four stages of distortion and a reverse bass in the host's tempo."
            }
        }
    }

    fn de(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Distortion => "Verzerrung",
            Self::Curve => "Kurve",
            Self::Tone => "Klang",
            Self::Level => "Pegel",
            Self::Punch => "Punch",
            Self::ReverseBass => "Reverse Bass",
            Self::PitchCurve => "Tonhöhenkurve",
            Self::Point => "Punkt",
            Self::Start => "Start",
            Self::Time => "Zeit",
            Self::Pitch => "Tonhöhe",
            Self::Bend => "Biegung",
            Self::LoadSample => "Sample laden…",
            Self::LoadSampleTitle => "Ein Sample für den Punch laden",
            Self::SampleFiles => "WAV-Dateien",
            Self::NoSample => "Kein Sample",
            Self::SampleHint => {
                "Steht der Punch auf Sample, spielt das Sample in seiner eigenen Tonhöhe und \
                 Länge, im Pegel des Punchs; das Projekt merkt sich, wo die Datei liegt."
            }
            Self::CurveHint => {
                "Ziehe einen Kreis, um einen Punkt der Tonhöhenkurve zu verschieben, eine Raute, \
                 um den Weg zu ihm zu biegen. Ein Doppelklick setzt ihn zurück."
            }
            Self::KeysHint => {
                "Die angeschlagene Taste ist der Ton des Ausklangs; die Stimmung verschiebt ihn. \
                 Die Tonhöhenkurve zählt in Halbtönen darüber."
            }
            Self::Description => {
                "Ein Kick-Synthesizer: eine Tonhöhenkurve in einen Ausklang im Ton der \
                 angeschlagenen Taste, ein Punch, bis zu vier Stufen Verzerrung und ein Reverse \
                 Bass im Tempo des Hosts."
            }
        }
    }
}

/// Why a sample couldn't be loaded, as the window says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleError {
    /// The file is larger than `sample::MAX_BYTES`.
    TooLarge,
    /// The file couldn't be read.
    ReadFailed,
    /// The file isn't a WAV file.
    NotWav,
    /// The WAV file has a format, a rate or a number of channels the plugin doesn't read.
    Unsupported,
    /// The file holds no sound.
    Empty,
}

impl SampleError {
    /// All of them.
    pub const ALL: [Self; 5] = [
        Self::TooLarge,
        Self::ReadFailed,
        Self::NotWav,
        Self::Unsupported,
        Self::Empty,
    ];

    /// The text in a language.
    #[must_use]
    pub const fn get(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::TooLarge) => "The file is larger than 64 MB, too large for a sample.",
            (Lang::En, Self::ReadFailed) => "The file couldn't be read.",
            (Lang::En, Self::NotWav) => "The file isn't a WAV file.",
            (Lang::En, Self::Unsupported) => {
                "The plugin reads WAV files of 8 to 32 bits or 32-bit floats, at 8 to 384 kHz, \
                 with up to 32 channels."
            }
            (Lang::En, Self::Empty) => "The file holds no sound.",
            (Lang::De, Self::TooLarge) => "Die Datei ist größer als 64 MB, zu groß für ein Sample.",
            (Lang::De, Self::ReadFailed) => "Die Datei konnte nicht gelesen werden.",
            (Lang::De, Self::NotWav) => "Die Datei ist keine WAV-Datei.",
            (Lang::De, Self::Unsupported) => {
                "Das Plugin liest WAV-Dateien mit 8 bis 32 Bit oder 32-Bit-Gleitkomma, mit 8 bis \
                 384 kHz und bis zu 32 Kanälen."
            }
            (Lang::De, Self::Empty) => "Die Datei enthält keinen Klang.",
        }
    }
}

/// The factory presets, with their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Factory {
    /// The defaults: a hardstyle kick with one stage of distortion.
    Default,
    /// A long, tuned tail and a reverse bass: euphoric hardstyle.
    Euphoric,
    /// Every stage of the distortion, hard: rawstyle.
    Rawstyle,
    /// A square, hard and fast: gabber.
    Gabber,
    /// Short and dry, with noise for the punch.
    HardTechno,
    /// Short, high and clean, with a click.
    DrumAndBass,
    /// A long sine that falls a little: the boom of a drum machine.
    Boom,
}

impl Factory {
    /// All factory presets, in the order the window lists them; the defaults first.
    pub const ALL: [Self; 7] = [
        Self::Default,
        Self::Euphoric,
        Self::Rawstyle,
        Self::Gabber,
        Self::HardTechno,
        Self::DrumAndBass,
        Self::Boom,
    ];

    /// The preset's name in a language.
    #[must_use]
    pub fn name(self, lang: Lang) -> &'static str {
        match (lang, self) {
            (Lang::En, Self::Default) => "Default",
            (Lang::De, Self::Default) => "Standard",
            (Lang::En, Self::Euphoric) => "Euphoric",
            (Lang::De, Self::Euphoric) => "Euphorisch",
            (_, Self::Rawstyle) => "Rawstyle",
            (_, Self::Gabber) => "Gabber",
            (Lang::En, Self::HardTechno) => "Hard techno",
            (Lang::De, Self::HardTechno) => "Hard Techno",
            (Lang::En, Self::DrumAndBass) => "Drum and bass",
            (Lang::De, Self::DrumAndBass) => "Drum and Bass",
            (Lang::En, Self::Boom) => "Boom",
            (Lang::De, Self::Boom) => "Wumms",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Choice, Factory, Lang, Param, PunchKind, SampleError, Text, Wave};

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
            distinct(&Wave::ALL.iter().map(|v| v.name(lang)).collect::<Vec<_>>());
            distinct(
                &PunchKind::ALL
                    .iter()
                    .map(|v| v.name(lang))
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(Param::Stage3Hardness.name(Lang::De), "Stufe 3 Härte");
        assert_eq!(Wave::Saw.name(Lang::De), "Sägezahn");
        assert_eq!(PunchKind::Noise.name(Lang::De), "Rauschen");
        assert_eq!(Factory::Default.name(Lang::De), "Standard");
    }

    #[test]
    fn every_text_of_the_window_is_in_every_language() {
        for lang in Lang::ALL {
            distinct(&Text::ALL.map(|text| text.get(lang)));
        }
        assert_eq!(Text::Curve.get(Lang::De), "Kurve");
        for lang in Lang::ALL {
            distinct(&SampleError::ALL.map(|error| error.get(lang)));
        }
    }

    #[test]
    fn choices_from_numbers() {
        assert_eq!(Wave::from_value(2.4), Wave::Saw);
        assert_eq!(Wave::from_value(f32::NAN), Wave::Sine);
        assert_eq!(Wave::from_value(99.0), Wave::Square);
        assert_eq!(PunchKind::from_value(-3.0), PunchKind::Click);
    }

    #[test]
    fn the_points_and_stages_list_their_parameters_in_order() {
        let points: Vec<Param> = Param::POINTS.iter().flatten().copied().collect();
        let start = Param::ALL.iter().position(|p| *p == Param::Point1Time);
        assert_eq!(
            Some(points.as_slice()),
            start.and_then(|start| Param::ALL.get(start..start + 15))
        );
        let stages: Vec<Param> = Param::STAGES.iter().flatten().copied().collect();
        let start = Param::ALL.iter().position(|p| *p == Param::Stage1);
        assert_eq!(
            Some(stages.as_slice()),
            start.and_then(|start| Param::ALL.get(start..start + 20))
        );
    }
}
