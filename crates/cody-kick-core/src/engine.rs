//! Cody Kick's engine: a kick drum, struck by MIDI notes, one at a time, and a reverse bass that
//! swells into the beat after each kick.
//!
//! - **Kick:** an oscillator (`cody_dsp::osc`) whose pitch follows the pitch curve from its start
//!   through its points to the tail, whose note is the key struck, moved by the tuning; and whose
//!   level follows the level curve (`cody_dsp::curve`), which ends the kick where it reaches
//!   silence. [`Engine::set_curve`] puts in a curve the window drew. A softly struck key plays
//!   softer by the velocity's share. A new kick cuts the one before, which fades out over
//!   [`CUT_SECONDS`], so the two don't click; note-offs don't end a kick.
//! - **Punch:** a click, a short tone at the punch's frequency, or noise in a band around it,
//!   which falls by 60 dB in the punch's decay, or a sample (`crate::sample`), which plays to its
//!   end at its own rate; past the distortion, or through it. [`Engine::swap_sample`] puts one
//!   in and hands the one before back, to be freed off the audio thread.
//! - **Distortion:** up to four stages in series, each the suite's distortion
//!   (`cody_dsp::effects::distortion`), with its drive, hardness, a low cut before and a high cut
//!   after, at four times the sample rate and with antiderivative antialiasing.
//! - **Reverse bass:** after each kick, a tone at the tail's pitch swells from a share of a beat
//!   before the next beat into it, in the host's tempo, as a reversed tail does, and ends there in
//!   [`CUT_SECONDS`]; the next kick cuts it as well. It goes through its own channel of the same
//!   stages of distortion, so it sounds like the tail without mixing with it before, and the kick
//!   lowers it by the ducking while it sounds.
//!
//! Every time is in seconds or beats of the host's tempo, every frequency in Hz, so the kick sounds
//! the same at every sample rate.
//!
//! ```
//! use cody_dsp::time::{Note, Transport};
//! use cody_kick_core::engine::Engine;
//!
//! let mut engine = Engine::new(48_000.0);
//! engine.set_params(&|param| param.spec().default);
//! let mut left = vec![0.0; 4_800];
//! let mut right = vec![0.0; 4_800];
//! let strike = Note { at: 0, key: 36, velocity: 1.0, on: true };
//! let mut channels = [left.as_mut_slice(), right.as_mut_slice()];
//! engine.process(&mut channels, &Transport::STOPPED, &[strike]);
//! assert!(left.iter().any(|x| x.abs() > 0.1));
//! assert_eq!(left, right);
//! ```

use cody_dsp::curve::{self, Curve};
use cody_dsp::effects::Effect;
use cody_dsp::effects::distortion::{self, Distortion};
use cody_dsp::filter::Pass;
use cody_dsp::gain::{Ramp, db_to_gain, ramp_samples};
use cody_dsp::lfo::Rng;
use cody_dsp::osc::{self, Oscillator};
use cody_dsp::time::{MAX_TEMPO, MIN_TEMPO, Note, Transport, key_frequency, semitone_ratio};
use cody_dsp::{capacity, samples};

use crate::i18n::{Choice, Param, PunchKind, Wave};
use crate::params::Shape;
use crate::sample::Sample;

/// How long a kick fades out when the next one cuts it, and the reverse bass at its end, in
/// seconds.
pub const CUT_SECONDS: f32 = 0.003;

/// How far the punch falls in its decay, 60 dB, as a natural logarithm: ln 1000.
const DECAY_LOG: f32 = 6.907_755;

/// The seed of the punch's noise: the same noise for every kick, so each sounds the same.
const NOISE_SEED: u32 = 0x6b69_636b;

/// The tempo without a host that tells one, in beats per minute.
const DEFAULT_TEMPO: f64 = 120.0;

/// The oscillator's wave of the parameter's.
const fn wave(wave: Wave) -> osc::Wave {
    match wave {
        Wave::Sine => osc::Wave::Sine,
        Wave::Triangle => osc::Wave::Triangle,
        Wave::Saw => osc::Wave::Saw,
        Wave::Square => osc::Wave::Square,
    }
}

/// What the engine reads of the parameters and the curves, in seconds, Hz, semitones and factors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Semitones the tail moves from the key struck.
    pub tune: f32,
    /// How much softer a softly struck key plays, from 0 to 1.
    pub velocity: f32,
    /// The oscillator's wave.
    pub wave: osc::Wave,
    /// The pitch curve, in semitones above the tail.
    pub pitch: Curve,
    /// The level curve, from 0 to 1: up from silence and down to it.
    pub amp: Curve,
    /// What the punch is.
    pub punch: PunchKind,
    /// The punch's level, from 0 to 1.
    pub punch_level: f32,
    /// The time the punch takes to fall by 60 dB, in seconds.
    pub punch_decay: f32,
    /// The punch's frequency, in Hz.
    pub punch_tone: f32,
    /// Whether the punch goes through the distortion.
    pub punch_distorted: bool,
    /// The stages of the distortion.
    pub stages: [distortion::Settings; 4],
    /// Whether the reverse bass plays.
    pub reverse: bool,
    /// The reverse bass's level, from 0 to 1.
    pub reverse_level: f32,
    /// How long the reverse bass swells, in beats.
    pub reverse_length: f32,
    /// The reverse bass's pitch, in semitones from the tail.
    pub reverse_pitch: f32,
    /// The bend of its swell, see `cody_dsp::curve::bend`.
    pub reverse_bend: f32,
    /// How much the kick's level lowers it, from 0 to 1.
    pub reverse_duck: f32,
    /// The output level, as a factor.
    pub output: f32,
    /// Whether the plugin is silent.
    pub bypass: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_params(&|param| param.spec().default)
    }
}

