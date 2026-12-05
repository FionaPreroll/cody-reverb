//! Onsets, where notes and hits begin, found as the signal comes in: the SuperFlux of Böck and
//! Widmer ("Maximum filter vibrato suppression for onset detection", DAFx 2013), with its online
//! peak picking, and the attack then placed to the sample.
//!
//! Every 5 ms, the last 46.4 ms of the signal, Hann-windowed, go through the FFT, the magnitudes
//! through triangular filters of 24 bands per octave from 30 Hz to 17 kHz, and the bands through
//! log10(1 + x). The flux is the sum of how much each band rose since the frame 10 ms before, after
//! a maximum filter over three bands of that frame, which keeps vibrato from counting as onsets. A
//! frame holds an onset when its flux is the largest of the last 10 ms and above the mean of the
//! last 150 ms by the threshold, and the frame before that held none in the last 30 ms. These are
//! SuperFlux's values; the reference implementation (github.com/CPJKU/SuperFlux) analyses 2048
//! samples at 44.1 kHz with a hop of 5 ms.
//!
//! The frames tell an onset to 5 ms; the attack is then found in the samples: the millisecond whose
//! level rose most, and in it and the one before, the first sample at half its peak.
//!
//! The sample rate doesn't change what it finds: rates above 64 kHz are halved for the analysis,
//! and the filters are triangles in Hz, at the frequencies that SuperFlux's 2048 bins at 44.1 kHz
//! give them, weighted by the width of the bins.
//!
//! ```
//! use cody_dsp::onset::Detector;
//!
//! let rate = 48_000.0;
//! let mut detector = Detector::new(rate);
//! let mut found = Vec::new();
//! for n in 0..24_000 {
//!     // Silence, then a decaying tone from 0.25 s on.
//!     let t = n as f32 / rate;
//!     let x = if t < 0.25 { 0.0 } else { (6_000.0 * t).sin() * (-(t - 0.25) / 0.05).exp() };
//!     if let Some(age) = detector.push(x) {
//!         found.push(t - age);
//!     }
//! }
//! assert_eq!(found.len(), 1);
//! assert!((found[0] - 0.25).abs() < 0.001);
//! ```

use crate::fft::Fft;
use crate::halfband::Downsampler;

/// The length of a frame: SuperFlux's 2048 samples at 44.1 kHz.
pub const WINDOW_SECONDS: f32 = 2_048.0 / 44_100.0;
/// The time from one frame to the next, 200 frames a second.
pub const HOP_SECONDS: f32 = 0.005;
/// The filters' bands per octave.
pub const BANDS_PER_OCTAVE: f32 = 24.0;
/// The middle of the lowest band.
pub const LOWEST_HZ: f32 = 30.0;
/// The highest frequency of the bands.
pub const HIGHEST_HZ: f32 = 17_000.0;
/// How far back an onset must be the largest flux.
pub const PRE_MAX_SECONDS: f32 = 0.01;
/// How far back the mean of the flux reaches.
pub const PRE_AVERAGE_SECONDS: f32 = 0.15;
/// The shortest time between two onsets.
pub const COMBINE_SECONDS: f32 = 0.03;
/// By how much the flux must exceed its mean for an onset, by default.
pub const THRESHOLD: f32 = 1.1;
/// The resolution at which SuperFlux places its bands: 2048 bins at 44.1 kHz.
pub const REFERENCE_BIN_HZ: f32 = 44_100.0 / 2_048.0;
/// The highest rate of the analysis: higher rates are halved.
pub const MAX_ANALYSIS_RATE: f32 = 64_000.0;
/// The blocks in which the attack is looked for.
pub const ATTACK_BLOCK_SECONDS: f32 = 0.001;

/// A band of the filters: its first bin and where its weights are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Band {
    first: usize,
    offset: usize,
    count: usize,
}

