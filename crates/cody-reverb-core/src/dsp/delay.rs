//! A delay line of one channel that reads at fractional delays: with cubic interpolation, which is
//! cheap; with a windowed sinc, which keeps the high frequencies, for delays that move inside a
//! feedback loop; or through an allpass, which keeps every frequency, for delays that stay.
//!
//! ```
//! use cody_reverb_core::dsp::delay::DelayLine;
//!
//! let mut line = DelayLine::new(8);
//! for x in [1.0, 2.0, 3.0, 4.0] {
//!     line.push(x);
//! }
//! // 0 is the sample pushed last, 1 the one before.
//! assert!((line.read(0.0) - 4.0).abs() < 1e-6);
//! assert!((line.read(1.0) - 3.0).abs() < 1e-6);
//! assert!((line.read(1.5) - 2.5).abs() < 1e-6);
//! ```

/// A delay line, allocated once for its longest delay. Its length is a power of two, so a position
/// wraps around with a mask instead of a division.
#[derive(Debug, Clone, PartialEq)]
pub struct DelayLine {
    buffer: Vec<f32>,
    /// The length less 1.
    mask: usize,
    /// The slot of the sample pushed last.
    newest: usize,
}

impl DelayLine {
    /// A delay line of at least `capacity` samples, and at least 4, so the interpolation always
    /// has its points: the next power of two.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let length = capacity.max(4).next_power_of_two();
        Self {
            buffer: vec![0.0; length],
            mask: length - 1,
            newest: 0,
        }
    }

    /// The longest delay in samples that [`DelayLine::read`] reaches; longer ones are clamped.
    #[must_use]
    pub fn max_delay(&self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "capacities stay far below 2^24 samples"
        )]
        let length = self.buffer.len() as f32;
        length - 3.0
    }

    /// Empties the line, e.g. when the host stops and starts playback again.
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Writes the next sample.
    pub fn push(&mut self, sample: f32) {
        self.newest = (self.newest + 1) & self.mask;
        // The slot is always there: the position is masked to the length.
        for slot in self.buffer.iter_mut().skip(self.newest).take(1) {
            *slot = super::flush(sample);
        }
    }

    /// The slot of the sample pushed `delay` samples before the last one.
    fn slot(&self, delay: usize) -> usize {
        self.newest.wrapping_sub(delay) & self.mask
    }

    /// The sample pushed `delay` samples before the last one.
    fn tap(&self, delay: usize) -> f32 {
        self.buffer.get(self.slot(delay)).copied().unwrap_or(0.0)
    }

    /// The signal `delay` samples ago, 0 being the sample pushed last, interpolated with a cubic
    /// Hermite spline between whole samples. Delays outside `0..=max_delay`, and NaN, are clamped.
    #[must_use]
    pub fn read(&self, delay: f32) -> f32 {
        let delay = if delay.is_nan() {
            0.0
        } else {
            delay.clamp(0.0, self.max_delay())
        };
        let (i, t) = split(delay);
        // The newer neighbour of the first point; at a delay below 1 the newest sample stands in.
        let newer = self.tap(i.saturating_sub(1));
        let y0 = self.tap(i);
        let y1 = self.tap(i + 1);
        let y2 = self.tap(i + 2);
        let c1 = 0.5 * (y1 - newer);
        let c2 = newer - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - newer) + 1.5 * (y0 - y1);
        ((c3 * t + c2) * t + c1) * t + y0
    }
}

/// A delay of 0 or more as its whole samples and its fraction. The cast truncates, which is the
/// floor for numbers of 0 or more, and cheaper than `floor`.
fn split(delay: f32) -> (usize, f32) {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a delay from 0 to max_delay, below the capacity"
    )]
    let whole = delay as usize;
    #[expect(clippy::cast_precision_loss, reason = "below 2^24 samples")]
    let fraction = delay - whole as f32;
    (whole, fraction)
}

/// The number of points of the windowed-sinc interpolation.
pub const SINC_POINTS: usize = 8;
/// The number of fractions the windowed-sinc kernels are computed for; those in between are
/// interpolated linearly.
const SINC_PHASES: usize = 64;
/// The β of the Kaiser window of the sinc: its side lobes against its width.
const KAISER_BETA: f64 = 8.0;

