//! The cut plan of a phrase: which part of the last bars each cut plays, how long, how often, and
//! with which effects.
//!
//! The cutting follows the ideas of Nick Collins' `BBCut` library for `SuperCollider`, as its
//! documentation describes them, implemented anew: a phrase of one or more bars is split into
//! blocks of whole steps of the grid; a block is a cut that plays once or repeats, plays as it
//! came in, or is a roll; and a phrase may end with a roll. Three styles choose the blocks:
//!
//! - **Classic**, after `BBCutProc11`, "the original automatic breakbeat cutting algorithm": blocks
//!   of mostly small odd numbers of steps, each a cut at one place that repeats.
//! - **Warp**, after `WarpCutProc1`: blocks of two to four steps, played as they are, as even rolls,
//!   or as rolls that speed up in a geometric series, until a pitch is heard.
//! - **Change ringing**, after `CampCutProc`: the blocks of a bar, four bells, swap places in pairs
//!   from bar to bar, as in the plain hunt of change ringing.
//!
//! A plan follows only from its settings, the seed and the number of the phrase: the same phrase
//! of a song cuts the same on every pass, an export sounds as the playback, and the window draws
//! the plan that plays by planning it itself. Making a plan doesn't allocate, so the audio thread
//! plans each phrase when it begins.
//!
//! ```
//! use cody_cut_core::plan::{Plan, Settings};
//!
//! let settings = Settings::default();
//! let mut plan = Plan::new();
//! plan.make(&settings, 3);
//! // The cuts fill the phrase: two bars of sixteenths, 32 steps.
//! let end = plan.cuts().last().map(|cut| cut.start + cut.length);
//! assert_eq!(end, Some(32.0));
//! ```

use cody_dsp::lfo::Rng;
use cody_dsp::time::semitone_ratio;

use crate::i18n::{Choice, Grid, Param, Phrase, Style};

/// The most cuts in a phrase; what doesn't fit plays as it came in. A phrase has at most 128 steps
/// (four bars of thirty-seconds), and a roll at most 32 cuts per block of two steps.
pub const MAX_CUTS: usize = 2_048;

/// The lowest cutoff of the low passes of filtered cuts, in Hz.
pub const LOW_PASS_FROM: f32 = 400.0;
/// The highest cutoff of the low passes of filtered cuts, in Hz.
pub const LOW_PASS_TO: f32 = 4_000.0;
/// The lowest cutoff of the high passes of filtered cuts, in Hz.
pub const HIGH_PASS_FROM: f32 = 300.0;
/// The highest cutoff of the high passes of filtered cuts, in Hz.
pub const HIGH_PASS_TO: f32 = 3_000.0;

/// The number of blocks, bells, that change ringing swaps in a bar.
pub const BELLS: u32 = 4;

impl Grid {
    /// The steps of the grid in a beat, a quarter note.
    #[must_use]
    pub const fn steps_per_beat(self) -> f64 {
        match self {
            Self::Eighths => 2.0,
            Self::Sixteenths => 4.0,
            Self::ThirtySeconds => 8.0,
            Self::EighthTriplets => 3.0,
            Self::SixteenthTriplets => 6.0,
        }
    }

    /// The steps of the grid in a bar of a length in beats: whole steps, at least one.
    #[must_use]
    pub fn steps_per_bar(self, bar_beats: f64) -> u32 {
        let steps = (self.steps_per_beat() * bar_beats).round();
        if steps.is_nan() {
            return 1;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to a few hundred steps"
        )]
        let steps = steps.clamp(1.0, 256.0) as u32;
        steps
    }
}

impl Phrase {
    /// The bars of the phrase.
    #[must_use]
    pub const fn bars(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}

/// The chances and ranges of the effects of single cuts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chances {
    /// The chance that a cut plays backwards.
    pub reverse: f32,
    /// The chance that a cut plays higher or lower.
    pub pitch: f32,
    /// How far, at most, in whole semitones.
    pub pitch_range: u32,
    /// The chance that a cut slows down to a stop.
    pub tape_stop: f32,
    /// The chance that a cut stops early.
    pub gate: f32,
    /// How much of a cut that stops early plays, from 0 to 1.
    pub gate_length: f32,
    /// The chance that a cut is crushed.
    pub crush: f32,
    /// The chance that a cut is filtered.
    pub filter: f32,
}