/// Finds onsets in a signal as it comes in, sample by sample, without allocating once made.
#[derive(Debug, Clone)]
pub struct Detector {
    /// The halvings of the rate before the analysis, each with the first sample of a pair.
    halvings: Vec<(Downsampler, Option<f32>)>,
    /// The rate of the analysis.
    rate: f32,
    fft: Fft,
    /// The Hann window of a frame, scaled to SuperFlux's 2048 samples.
    window: Vec<f32>,
    /// The last samples, as long as the FFT, and where the next goes.
    ring: Vec<f32>,
    written: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    bands: Vec<Band>,
    weights: Vec<f32>,
    /// The bands of the last frames, the one the flux compares with first and the newest last.
    history: Vec<Vec<f32>>,
    /// The flux of the last frames, the newest last.
    flux: Vec<f32>,
    /// Samples of the analysis per frame, and until the next.
    hop: f64,
    until: f64,
    /// Frames since the last frame that held an onset.
    since: usize,
    pre_max: usize,
    combine: usize,
    attack_block: usize,
    threshold: f32,
}

impl Detector {
    /// A detector for a sample rate, with the threshold [`THRESHOLD`].
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let mut rate = sample_rate.max(1_000.0);
        let mut halvings = Vec::new();
        while rate > MAX_ANALYSIS_RATE {
            rate *= 0.5;
            halvings.push((Downsampler::new(), None));
        }
        let length = crate::capacity(crate::samples(WINDOW_SECONDS, rate).round()).max(16);
        let fft = Fft::new(length);
        let size = fft.size();
        #[expect(clippy::cast_precision_loss, reason = "a frame's length")]
        let window = {
            let last = (length - 1) as f32;
            let scale = 2_048.0 / length as f32;
            (0..length)
                .map(|n| scale * (0.5 - 0.5 * (core::f32::consts::TAU * n as f32 / last).cos()))
                .collect()
        };
        let (bands, weights) = filters(rate, size);
        let frames = |seconds: f32| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a few frames"
            )]
            let frames = (seconds / HOP_SECONDS).round() as usize;
            frames
        };
        // The frame the flux compares with: where the window has fallen to half, a quarter of it
        // from its middle, as SuperFlux's ratio of 0.5 gives.
        let lag = frames(WINDOW_SECONDS / 4.0).max(1);
        let band_count = bands.len();
        Self {
            halvings,
            rate,
            fft,
            window,
            ring: vec![0.0; size],
            written: 0,
            re: vec![0.0; size],
            im: vec![0.0; size],
            bands,
            weights,
            history: vec![vec![0.0; band_count]; lag + 1],
            flux: vec![0.0; frames(PRE_AVERAGE_SECONDS) + 1],
            hop: f64::from(HOP_SECONDS * rate),
            until: f64::from(HOP_SECONDS * rate),
            since: usize::MAX,
            pre_max: frames(PRE_MAX_SECONDS),
            combine: frames(COMBINE_SECONDS),
            attack_block: crate::capacity(crate::samples(ATTACK_BLOCK_SECONDS, rate).round()),
            threshold: THRESHOLD,
        }
    }

    /// Forgets the signal so far.
    pub fn reset(&mut self) {
        for (down, held) in &mut self.halvings {
            down.reset();
            *held = None;
        }
        self.ring.fill(0.0);
        self.written = 0;
        for frame in &mut self.history {
            frame.fill(0.0);
        }
        self.flux.fill(0.0);
        self.until = self.hop;
        self.since = usize::MAX;
    }

    /// Sets by how much the flux must exceed its mean for an onset: lower finds more.
    pub fn set_threshold(&mut self, threshold: f32) {
        self.threshold = threshold;
    }

    /// Takes the next sample. When it completes a frame that holds an onset, returns how long ago
    /// its attack began, in seconds.
    pub fn push(&mut self, x: f32) -> Option<f32> {
        let mut sample = Some(x);
        for (down, held) in &mut self.halvings {
            sample = sample.and_then(|x| {
                held.take().map_or_else(
                    || {
                        *held = Some(x);
                        None
                    },
                    |first| Some(down.process(first, x)),
                )
            });
        }
        sample.and_then(|x| self.analyse(x))
    }

    /// Takes the next sample at the rate of the analysis.
    fn analyse(&mut self, x: f32) -> Option<f32> {
        // The slot is always there: the position is masked to the length.
        for slot in self.ring.iter_mut().skip(self.written).take(1) {
            *slot = crate::flush(x);
        }
        self.written = (self.written + 1) % self.ring.len().max(1);
        self.until -= 1.0;
        if self.until > 0.0 {
            return None;
        }
        self.until += self.hop;
        self.frame()
            .then(|| self.attack())
            .map(|samples| samples / self.rate)
    }

    /// Analyses the last frame, and tells whether it holds an onset.
    fn frame(&mut self) -> bool {
        let length = self.window.len();
        let samples = recent(&self.ring, self.written, length);
        for (slot, (x, w)) in self.re.iter_mut().zip(samples.zip(&self.window)) {
            *slot = x * w;
        }
        for slot in self.re.iter_mut().skip(length) {
            *slot = 0.0;
        }
        self.im.fill(0.0);
        self.fft.forward(&mut self.re, &mut self.im);
        // The magnitudes up to half the rate, which the bands reach at most.
        let half = self.re.len() / 2 + 1;
        for (re, im) in self.re.iter_mut().zip(&self.im).take(half) {
            *re = re.mul_add(*re, im * im).sqrt();
        }
        // The oldest frame becomes the newest.
        self.history.rotate_left(1);
        let frames = self.history.len().saturating_sub(1);
        let (compared, newest) = self.history.split_at_mut(frames);
        let mut flux = 0.0;
        for (now, (band, maximum)) in newest
            .iter_mut()
            .flatten()
            .zip(self.bands.iter().zip(maximum_of_three(compared.first())))
        {
            let weights = self.weights.iter().skip(band.offset).take(band.count);
            let magnitudes = self.re.iter().skip(band.first);
            let sum: f32 = weights.zip(magnitudes).map(|(w, m)| w * m).sum();
            *now = (1.0 + sum).log10();
            flux += (*now - maximum).max(0.0);
        }
        self.flux.rotate_left(1);
        for last in self.flux.iter_mut().rev().take(1) {
            *last = flux;
        }
        #[expect(clippy::cast_precision_loss, reason = "a few frames")]
        let mean = self.flux.iter().sum::<f32>() / self.flux.len().max(1) as f32;
        let largest = self
            .flux
            .iter()
            .rev()
            .take(self.pre_max + 1)
            .all(|earlier| flux >= *earlier);
        self.since = self.since.saturating_add(1);
        if !(largest && flux >= mean + self.threshold) {
            return false;
        }
        let combined = self.since <= self.combine;
        self.since = 0;
        !combined
    }

    /// How many samples ago, at the rate of the analysis, the attack of the onset in the last
    /// frame began: in its second half, the block whose level rose most, and in it and the block
    /// before, the first sample at half its peak.
    fn attack(&self) -> f32 {
        let block = self.attack_block;
        let blocks = self.window.len() / 2 / block;
        let length = (blocks + 1) * block;
        let rms = |index: usize| {
            let samples = recent(&self.ring, self.written, length);
            let sum: f32 = samples.skip(index * block).take(block).map(|x| x * x).sum();
            sum.sqrt()
        };
        let (rise, _) = (1..=blocks)
            .map(|index| (index, rms(index) - rms(index - 1)))
            .fold((1, f32::MIN), |best, (index, rise)| {
                if rise > best.1 { (index, rise) } else { best }
            });
        let peak = recent(&self.ring, self.written, length)
            .skip(rise * block)
            .take(block)
            .fold(0.0_f32, |peak, x| peak.max(x.abs()));
        let start = recent(&self.ring, self.written, length)
            .skip((rise - 1) * block)
            .take(2 * block)
            .position(|x| x.abs() >= 0.5 * peak)
            .map_or(rise * block, |position| (rise - 1) * block + position);
        #[expect(clippy::cast_precision_loss, reason = "a frame's samples")]
        let ago = (length - start) as f32;
        ago
    }
}