/// The kernels of the windowed-sinc interpolation, one per fraction of a sample, for
/// [`DelayLine::read_sinc`]. Each is a sinc in a Kaiser window, of [`SINC_POINTS`] points, scaled
/// so its gain is at most 1 at every frequency: inside a feedback loop it then never adds energy.
/// Up to 0.35 of the Nyquist frequency, e.g. 8 kHz at 48 kHz, it loses less than 0.01 dB, and at
/// half of it less than 0.15 dB, where the cubic interpolation of [`DelayLine::read`] loses 0.2 and
/// 1 dB at a fraction of a half.
#[derive(Debug, Clone, PartialEq)]
pub struct SincTable {
    kernels: Vec<[f32; SINC_POINTS]>,
}

impl Default for SincTable {
    fn default() -> Self {
        Self::new()
    }
}

/// The modified Bessel function of the first kind and order 0, for the Kaiser window.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut k = 1.0;
    while term > 1e-12 * sum {
        term *= (x / (2.0 * k)).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}

/// The kernel for a fraction from 0 to 1: the weights of the points at delays whole + 4 down to
/// whole − 3, in the order the line holds them.
fn sinc_kernel(fraction: f64) -> [f32; SINC_POINTS] {
    let half = 4.0;
    let mut weights = [0.0_f64; SINC_POINTS];
    for (k, weight) in (-3_i32..).zip(weights.iter_mut()) {
        let x = f64::from(k) - fraction;
        let sinc = if x.abs() < 1e-12 {
            1.0
        } else {
            (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
        };
        let window = bessel_i0(KAISER_BETA * (1.0 - (x / half).powi(2)).max(0.0).sqrt())
            / bessel_i0(KAISER_BETA);
        *weight = sinc * window;
    }
    let sum: f64 = weights.iter().sum();
    let mut weights = weights.map(|w| w / sum);
    // The highest gain over the frequencies, which the ripple of the window lifts a little above 1.
    let peak = (0..=256)
        .map(|i| {
            let w = core::f64::consts::PI * f64::from(i) / 256.0;
            let (re, im) = (-3_i32..)
                .zip(weights)
                .fold((0.0, 0.0), |(re, im), (k, weight)| {
                    let phase = w * f64::from(k);
                    (re + weight * phase.cos(), im - weight * phase.sin())
                });
            f64::hypot(re, im)
        })
        .fold(1.0, f64::max);
    // A little more, for the frequencies between those checked.
    let scale = 1.0 / (peak * (1.0 + 1e-6));
    weights.reverse();
    #[expect(clippy::cast_possible_truncation, reason = "weights computed in f64")]
    weights.map(|w| (w * scale) as f32)
}

impl SincTable {
    /// Computes the kernels. It allocates, so make it outside the audio thread.
    #[must_use]
    pub fn new() -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a count of 64")]
        let phases = SINC_PHASES as f64;
        Self {
            kernels: (0..=SINC_PHASES)
                .map(|phase| {
                    #[expect(clippy::cast_precision_loss, reason = "an index up to 64")]
                    let fraction = phase as f64 / phases;
                    sinc_kernel(fraction)
                })
                .collect(),
        }
    }
}

impl DelayLine {
    /// The signal `delay` samples ago, as for [`DelayLine::read`], interpolated with a windowed sinc
    /// of [`SINC_POINTS`] points from a [`SincTable`]. Delays are clamped to 3, as the sinc reaches
    /// 3 samples to the newer side, and to `max_delay − 2`, as it reaches 4 to the older one.
    #[must_use]
    pub fn read_sinc(&self, delay: f32, table: &SincTable) -> f32 {
        let delay = if delay.is_nan() {
            3.0
        } else {
            delay.clamp(3.0, (self.max_delay() - 2.0).max(3.0))
        };
        let (i, fraction) = split(delay);
        #[expect(clippy::cast_precision_loss, reason = "a count of 64")]
        let (phase, blend) = split(fraction * SINC_PHASES as f32);
        // The phase is below SINC_PHASES, so both kernels exist.
        let kernels = table.kernels.get(phase).zip(table.kernels.get(phase + 1));
        kernels.map_or(0.0, |(first, second)| {
            let weight = |(a, b): (&f32, &f32)| a + (b - a) * blend;
            // The points from delay i + 4 to i − 3 lie side by side, unless they wrap around.
            let start = self.slot(i + 4);
            match self.buffer.get(start..start + SINC_POINTS) {
                Some(points) => points
                    .iter()
                    .zip(first.iter().zip(second).map(weight))
                    .map(|(x, w)| x * w)
                    .sum(),
                None => (0..SINC_POINTS)
                    .zip(first.iter().zip(second).map(weight))
                    .map(|(m, w)| self.tap(i + 4 - m) * w)
                    .sum(),
            }
        })
    }
}

