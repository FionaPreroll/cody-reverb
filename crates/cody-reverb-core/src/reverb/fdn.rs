//! The feedback delay network (FDN) of the reverb: [`LINES`] delay lines whose outputs are mixed
//! by an orthogonal matrix and fed back.
//!
//! - The matrix is the normalized Hadamard matrix, after slowly turning rotations of pairs of
//!   lines (Schlecht and Habets, JASA 138, 2015; Coppola, DAFx 2026). Both are orthogonal, so the
//!   loop loses no energy of its own and static resonances break up without a change of pitch.
//! - Each line has an attenuation filter after the two-stage design of Välimäki, Prawda and
//!   Schlecht (IEEE SPL 31, 2024), here its first stage: a broadband gain for the middle band and a
//!   low and a high shelf at the two crossovers. Each band loses −60 · L / T60 dB per pass through a
//!   line of L seconds (Jot), so the reverb decays by 60 dB in T60 seconds in each band, whatever
//!   the lengths and the sample rate.
//! - Each line's length drifts with a smooth random LFO of its own. The lines are read with a
//!   windowed sinc, which keeps the high frequencies, unlike a cubic interpolation, whose losses
//!   in each pass would shorten their decay, more at 44.1 kHz than at 192 kHz.
//! - The output is scaled with the square root of the size: in a larger room the echoes are
//!   sparser, which would make the reverb quieter.

use crate::dsp::delay::{DelayLine, SincTable};
use crate::dsp::filter::{DcBlocker, Shelf, prewarp};
use crate::dsp::hadamard::{hadamard, rotate_pairs};
use crate::dsp::lfo::{RandomLfo, SineLfo};
use crate::dsp::{capacity, samples};
use crate::gain::{Ramp, db_to_gain};

/// The number of delay lines.
pub const LINES: usize = 16;
/// The number of pairs the rotations turn.
const PAIRS: usize = LINES / 2;

/// The shortest line at size 1, in seconds.
pub const SHORTEST: f32 = 0.012;
/// The longest line at size 1, in seconds.
pub const LONGEST: f32 = 0.090;
/// The largest size factor, which the lines are made for.
pub const MAX_SIZE: f32 = 2.5;
/// The deepest modulation, in seconds.
pub const MAX_DEPTH: f32 = 0.002;
/// The largest angle of the rotations, in radians.
const ROTATION_DEPTH: f32 = 0.15;

/// The gain in dB of each pass while frozen, that of a factor of 0.9999: just below 0 dB, as a
/// margin for the rounding in the loop. A line of 50 ms then loses 60 dB in about an hour.
pub const FREEZE_DB: f32 = -0.000_868_6;

/// The gain of the input into the lines and of the lines into the output, so the reverb's level
/// stays near the input's for medium decay times.
const INPUT_GAIN: f32 = 0.5;
const OUTPUT_GAIN: f32 = 0.4;

/// The length of line `i` at size 1, in seconds: spread exponentially from [`SHORTEST`] to
/// [`LONGEST`], each moved by a share of the golden ratio's fraction, so no two are in a simple
/// ratio and their echoes don't line up.
#[must_use]
pub fn base_length(i: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "an index below LINES")]
    let (index, last) = (i as f32, (LINES - 1) as f32);
    let spread = SHORTEST * (LONGEST / SHORTEST).powf(index / last);
    let golden = (index * 0.618_034).fract();
    spread * (1.0 + 0.02 * golden)
}

/// How the network decays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decay {
    /// T60 of the middle band, in seconds.
    pub time: f32,
    /// T60 below the low crossover, as a factor of `time`.
    pub bass: f32,
    /// T60 above the high crossover, as a factor of `time`.
    pub treble: f32,
    /// The crossover between the low and the middle band, in Hz.
    pub low_crossover: f32,
    /// The crossover between the middle and the high band, in Hz.
    pub high_crossover: f32,
    /// How far the reverb is held, from 0 to 1 (frozen: almost no losses in the loop). In between,
    /// each band's loss per pass moves in dB from its own to that of [`FREEZE_DB`], so freezing
    /// fades in instead of switching.
    pub hold: f32,
}

impl Default for Decay {
    fn default() -> Self {
        Self {
            time: 2.0,
            bass: 1.0,
            treble: 1.0,
            low_crossover: 250.0,
            high_crossover: 4_000.0,
            hold: 0.0,
        }
    }
}

/// The gain in dB of one pass through a line of `length` seconds, for a T60 in seconds.
#[must_use]
pub fn pass_db(length: f32, t60: f32) -> f32 {
    if t60 > 0.0 {
        -60.0 * length / t60
    } else {
        -120.0
    }
}

/// The attenuation filter of one line, and its DC blocker.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LineFilter {
    /// The broadband gain, which moves linearly to a new value instead of jumping: inside the
    /// loop, even small steps would sound like a zipper while the time changes.
    gain: Ramp,
    low: Shelf,
    high: Shelf,
    dc: DcBlocker,
}