/// The last `count` samples of a ring whose next slot is `written`, the oldest first.
fn recent(ring: &[f32], written: usize, count: usize) -> impl Iterator<Item = f32> + '_ {
    let (newer, older) = ring.split_at(written.min(ring.len()));
    older
        .iter()
        .chain(newer)
        .copied()
        .skip(ring.len().saturating_sub(count))
}

/// Each band of a frame as the largest of it and its neighbours; zeros without a frame.
fn maximum_of_three(frame: Option<&Vec<f32>>) -> impl Iterator<Item = f32> + '_ {
    let bands = frame.map_or(&[][..], Vec::as_slice);
    let lower = core::iter::once(f32::MIN).chain(bands.iter().copied());
    let upper = bands
        .iter()
        .copied()
        .skip(1)
        .chain(core::iter::once(f32::MIN));
    bands
        .iter()
        .zip(lower.zip(upper))
        .map(|(band, (lower, upper))| band.max(lower).max(upper))
        .chain(core::iter::repeat(0.0))
}

/// The triangular filters for an FFT of `size` at a rate: SuperFlux's bands, 24 per octave from
/// 30 Hz to 17 kHz, each spanning from the middle of the band below to the middle of the band
/// above, at the bins of 2048 at 44.1 kHz that their frequencies round to, without repeats; in
/// Hz, weighted by the bins' width at this rate relative to there.
fn filters(rate: f32, size: usize) -> (Vec<Band>, Vec<f32>) {
    let mut middles: Vec<f32> = Vec::new();
    for k in 0_u16.. {
        let hz = LOWEST_HZ * (f32::from(k) / BANDS_PER_OCTAVE).exp2();
        if hz > HIGHEST_HZ {
            break;
        }
        let bin = (hz / REFERENCE_BIN_HZ).round() * REFERENCE_BIN_HZ;
        if middles.last().is_none_or(|last| bin > *last) {
            middles.push(bin);
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "an FFT's size")]
    let bin_hz = rate / size as f32;
    let scale = bin_hz / REFERENCE_BIN_HZ;
    let (mut bands, mut weights) = (Vec::new(), Vec::new());
    let triples = middles
        .iter()
        .zip(middles.iter().skip(1))
        .zip(middles.iter().skip(2));
    for ((&low, &middle), &high) in triples {
        let offset = weights.len();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "bins of an FFT"
        )]
        let first = (low / bin_hz).floor() as usize + 1;
        #[expect(clippy::cast_precision_loss, reason = "bins of an FFT")]
        let hz = |bin: usize| bin as f32 * bin_hz;
        let count = (first..=size / 2).take_while(|bin| hz(*bin) < high).count();
        weights.extend((first..first + count).map(|bin| {
            let f = hz(bin);
            let rise = if f < middle {
                (f - low) / (middle - low)
            } else {
                (high - f) / (high - middle)
            };
            rise * scale
        }));
        bands.push(Band {
            first,
            offset,
            count,
        });
    }
    (bands, weights)
}