/// What a plan follows: the style, the grid, the length of the phrase, the chances and the seed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How the phrase is cut.
    pub style: Style,
    /// The steps of the grid in a bar.
    pub steps_per_bar: u32,
    /// The bars of the phrase.
    pub bars: u32,
    /// The chance that a block is cut rather than played as it came in.
    pub density: f32,
    /// The most times a cut plays in a row, at least 1.
    pub repeats: u32,
    /// The chance that a cut plays from another place of the bar than its own.
    pub chaos: f32,
    /// The chance that the phrase ends with a roll.
    pub roll_chance: f32,
    /// The length of that roll as a share of a bar.
    pub roll_length: f32,
    /// The cuts of a roll per step, at least 1.
    pub roll_speed: u32,
    /// The ratio of the lengths of successive cuts of an accelerating roll, below 1.
    pub accel: f32,
    /// The number the random choices follow.
    pub seed: u32,
    /// The effects of single cuts.
    pub effects: Chances,
}

impl Default for Settings {
    /// The settings of the parameters' defaults, in 4/4.
    fn default() -> Self {
        Self::from_params(&|param| param.spec().default, 4.0)
    }
}

/// A value as a whole number, rounded and clamped to a range.
fn whole(value: f32, min: u32, max: u32) -> u32 {
    let value = if value.is_nan() { 0.0 } else { value };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rounded and clamped to a small range"
    )]
    #[expect(clippy::cast_precision_loss, reason = "small numbers")]
    let whole = value.round().clamp(min as f32, max as f32) as u32;
    whole
}

impl Settings {
    /// The settings of the parameters' values, clamped to their ranges, in bars of a length in
    /// beats.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32, bar_beats: f64) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        Self {
            style: Style::from_value(get(Param::Style)),
            steps_per_bar: Grid::from_value(get(Param::Grid)).steps_per_bar(bar_beats),
            bars: Phrase::from_value(get(Param::Phrase)).bars(),
            density: get(Param::Density),
            repeats: whole(get(Param::Repeats), 1, 4),
            chaos: get(Param::Chaos),
            roll_chance: get(Param::RollChance),
            roll_length: get(Param::RollLength),
            roll_speed: whole(get(Param::RollSpeed), 1, 4),
            accel: get(Param::Accel),
            seed: whole(get(Param::Seed), 0, 999),
            effects: Chances {
                reverse: get(Param::Reverse),
                pitch: get(Param::Pitch),
                pitch_range: whole(get(Param::PitchRange), 1, 24),
                tape_stop: get(Param::TapeStop),
                gate: get(Param::Gate),
                gate_length: get(Param::GateLength),
                crush: get(Param::Crush),
                filter: get(Param::Filter),
            },
        }
    }

    /// The steps of a phrase.
    #[must_use]
    pub fn steps(&self) -> u32 {
        self.steps_per_bar.max(1) * self.bars.max(1)
    }

    /// Where a time in beats lies, in bars of a length in beats: the phrase, numbered from the
    /// start of the song, and the step in it.
    #[must_use]
    pub fn position(&self, beats: f64, bar_beats: f64) -> Position {
        let step_beats = bar_beats / f64::from(self.steps_per_bar.max(1));
        let phrase_beats = step_beats * f64::from(self.steps());
        let phrase = (beats / phrase_beats).floor();
        let start = phrase * phrase_beats;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "phrases of a song, far below 2^63; NaN is 0"
        )]
        let number = phrase as i64;
        Position {
            phrase: number,
            start,
            step: (beats - start) / step_beats,
            step_beats,
            phrase_beats,
        }
    }
}

/// Where a time in beats lies in the phrases, see [`Settings::position`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// The phrase, numbered from the start of the song.
    pub phrase: i64,
    /// Where the phrase starts, in beats.
    pub start: f64,
    /// The step within the phrase, with its fraction.
    pub step: f64,
    /// The length of a step and of the phrase, in beats.
    pub step_beats: f64,
    pub phrase_beats: f64,
}

/// How a cut came about, which the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Plays as it came in.
    Straight,
    /// Plays from another place, the first time.
    Cut,
    /// Plays the cut before it again.
    Repeat,
    /// A cut of a roll.
    Roll,
}

/// The filter of a cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Filter {
    /// None.
    Off,
    /// A low pass at a cutoff in Hz.
    LowPass(f32),
    /// A high pass at a cutoff in Hz.
    HighPass(f32),
}

/// The effects of a cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    /// Plays backwards.
    pub reverse: bool,
    /// Plays higher or lower by semitones, faster or slower, as a sampler does.
    pub semitones: f32,
    /// Slows down to a stop over its length, as a tape does.
    pub tape_stop: bool,
    /// The share of its length it plays, from 0 to 1.
    pub gate: f32,
    /// Plays at a lower sample rate and with fewer bits.
    pub crush: bool,
    /// Plays through a filter.
    pub filter: Filter,
}