/// Reads a [`DelayLine`] at a fractional delay through a first-order Thiran allpass, which passes
/// every frequency at its level, unlike the cubic interpolation of [`DelayLine::read`], which
/// lowers the highest ones. Meant for delays that stay or move slowly, e.g. those of the diffuser,
/// which follow the size: each reader has a state of its own, and a jump of the delay causes a short
/// transient.
///
/// ```
/// use cody_reverb_core::dsp::delay::{AllpassReader, DelayLine};
///
/// let mut line = DelayLine::new(16);
/// let mut reader = AllpassReader::default();
/// let mut out = Vec::new();
/// for n in 0..8 {
///     out.push(reader.read(&line, 2.0));
///     line.push(if n == 0 { 1.0 } else { 0.0 });
/// }
/// // A whole delay of 2, read before the next push, delays by 3 samples.
/// assert!((out[3] - 1.0).abs() < 1e-6);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AllpassReader {
    previous: f32,
}

impl AllpassReader {
    /// The signal `delay` samples ago, at least 0.5, as [`DelayLine::read`] counts it. Call it once
    /// per sample, as its state is the output of the call before.
    pub fn read(&mut self, line: &DelayLine, delay: f32) -> f32 {
        let delay = if delay.is_nan() {
            0.5
        } else {
            delay.clamp(0.5, line.max_delay())
        };
        // A whole part and a fraction from 0.5 to 1.5, where the allpass's delay is flattest.
        let (i, below) = split(delay - 0.5);
        let fraction = below + 0.5;
        let eta = (1.0 - fraction) / (1.0 + fraction);
        // y[n] = η·s[n] + s[n−1] − η·y[n−1], where s[n−1] is now one sample further back.
        let out = eta * (line.tap(i) - self.previous) + line.tap(i + 1);
        self.previous = super::flush(out);
        out
    }

    /// Clears the state, e.g. together with the line.
    pub fn reset(&mut self) {
        self.previous = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::{AllpassReader, DelayLine, SincTable, bessel_i0};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn whole_delays_return_the_samples_pushed() {
        let mut line = DelayLine::new(16);
        for x in 0..10 {
            line.push(f32::from(u8::try_from(x).unwrap()));
        }
        assert!(close(line.read(0.0), 9.0));
        assert!(close(line.read(3.0), 6.0));
        assert!(close(line.read(9.0), 0.0));
    }

    #[test]
    fn fractions_interpolate_a_line_exactly() {
        let mut line = DelayLine::new(16);
        for x in 0..12 {
            line.push(f32::from(u8::try_from(x).unwrap()));
        }
        // A cubic spline reproduces a straight line between its points.
        assert!(close(line.read(2.25), 8.75));
        assert!(close(line.read(5.5), 5.5));
        // Below 1, the newest sample stands in for the missing neighbour.
        assert!((line.read(0.5) - 10.5).abs() < 0.1);
    }

    #[test]
    fn delays_are_clamped() {
        let mut line = DelayLine::new(2);
        assert!(close(line.max_delay(), 1.0));
        line.push(1.0);
        line.push(2.0);
        assert!(close(line.read(-3.0), 2.0));
        assert!(close(line.read(f32::NAN), 2.0));
        assert!(line.read(100.0).is_finite());
    }

    #[test]
    fn the_line_wraps_around_and_clears() {
        let mut line = DelayLine::new(4);
        for x in 0..9 {
            line.push(f32::from(u8::try_from(x).unwrap()));
        }
        assert!(close(line.read(0.0), 8.0));
        assert!(close(line.read(1.0), 7.0));
        line.clear();
        assert!(close(line.read(0.0), 0.0));
    }

    /// The magnitude of a response at a frequency, as a share of the sample rate.
    fn magnitude(response: &[f32], frequency: f32) -> f32 {
        let (re, im) = response
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(re, im), (n, x)| {
                #[expect(clippy::cast_precision_loss, reason = "a test index")]
                let phase = -2.0 * core::f32::consts::PI * frequency * n as f32;
                (re + x * phase.cos(), im + x * phase.sin())
            });
        f32::hypot(re, im)
    }