#[cfg(test)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "times and counts of samples in tests"
)]
mod tests {
    use super::{Detector, filters};
    use crate::lfo::Rng;

    const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    /// Runs a signal through a detector and returns the times its onsets began, in seconds.
    fn onsets(
        detector: &mut Detector,
        rate: f32,
        signal: impl Fn(f32) -> f32,
        seconds: f32,
    ) -> Vec<f32> {
        let count = (seconds * rate) as usize;
        (0..count)
            .filter_map(|n| {
                let t = n as f32 / rate;
                detector.push(signal(t)).map(|age| t - age)
            })
            .collect()
    }

    /// Hits that decay, at the given times and levels: 20 partials from 100 Hz to 10 kHz, with
    /// phases at random, the same at every rate.
    fn hits(times: &'static [(f32, f32)]) -> impl Fn(f32) -> f32 {
        let mut rng = Rng::new(7);
        let partials: Vec<(f32, f32)> = (0..20)
            .map(|i| {
                let hz = 100.0 * 100.0_f32.powf(i as f32 / 19.0);
                (hz, core::f32::consts::PI * rng.next_bipolar())
            })
            .collect();
        move |t| {
            let sound: f32 = partials
                .iter()
                .map(|(hz, phase)| (core::f32::consts::TAU * hz * t + phase).sin())
                .sum::<f32>()
                / 20.0_f32.sqrt();
            times
                .iter()
                .filter(|(at, _)| t >= *at)
                .map(|(at, level)| sound * level * (-(t - at) / 0.04).exp())
                .sum()
        }
    }