impl Effects {
    /// No effects.
    pub const NONE: Self = Self {
        reverse: false,
        semitones: 0.0,
        tape_stop: false,
        gate: 1.0,
        crush: false,
        filter: Filter::Off,
    };
}

/// A cut: a part of the input, played at a time. Times count steps of the grid, or beats once
/// the engine plays it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// When it starts.
    pub start: f64,
    /// How long it plays.
    pub length: f64,
    /// Where the part of the input it plays starts.
    pub source: f64,
    /// How it came about.
    pub kind: Kind,
    /// Its effects.
    pub effects: Effects,
}

impl Cut {
    /// A cut that plays as it came in.
    #[must_use]
    pub const fn straight(start: f64, length: f64) -> Self {
        Self {
            start,
            length,
            source: start,
            kind: Kind::Straight,
            effects: Effects::NONE,
        }
    }

    /// The end of the cut.
    #[must_use]
    pub fn end(&self) -> f64 {
        self.start + self.length
    }

    /// The ratio of its speed to the input's, from its pitch.
    #[must_use]
    pub fn rate(&self) -> f64 {
        f64::from(semitone_ratio(self.effects.semitones))
    }

    /// The place in the input it plays a time after its start, in its units: forwards, backwards,
    /// or slowing down to a stop. After its end, it plays on the same way, while it fades out.
    #[must_use]
    pub fn read_at(&self, elapsed: f64) -> f64 {
        let elapsed = elapsed.max(0.0);
        if self.effects.tape_stop {
            // The speed falls from 1 to 0 over the length: the place is its integral.
            let length = self.length.max(1e-9);
            let t = elapsed.min(length);
            return self.source + t - t * t / (2.0 * length);
        }
        let rate = self.rate();
        if self.effects.reverse {
            self.source + (self.length - elapsed) * rate
        } else {
            self.source + elapsed * rate
        }
    }

    /// The latest the source can start so the cut never reads the input before it comes in.
    #[must_use]
    pub fn latest_source(&self) -> f64 {
        if self.effects.tape_stop {
            self.start
        } else if self.effects.reverse {
            self.start - self.length * self.rate()
        } else {
            self.start - self.length * (self.rate() - 1.0).max(0.0)
        }
    }

    /// The cut with its source moved back by whole bars, if needed, so it never reads the input
    /// before it comes in.
    #[must_use]
    pub fn fit(mut self, bar: f64) -> Self {
        let latest = self.latest_source();
        if self.source > latest + 1e-9 && bar > 0.0 {
            let bars = ((self.source - latest - 1e-9) / bar).ceil();
            self.source -= bars * bar;
        }
        self
    }

    /// The cut in other units: times scaled by a factor and moved by an offset, e.g. from steps of
    /// the grid in a phrase to beats in the song.
    #[must_use]
    pub fn scaled(mut self, factor: f64, offset: f64) -> Self {
        self.start = self.start * factor + offset;
        self.length *= factor;
        self.source = self.source * factor + offset;
        self
    }
}

/// The cuts of a phrase, in the order they play, without gaps from its start.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    cuts: Vec<Cut>,
}

impl Default for Plan {
    fn default() -> Self {
        Self::new()
    }
}

/// The generator of a phrase's choices: its seed mixed with the phrase's number (`SplitMix32`), so
/// neighbouring phrases and seeds give unrelated choices.
fn rng(seed: u32, phrase: i64) -> Rng {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the bits of the number, wrapped"
    )]
    let phrase = phrase as u32;
    let mut x = seed
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(phrase.wrapping_mul(0x85eb_ca6b))
        .wrapping_add(0x6d2b_79f5);
    x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
    x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
    Rng::new(x ^ (x >> 15))
}

/// The sizes of the blocks of the classic style in steps, with their weights: mostly small odd
/// numbers, as `BBCutProc11` favours them.
const CLASSIC_SIZES: [(u32, u32); 8] = [
    (1, 1),
    (2, 2),
    (3, 6),
    (4, 2),
    (5, 4),
    (6, 1),
    (7, 2),
    (8, 1),
];

/// The sizes of the blocks of the warp style in steps, with their weights.
const WARP_SIZES: [(u32, u32); 4] = [(2, 3), (3, 1), (4, 3), (8, 1)];

/// A size from a weighted list, at most `left`, and `left` if none fits.
fn pick(rng: &mut Rng, sizes: &[(u32, u32)], left: u32) -> u32 {
    let total: u32 = sizes.iter().map(|(_, weight)| weight).sum();
    let mut draw = rng.below(total);
    for (size, weight) in sizes {
        if draw < *weight {
            return (*size).min(left);
        }
        draw -= weight;
    }
    left
}