impl Settings {
    /// The settings of the parameters' values, which are clamped to their ranges, NaN to their
    /// defaults, with the default curves.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        use Param::{
            Bypass, Output, Punch, PunchDecay, PunchDistorted, PunchLevel, PunchTone, Reverse,
            ReverseBend, ReverseDuck, ReverseLength, ReverseLevel, ReversePitch, Tune, Velocity,
        };
        let get = |param: Param| param.spec().clamp(value(param));
        let seconds = |param: Param| get(param) / 1_000.0;
        let switch = |param: Param| get(param) >= 0.5;
        let stage = |[on, drive, hardness, low, high]: [Param; 5]| distortion::Settings {
            on: switch(on),
            mix: 1.0,
            drive: get(drive),
            hardness: get(hardness),
            low_cut: get(low),
            high_cut: get(high),
        };
        Self {
            tune: get(Tune),
            velocity: get(Velocity),
            wave: wave(Wave::from_value(get(Param::Wave))),
            pitch: Shape::Pitch.spec().default_curve(),
            amp: Shape::Level.spec().default_curve(),
            punch: PunchKind::from_value(get(Punch)),
            punch_level: get(PunchLevel),
            punch_decay: seconds(PunchDecay),
            punch_tone: get(PunchTone),
            punch_distorted: switch(PunchDistorted),
            stages: Param::STAGES.map(stage),
            reverse: switch(Reverse),
            reverse_level: get(ReverseLevel),
            reverse_length: get(ReverseLength),
            reverse_pitch: get(ReversePitch),
            reverse_bend: get(ReverseBend),
            reverse_duck: get(ReverseDuck),
            output: db_to_gain(get(Output)),
            bypass: switch(Bypass),
        }
    }

    /// How long a kick lasts, in seconds: until its level reaches silence.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.amp.length()
    }

    /// One of the curves.
    #[must_use]
    pub const fn curve(&self, shape: Shape) -> &Curve {
        match shape {
            Shape::Pitch => &self.pitch,
            Shape::Level => &self.amp,
        }
    }
}

/// The seconds of a count of samples.
fn seconds(samples: u32, sample_rate: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "seconds of a kick, far below 2^24"
    )]
    let samples = samples as f32;
    samples / sample_rate
}

/// The body and tail of a kick.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Voice {
    osc: Oscillator,
    /// Samples since it was struck.
    age: u32,
    /// The frequency of the tail, in Hz.
    tail: f32,
    /// The level of the velocity.
    level: f32,
    /// 1, and down to 0 once the next kick cuts it.
    fade: Ramp,
    sounding: bool,
}

impl Voice {
    /// A voice that is silent, cut within `cut` samples.
    fn silent(cut: u16) -> Self {
        Self {
            osc: Oscillator::new(),
            age: 0,
            tail: 0.0,
            level: 0.0,
            fade: Ramp::new(1.0, cut),
            sounding: false,
        }
    }

    /// Strikes a kick with a tail in Hz, at a level.
    fn strike(&mut self, tail: f32, level: f32, cut: u16) {
        *self = Self {
            tail,
            level,
            sounding: true,
            ..Self::silent(cut)
        };
    }

    /// The next sample, and the level of the curve and the fade in it.
    fn next(&mut self, settings: &Settings, sample_rate: f32) -> (f32, f32) {
        if !self.sounding {
            return (0.0, 0.0);
        }
        let time = seconds(self.age, sample_rate);
        let envelope = settings.amp.value_at(time) * self.fade.next_value();
        let pitch = settings.pitch.value_at(time);
        let frequency = self.tail * semitone_ratio(pitch);
        let y = self.osc.next(settings.wave, frequency, sample_rate);
        self.age = self.age.saturating_add(1);
        self.sounding = time < settings.length() && self.fade.value() > 0.0;
        (y * envelope * self.level, envelope)
    }
}

/// The punch at the start of a kick.
#[derive(Debug, Clone, PartialEq)]
struct Punch {
    osc: Oscillator,
    rng: Rng,
    /// The band of the noise.
    high: Pass,
    low: Pass,
    /// Samples since it was struck.
    age: u32,
    /// Where a sample plays, in its frames.
    position: f64,
    /// The level of the velocity.
    level: f32,
    sounding: bool,
}

impl Punch {
    fn new(sample_rate: f32) -> Self {
        Self {
            osc: Oscillator::new(),
            rng: Rng::new(NOISE_SEED),
            high: Pass::highpass(1_000.0, sample_rate),
            low: Pass::lowpass(4_000.0, sample_rate),
            age: 0,
            position: 0.0,
            level: 0.0,
            sounding: false,
        }
    }

