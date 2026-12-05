//! Cody Cut's engine: records the input, and while the host's transport runs, plays the cuts of
//! the plan of each phrase from that recording, in the host's tempo, without latency.
//!
//! Each cut plays in a voice of its own, which fades in over the fade time, and fades out while
//! the next cut fades in, so the edges of the cuts don't click. A voice reads the recording at the
//! place its cut gives, forwards, backwards, faster or slower, through its crusher and filter.
//! Three notes play the cutter live: C1 cuts while held, even with the cutting switched off, D1
//! rolls the step where it was struck, and E1 plays the cuts that start backwards.
//!
//! An onset detector (`cody_dsp::onset`) listens to the input and remembers where its transients
//! began. With snapping on, a cut begins on the transient nearest to the place the plan gives it,
//! within the snap range: a hit a few milliseconds off the grid plays from its attack, not from just
//! before or into it. It never moves a cut to what hasn't come in yet.
//!
//! ```
//! use cody_cut_core::engine::Engine;
//! use cody_dsp::time::Transport;
//!
//! let mut engine = Engine::new(48_000.0);
//! engine.set_params(&|param| param.spec().default);
//! let mut left = vec![0.25; 512];
//! let mut right = vec![0.25; 512];
//! let mut channels = [left.as_mut_slice(), right.as_mut_slice()];
//! engine.process(&mut channels, &Transport::playing(174.0, 0.0, 4.0), &[]);
//! ```

use cody_dsp::filter::Pass;
use cody_dsp::gain::{Ramp, db_to_gain, ramp_samples};
use cody_dsp::onset::{Detector, THRESHOLD};
use cody_dsp::record::Recorder;
use cody_dsp::smooth::Smoother;
use cody_dsp::time::{Note, Transport};

use crate::i18n::Param;
use crate::plan::{Cut, Filter, Kind, Plan, Settings};

/// How long the recording is, in seconds: two bars of 4/4 down to 48 beats per minute. Cuts that
/// would reach further back play as the input comes in.
pub const RECORD_SECONDS: f32 = 10.0;

/// The voices that play cuts at once: the current one and those still fading out.
pub const VOICES: usize = 3;

/// The onsets remembered: more than the recording holds, as they come at most every 30 ms.
pub const ONSETS: usize = 512;

/// The key that cuts while it is held, even with the cutting switched off: C1.
pub const CUT_KEY: u8 = 36;
/// The key that rolls the step where it was struck while it is held: D1.
pub const ROLL_KEY: u8 = 38;
/// The key that plays the cuts that start while it is held backwards: E1.
pub const REVERSE_KEY: u8 = 40;

/// What the voices play.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Playing {
    /// A cut of a plan, by the plan's count and the cut's index; or, where the plan has no cut,
    /// which a plan that fills its phrase never has, the input as it comes in.
    Plan(u64, Option<usize>),
    /// A cut of the roll of the roll key.
    Roll(i64),
}

/// A voice: a cut, in beats of the song, and its fades, crusher and filter.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Voice {
    /// The cut it plays, snapped to a transient, and the cut of the plan, before that.
    cut: Cut,
    planned: Cut,
    active: bool,
    /// Samples since it started.
    age: f32,
    /// The samples of its fade in and its fade out.
    fade: f32,
    /// Whether it fades in; not when the cutting starts, as then the input fades into the cuts.
    fades_in: bool,
    /// The age at which it starts to fade out.
    release_at: f32,
    filter: Option<[Pass; 2]>,
    crush_phase: f32,
    held: (f32, f32),
}

impl Voice {
    const SILENT: Self = Self {
        cut: Cut::straight(0.0, 0.0),
        planned: Cut::straight(0.0, 0.0),
        active: false,
        age: 0.0,
        fade: 1.0,
        fades_in: true,
        release_at: 0.0,
        filter: None,
        crush_phase: 1.0,
        held: (0.0, 0.0),
    };

    /// The gain of its fades now, 0 once it has faded out.
    fn gain(&self) -> f32 {
        let fade_in = if self.fades_in {
            (self.age / self.fade).min(1.0)
        } else {
            1.0
        };
        let fade_out = 1.0 - ((self.age - self.release_at) / self.fade).max(0.0);
        fade_in * fade_out.max(0.0)
    }
}

/// The parameters that the engine reads beside the plan's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Levels {
    output: f32,
    bypass: bool,
    mix: f32,
    cutting: bool,
    fade_seconds: f32,
    snap: bool,
    snap_seconds: f32,
    crush_bits: f32,
    crush_rate: f32,
}

/// What the notes hold.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Keys {
    cut: bool,
    reverse: bool,
    /// Whether the roll key is held.
    roll: bool,
    /// Where the roll started, in beats, and the place it repeats, once the transport runs.
    roll_at: Option<(f64, f64)>,
}