/// What one phrase's planning keeps: the generator, the settings and the cuts made so far.
struct Planner<'a> {
    rng: Rng,
    settings: &'a Settings,
    cuts: &'a mut Vec<Cut>,
}

impl Planner<'_> {
    /// The steps of a bar, as a number of steps.
    fn bar(&self) -> f64 {
        f64::from(self.settings.steps_per_bar.max(1))
    }

    /// The effects of a cut, drawn with the chances of the settings.
    fn effects(&mut self) -> Effects {
        let chances = self.settings.effects;
        let mut effects = Effects::NONE;
        effects.reverse = self.rng.chance(chances.reverse);
        if self.rng.chance(chances.pitch) {
            let range = chances.pitch_range.max(1);
            let step = 1 + self.rng.below(range);
            #[expect(clippy::cast_precision_loss, reason = "at most 24")]
            let step = step as f32;
            effects.semitones = if self.rng.chance(0.5) { step } else { -step };
        }
        effects.tape_stop = self.rng.chance(chances.tape_stop);
        if self.rng.chance(chances.gate) {
            effects.gate = chances.gate_length.clamp(0.05, 1.0);
        }
        effects.crush = self.rng.chance(chances.crush);
        if self.rng.chance(chances.filter) {
            let draw = self.rng.next_unit();
            effects.filter = if self.rng.chance(0.5) {
                Filter::LowPass(LOW_PASS_FROM * (LOW_PASS_TO / LOW_PASS_FROM).powf(draw))
            } else {
                Filter::HighPass(HIGH_PASS_FROM * (HIGH_PASS_TO / HIGH_PASS_FROM).powf(draw))
            };
        }
        effects
    }

    /// Where in its bar a cut starting at a step plays from: its own place, or by the chance of
    /// the chaos another step of the bar.
    fn offset(&mut self, at: u32) -> u32 {
        let steps = self.settings.steps_per_bar.max(1);
        if self.rng.chance(self.settings.chaos) {
            self.rng.below(steps)
        } else {
            at % steps
        }
    }

    /// Adds a cut, its source an offset into the bar of its start, moved back by bars as needed.
    fn add(&mut self, start: f64, length: f64, offset: f64, kind: Kind, effects: Effects) {
        if self.cuts.len() >= MAX_CUTS {
            return;
        }
        let bar = self.bar();
        let bar_start = (start / bar).floor() * bar;
        let cut = Cut {
            start,
            length,
            source: bar_start + offset,
            kind,
            effects,
        };
        self.cuts.push(cut.fit(bar));
    }

    /// Adds a block that plays as it came in.
    fn straight(&mut self, start: u32, size: u32) {
        let bar = self.bar();
        let start = f64::from(start);
        self.add(
            start,
            f64::from(size),
            start % bar,
            Kind::Straight,
            Effects::NONE,
        );
    }

    /// The classic style, from step `from` to `to`.
    fn classic(&mut self, from: u32, to: u32) {
        let mut at = from;
        while at < to {
            let left = to - at;
            let size = pick(&mut self.rng, &CLASSIC_SIZES, left);
            if !self.rng.chance(self.settings.density) {
                self.straight(at, size);
                at += size;
                continue;
            }
            let mut repeats = 1 + self.rng.below(self.settings.repeats.max(1));
            while repeats > 1 && size * repeats > left {
                repeats -= 1;
            }
            let offset = f64::from(self.offset(at));
            for repeat in 0..repeats {
                let kind = if repeat == 0 { Kind::Cut } else { Kind::Repeat };
                let effects = self.effects();
                let start = f64::from(at + repeat * size);
                self.add(start, f64::from(size), offset, kind, effects);
            }
            at += size * repeats;
        }
    }

    /// The warp style, from step `from` to `to`.
    fn warp(&mut self, from: u32, to: u32) {
        let mut at = from;
        while at < to {
            let size = pick(&mut self.rng, &WARP_SIZES, to - at);
            if !self.rng.chance(self.settings.density) {
                self.straight(at, size);
                at += size;
                continue;
            }
            let offset = f64::from(self.offset(at));
            let start = f64::from(at);
            let length = f64::from(size);
            match self.rng.below(3) {
                // A statement: the block once, from elsewhere.
                0 => {
                    let effects = self.effects();
                    self.add(start, length, offset, Kind::Cut, effects);
                }
                // An even roll: 2 to 32 equal cuts of the same place.
                1 => {
                    let doublings = 1 + self.rng.below(self.settings.roll_speed.max(1) + 1);
                    let count = 1_u32 << doublings.min(5);
                    let piece = length / f64::from(count);
                    for k in 0..count {
                        self.add(
                            start + f64::from(k) * piece,
                            piece,
                            offset,
                            Kind::Roll,
                            Effects::NONE,
                        );
                    }
                }
                // An accelerating roll: each cut shorter by the ratio, the last 1/32 of the first.
                _ => {
                    let ratio = f64::from(self.settings.accel.clamp(0.5, 0.95));
                    let count = ((1.0_f64 / 32.0).ln() / ratio.ln()).floor() + 1.0;
                    let count = count.clamp(3.0, 32.0);
                    let first = length * (1.0 - ratio) / (1.0 - ratio.powf(count));
                    let mut t = start;
                    let mut piece = first;
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "from 3 to 32"
                    )]
                    for k in 0..count as u32 {
                        // The last cut ends the block exactly.
                        let piece_here = if k + 1 == count as u32 {
                            start + length - t
                        } else {
                            piece
                        };
                        self.add(t, piece_here, offset, Kind::Roll, Effects::NONE);
                        t += piece_here;
                        piece *= ratio;
                    }
                }
            }
            at += size;
        }
    }

    /// Change ringing, from step `from` to `to`: each bar's bells swap in pairs by the plain hunt,
    /// more changes per bar with more chaos.
    fn ringing(&mut self, from: u32, to: u32) {
        let steps = self.settings.steps_per_bar.max(1);
        let bells = if steps.is_multiple_of(BELLS) {
            BELLS
        } else {
            1
        };
        let block = steps / bells;
        let mut order = [0_u32, 1, 2, 3];
        let mut change = 0_u32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 1 to 3"
        )]
        let changes = 1 + (self.settings.chaos.clamp(0.0, 1.0) * 2.0).round() as u32;
        for bar in 0..self.settings.bars.max(1) {
            for _ in 0..changes {
                // The plain hunt: swap the pairs 1-2 and 3-4, then the pair 2-3, and again.
                if change.is_multiple_of(2) {
                    order.swap(0, 1);
                    order.swap(2, 3);
                } else {
                    order.swap(1, 2);
                }
                change += 1;
            }
            let rung = self.rng.chance(self.settings.density);
            for (bell, place) in (0..bells).zip(order) {
                let at = bar * steps + bell * block;
                if at < from || at >= to {
                    continue;
                }
                let size = block.min(to - at);
                if rung && bells > 1 {
                    let effects = self.effects();
                    let offset = f64::from(place * block);
                    self.add(f64::from(at), f64::from(size), offset, Kind::Cut, effects);
                } else {
                    self.straight(at, size);
                }
            }
        }
    }

    /// The roll that ends a phrase, from step `from` to `to`: a short cut of one place, repeated.
    fn roll(&mut self, from: u32, to: u32) {
        let speed = self.settings.roll_speed.max(1);
        let offset = f64::from(self.offset(from));
        let piece = 1.0 / f64::from(speed);
        for k in 0..(to - from) * speed {
            let start = f64::from(from) + f64::from(k) * piece;
            self.add(start, piece, offset, Kind::Roll, Effects::NONE);
        }
    }
}