    /// Strikes the punch at a level, with the band of its noise an octave around its frequency.
    fn strike(&mut self, settings: &Settings, level: f32, sample_rate: f32) {
        self.osc.reset();
        self.rng = Rng::new(NOISE_SEED);
        self.high.reset();
        self.low.reset();
        self.high.set_cutoff(settings.punch_tone / 2.0, sample_rate);
        self.low.set_cutoff(settings.punch_tone * 2.0, sample_rate);
        self.age = 0;
        self.position = 0.0;
        self.level = level;
        self.sounding = true;
    }

    /// The next sample: a click or noise falls by 60 dB in the punch's decay; a sample plays to
    /// its end at its own rate, and nothing while none is loaded.
    fn next(&mut self, settings: &Settings, sample: Option<&Sample>, sample_rate: f32) -> f32 {
        if !self.sounding {
            return 0.0;
        }
        let level = self.level * settings.punch_level;
        let y = match (settings.punch, sample) {
            (PunchKind::Sample, Some(sample)) => {
                let y = sample.at(self.position);
                self.position += f64::from(sample.rate()) / f64::from(sample_rate);
                #[expect(clippy::cast_precision_loss, reason = "at most 768 000 frames")]
                let end = sample.frames().len() as f64;
                self.sounding = self.position < end;
                return y * level;
            }
            (PunchKind::Sample, None) => {
                self.sounding = false;
                return 0.0;
            }
            (PunchKind::Click, _) => {
                self.osc
                    .next(osc::Wave::Sine, settings.punch_tone, sample_rate)
            }
            (PunchKind::Noise, _) => self.low.process(self.high.process(self.rng.next_bipolar())),
        };
        let time = seconds(self.age, sample_rate);
        let envelope = (-DECAY_LOG * time / settings.punch_decay).exp();
        self.age = self.age.saturating_add(1);
        self.sounding = time < settings.punch_decay;
        y * envelope * level
    }
}

/// A swell of the reverse bass: when it starts, how long it lasts, its frequency and level.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Swell {
    /// Samples until it starts.
    wait: u32,
    /// Samples it swells.
    length: u32,
    frequency: f32,
    level: f32,
}

/// The reverse bass.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ReverseBass {
    osc: Oscillator,
    /// The swell to come.
    queued: Option<Swell>,
    /// The swell that plays.
    swell: Swell,
    /// Samples since it started.
    age: u32,
    /// 1, and down to 0 at its end or once cut.
    fade: Ramp,
    sounding: bool,
}

impl ReverseBass {
    fn new(cut: u16) -> Self {
        Self {
            osc: Oscillator::new(),
            queued: None,
            swell: Swell {
                wait: 0,
                length: 1,
                frequency: 0.0,
                level: 0.0,
            },
            age: 0,
            fade: Ramp::new(1.0, cut),
            sounding: false,
        }
    }

    /// After a kick: cuts the swell that plays, and queues the next, if the reverse bass is on, to
    /// end a beat of `beat` samples after the kick.
    fn strike(&mut self, settings: &Settings, frequency: f32, level: f32, beat: u32) {
        self.fade.set_target(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a share of a beat in samples, below the beat's"
        )]
        let length = ((settings.reverse_length * beat as f32).round() as u32).clamp(1, beat);
        self.queued = settings.reverse.then_some(Swell {
            wait: beat - length,
            length,
            frequency,
            level,
        });
    }

    /// The next sample, with the level of the kick that ducks it.
    fn next(&mut self, settings: &Settings, kick: f32, sample_rate: f32, cut: u16) -> f32 {
        if let Some(swell) = self.queued.take_if(|swell| swell.wait == 0) {
            *self = Self {
                swell,
                sounding: true,
                ..Self::new(cut)
            };
        }
        self.queued = self.queued.map(|swell| Swell {
            wait: swell.wait.saturating_sub(1),
            ..swell
        });
        if !self.sounding {
            return 0.0;
        }
        if self.age >= self.swell.length || !settings.reverse {
            self.fade.set_target(0.0);
        }
        #[expect(clippy::cast_precision_loss, reason = "samples of a beat")]
        let share = self.age as f32 / self.swell.length as f32;
        let gain = curve::bend(share, settings.reverse_bend)
            * self.fade.next_value()
            * (1.0 - settings.reverse_duck * kick.clamp(0.0, 1.0))
            * self.swell.level
            * settings.reverse_level;
        let y = self
            .osc
            .next(settings.wave, self.swell.frequency, sample_rate);
        self.age = self.age.saturating_add(1);
        self.sounding = self.fade.value() > 0.0;
        y * gain
    }

    /// Whether it plays, or a swell is queued.
    const fn is_busy(&self) -> bool {
        self.sounding || self.queued.is_some()
    }
}

/// The engine.
#[derive(Debug, Clone)]
pub struct Engine {
    sample_rate: f32,
    settings: Settings,
    /// The kick that plays, and the one it cut, fading out.
    voice: Voice,
    fading: Voice,
    punch: Punch,
    /// The sample the punch plays, if one is loaded.
    sample: Option<Sample>,
    reverse: ReverseBass,
    stages: [Distortion; 4],
    output: Ramp,
    bypass: Ramp,
    /// The samples of [`CUT_SECONDS`].
    cut: u16,
}