/// The engine.
#[derive(Debug, Clone)]
pub struct Engine {
    sample_rate: f32,
    recorder: Recorder,
    detector: Detector,
    /// Where the last onsets began in the recording, in a ring, and the slot of the next.
    onsets: [f64; ONSETS],
    onset_slot: usize,
    plan: Plan,
    planned: Option<(i64, Settings)>,
    /// The plans made so far, which tells a new plan from the last.
    plans: u64,
    values: [f32; Param::ALL.len()],
    levels: Levels,
    voices: [Voice; VOICES],
    playing: Option<Playing>,
    /// The place in the recording where the transport started running.
    since: Option<f64>,
    /// Whether the output was the input alone before this sample.
    dry: bool,
    keys: Keys,
    /// From the input, 0, to the cuts, 1.
    wet: Ramp,
    mix: Smoother,
    output: Ramp,
    bypass: Ramp,
}

impl Engine {
    /// An engine at a sample rate in Hz, at the parameters' defaults. Allocates the recording and
    /// the plan, so make it outside the audio thread.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let ramp = ramp_samples(sample_rate);
        let mut mix = Smoother::new(1.0);
        mix.set_time(cody_dsp::SMOOTH_SECONDS, sample_rate);
        let mut engine = Self {
            sample_rate,
            recorder: Recorder::new(cody_dsp::capacity(cody_dsp::samples(
                RECORD_SECONDS,
                sample_rate,
            ))),
            detector: Detector::new(sample_rate),
            onsets: [f64::NEG_INFINITY; ONSETS],
            onset_slot: 0,
            plan: Plan::new(),
            planned: None,
            plans: 0,
            values: Param::ALL.map(|param| param.spec().default),
            levels: Levels {
                output: 1.0,
                bypass: false,
                mix: 1.0,
                cutting: true,
                fade_seconds: 0.003,
                snap: true,
                snap_seconds: 0.02,
                crush_bits: 6.0,
                crush_rate: 8_000.0,
            },
            voices: [Voice::SILENT; VOICES],
            playing: None,
            since: None,
            dry: true,
            keys: Keys::default(),
            wet: Ramp::new(0.0, ramp),
            mix,
            output: Ramp::new(1.0, ramp),
            bypass: Ramp::new(0.0, ramp),
        };
        engine.set_params(&|param| param.spec().default);
        engine.reset();
        engine
    }

    /// Sets the parameters' values, which are clamped to their ranges; levels and the mix move
    /// smoothly, the plan changes from the next sample.
    pub fn set_params(&mut self, value: &dyn Fn(Param) -> f32) {
        for (slot, param) in self.values.iter_mut().zip(Param::ALL) {
            *slot = param.spec().clamp(value(param));
        }
        let get = |param: Param| self.values.get(param.index()).copied().unwrap_or(0.0);
        self.levels = Levels {
            output: db_to_gain(get(Param::Output)),
            bypass: get(Param::Bypass) >= 0.5,
            mix: get(Param::Mix),
            cutting: get(Param::Cutting) >= 0.5,
            fade_seconds: get(Param::Fade) / 1_000.0,
            snap: get(Param::Snap) >= 0.5,
            snap_seconds: get(Param::SnapRange) / 1_000.0,
            crush_bits: get(Param::CrushBits),
            crush_rate: get(Param::CrushRate),
        };
        // From 4.4 at no sensitivity over SuperFlux's 1.1 at half to 0.275 at full.
        let sensitivity = get(Param::Sensitivity);
        self.detector
            .set_threshold(THRESHOLD * 4.0_f32.powf(1.0 - 2.0 * sensitivity));
        self.output.set_target(self.levels.output);
        self.bypass
            .set_target(if self.levels.bypass { 1.0 } else { 0.0 });
        self.mix.set_target(self.levels.mix);
    }

    /// Forgets the recording, the voices and the held notes, e.g. when the host starts playback
    /// anew; the levels jump to their targets.
    pub fn reset(&mut self) {
        self.recorder.clear();
        self.detector.reset();
        self.onsets = [f64::NEG_INFINITY; ONSETS];
        self.onset_slot = 0;
        self.voices = [Voice::SILENT; VOICES];
        self.playing = None;
        self.planned = None;
        self.since = None;
        self.keys = Keys::default();
        self.wet.set_target(0.0);
        self.wet.finish();
        self.mix.snap();
        self.output.finish();
        self.bypass.finish();
    }

    /// The plan of the phrase that plays, in steps of the grid, and its number; for the window.
    #[must_use]
    pub fn plan(&self) -> (&Plan, Option<i64>) {
        (&self.plan, self.planned.map(|(phrase, _)| phrase))
    }

    /// The settings of the plan in bars of a length in beats.
    fn settings(&self, bar_beats: f64) -> Settings {
        Settings::from_params(
            &|param| self.values.get(param.index()).copied().unwrap_or(0.0),
            bar_beats,
        )
    }

    /// Processes a block of two channels in place, with where the transport stood at its start
    /// and the notes within it, in the order they come. Doesn't allocate.
    pub fn process(&mut self, channels: &mut [&mut [f32]], transport: &Transport, notes: &[Note]) {
        let [left, right, ..] = channels else {
            return;
        };
        let settings = self.settings(transport.bar_beats);
        let samples_per_beat = 1.0 / transport.beats_per_sample(self.sample_rate);
        let mut notes = notes.iter().peekable();
        for (index, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let beats = transport.beats_at(index, self.sample_rate);
            while let Some(note) = notes.next_if(|note| note.at <= index) {
                self.key(note);
            }
            let dry = (*l, *r);
            self.recorder.push(dry.0, dry.1);
            if let Some(age) = self.detector.push(f32::midpoint(dry.0, dry.1)) {
                self.onset(self.recorder.newest() - f64::from(age * self.sample_rate));
            }
            match beats {
                Some(_) if self.since.is_none() => self.since = Some(self.recorder.newest()),
                None => self.since = None,
                Some(_) => {}
            }
            let cutting = self.levels.cutting || self.keys.cut || self.keys.roll;
            let on = cutting && beats.is_some();
            self.dry = self.wet.value() <= 0.0;
            self.wet.set_target(if on { 1.0 } else { 0.0 });
            let wet_share = self.wet.next_value();
            let cut = match beats {
                Some(beats) if on || wet_share > 0.0 => {
                    self.follow(beats, &settings, transport.bar_beats, samples_per_beat);
                    self.voices(beats, samples_per_beat)
                }
                _ => {
                    self.release_all();
                    self.playing = None;
                    dry
                }
            };
            let share = wet_share * self.mix.next_value();
            let output = self.output.next_value();
            let bypass = self.bypass.next_value();
            let mixed = |dry: f32, cut: f32| {
                let processed = (dry + (cut - dry) * share) * output;
                processed + (dry - processed) * bypass
            };
            *l = mixed(dry.0, cut.0);
            *r = mixed(dry.1, cut.1);
        }
    }

    /// Remembers where an onset began in the recording.
    fn onset(&mut self, position: f64) {
        for slot in self.onsets.iter_mut().skip(self.onset_slot).take(1) {
            *slot = position;
        }
        self.onset_slot = (self.onset_slot + 1) % ONSETS;
    }

    /// The cut moved to begin on the transient nearest to its source, within the snap range, if
    /// snapping is on and one lies there: never to what hasn't come in while it plays. Cuts that
    /// play the input as it comes stay.
    fn snap(&self, cut: Cut, beats: f64, samples_per_beat: f64) -> Cut {
        if !self.levels.snap || cut.kind == Kind::Straight {
            return cut;
        }
        // Where the source lies in the recording, which holds the input up to now, `beats`.
        let source = self.recorder.newest() - (beats - cut.source) * samples_per_beat;
        // How far behind the input the cut reads, at its ends, where it reads closest.
        let behind = |elapsed: f64| cut.start + elapsed - cut.read_at(elapsed);
        let latest = behind(0.0).min(behind(cut.length)) * samples_per_beat;
        let range = f64::from(self.levels.snap_seconds * self.sample_rate);
        self.onsets
            .iter()
            .map(|onset| onset - source)
            .filter(|offset| (-range..=range.min(latest)).contains(offset))
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .map_or(cut, |offset| Cut {
                source: cut.source + offset / samples_per_beat,
                ..cut
            })
    }

    /// Takes a note: the keys of the cutting, the roll and reverse.
    fn key(&mut self, note: &Note) {
        match note.key {
            CUT_KEY => self.keys.cut = note.on,
            REVERSE_KEY => self.keys.reverse = note.on,
            ROLL_KEY => {
                self.keys.roll = note.on;
                self.keys.roll_at = None;
            }
            _ => {}
        }
    }

    /// Plans the phrase at a time in beats if needed, and starts a voice for the cut that plays
    /// there when it changed.
    fn follow(&mut self, beats: f64, settings: &Settings, bar_beats: f64, samples_per_beat: f64) {
        let step_beats = bar_beats / f64::from(settings.steps_per_bar.max(1));
        let phrase_beats = step_beats * f64::from(settings.steps());
        let phrase_float = (beats / phrase_beats).floor();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "phrases of a song, far below 2^63"
        )]
        let phrase = phrase_float as i64;
        if self.planned != Some((phrase, *settings)) {
            self.plan.make(settings, phrase);
            self.planned = Some((phrase, *settings));
            self.plans += 1;
        }
        let phrase_start = phrase_float * phrase_beats;
        let step = (beats - phrase_start) / step_beats;
        if self.keys.roll {
            // The roll repeats the step where the key was struck, fitted to what has come in.
            let (from, source) = *self.keys.roll_at.get_or_insert_with(|| {
                let place = (beats / step_beats).floor() * step_beats;
                (beats, place)
            });
            let piece = step_beats / f64::from(settings.roll_speed.max(1));
            let k = ((beats - from) / piece).floor();
            #[expect(clippy::cast_possible_truncation, reason = "cuts of a held key")]
            let playing = Playing::Roll(k as i64);
            if self.playing != Some(playing) {
                let cut = Cut {
                    start: from + k * piece,
                    length: piece,
                    source,
                    kind: Kind::Roll,
                    effects: crate::plan::Effects::NONE,
                };
                let cut = cut.fit(bar_beats);
                let snapped = self.snap(cut, beats, samples_per_beat);
                self.start(snapped, cut, playing, samples_per_beat);
            }
            return;
        }
        let index = self.plan.at(step);
        let playing = Playing::Plan(self.plans, index);
        if self.playing == Some(playing) {
            return;
        }
        let cut = index.and_then(|index| self.plan.cuts().get(index)).map_or(
            Cut::straight(beats, phrase_start + phrase_beats - beats),
            |cut| {
                let mut cut = cut.scaled(step_beats, phrase_start);
                cut.effects.reverse |= self.keys.reverse;
                cut.fit(bar_beats)
            },
        );
        // A new plan may have the same cut there: it plays on.
        let same = self
            .voices
            .iter()
            .any(|voice| voice.active && voice.release_at.is_infinite() && voice.planned == cut);
        if same {
            self.playing = Some(playing);
        } else {
            let snapped = self.snap(cut, beats, samples_per_beat);
            self.start(snapped, cut, playing, samples_per_beat);
        }
    }

    /// Starts a voice for a cut, in beats, snapped from the cut of the plan, and fades out the
    /// others while it fades in.
    fn start(&mut self, cut: Cut, planned: Cut, playing: Playing, samples_per_beat: f64) {
        #[expect(clippy::cast_possible_truncation, reason = "samples of a cut")]
        let length = (cut.length * samples_per_beat) as f32;
        // At most half the cut, so its fades never overlap.
        let fade = (self.levels.fade_seconds * self.sample_rate)
            .min(length * 0.5)
            .max(1.0);
        for voice in &mut self.voices {
            if voice.release_at > voice.age {
                // The crossfade: out as the new voice comes in.
                voice.release_at = voice.age;
                voice.fade = fade;
            }
        }
        self.playing = Some(playing);
        // A free voice, or the quietest.
        let slot = self
            .voices
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let gain = |voice: &Voice| if voice.active { voice.gain() } else { -1.0 };
                gain(a).total_cmp(&gain(b))
            })
            .map_or(0, |(slot, _)| slot);
        let sample_rate = self.sample_rate;
        let filter = match cut.effects.filter {
            Filter::Off => None,
            Filter::LowPass(cutoff) => Some([Pass::lowpass(cutoff, sample_rate); 2]),
            Filter::HighPass(cutoff) => Some([Pass::highpass(cutoff, sample_rate); 2]),
        };
        // The slot is always there: it is one of the voices.
        for voice in self.voices.iter_mut().skip(slot).take(1) {
            *voice = Voice {
                cut,
                planned,
                active: true,
                age: 0.0,
                fade,
                fades_in: !self.dry,
                release_at: if cut.effects.gate < 1.0 {
                    cut.effects.gate * length
                } else {
                    f32::INFINITY
                },
                filter,
                crush_phase: 1.0,
                held: (0.0, 0.0),
            };
        }
    }

    /// Fades out every voice from now.
    fn release_all(&mut self) {
        for voice in &mut self.voices {
            voice.release_at = voice.release_at.min(voice.age);
        }
    }

    /// The sum of the voices at a time in beats.
    fn voices(&mut self, beats: f64, samples_per_beat: f64) -> (f32, f32) {
        let crush_step = self.levels.crush_rate / self.sample_rate;
        let levels = (self.levels.crush_bits - 1.0).exp2();
        let newest = self.recorder.newest();
        let oldest = self.since.unwrap_or(newest).max(self.recorder.oldest());
        let mut sum = (0.0, 0.0);
        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            let cut = voice.cut;
            let elapsed = beats - cut.start;
            let delay = (beats - cut.read_at(elapsed)).max(0.0) * samples_per_beat;
            let mut position = newest - delay;
            // What came in before the transport started, or is no longer held, plays as it
            // comes in.
            if position < oldest {
                position = newest;
            }
            let (mut l, mut r) = self.recorder.read(position);
            if cut.effects.crush {
                voice.crush_phase += crush_step;
                if voice.crush_phase >= 1.0 {
                    voice.crush_phase -= voice.crush_phase.floor();
                    voice.held = ((l * levels).round() / levels, (r * levels).round() / levels);
                }
                (l, r) = voice.held;
            }
            if let Some([left, right]) = &mut voice.filter {
                l = left.process(l);
                r = right.process(r);
            }
            let gain = voice.gain();
            sum.0 += l * gain;
            sum.1 += r * gain;
            voice.age += 1.0;
            if voice.age > voice.release_at + voice.fade {
                voice.active = false;
            }
        }
        sum
    }
}