impl Plan {
    /// An empty plan, allocated for [`MAX_CUTS`] cuts.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cuts: Vec::with_capacity(MAX_CUTS),
        }
    }

    /// The cuts, in the order they play, in steps of the grid from the start of the phrase.
    #[must_use]
    pub fn cuts(&self) -> &[Cut] {
        &self.cuts
    }

    /// The index of the cut that plays at a time in steps from the start of the phrase, if one
    /// does.
    #[must_use]
    pub fn at(&self, step: f64) -> Option<usize> {
        let index = self.cuts.partition_point(|cut| cut.start <= step);
        let index = index.checked_sub(1)?;
        self.cuts
            .get(index)
            .is_some_and(|cut| step < cut.end())
            .then_some(index)
    }

    /// Plans a phrase, numbered from the start of the song, after the settings; without
    /// allocating.
    pub fn make(&mut self, settings: &Settings, phrase: i64) {
        self.cuts.clear();
        let mut planner = Planner {
            rng: rng(settings.seed, phrase),
            settings,
            cuts: &mut self.cuts,
        };
        let steps = settings.steps();
        let bar = settings.steps_per_bar.max(1);
        let roll = if planner.rng.chance(settings.roll_chance) {
            #[expect(clippy::cast_precision_loss, reason = "at most 256 steps")]
            let length = settings.roll_length * bar as f32;
            whole(length, 1, bar)
        } else {
            0
        };
        let body = steps - roll;
        match settings.style {
            Style::Classic => planner.classic(0, body),
            Style::Warp => planner.warp(0, body),
            Style::Ringing => planner.ringing(0, body),
        }
        if roll > 0 {
            planner.roll(body, steps);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Cut, Effects, Filter, Grid, HIGH_PASS_FROM, HIGH_PASS_TO, Kind, LOW_PASS_FROM, LOW_PASS_TO,
        MAX_CUTS, Phrase, Plan, Settings, pick, whole,
    };
    use crate::i18n::{Param, Style};

    /// The settings of the defaults, changed.
    fn settings(change: impl Fn(&mut Settings)) -> Settings {
        let mut settings = Settings::default();
        change(&mut settings);
        settings
    }

    /// Checks what every plan must be: cuts without gaps or overlaps from 0 to the end of the
    /// phrase, none reading the input before it comes in.
    fn check(plan: &Plan, settings: &Settings) {
        let mut at = 0.0;
        for cut in plan.cuts() {
            assert!((cut.start - at).abs() < 1e-9, "{cut:?} after {at}");
            assert!(cut.length > 0.0, "{cut:?}");
            assert!(cut.source <= cut.latest_source() + 1e-9, "{cut:?}");
            // At most a bar and the cut's own reach back.
            let bar = f64::from(settings.steps_per_bar);
            assert!(cut.source > cut.latest_source() - bar - 1e-9, "{cut:?}");
            at = cut.end();
        }
        assert!((at - f64::from(settings.steps())).abs() < 1e-9, "{at}");
    }

    #[test]
    fn every_style_fills_the_phrase_at_every_grid() {
        for style in [Style::Classic, Style::Warp, Style::Ringing] {
            for grid in [
                Grid::Eighths,
                Grid::Sixteenths,
                Grid::ThirtySeconds,
                Grid::EighthTriplets,
                Grid::SixteenthTriplets,
            ] {
                for (bar_beats, bars) in [(4.0, 1), (4.0, 4), (3.0, 2), (3.5, 2)] {
                    let settings = settings(|s| {
                        s.style = style;
                        s.steps_per_bar = grid.steps_per_bar(bar_beats);
                        s.bars = bars;
                        s.density = 0.9;
                        s.roll_chance = 0.5;
                    });
                    let mut plan = Plan::new();
                    for phrase in -3..20 {
                        plan.make(&settings, phrase);
                        check(&plan, &settings);
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_seed_and_phrase_cut_the_same() {
        let settings = Settings::default();
        let (mut a, mut b) = (Plan::new(), Plan::new());
        a.make(&settings, 5);
        b.make(&settings, 5);
        assert_eq!(a, b);
        b.make(&settings, 6);
        assert_ne!(a, b);
        let other = self::settings(|s| s.seed = 2);
        b.make(&other, 5);
        assert_ne!(a, b);
    }

    #[test]
    fn without_density_and_rolls_the_input_plays_as_it_came_in() {
        for style in [Style::Classic, Style::Warp, Style::Ringing] {
            let settings = settings(|s| {
                s.style = style;
                s.density = 0.0;
                s.roll_chance = 0.0;
            });
            let mut plan = Plan::new();
            plan.make(&settings, 0);
            for cut in plan.cuts() {
                assert_eq!(cut.kind, Kind::Straight);
                assert!((cut.source - cut.start).abs() < 1e-9);
                assert_eq!(cut.effects, Effects::NONE);
            }
        }
    }

    #[test]
    fn classic_cuts_repeat_and_favour_odd_sizes() {
        let settings = settings(|s| {
            s.density = 1.0;
            s.roll_chance = 0.0;
            s.repeats = 4;
            s.chaos = 0.0;
        });
        let mut plan = Plan::new();
        let (mut odd, mut even, mut repeats) = (0, 0, 0);
        for phrase in 0..200 {
            plan.make(&settings, phrase);
            for cut in plan.cuts() {
                assert_ne!(cut.kind, Kind::Straight);
                if cut.kind == Kind::Repeat {
                    repeats += 1;
                }
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a few steps"
                )]
                if cut.length as u32 % 2 == 1 {
                    odd += 1;
                } else {
                    even += 1;
                }
            }
        }
        assert!(odd > even, "{odd} odd, {even} even");
        assert!(repeats > 500, "{repeats}");
    }

    #[test]
    fn warp_rolls_are_even_or_speed_up() {
        let settings = settings(|s| {
            s.style = Style::Warp;
            s.density = 1.0;
            s.roll_chance = 0.0;
            s.roll_speed = 4;
        });
        let mut plan = Plan::new();
        let (mut accelerating, mut even) = (false, false);
        for phrase in 0..100 {
            plan.make(&settings, phrase);
            for pair in plan.cuts().windows(2) {
                if let [a, b] = pair
                    && a.kind == Kind::Roll
                    && b.kind == Kind::Roll
                    && (a.source - b.source).abs() < 1e-9
                {
                    // Within a block, each cut of an accelerating roll is the ratio of the one
                    // before; the last may differ, as it ends the block.
                    let ratio = b.length / a.length;
                    accelerating |= (ratio - 0.8).abs() < 1e-6;
                    even |= (ratio - 1.0).abs() < 1e-9;
                }
            }
        }
        assert!(accelerating && even);
    }

    #[test]
    fn change_ringing_swaps_the_bells_of_each_bar() {
        let settings = settings(|s| {
            s.style = Style::Ringing;
            s.density = 1.0;
            s.roll_chance = 0.0;
            s.chaos = 0.0;
            s.effects.reverse = 0.0;
            s.effects.pitch = 0.0;
            s.effects.tape_stop = 0.0;
            s.bars = 4;
        });
        let mut plan = Plan::new();
        plan.make(&settings, 0);
        // One change per bar: 2-1-4-3, 2-4-1-3, 4-2-3-1, 4-3-2-1 of the plain hunt.
        let places: Vec<f64> = plan
            .cuts()
            .iter()
            .map(|cut| (cut.source.rem_euclid(16.0)) / 4.0)
            .collect();
        assert_eq!(
            places,
            [
                1.0, 0.0, 3.0, 2.0, 1.0, 3.0, 0.0, 2.0, 3.0, 1.0, 2.0, 0.0, 3.0, 2.0, 1.0, 0.0
            ]
        );
        // A grid that doesn't divide by four rings one bell: the bar as it came in.
        let odd = self::settings(|s| {
            s.style = Style::Ringing;
            s.steps_per_bar = 7;
            s.density = 1.0;
        });
        plan.make(&odd, 1);
        check(&plan, &odd);
        assert!(
            plan.cuts()
                .iter()
                .take(1)
                .all(|cut| cut.kind == Kind::Straight)
        );
    }

    #[test]
    fn a_roll_ends_the_phrase() {
        let settings = settings(|s| {
            s.roll_chance = 1.0;
            s.roll_length = 0.25;
            s.roll_speed = 3;
        });
        let mut plan = Plan::new();
        plan.make(&settings, 0);
        // A quarter of a bar of sixteenths, three cuts per step: the last 12 cuts.
        let rolls: Vec<&Cut> = plan.cuts().iter().rev().take(12).collect();
        assert!(rolls.iter().all(|cut| cut.kind == Kind::Roll));
        assert!(
            rolls
                .iter()
                .all(|cut| (cut.length - 1.0 / 3.0).abs() < 1e-9)
        );
        let first = rolls.last().unwrap();
        assert!((first.start - 28.0).abs() < 1e-9);
    }

    #[test]
    fn effects_follow_their_chances() {
        let settings = settings(|s| {
            s.density = 1.0;
            s.roll_chance = 0.0;
            s.effects.reverse = 1.0;
            s.effects.pitch = 1.0;
            s.effects.pitch_range = 3;
            s.effects.tape_stop = 0.0;
            s.effects.gate = 1.0;
            s.effects.gate_length = 0.3;
            s.effects.crush = 1.0;
            s.effects.filter = 1.0;
        });
        let mut plan = Plan::new();
        let (mut cuts, mut low, mut high) = (0, 0, 0);
        for phrase in 0..20 {
            plan.make(&settings, phrase);
            for cut in plan.cuts().iter().filter(|cut| cut.kind != Kind::Straight) {
                let effects = cut.effects;
                assert!(effects.reverse && effects.crush);
                assert!((1.0..=3.0).contains(&effects.semitones.abs()));
                assert!((effects.gate - 0.3).abs() < 1e-6);
                cuts += 1;
                low += usize::from(matches!(effects.filter,
                    Filter::LowPass(cutoff) if (LOW_PASS_FROM..=LOW_PASS_TO).contains(&cutoff)));
                high += usize::from(matches!(effects.filter,
                    Filter::HighPass(cutoff) if (HIGH_PASS_FROM..=HIGH_PASS_TO).contains(&cutoff)));
            }
        }
        // Every cut is filtered, in its range, low or high.
        assert_eq!(low + high, cuts);
        assert!(low > 0 && high > 0);
    }

    #[test]
    fn cuts_read_forwards_backwards_and_to_a_stop() {
        let base = Cut {
            start: 8.0,
            length: 2.0,
            source: 4.0,
            kind: Kind::Cut,
            effects: Effects::NONE,
        };
        assert!((base.read_at(1.0) - 5.0).abs() < 1e-9);
        assert!((base.read_at(-1.0) - 4.0).abs() < 1e-9);
        assert!((base.latest_source() - 8.0).abs() < 1e-9);
        let up = Cut {
            effects: Effects {
                semitones: 12.0,
                ..Effects::NONE
            },
            ..base
        };
        assert!((up.read_at(1.0) - 6.0).abs() < 1e-6);
        // An octave up reads twice as far: the source must start a length earlier.
        assert!((up.latest_source() - 6.0).abs() < 1e-6);
        let back = Cut {
            effects: Effects {
                reverse: true,
                ..Effects::NONE
            },
            ..base
        };
        assert!((back.read_at(0.0) - 6.0).abs() < 1e-9);
        assert!((back.read_at(2.0) - 4.0).abs() < 1e-9);
        assert!((back.latest_source() - 6.0).abs() < 1e-9);
        let stop = Cut {
            effects: Effects {
                tape_stop: true,
                ..Effects::NONE
            },
            ..base
        };
        assert!((stop.read_at(2.0) - 5.0).abs() < 1e-9);
        assert!((stop.read_at(10.0) - 5.0).abs() < 1e-9);
        assert!((stop.latest_source() - 8.0).abs() < 1e-9);
        // A source too late moves back by bars.
        let late = Cut {
            source: 9.0,
            ..back
        };
        assert!((late.fit(4.0).source - 5.0).abs() < 1e-9);
        assert!((late.fit(0.0).source - 9.0).abs() < 1e-9);
        assert!((base.fit(4.0).source - 4.0).abs() < 1e-9);
        // From steps to beats.
        let beats = base.scaled(0.25, 100.0);
        assert!((beats.start - 102.0).abs() < 1e-9);
        assert!((beats.length - 0.5).abs() < 1e-9);
        assert!((beats.source - 101.0).abs() < 1e-9);
        assert!((Cut::straight(3.0, 1.0).end() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn positions_in_phrases_and_steps() {
        // Sixteenths in 4/4, phrases of two bars: 32 steps of a quarter beat, 8 beats.
        let settings = Settings::default();
        let position = settings.position(19.5, 4.0);
        assert_eq!(position.phrase, 2);
        assert!((position.start - 16.0).abs() < 1e-12);
        assert!((position.step - 14.0).abs() < 1e-12);
        assert!((position.step_beats - 0.25).abs() < 1e-12);
        assert!((position.phrase_beats - 8.0).abs() < 1e-12);
        // In 6/8, a bar of three beats.
        let waltz = Settings::from_params(&|param| param.spec().default, 3.0);
        assert_eq!(waltz.position(-0.5, 3.0).phrase, -1);
        assert_eq!(waltz.position(f64::NAN, 3.0).phrase, 0);
    }

    #[test]
    fn the_cut_at_a_time() {
        let mut plan = Plan::default();
        plan.make(&Settings::default(), 0);
        let cuts = plan.cuts().to_vec();
        for (index, cut) in cuts.iter().enumerate() {
            assert_eq!(plan.at(cut.start), Some(index));
            assert_eq!(plan.at(cut.start + cut.length * 0.5), Some(index));
        }
        assert_eq!(plan.at(-0.5), None);
        assert_eq!(plan.at(1_000.0), None);
    }

    #[test]
    fn settings_from_the_parameters() {
        let settings = Settings::from_params(
            &|param| match param {
                Param::Style | Param::Phrase => 2.0,
                Param::Grid => 4.0,
                Param::Repeats => 9.0,
                Param::Seed => f32::NAN,
                param => param.spec().default,
            },
            3.0,
        );
        assert_eq!(settings.style, Style::Ringing);
        assert_eq!(settings.steps_per_bar, 18);
        assert_eq!(settings.bars, Phrase::Four.bars());
        let bars = [Phrase::One, Phrase::Two, Phrase::Four].map(Phrase::bars);
        assert_eq!(bars, [1, 2, 4]);
        assert_eq!(settings.repeats, 4);
        assert_eq!(settings.seed, 1);
        assert_eq!(settings.steps(), 72);
        assert_eq!(Grid::Eighths.steps_per_bar(f64::NAN), 1);
        assert_eq!(Grid::ThirtySeconds.steps_per_bar(1_000.0), 256);
        assert_eq!(whole(f32::NAN, 1, 4), 1);
    }

    #[test]
    fn plans_stay_within_their_capacity() {
        let settings = settings(|s| {
            s.style = Style::Warp;
            s.steps_per_bar = 256;
            s.bars = 4;
            s.density = 1.0;
            s.roll_speed = 4;
        });
        let mut plan = Plan::new();
        for phrase in 0..5 {
            plan.make(&settings, phrase);
            assert!(plan.cuts().len() <= MAX_CUTS);
        }
        let mut rng = cody_dsp::lfo::Rng::new(1);
        assert_eq!(pick(&mut rng, &[], 3), 3);
    }
}