impl Engine {
    /// An engine at a sample rate in Hz, at the parameters' defaults. Allocates the filters of
    /// the distortion, so make it outside the audio thread.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let cut = u16::try_from(capacity(samples(CUT_SECONDS, sample_rate))).unwrap_or(u16::MAX);
        let ramp = ramp_samples(sample_rate);
        let mut engine = Self {
            sample_rate,
            settings: Settings::default(),
            voice: Voice::silent(cut),
            fading: Voice::silent(cut),
            punch: Punch::new(sample_rate),
            sample: None,
            reverse: ReverseBass::new(cut),
            stages: core::array::from_fn(|_| Distortion::new(sample_rate)),
            output: Ramp::new(1.0, ramp),
            bypass: Ramp::new(0.0, ramp),
            cut,
        };
        engine.apply();
        engine.reset();
        engine
    }

    /// Sets the parameters' values, which are clamped to their ranges; the levels and the
    /// distortion move smoothly. The curves stay.
    pub fn set_params(&mut self, value: &dyn Fn(Param) -> f32) {
        let (pitch, amp) = (self.settings.pitch, self.settings.amp);
        self.settings = Settings {
            pitch,
            amp,
            ..Settings::from_params(value)
        };
        self.apply();
    }

    /// Sets a curve, clamped to its spec; it changes from the next sample, also in a kick that
    /// sounds.
    pub fn set_curve(&mut self, shape: Shape, curve: &Curve) {
        let clamped = shape.spec().clamp(curve);
        match shape {
            Shape::Pitch => self.settings.pitch = clamped,
            Shape::Level => self.settings.amp = clamped,
        }
    }

    /// Hands the settings to the stages and the levels.
    fn apply(&mut self) {
        for (stage, settings) in self.stages.iter_mut().zip(&self.settings.stages) {
            stage.set(settings);
        }
        self.output.set_target(self.settings.output);
        self.bypass
            .set_target(if self.settings.bypass { 1.0 } else { 0.0 });
    }

    /// The settings it plays with.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Silences every kick, punch and reverse bass, e.g. when the host starts playback anew; the
    /// levels jump to their targets.
    pub fn reset(&mut self) {
        self.voice = Voice::silent(self.cut);
        self.fading = Voice::silent(self.cut);
        self.punch = Punch::new(self.sample_rate);
        self.reverse = ReverseBass::new(self.cut);
        for stage in &mut self.stages {
            stage.reset();
        }
        self.output.finish();
        self.bypass.finish();
    }

    /// Puts in the sample the punch plays, or none, and hands back the one before, so the caller
    /// frees it where that may allocate, not on the audio thread. A sample that plays stops.
    pub fn swap_sample(&mut self, sample: Option<Sample>) -> Option<Sample> {
        self.punch.position = f64::INFINITY;
        core::mem::replace(&mut self.sample, sample)
    }

    /// The sample the punch plays, if one is loaded.
    #[must_use]
    pub const fn sample(&self) -> Option<&Sample> {
        self.sample.as_ref()
    }

    /// Whether anything still sounds or is to come: a kick, its punch or a reverse bass.
    #[must_use]
    pub const fn is_sounding(&self) -> bool {
        self.voice.sounding || self.fading.sounding || self.punch.sounding || self.reverse.is_busy()
    }

    /// Fills a block of channels with the kick, the same in each, with the host's tempo and the
    /// notes within the block, in the order they come. A note at or after the block's end strikes
    /// at its end. Doesn't allocate.
    pub fn process(&mut self, channels: &mut [&mut [f32]], transport: &Transport, notes: &[Note]) {
        let tempo = if transport.tempo.is_nan() {
            DEFAULT_TEMPO
        } else {
            transport.tempo.clamp(MIN_TEMPO, MAX_TEMPO)
        };
        let Some((first, rest)) = channels.split_first_mut() else {
            return;
        };
        let mut notes = notes.iter().peekable();
        for (index, sample) in first.iter_mut().enumerate() {
            while let Some(note) = notes.next_if(|note| note.at <= index) {
                self.note(note, tempo);
            }
            *sample = self.next_sample();
        }
        for note in notes {
            self.note(note, tempo);
        }
        for channel in rest {
            for (out, sample) in channel.iter_mut().zip(first.iter()) {
                *out = *sample;
            }
        }
    }

    /// Takes a note: a key struck strikes a kick; note-offs and keys struck at no velocity don't
    /// count.
    fn note(&mut self, note: &Note, tempo: f64) {
        if !note.on || note.velocity <= 0.0 {
            return;
        }
        let settings = self.settings;
        let tail = key_frequency(f32::from(note.key) + settings.tune);
        let level = 1.0 - settings.velocity * (1.0 - note.velocity.min(1.0));
        core::mem::swap(&mut self.voice, &mut self.fading);
        self.fading.fade.set_target(0.0);
        self.voice.strike(tail, level, self.cut);
        self.punch.strike(&settings, level, self.sample_rate);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a beat in samples, at most 3 s at 192 kHz"
        )]
        let beat = (60.0 / tempo * f64::from(self.sample_rate))
            .round()
            .max(1.0) as u32;
        let frequency = tail * semitone_ratio(settings.reverse_pitch);
        self.reverse.strike(&settings, frequency, level, beat);
    }

    /// The next sample of the output.
    fn next_sample(&mut self) -> f32 {
        let settings = &self.settings;
        let rate = self.sample_rate;
        let (kick, envelope) = self.voice.next(settings, rate);
        let (fading, fading_envelope) = self.fading.next(settings, rate);
        let punch = self.punch.next(settings, self.sample.as_ref(), rate);
        let reverse = self
            .reverse
            .next(settings, envelope.max(fading_envelope), rate, self.cut);
        let body = kick + fading;
        let (mut left, past) = if settings.punch_distorted {
            (body + punch, 0.0)
        } else {
            (body, punch)
        };
        let mut right = reverse;
        for stage in &mut self.stages {
            (left, right) = stage.process(left, right);
        }
        let out = (left + right + past) * self.output.next_value();
        out * (1.0 - self.bypass.next_value())
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test signals, counts and times"
    )]

    use cody_dsp::curve::{Curve, Point};
    use cody_dsp::osc;
    use cody_dsp::time::{Note, Transport};

    use super::{CUT_SECONDS, Engine, Settings};
    use crate::i18n::Param;
    use crate::params::Shape;
    use crate::sample::Sample;

    const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    /// A note that strikes a key at a sample.
    const fn strike(at: usize, key: u8, velocity: f32) -> Note {
        Note {
            at,
            key,
            velocity,
            on: true,
        }
    }

    /// A level curve that rises in 0.5 ms, holds and decays, in milliseconds.
    fn level(hold: f32, decay: f32) -> Curve {
        let point = |ms: f32, value: f32| Point {
            seconds: ms / 1_000.0,
            value,
            bend: 0.0,
        };
        Curve::new(0.0, &[point(0.5, 1.0), point(hold, 1.0), point(decay, 0.0)])
    }

    /// A kick that holds its level for a second.
    fn long() -> Curve {
        level(1_000.0, 400.0)
    }

    /// A kick that is over in 10 ms.
    fn short() -> Curve {
        level(0.05, 10.0)
    }

    /// An engine as [`engine`] makes it, with a level curve.
    fn with_level(rate: f32, values: &[(Param, f32)], level: &Curve) -> Engine {
        let mut engine = engine(rate, values);
        engine.set_curve(Shape::Level, level);
        engine
    }

    /// An engine at a rate with the defaults but some values, the distortion off and no punch
    /// unless they say, so the kick is clean and sums linearly.
    fn engine(rate: f32, values: &[(Param, f32)]) -> Engine {
        let mut engine = Engine::new(rate);
        let values = values.to_vec();
        engine.set_params(&move |param| {
            values.iter().find(|(p, _)| *p == param).map_or_else(
                || match param {
                    Param::Stage1 | Param::PunchLevel => 0.0,
                    _ => param.spec().default,
                },
                |(_, value)| *value,
            )
        });
        engine.reset();
        engine
    }

    /// Runs an engine for some seconds in blocks of 64 samples, with notes at times in seconds, at
    /// a tempo; the left channel.
    fn render(engine: &mut Engine, rate: f32, seconds: f32, kicks: &[f32], tempo: f64) -> Vec<f32> {
        let length = (seconds * rate) as usize;
        let mut out = Vec::with_capacity(length);
        let mut left = [0.0; 64];
        let mut right = [0.0; 64];
        let transport = Transport {
            tempo,
            ..Transport::STOPPED
        };
        let mut start = 0;
        while start < length {
            let notes: Vec<Note> = kicks
                .iter()
                .map(|time| (time * rate).round() as usize)
                .filter(|at| (start..start + 64).contains(at))
                .map(|at| strike(at - start, 33, 1.0))
                .collect();
            engine.process(&mut [&mut left, &mut right], &transport, &notes);
            assert_eq!(left, right);
            out.extend_from_slice(&left);
            start += 64;
        }
        out.truncate(length);
        out
    }

    /// The samples from one time to another, in seconds.
    fn part(signal: &[f32], rate: f32, from: f32, to: f32) -> &[f32] {
        let from = ((from * rate) as usize).min(signal.len());
        let to = ((to * rate) as usize).min(signal.len());
        &signal[from..to]
    }

    fn peak(signal: &[f32]) -> f32 {
        signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
    }

    fn rms(signal: &[f32]) -> f32 {
        (signal.iter().map(|x| x * x).sum::<f32>() / signal.len().max(1) as f32).sqrt()
    }

    /// The frequency of a signal by its rising zero crossings, in Hz.
    fn frequency(signal: &[f32], rate: f32) -> f32 {
        let crossings: Vec<usize> = signal
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
            .map(|(index, _)| index)
            .collect();
        let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
        (crossings.len() - 1) as f32 * rate / (last - first) as f32
    }

    #[test]
    fn the_tail_sounds_the_key_and_the_tuning_at_every_rate() {
        for rate in RATES {
            let mut kick = with_level(rate, &[], &long());
            let out = render(&mut kick, rate, 0.9, &[0.0], 120.0);
            // Key 33 is A1, 55 Hz.
            let tail = frequency(part(&out, rate, 0.4, 0.9), rate);
            assert!((tail - 55.0).abs() < 0.2, "{rate}: {tail}");
            // Higher at first, along the curve.
            let start = frequency(part(&out, rate, 0.0, 0.01), rate);
            assert!(start > 200.0, "{rate}: {start}");
            let mut tuned = with_level(rate, &[(Param::Tune, 12.0)], &long());
            let out = render(&mut tuned, rate, 0.9, &[0.0], 120.0);
            let tail = frequency(part(&out, rate, 0.4, 0.9), rate);
            assert!((tail - 110.0).abs() < 0.4, "{rate}: {tail}");
        }
    }

    #[test]
    fn every_wave_plays_in_tune() {
        let rate = 48_000.0;
        let mut tails: Vec<Vec<f32>> = Vec::new();
        let waves = [
            osc::Wave::Sine,
            osc::Wave::Triangle,
            osc::Wave::Saw,
            osc::Wave::Square,
        ];
        for (index, wave) in waves.into_iter().enumerate() {
            let mut kick = with_level(rate, &[(Param::Wave, index as f32)], &long());
            assert_eq!(kick.settings().wave, wave);
            let out = render(&mut kick, rate, 0.9, &[0.0], 120.0);
            let tail = part(&out, rate, 0.4, 0.9).to_vec();
            assert!((frequency(&tail, rate) - 55.0).abs() < 0.3, "{wave:?}");
            assert!(tails.iter().all(|other| other != &tail));
            tails.push(tail);
        }
    }

    #[test]
    fn a_kick_ends_after_its_curve_at_every_rate() {
        for rate in RATES {
            let mut kick = engine(rate, &[]);
            let length = Settings::default().length();
            assert!((length - 0.5505).abs() < 1e-6);
            let out = render(&mut kick, rate, 0.7, &[0.0], 120.0);
            assert!(peak(part(&out, rate, 0.0, 0.3)) > 0.9, "{rate}");
            assert!(peak(part(&out, rate, 0.4, 0.5)) > 0.01, "{rate}");
            assert!(peak(part(&out, rate, 0.552, 0.7)) < 1e-6, "{rate}");
            assert!(!kick.is_sounding());
        }
    }

    #[test]
    fn a_new_kick_cuts_the_one_before_without_a_click() {
        let rate = 48_000.0;
        let steepest = |signal: &[f32]| {
            signal
                .windows(2)
                .fold(0.0_f32, |step, pair| step.max((pair[1] - pair[0]).abs()))
        };
        let mut single = engine(rate, &[]);
        let one = render(&mut single, rate, 0.3, &[0.0], 120.0);
        let mut double = engine(rate, &[]);
        let two = render(&mut double, rate, 0.3, &[0.0, 0.1], 120.0);
        assert!(steepest(&two) <= steepest(&one) * 1.2);
        // The first fades out within the cut: after it, only the second sounds, as a kick alone.
        let after = 0.1 + CUT_SECONDS + 0.001;
        let shifted = part(&one, rate, after - 0.1, 0.2);
        let later = part(&two, rate, after, 0.3);
        for (a, b) in shifted.iter().zip(later) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn velocity_lowers_the_level_by_its_share() {
        let rate = 48_000.0;
        for (share, level) in [(1.0, 0.5), (0.0, 1.0), (0.5, 0.75)] {
            let mut kick = engine(rate, &[(Param::Velocity, share)]);
            let mut left = vec![0.0; 9_600];
            let mut right = vec![0.0; 9_600];
            kick.process(
                &mut [&mut left, &mut right],
                &Transport::STOPPED,
                &[strike(0, 33, 0.5)],
            );
            assert!(
                (peak(&left) - level).abs() < 0.01,
                "{share}: {}",
                peak(&left)
            );
        }
    }

    #[test]
    fn the_punch_clicks_or_hisses_and_fades() {
        let rate = 96_000.0;
        let mut plain = engine(rate, &[]);
        let kick = render(&mut plain, rate, 0.05, &[0.0], 120.0);
        for (kind, sounds) in [(0.0, true), (1.0, true), (2.0, false)] {
            let mut punched = engine(
                rate,
                &[
                    (Param::Punch, kind),
                    (Param::PunchLevel, 1.0),
                    (Param::PunchDecay, 10.0),
                ],
            );
            let out = render(&mut punched, rate, 0.05, &[0.0], 120.0);
            let punch: Vec<f32> = out.iter().zip(&kick).map(|(a, b)| a - b).collect();
            assert_eq!(peak(part(&punch, rate, 0.0, 0.01)) > 0.01, sounds, "{kind}");
            assert!(peak(part(&punch, rate, 0.0101, 0.05)) < 1e-6, "{kind}");
        }
        // Through the distortion or past it.
        let values = |distorted: f32| {
            [
                (Param::Stage1, 1.0),
                (Param::PunchLevel, 1.0),
                (Param::PunchDistorted, distorted),
            ]
        };
        let mut past = engine(rate, &values(0.0));
        let mut through = engine(rate, &values(1.0));
        let a = render(&mut past, rate, 0.02, &[0.0], 120.0);
        let b = render(&mut through, rate, 0.02, &[0.0], 120.0);
        assert!(a.iter().zip(&b).any(|(a, b)| (a - b).abs() > 0.01));
    }

    #[test]
    fn a_sample_plays_at_its_own_rate_at_every_rate() {
        // 10 ms at 48 kHz, at half the level.
        let sample = Sample::new(vec![0.5; 480], 48_000.0);
        for rate in RATES {
            let mut plain = engine(rate, &[]);
            let kick = render(&mut plain, rate, 0.03, &[0.0], 120.0);
            let values = [(Param::Punch, 2.0), (Param::PunchLevel, 0.8)];
            let mut sampled = engine(rate, &values);
            assert_eq!(sampled.swap_sample(Some(sample.clone())), None);
            assert_eq!(sampled.sample(), Some(&sample));
            let out = render(&mut sampled, rate, 0.03, &[0.0], 120.0);
            let punch: Vec<f32> = out.iter().zip(&kick).map(|(a, b)| a - b).collect();
            // At the punch's level, neither the punch's decay nor its tone shape it.
            let body = part(&punch, rate, 0.0, 0.0099);
            assert!(body.iter().all(|x| (x - 0.4).abs() < 1e-4), "{rate}");
            assert!(peak(part(&punch, rate, 0.0101, 0.03)) < 1e-6, "{rate}");
            // A new sample stops the one that plays, and the old one comes back.
            let mut swapped = engine(rate, &values);
            swapped.swap_sample(Some(sample.clone()));
            let start = render(&mut swapped, rate, 0.002, &[0.0], 120.0);
            assert!(
                start
                    .iter()
                    .zip(&kick)
                    .all(|(a, b)| (a - b - 0.4).abs() < 1e-4)
            );
            assert_eq!(swapped.swap_sample(None), Some(sample.clone()));
            assert_eq!(swapped.sample(), None);
            // render runs whole blocks of 64 samples.
            let done = start.len().div_ceil(64) * 64;
            let rest = render(&mut swapped, rate, 0.01, &[], 120.0);
            let kick_rest = &kick[done..done + rest.len()];
            assert!(
                rest.iter()
                    .zip(kick_rest)
                    .all(|(a, b)| (a - b).abs() < 1e-6)
            );
        }
    }

    /// The reverse bass alone: the kick with it minus the kick without, as everything sums
    /// linearly without distortion.
    fn reverse_bass(
        rate: f32,
        (values, level): (&[(Param, f32)], &Curve),
        kicks: &[f32],
        tempo: f64,
    ) -> Vec<f32> {
        let mut without = with_level(rate, values, level);
        let mut values = values.to_vec();
        values.push((Param::Reverse, 1.0));
        let mut with = with_level(rate, &values, level);
        let a = render(&mut with, rate, 1.0, kicks, tempo);
        let b = render(&mut without, rate, 1.0, kicks, tempo);
        a.iter().zip(&b).map(|(a, b)| a - b).collect()
    }

    #[test]
    fn the_reverse_bass_swells_into_the_next_beat_at_every_rate() {
        for rate in RATES {
            for (tempo, beat) in [(120.0, 0.5), (150.0, 0.4)] {
                let swell = reverse_bass(rate, (&[], &short()), &[0.0], tempo);
                let start = beat / 2.0;
                assert!(
                    peak(part(&swell, rate, 0.0, start - 0.001)) < 1e-6,
                    "{rate}"
                );
                let early = rms(part(&swell, rate, start, start + 0.05));
                let late = rms(part(&swell, rate, beat - 0.05, beat));
                assert!(late > 0.3 && late > early * 2.0, "{rate}: {early} {late}");
                let end = beat + CUT_SECONDS + 0.001;
                assert!(peak(part(&swell, rate, end, 1.0)) < 1e-6, "{rate}");
            }
        }
        // Shorter, and lower.
        let rate = 48_000.0;
        let values = [(Param::ReverseLength, 0.25), (Param::ReversePitch, -12.0)];
        let swell = reverse_bass(rate, (&values, &short()), &[0.0], 120.0);
        assert!(peak(part(&swell, rate, 0.0, 0.37)) < 1e-6);
        let tail = frequency(part(&swell, rate, 0.38, 0.5), rate);
        assert!((tail - 27.5).abs() < 1.0, "{tail}");
    }

    #[test]
    fn the_kick_ducks_the_reverse_bass_and_cuts_it() {
        let rate = 48_000.0;
        let free = [(Param::ReverseDuck, 0.0)];
        let ducked = [(Param::ReverseDuck, 1.0)];
        let free = reverse_bass(rate, (&free, &long()), &[0.0], 120.0);
        let ducked = reverse_bass(rate, (&ducked, &long()), &[0.0], 120.0);
        let (free, ducked) = (
            rms(part(&free, rate, 0.25, 0.5)),
            rms(part(&ducked, rate, 0.25, 0.5)),
        );
        assert!(free > 0.1 && ducked < free * 0.1, "{free} {ducked}");
        // A kick before the beat cuts the swell, and the next one begins a beat after it.
        let swell = reverse_bass(rate, (&[], &short()), &[0.0, 0.4], 120.0);
        assert!(peak(part(&swell, rate, 0.3, 0.4)) > 0.1);
        assert!(peak(part(&swell, rate, 0.4 + CUT_SECONDS + 0.001, 0.65)) < 1e-6);
        assert!(peak(part(&swell, rate, 0.66, 0.9)) > 0.1);
    }

    #[test]
    fn switching_the_reverse_bass_off_fades_it() {
        let rate = 48_000.0;
        let values = |reverse: f32| {
            move |param: Param| match param {
                Param::Stage1 | Param::PunchLevel => 0.0,
                Param::Reverse => reverse,
                _ => param.spec().default,
            }
        };
        let mut kick = Engine::new(rate);
        kick.set_curve(Shape::Level, &short());
        kick.set_params(&values(1.0));
        kick.reset();
        let swelling = render(&mut kick, rate, 0.4, &[0.0], 120.0);
        assert!(peak(part(&swelling, rate, 0.3, 0.4)) > 0.1);
        kick.set_params(&values(0.0));
        assert_eq!(kick.settings().curve(Shape::Level), &short());
        let after = render(&mut kick, rate, 0.2, &[], 120.0);
        assert!(peak(part(&after, rate, 0.005, 0.2)) < 1e-6);
        assert!(!kick.is_sounding());
    }

    #[test]
    fn the_stages_of_the_distortion_shape_the_kick() {
        let rate = 48_000.0;
        let mut clean = engine(rate, &[]);
        let mut one = engine(rate, &[(Param::Stage1, 1.0)]);
        let all: Vec<(Param, f32)> = Param::STAGES
            .iter()
            .flat_map(|[on, drive, ..]| [(*on, 1.0), (*drive, 30.0)])
            .collect();
        let mut four = engine(rate, &all);
        let clean = render(&mut clean, rate, 0.3, &[0.0], 120.0);
        let one = render(&mut one, rate, 0.3, &[0.0], 120.0);
        let four = render(&mut four, rate, 0.3, &[0.0], 120.0);
        assert!(clean.iter().zip(&one).any(|(a, b)| (a - b).abs() > 0.05));
        assert!(one.iter().zip(&four).any(|(a, b)| (a - b).abs() > 0.05));
        assert!(four.iter().all(|x| x.is_finite() && x.abs() < 1.5));
        // Hard distortion squares the tail: its level stays near its peak.
        let tail = part(&four, rate, 0.1, 0.2);
        assert!(rms(tail) > 0.7 * peak(tail));
    }

    #[test]
    fn output_and_bypass_set_the_level() {
        let rate = 48_000.0;
        let mut quiet = engine(rate, &[(Param::Output, -6.0)]);
        let out = render(&mut quiet, rate, 0.2, &[0.0], 120.0);
        assert!((peak(&out) - 0.501).abs() < 0.01);
        let mut silent = engine(rate, &[(Param::Bypass, 1.0)]);
        let out = render(&mut silent, rate, 0.2, &[0.0], 120.0);
        assert!(peak(&out) < 1e-9);
    }

    #[test]
    fn notes_after_the_block_note_offs_and_resets() {
        let rate = 48_000.0;
        let mut kick = engine(rate, &[]);
        let mut left = [0.0; 32];
        let mut right = [0.0; 16];
        let off = Note {
            on: false,
            ..strike(0, 33, 1.0)
        };
        kick.process(
            &mut [&mut left, &mut right],
            &Transport::STOPPED,
            &[off, strike(3, 33, 0.0), strike(40, 33, 1.0)],
        );
        // Nothing yet: the kick strikes at the block's end.
        assert!(peak(&left) < 1e-9);
        assert!(kick.is_sounding());
        kick.process(&mut [&mut left, &mut right], &Transport::STOPPED, &[]);
        assert!(peak(&left) > 1e-4);
        // The shorter channel takes what fits.
        assert_eq!(left[..16], right);
        kick.reset();
        assert!(!kick.is_sounding());
        kick.process(&mut [&mut left], &Transport::STOPPED, &[]);
        assert!(peak(&left) < 1e-9);
        // No channels, nothing to do.
        kick.process(&mut [], &Transport::STOPPED, &[strike(0, 33, 1.0)]);
        assert!(!kick.is_sounding());
    }

    #[test]
    fn odd_values_are_safe() {
        let rate = 48_000.0;
        let mut kick = Engine::new(rate);
        kick.set_params(&|_| f32::NAN);
        assert_eq!(*kick.settings(), Settings::default());
        // Curves beyond their specs are clamped, too few points give the default.
        let wild = Curve::new(
            f32::NAN,
            &[Point {
                seconds: 1e9,
                value: 1e9,
                bend: f32::NAN,
            }],
        );
        kick.set_curve(Shape::Pitch, &wild);
        let pitch = kick.settings().curve(Shape::Pitch);
        assert!(pitch.points().iter().all(|point| point.seconds <= 2.0));
        assert!((pitch.start + 12.0).abs() < 1e-6);
        kick.set_curve(Shape::Level, &wild);
        assert_eq!(
            kick.settings().curve(Shape::Level),
            &Shape::Level.spec().default_curve()
        );
        for tempo in [f64::NAN, 1e9, -3.0] {
            let mut kick = engine(rate, &[(Param::Reverse, 1.0)]);
            let out = render(&mut kick, rate, 1.0, &[0.0], tempo);
            assert!(out.iter().all(|x| x.is_finite()));
        }
        assert!(format!("{kick:?}").contains("Engine"));
    }
}