    #[test]
    fn hits_are_found_where_they_begin_at_every_rate() {
        const TIMES: [(f32, f32); 6] = [
            (0.3, 0.5),
            (0.55, 0.2),
            (0.8, 0.8),
            (1.05, 0.1),
            (1.4, 0.5),
            (1.45, 0.5),
        ];
        for rate in RATES {
            let mut detector = Detector::new(rate);
            let found = onsets(&mut detector, rate, hits(&TIMES), 2.0);
            assert_eq!(found.len(), TIMES.len(), "{rate} Hz: {found:?}");
            for (found, (at, _)) in found.iter().zip(TIMES) {
                assert!((found - at).abs() < 0.000_5, "{rate} Hz: {found} for {at}");
            }
        }
    }

    #[test]
    fn a_tone_with_vibrato_begins_once() {
        for rate in RATES {
            let mut detector = Detector::new(rate);
            let tone = |t: f32| {
                if t < 0.2 {
                    return 0.0;
                }
                // 440 Hz, a quarter tone up and down five times a second.
                let phase = 440.0 * t
                    + 0.5 / 12.0 * 440.0 / (5.0 * core::f32::consts::TAU)
                        * (1.0 - (5.0 * core::f32::consts::TAU * t).cos())
                        * core::f32::consts::LN_2;
                0.5 * (core::f32::consts::TAU * phase).sin()
            };
            let found = onsets(&mut detector, rate, tone, 2.0);
            assert_eq!(found.len(), 1, "{rate} Hz: {found:?}");
            assert!((found[0] - 0.2).abs() < 0.001);
        }
    }

    #[test]
    fn the_threshold_and_reset() {
        const TIMES: [(f32, f32); 2] = [(0.3, 0.5), (0.6, 0.5)];
        // Hits closer than 30 ms are one onset.
        const CLOSE: [(f32, f32); 2] = [(0.3, 0.5), (0.31, 0.9)];
        let rate = 48_000.0;
        let mut detector = Detector::new(rate);
        detector.set_threshold(100.0);
        assert_eq!(onsets(&mut detector, rate, hits(&TIMES), 1.0), []);
        detector.set_threshold(super::THRESHOLD);
        detector.reset();
        assert_eq!(onsets(&mut detector, rate, hits(&TIMES), 1.0).len(), 2);
        let mut halved = Detector::new(96_000.0);
        halved.push(1.0);
        halved.reset();
        assert_eq!(halved.halvings[0].1, None);
        let mut detector = Detector::new(rate);
        assert_eq!(onsets(&mut detector, rate, hits(&CLOSE), 1.0).len(), 1);
    }

    #[test]
    fn odd_rates_and_the_filters() {
        // Nonsense rates analyse as 1 kHz, without failing.
        let mut detector = Detector::new(f32::NAN);
        assert_eq!(detector.rate, 1_000.0);
        for n in 0..2_000 {
            detector.push((n % 7) as f32);
        }
        // At SuperFlux's resolution, the filters are its: the first rises from bin 1 to 2.
        let (bands, weights) = filters(44_100.0, 2_048);
        assert!(bands.len() > 130 && bands.len() < 150, "{}", bands.len());
        assert_eq!((bands[0].first, bands[0].count), (2, 1));
        assert!((weights[0] - 1.0).abs() < 1e-6);
        // At a finer resolution, as much weight lies on each band.
        let (fine, fine_weights) = filters(48_000.0, 4_096);
        assert_eq!(fine.len(), bands.len());
        let total = |bands: &[super::Band], weights: &[f32], index: usize| -> f32 {
            let band = bands[index];
            weights[band.offset..band.offset + band.count].iter().sum()
        };
        for index in [40, 80, 120] {
            let (coarse, fine) = (
                total(&bands, &weights, index),
                total(&fine, &fine_weights, index),
            );
            assert!(
                (coarse / fine - 1.0).abs() < 0.2,
                "{index}: {coarse} {fine}"
            );
        }
    }
}