impl LineFilter {
    fn new(sample_rate: f32) -> Self {
        let decay = Decay::default();
        Self {
            gain: Ramp::new(1.0, 1),
            low: Shelf::low(decay.low_crossover, sample_rate),
            high: Shelf::high(decay.high_crossover, sample_rate),
            dc: DcBlocker::new(sample_rate),
        }
    }

    /// Sets the gains for a line of `length` seconds, with the crossovers [`prewarp`]ed.
    fn set(&mut self, length: f32, decay: &Decay, crossovers: (f64, f64)) {
        let hold = if decay.hold.is_nan() {
            0.0
        } else {
            decay.hold.clamp(0.0, 1.0)
        };
        let toward_freeze = |db: f32| db + (FREEZE_DB - db) * hold;
        let middle = toward_freeze(pass_db(length, decay.time));
        let low = toward_freeze(pass_db(length, decay.time * decay.bass));
        let high = toward_freeze(pass_db(length, decay.time * decay.treble));
        self.gain.set_target(db_to_gain(middle));
        self.low
            .set_prewarped(crossovers.0, db_to_gain(low - middle));
        self.high
            .set_prewarped(crossovers.1, db_to_gain(high - middle));
    }

    fn process(&mut self, x: f32) -> f32 {
        let gain = self.gain.next_value();
        self.dc
            .process(self.high.process(self.low.process(x * gain)))
    }

    fn reset(&mut self) {
        self.gain.finish();
        self.low.reset();
        self.high.reset();
        self.dc.reset();
    }
}

/// The feedback delay network.
#[derive(Debug, Clone, PartialEq)]
pub struct Fdn {
    sample_rate: f32,
    /// The lengths of the lines at size 1, in seconds, from [`base_length`].
    lengths: [f32; LINES],
    lines: [DelayLine; LINES],
    table: SincTable,
    filters: [LineFilter; LINES],
    lfos: [RandomLfo; LINES],
    /// The modulation's depth in samples.
    depth: Ramp,
    /// The rotations' LFOs and their rates in Hz.
    rotations: [(SineLfo, f32); PAIRS],
    /// The cosine and sine of each pair's current angle.
    angles: [(f32, f32); PAIRS],
}