#[cfg(test)]
#[expect(
    clippy::match_same_arms,
    reason = "the tests list the parameters they set by what they do"
)]
mod tests {
    use cody_dsp::time::{Note, Transport};

    use super::{CUT_KEY, Engine, RECORD_SECONDS, REVERSE_KEY, ROLL_KEY};
    use crate::i18n::Param;
    use crate::plan::{Cut, Effects, Kind};

    const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    /// A ramp from 0 upwards, one step per sample, scaled: each sample tells where it came from.
    fn ramp(from: usize, count: usize, scale: f32) -> Vec<f32> {
        #[expect(clippy::cast_precision_loss, reason = "positions below 2^24")]
        (from..from + count).map(|i| i as f32 * scale).collect()
    }

    /// Runs the engine over a signal in blocks, with the transport playing from beat 0.
    fn run(
        engine: &mut Engine,
        signal: &[f32],
        rate: f32,
        tempo: f64,
        block: usize,
        notes: &[(usize, u8, bool)],
    ) -> Vec<f32> {
        let mut out = Vec::with_capacity(signal.len());
        let per_sample = tempo / 60.0 / f64::from(rate);
        for (number, chunk) in signal.chunks(block).enumerate() {
            let first = number * block;
            let mut left = chunk.to_vec();
            let mut right = chunk.to_vec();
            #[expect(clippy::cast_precision_loss, reason = "positions below 2^52")]
            let transport = Transport::playing(tempo, first as f64 * per_sample, 4.0);
            let within: Vec<Note> = notes
                .iter()
                .filter(|(at, ..)| (first..first + chunk.len()).contains(at))
                .map(|(at, key, on)| Note {
                    at: at - first,
                    key: *key,
                    velocity: 1.0,
                    on: *on,
                })
                .collect();
            engine.process(
                &mut [left.as_mut_slice(), right.as_mut_slice()],
                &transport,
                &within,
            );
            assert_eq!(left, right);
            out.extend(left);
        }
        out
    }