    #[test]
    fn the_allpass_keeps_every_frequency_and_delays_by_the_fraction() {
        for delay in [0.5, 0.75, 1.0, 3.3, 7.5] {
            let mut line = DelayLine::new(64);
            let mut reader = AllpassReader::default();
            let response: Vec<f32> = (0..512)
                .map(|n| {
                    let out = reader.read(&line, delay);
                    line.push(if n == 0 { 1.0 } else { 0.0 });
                    out
                })
                .collect();
            for frequency in [0.01, 0.1, 0.25, 0.4, 0.49] {
                let gain = magnitude(&response, frequency);
                assert!(
                    (gain - 1.0).abs() < 1e-3,
                    "{gain} at {frequency} for {delay}"
                );
            }
            // At low frequencies the delay is the one asked for, plus the one of the push.
            #[expect(clippy::cast_precision_loss, reason = "a test index")]
            let centre: f32 = response.iter().enumerate().map(|(n, x)| n as f32 * x).sum();
            assert!(
                (centre - (delay + 1.0)).abs() < 0.05,
                "{centre} for {delay}"
            );
        }
    }

    #[test]
    fn the_allpass_clamps_and_resets() {
        let mut line = DelayLine::new(8);
        let mut reader = AllpassReader::default();
        line.push(1.0);
        assert!(reader.read(&line, f32::NAN).is_finite());
        assert!(reader.read(&line, 100.0).is_finite());
        assert!(reader.read(&line, -1.0).is_finite());
        reader.reset();
        assert_eq!(reader, AllpassReader::default());
    }

    #[test]
    fn the_sinc_keeps_the_highs_and_never_gains() {
        let table = SincTable::default();
        for delay in [3.0, 10.25, 10.5, 10.75, 20.9] {
            let mut line = DelayLine::new(64);
            let response: Vec<f32> = (0..64)
                .map(|n| {
                    line.push(if n == 0 { 1.0 } else { 0.0 });
                    line.read_sinc(delay, &table)
                })
                .collect();
            for (frequency, lowest) in [(0.0, 0.999), (0.1, 0.999), (0.175, 0.998), (0.25, 0.98)] {
                let gain = magnitude(&response, frequency);
                assert!(gain <= 1.0 + 1e-5, "{gain} at {frequency} for {delay}");
                assert!(gain > lowest, "{gain} at {frequency} for {delay}");
            }
            // Even at the Nyquist frequency it doesn't gain.
            assert!(magnitude(&response, 0.5) <= 1.0 + 1e-5);
            #[expect(clippy::cast_precision_loss, reason = "a test index")]
            let centre: f32 = response.iter().enumerate().map(|(n, x)| n as f32 * x).sum();
            assert!((centre - delay).abs() < 0.01, "{centre} for {delay}");
        }
    }

    #[test]
    fn the_sinc_reads_whole_delays_exactly_and_clamps() {
        let table = SincTable::new();
        let mut line = DelayLine::new(32);
        for x in 0..32 {
            line.push(f32::from(u8::try_from(x).unwrap()));
        }
        // Scaled down by a millionth, for safety.
        assert!((line.read_sinc(5.0, &table) - 26.0).abs() < 1e-4);
        assert!((line.read_sinc(0.0, &table) - 28.0).abs() < 1e-4);
        assert!((line.read_sinc(f32::NAN, &table) - 28.0).abs() < 1e-4);
        assert!(line.read_sinc(1e9, &table).is_finite());
        assert!((bessel_i0(0.0) - 1.0).abs() < 1e-12);
        assert!((bessel_i0(1.0) - 1.266_065_878).abs() < 1e-9);
    }
}