impl Fdn {
    /// A network at a sample rate in Hz, decaying as [`Decay::default`] at size 1. It allocates
    /// its lines for [`MAX_SIZE`] and [`MAX_DEPTH`].
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let longest = base_length(LINES - 1) * MAX_SIZE + MAX_DEPTH;
        let line_capacity = capacity(samples(longest, sample_rate)) + 8;
        let mut fdn = Self {
            sample_rate,
            lengths: core::array::from_fn(base_length),
            lines: core::array::from_fn(|_| DelayLine::new(line_capacity)),
            table: SincTable::new(),
            filters: [LineFilter::new(sample_rate); LINES],
            lfos: core::array::from_fn(|i| {
                RandomLfo::new(u32::try_from(i).map_or(1, |i| 0x9e37_79b9_u32.wrapping_mul(i + 1)))
            }),
            depth: Ramp::new(0.0, 1),
            rotations: core::array::from_fn(|k| {
                #[expect(clippy::cast_precision_loss, reason = "an index below PAIRS")]
                let k = k as f32;
                (SineLfo::new(k * 0.137), 0.05 + 0.011 * k)
            }),
            angles: [(1.0, 0.0); PAIRS],
        };
        fdn.set_decay(&Decay::default(), 1.0);
        fdn.reset();
        fdn
    }

    /// Sets how many samples a change of the decay or of the modulation's depth takes to reach the
    /// lines, e.g. the time between two updates of them; 1 at first.
    pub fn set_ramp(&mut self, samples: u16) {
        for filter in &mut self.filters {
            filter.gain.set_length(samples);
            filter.low.set_ramp(samples);
            filter.high.set_ramp(samples);
        }
        self.depth.set_length(samples);
    }

    /// Sets the decay for the lines at a size factor, from 0 to [`MAX_SIZE`].
    pub fn set_decay(&mut self, decay: &Decay, size: f32) {
        let size = size.clamp(0.0, MAX_SIZE);
        let crossovers = (
            prewarp(decay.low_crossover, self.sample_rate),
            prewarp(decay.high_crossover, self.sample_rate),
        );
        for (filter, length) in self.filters.iter_mut().zip(self.lengths) {
            filter.set(length * size, decay, crossovers);
        }
    }

    /// Sets the modulation: its depth in seconds, up to [`MAX_DEPTH`], and the rate in Hz at which
    /// each line's LFO moves to a new random value.
    pub fn set_modulation(&mut self, depth: f32, rate: f32) {
        let depth = if depth.is_nan() {
            0.0
        } else {
            depth.clamp(0.0, MAX_DEPTH)
        };
        self.depth.set_target(samples(depth, self.sample_rate));
        for lfo in &mut self.lfos {
            lfo.set_rate(rate, self.sample_rate);
        }
    }

    /// Moves the rotations on by a time in seconds, e.g. once per block of samples.
    pub fn turn(&mut self, seconds: f32) {
        for ((lfo, rate), angle) in self.rotations.iter_mut().zip(self.angles.iter_mut()) {
            let theta = ROTATION_DEPTH * lfo.advance(*rate, seconds);
            *angle = (theta.cos(), theta.sin());
        }
    }

    /// Processes one stereo sample at a size factor, from 0 to [`MAX_SIZE`]: the input goes into
    /// the even lines from the left and the odd lines from the right, the output comes from them.
    pub fn process(&mut self, left: f32, right: f32, size: f32) -> (f32, f32) {
        let size = size.clamp(0.0, MAX_SIZE);
        let length = size * self.sample_rate;
        let depth = self.depth.next_value();
        let mut taps = [0.0_f32; LINES];
        for (((tap, line), lfo), base) in taps
            .iter_mut()
            .zip(&self.lines)
            .zip(&mut self.lfos)
            .zip(self.lengths)
        {
            // Read before the push: a delay of d samples reads d − 1 back.
            let delay = base * length + depth * lfo.next_value() - 1.0;
            *tap = line.read_sinc(delay, &self.table);
        }
        for (tap, filter) in taps.iter_mut().zip(&mut self.filters) {
            *tap = filter.process(*tap);
        }
        // The even lines go to the left, the odd ones to the right, with alternating signs, which
        // keep the two outputs uncorrelated.
        let (mut out_left, mut out_right) = (0.0, 0.0);
        for (i, tap) in taps.iter().enumerate() {
            let pair = i / 2;
            if i % 2 == 0 {
                out_left += if pair % 2 == 0 { *tap } else { -tap };
            } else {
                out_right += if (pair / 2) % 2 == 0 { *tap } else { -tap };
            }
        }
        rotate_pairs(&mut taps, &self.angles);
        hadamard(&mut taps);
        for (i, (tap, line)) in taps.iter().zip(&mut self.lines).enumerate() {
            let input = if i % 2 == 0 { left } else { right };
            line.push(tap + INPUT_GAIN * input);
        }
        let gain = OUTPUT_GAIN * size.sqrt();
        (gain * out_left, gain * out_right)
    }

    /// Empties the lines and filters.
    pub fn reset(&mut self) {
        for line in &mut self.lines {
            line.clear();
        }
        for filter in &mut self.filters {
            filter.reset();
        }
        self.depth.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::{Decay, Fdn, LINES, base_length, pass_db};

    #[test]
    fn lengths_rise_from_shortest_to_longest_without_simple_ratios() {
        let lengths: Vec<f32> = (0..LINES).map(base_length).collect();
        assert!((lengths[0] - 0.012).abs() < 1e-6);
        assert!((lengths[LINES - 1] - 0.090).abs() < 0.002);
        for pair in lengths.windows(2) {
            assert!(pair[1] > pair[0]);
        }
    }

    #[test]
    fn each_pass_loses_its_share_of_60_db() {
        assert!((pass_db(0.05, 1.0) + 3.0).abs() < 1e-5);
        assert!((pass_db(0.05, 0.0) + 120.0).abs() < 1e-5);
    }

    #[test]
    fn frozen_it_keeps_ringing_and_stays_bounded() {
        let mut fdn = Fdn::new(48_000.0);
        fdn.set_decay(
            &Decay {
                hold: 1.0,
                ..Decay::default()
            },
            1.0,
        );
        fdn.set_modulation(0.001, 1.0);
        let mut peak_late: f32 = 0.0;
        for n in 0..96_000 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            if n % 32 == 0 {
                fdn.turn(32.0 / 48_000.0);
            }
            let (l, r) = fdn.process(x, x, 1.0);
            assert!(l.is_finite() && r.is_finite() && l.abs() < 2.0);
            if n > 90_000 {
                peak_late = peak_late.max(l.abs());
            }
        }
        assert!(peak_late > 1e-3, "{peak_late}");
        fdn.reset();
        assert!(fdn.process(0.0, 0.0, 1.0).0.abs() < f32::EPSILON);
    }

    #[test]
    fn a_hold_of_nan_doesnt_hold() {
        let response = |hold: f32| {
            let mut fdn = Fdn::new(48_000.0);
            fdn.set_decay(
                &Decay {
                    time: 0.2,
                    hold,
                    ..Decay::default()
                },
                1.0,
            );
            fdn.reset();
            (0..9_600)
                .map(|n| {
                    let x = if n == 0 { 1.0 } else { 0.0 };
                    fdn.process(x, x, 1.0).0.abs()
                })
                .skip(9_000)
                .fold(0.0_f32, f32::max)
        };
        assert!((response(f32::NAN) - response(0.0)).abs() < 1e-9);
        assert!(response(1.0) > 100.0 * response(0.0));
    }

    #[test]
    fn modulation_depths_are_bounded() {
        let mut fdn = Fdn::new(48_000.0);
        fdn.set_modulation(f32::NAN, 1.0);
        fdn.set_modulation(1.0, 1.0);
        for n in 0..1_000 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            assert!(fdn.process(x, -x, 9.0).0.is_finite());
        }
    }
}