    fn engine(rate: f32, change: impl Fn(Param) -> Option<f32>) -> Engine {
        let mut engine = Engine::new(rate);
        engine.set_params(&|param| change(param).unwrap_or(param.spec().default));
        engine.reset();
        engine
    }

    #[test]
    fn without_cuts_the_input_passes_unchanged() {
        for rate in RATES {
            let mut engine = engine(rate, |param| match param {
                Param::Density | Param::RollChance => Some(0.0),
                _ => None,
            });
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a rate"
            )]
            let count = rate as usize;
            let signal = ramp(0, count, 1e-6);
            let out = run(&mut engine, &signal, rate, 174.0, 301, &[]);
            for (i, (x, y)) in signal.iter().zip(&out).enumerate() {
                assert!((x - y).abs() < 1e-6, "{rate} Hz, sample {i}: {x} → {y}");
            }
        }
    }

    #[test]
    fn cuts_play_from_the_places_of_the_plan_at_every_rate() {
        // A slow ramp: each sample's value says the time it came in, in seconds.
        for rate in RATES {
            let mut engine = engine(rate, |param| match param {
                Param::Density => Some(1.0),
                Param::RollChance | Param::Reverse | Param::Pitch => Some(0.0),
                Param::TapeStop | Param::Gate | Param::Crush | Param::Filter => Some(0.0),
                Param::Chaos => Some(1.0),
                _ => None,
            });
            let tempo = 120.0;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a rate"
            )]
            let count = (rate * 8.0) as usize;
            let signal = ramp(0, count, 1.0 / rate);
            let out = run(&mut engine, &signal, rate, tempo, 512, &[]);
            // The second phrase, from 4 s to 8 s at 120 bpm: in the middle of each cut, where no
            // fade is, it plays the place the plan says, an eighth of a second per step.
            let (plan, phrase) = engine.plan();
            assert_eq!(phrase, Some(1));
            let mut cut_found = false;
            let step_seconds = 0.125;
            let phrase_start = 4.0;
            for cut in plan.cuts() {
                let middle = phrase_start + (cut.start + cut.length * 0.5) * step_seconds;
                let source = phrase_start + (cut.source + cut.length * 0.5) * step_seconds;
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a sample"
                )]
                let at = (middle * f64::from(rate)) as usize;
                let heard = f64::from(out[at]);
                assert!(
                    (heard - source).abs() < 2e-3,
                    "{rate} Hz: cut {cut:?} plays {heard} s, not {source} s"
                );
                cut_found |= cut.kind != Kind::Straight;
            }
            assert!(cut_found);
        }
    }

    #[test]
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "times and counts of samples"
    )]
    fn cuts_begin_on_the_transients_near_their_places() {
        // Hits 6 ms after each step of 1/8 s, in both channels; the right one also holds a slow
        // ramp, so the difference of the channels says where the cuts read, in seconds.
        const LATE: f64 = 0.006;
        for (rate, snap) in [(44_100.0, 1.0), (96_000.0, 1.0), (48_000.0, 0.0)] {
            let mut engine = engine(rate, |param| match param {
                Param::Density | Param::Chaos => Some(1.0),
                Param::Snap => Some(snap),
                Param::Phrase => Some(0.0),
                Param::RollChance | Param::Reverse | Param::Pitch => Some(0.0),
                Param::TapeStop | Param::Gate | Param::Crush | Param::Filter => Some(0.0),
                _ => None,
            });
            let step = 0.125;
            let hit = |t: f64| {
                let since = (t - LATE).rem_euclid(step);
                let partials = [(220.0, 0.3), (1_130.0, 1.7), (3_570.0, 0.9), (7_900.0, 2.4)];
                let sound: f64 = partials
                    .iter()
                    .map(|(hz, phase)| (core::f64::consts::TAU * hz * since + phase).sin())
                    .sum();
                if t < LATE {
                    0.0
                } else {
                    0.2 * sound * (-since / 0.02).exp()
                }
            };
            let per_sample = 120.0 / 60.0 / f64::from(rate);
            let block = 256;
            let mut heard = Vec::new();
            for number in 0..(6.0 * f64::from(rate)) as usize / block {
                let first = number * block;
                let times: Vec<f64> = (first..first + block)
                    .map(|n| n as f64 / f64::from(rate))
                    .collect();
                let mut left: Vec<f32> = times.iter().map(|t| hit(*t) as f32).collect();
                let mut right: Vec<f32> = times
                    .iter()
                    .zip(&left)
                    .map(|(t, x)| x + (t / 10.0) as f32)
                    .collect();
                let transport = Transport::playing(120.0, first as f64 * per_sample, 4.0);
                engine.process(
                    &mut [left.as_mut_slice(), right.as_mut_slice()],
                    &transport,
                    &[],
                );
                heard.extend(
                    left.iter()
                        .zip(&right)
                        .map(|(l, r)| f64::from(r - l) * 10.0),
                );
            }
            // The third bar, from 4 s on: in the middle of each cut, it reads 6 ms after the place
            // of the plan where the hit lies within reach, snapped, else at the place itself.
            let (plan, phrase) = engine.plan();
            assert_eq!(phrase, Some(2));
            let mut snapped = 0;
            for cut in plan.cuts().iter().filter(|cut| cut.kind != Kind::Straight) {
                let middle = 4.0 + (cut.start + cut.length * 0.5) * step;
                let place = 4.0 + (cut.source + cut.length * 0.5) * step;
                let reach = (cut.start - cut.source) * step >= LATE;
                let expected = if reach && snap > 0.5 {
                    place + LATE
                } else {
                    place
                };
                let at = (middle * f64::from(rate)) as usize;
                assert!(
                    (heard[at] - expected).abs() < 3e-4,
                    "{rate} Hz: {cut:?} reads {} s, not {expected} s",
                    heard[at]
                );
                snapped += usize::from(reach);
            }
            assert!(snapped > 0);
        }
    }

    #[test]
    fn cuts_snap_to_the_nearest_transient_that_has_come_in() {
        // 120 bpm at 48 kHz: 24 000 samples a beat; the recording holds one second, up to beat 2.
        let mut engine = Engine::new(48_000.0);
        for _ in 0..48_000 {
            engine.recorder.push(0.0, 0.0);
        }
        let per_beat = 24_000.0;
        let cut = Cut {
            start: 2.0,
            length: 0.25,
            source: 1.0,
            kind: Kind::Cut,
            effects: Effects::NONE,
        };
        let source = 23_999.0;
        let snapped = |engine: &Engine, cut: Cut| {
            (engine.snap(cut, 2.0, per_beat).source - cut.source) * per_beat
        };
        assert!(snapped(&engine, cut).abs() < 1e-9);
        // The nearest within 20 ms, 960 samples, earlier or later.
        engine.onset(source + 300.0);
        assert!((snapped(&engine, cut) - 300.0).abs() < 1e-6);
        engine.onset(source - 200.0);
        engine.onset(source + 5_000.0);
        assert!((snapped(&engine, cut) + 200.0).abs() < 1e-6);
        // Never to what hasn't come in while the cut plays.
        let late = Cut { source: 2.0, ..cut };
        engine.onset(47_999.0 + 100.0);
        assert!(snapped(&engine, late).abs() < 1e-9);
        // Not the input as it comes, nor with snapping off.
        let straight = Cut {
            kind: Kind::Straight,
            ..cut
        };
        assert!(snapped(&engine, straight).abs() < 1e-9);
        engine.set_params(&|param| match param {
            Param::Snap => 0.0,
            _ => param.spec().default,
        });
        assert!(snapped(&engine, cut).abs() < 1e-9);
        // The ring of onsets goes round.
        for _ in 0..super::ONSETS {
            engine.onset(0.0);
        }
        assert_eq!(engine.onset_slot, 4);
    }

    #[test]
    fn a_new_plan_with_the_same_cuts_plays_on() {
        // Without rolls, their speed doesn't change the plan: the engine plans again, but the
        // cut that plays goes on, without a crossfade.
        let rate = 48_000.0;
        let settings = |roll_speed: f32| {
            move |param| match param {
                Param::Density => 1.0,
                Param::RollChance | Param::Gate => 0.0,
                Param::RollSpeed => roll_speed,
                _ => param.spec().default,
            }
        };
        let mut changed = Engine::new(rate);
        let mut kept = Engine::new(rate);
        changed.set_params(&settings(2.0));
        kept.set_params(&settings(2.0));
        let per_sample = 120.0 / 60.0 / f64::from(rate);
        for block in 0..400_u32 {
            if block == 300 {
                changed.set_params(&settings(3.0));
            }
            let at = f64::from(block * 256) * per_sample;
            let transport = Transport::playing(120.0, at, 4.0);
            let signal = ramp(block as usize * 256, 256, 1.0 / rate);
            let (mut a, mut b) = (signal.clone(), signal.clone());
            let (mut a2, mut b2) = (signal.clone(), signal);
            changed.process(&mut [a.as_mut_slice(), a2.as_mut_slice()], &transport, &[]);
            kept.process(&mut [b.as_mut_slice(), b2.as_mut_slice()], &transport, &[]);
            assert_eq!(a, b, "block {block}");
        }
        assert_eq!(changed.plans, kept.plans + 1);
    }

    #[test]
    fn the_edges_of_cuts_fade() {
        // A constant input: the cuts that stop early, filtered or not, fade rather than jump.
        let rate = 48_000.0;
        let mut engine = engine(rate, |param| match param {
            Param::Density | Param::Chaos | Param::Reverse => Some(1.0),
            Param::Gate | Param::Filter => Some(1.0),
            Param::Fade => Some(5.0),
            _ => None,
        });
        let signal = vec![0.5; 144_000];
        let out = run(&mut engine, &signal, rate, 140.0, 256, &[]);
        // A 5 ms fade of 0.5 moves at most 0.5 / 240 per sample, two voices together twice that.
        let steepest = out
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(steepest < 0.005, "{steepest}");
        assert!(out.iter().any(|x| x.abs() < 0.01));
    }

    #[test]
    fn while_stopped_the_input_passes_and_levels_apply() {
        let rate = 44_100.0;
        let mut engine = engine(rate, |param| match param {
            Param::Output => Some(-6.0),
            _ => None,
        });
        let mut left = vec![0.5; 4_000];
        let mut right = vec![-0.5; 4_000];
        engine.process(
            &mut [left.as_mut_slice(), right.as_mut_slice()],
            &Transport::STOPPED,
            &[],
        );
        let gain = cody_dsp::gain::db_to_gain(-6.0);
        assert!((left[3_999] - 0.5 * gain).abs() < 1e-5);
        assert!((right[3_999] + 0.5 * gain).abs() < 1e-5);
        // Bypassed, the input passes unchanged.
        engine.set_params(&|param| match param {
            Param::Bypass => 1.0,
            Param::Output => -6.0,
            param => param.spec().default,
        });
        let mut left = vec![0.5; 4_000];
        let mut right = vec![0.5; 4_000];
        engine.process(
            &mut [left.as_mut_slice(), right.as_mut_slice()],
            &Transport::playing(120.0, 0.0, 4.0),
            &[],
        );
        assert!((left[3_999] - 0.5).abs() < 1e-6);
        // One channel only: nothing to do.
        let mut mono = vec![0.5; 16];
        engine.process(&mut [mono.as_mut_slice()], &Transport::STOPPED, &[]);
        assert!(mono.iter().all(|x| (x - 0.5).abs() < f32::EPSILON));
    }

    #[test]
    fn the_cut_key_cuts_while_held_and_the_roll_key_repeats_a_step() {
        let rate = 48_000.0;
        let off = |param| match param {
            Param::Cutting => Some(0.0),
            Param::Density | Param::Chaos => Some(1.0),
            Param::RollChance | Param::Reverse | Param::Pitch => Some(0.0),
            Param::TapeStop | Param::Gate | Param::Crush | Param::Filter => Some(0.0),
            _ => None,
        };
        let signal = ramp(0, 6 * 48_000, 1.0 / rate);
        // Cutting off: unchanged.
        let mut engine = engine(rate, off);
        let out = run(&mut engine, &signal, rate, 120.0, 480, &[]);
        assert!(signal.iter().zip(&out).all(|(x, y)| (x - y).abs() < 1e-6));
        // With the cut key held from 2 s to 4 s, the cuts play there, and not after.
        let mut engine = self::engine(rate, off);
        let notes = [(96_000, CUT_KEY, true), (192_000, CUT_KEY, false)];
        let out = run(&mut engine, &signal, rate, 120.0, 480, &notes);
        let moved = |range: std::ops::Range<usize>| {
            range
                .filter(|i| (signal[*i] - out[*i]).abs() > 1e-3)
                .count()
        };
        assert!(moved(100_000..190_000) > 10_000);
        assert_eq!(moved(200_000..288_000), 0);
        // The roll key, struck at 3.01 s, repeats the step from 3 s: an eighth of a second at 120
        // bpm in sixteenths, two cuts per step at the roll speed of 2.
        let mut engine = self::engine(rate, off);
        let notes = [(144_480, ROLL_KEY, true), (192_000, ROLL_KEY, false)];
        let out = run(&mut engine, &signal, rate, 120.0, 480, &notes);
        for k in 1..10 {
            // The middle of each cut of the roll: 1/32 s into one of 1/16 s.
            let at = 144_480 + k * 3_000 + 1_500;
            let heard = out[at];
            assert!((heard - (3.0 + 0.031_25)).abs() < 2e-3, "{k}: {heard}");
        }
        assert_eq!(moved(200_000..288_000), 0);
        // The reverse key plays the cuts backwards: the ramp falls within them.
        let mut engine = self::engine(rate, |param| match param {
            Param::Cutting => Some(1.0),
            Param::Density => Some(0.0),
            Param::RollChance => Some(0.0),
            _ => None,
        });
        let notes = [(0, REVERSE_KEY, true), (40, 60, true)];
        let out = run(&mut engine, &signal, rate, 120.0, 480, &notes);
        // From 5 s, the cuts reach back to what came in after the transport started.
        let falling = out
            .windows(2)
            .skip(240_000)
            .take(48_000)
            .filter(|pair| pair[1] < pair[0])
            .count();
        assert!(falling > 40_000, "{falling}");
    }

    #[test]
    fn effects_change_the_cuts() {
        let rate = 48_000.0;
        let signal: Vec<f32> = (0..4 * 48_000)
            .map(|i| {
                #[expect(clippy::cast_precision_loss, reason = "a short signal")]
                let t = i as f32 / rate;
                (t * 440.0 * core::f32::consts::TAU).sin() * 0.5
            })
            .collect();
        for effect in [
            Param::Reverse,
            Param::Pitch,
            Param::TapeStop,
            Param::Gate,
            Param::Crush,
            Param::Filter,
        ] {
            let mut engine = engine(rate, |param| match param {
                Param::Density => Some(1.0),
                Param::RollChance | Param::Reverse | Param::Pitch => Some(0.0),
                Param::TapeStop | Param::Gate | Param::Crush | Param::Filter => Some(0.0),
                _ => None,
            });
            let plain = run(&mut engine, &signal, rate, 120.0, 512, &[]);
            let mut engine = self::engine(rate, |param| match param {
                Param::Density => Some(1.0),
                Param::RollChance => Some(0.0),
                param if param == effect => Some(1.0),
                Param::Reverse | Param::Pitch | Param::TapeStop => Some(0.0),
                Param::Gate | Param::Crush | Param::Filter => Some(0.0),
                _ => None,
            });
            let changed = run(&mut engine, &signal, rate, 120.0, 512, &[]);
            let differ = plain
                .iter()
                .zip(&changed)
                .skip(48_000)
                .filter(|(a, b)| (*a - *b).abs() > 1e-3)
                .count();
            assert!(differ > 10_000, "{effect:?}: {differ}");
            assert!(changed.iter().all(|x| x.is_finite() && x.abs() < 2.0));
        }
    }

    #[test]
    fn the_recording_reaches_back_two_bars_at_slow_tempos() {
        let bar = 4.0 * 60.0 / 48.0;
        assert!(RECORD_SECONDS >= 2.0 * bar);
        // Before the transport ran, nothing was recorded: the first cuts play the input.
        let rate = 44_100.0;
        let mut engine = engine(rate, |param| match param {
            Param::Density | Param::Chaos | Param::Reverse => Some(1.0),
            Param::Gate | Param::Filter | Param::Crush => Some(0.0),
            _ => None,
        });
        let signal = vec![0.25; 4_410];
        let out = run(&mut engine, &signal, rate, 120.0, 441, &[]);
        assert!(out.iter().all(|x| (x - 0.25).abs() < 1e-6));
    }
}
