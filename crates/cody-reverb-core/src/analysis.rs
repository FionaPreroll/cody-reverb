//! Measurements of the sound, for the tests and for `cargo xtask measure`: impulse responses, octave
//! bands, the energy decay curve by Schroeder's backward integration, and the reverberation time
//! from it. They run offline and allocate, unlike the signal processing.
//!
//! ```
//! use cody_reverb_core::analysis::reverberation_time;
//!
//! // A decay of 60 dB per second, sampled at 1 kHz.
//! let decay: Vec<f32> = (0..2_000).map(|n| 10f32.powf(-3.0 * n as f32 / 1_000.0)).collect();
//! let t60 = reverberation_time(&decay, 1_000.0).unwrap();
//! assert!((t60 - 1.0).abs() < 0.01);
//! ```

use core::f64::consts::PI;

use crate::reverb::{Reverb, Settings};

/// The centres of the octave bands that [`decay_by_band`] measures, in Hz.
pub const OCTAVES: [f32; 8] = [
    125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

/// The range of the energy decay curve the reverberation time is fitted to, in dB below its start:
/// T20, from −5 to −25 dB, extrapolated to 60 dB.
pub const FIT_FROM_DB: f32 = -5.0;
/// See [`FIT_FROM_DB`].
pub const FIT_TO_DB: f32 = -25.0;

/// The left and the right channel of the reverb's wet response to an impulse in both channels, for
/// `seconds` at a sample rate in Hz.
#[must_use]
pub fn impulse_response(settings: &Settings, sample_rate: f32, seconds: f32) -> [Vec<f32>; 2] {
    let mut reverb = Reverb::new(sample_rate);
    reverb.set(settings);
    reverb.reset();
    let length = crate::dsp::capacity(crate::dsp::samples(seconds, sample_rate));
    let (left, right) = (0..length)
        .map(|n| {
            let x = if n == 0 { 1.0 } else { 0.0 };
            reverb.process(x, x)
        })
        .unzip();
    [left, right]
}

/// A second-order bandpass of one octave around a centre in Hz, after the Audio EQ Cookbook, in
/// f64.
#[derive(Debug, Clone, Copy)]
struct Bandpass {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Bandpass {
    fn new(centre: f32, sample_rate: f32) -> Self {
        let w0 = 2.0 * PI * f64::from(centre) / f64::from(sample_rate);
        // One octave between the -3 dB points.
        let alpha = w0.sin() * (core::f64::consts::LN_2 / 2.0 * w0 / w0.sin()).sinh();
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w0.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        (self.x2, self.x1) = (self.x1, x);
        (self.y2, self.y1) = (self.y1, y);
        y
    }
}

/// A signal filtered to the octave around a centre in Hz, through two bandpasses in series, which
/// fall off more steeply than one.
#[must_use]
pub fn octave_band(signal: &[f32], centre: f32, sample_rate: f32) -> Vec<f32> {
    let mut first = Bandpass::new(centre, sample_rate);
    let mut second = Bandpass::new(centre, sample_rate);
    #[expect(clippy::cast_possible_truncation, reason = "a filtered f32 signal")]
    signal
        .iter()
        .map(|x| second.process(first.process(f64::from(*x))) as f32)
        .collect()
}

/// The energy decay curve of an impulse response after Schroeder (1965): for each sample, the
/// energy from there to the end, in dB relative to the whole energy. Empty for a silent signal.
#[must_use]
pub fn energy_decay_db(signal: &[f32]) -> Vec<f32> {
    let total: f64 = signal.iter().map(|x| f64::from(*x).powi(2)).sum();
    if total <= 0.0 || !total.is_finite() {
        return Vec::new();
    }
    let mut remaining = total;
    signal
        .iter()
        .map(|x| {
            let db = 10.0 * (remaining.max(1e-300) / total).log10();
            remaining -= f64::from(*x).powi(2);
            #[expect(clippy::cast_possible_truncation, reason = "a level in dB")]
            let db = db as f32;
            db
        })
        .collect()
}

/// The reverberation time T60 in seconds of an impulse response at a sample rate in Hz: the slope
/// of a straight line fitted to its energy decay curve from [`FIT_FROM_DB`] to [`FIT_TO_DB`],
/// extrapolated to 60 dB. None if the curve doesn't fall through that range.
#[must_use]
pub fn reverberation_time(signal: &[f32], sample_rate: f32) -> Option<f32> {
    let curve = energy_decay_db(signal);
    // The least-squares line through the points (time, level): sums of t, y, t² and t·y.
    let (mut count, mut times, mut levels, mut squares, mut products) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, db) in curve.iter().enumerate() {
        if (FIT_TO_DB..=FIT_FROM_DB).contains(db) {
            #[expect(clippy::cast_precision_loss, reason = "a sample index")]
            let t = i as f64 / f64::from(sample_rate);
            let y = f64::from(*db);
            count += 1.0;
            times += t;
            levels += y;
            squares += t * t;
            products += t * y;
        }
    }
    let denominator = count * squares - times * times;
    if count < 2.0 || denominator <= 0.0 {
        return None;
    }
    let slope = (count * products - times * levels) / denominator;
    #[expect(clippy::cast_possible_truncation, reason = "a time in seconds")]
    (slope < 0.0).then(|| (-60.0 / slope) as f32)
}

/// The reverberation time of an impulse response in each band of [`OCTAVES`] below the Nyquist
/// frequency, as pairs of the band's centre and the time; a band without a decay is left out.
#[must_use]
pub fn decay_by_band(signal: &[f32], sample_rate: f32) -> Vec<(f32, f32)> {
    OCTAVES
        .iter()
        .filter(|centre| **centre * std::f32::consts::SQRT_2 < 0.5 * sample_rate)
        .filter_map(|centre| {
            reverberation_time(&octave_band(signal, *centre, sample_rate), sample_rate)
                .map(|t60| (*centre, t60))
        })
        .collect()
}

/// The power spectrum of a signal whose length is a power of two, by a radix-2 FFT in f64: the
/// squared magnitude of each bin from 0 Hz to half the sample rate, `len / 2 + 1` of them, each
/// `sample_rate / len` wide. Empty if the length isn't a power of two.
#[must_use]
pub fn power_spectrum(signal: &[f32]) -> Vec<f64> {
    let n = signal.len();
    if !n.is_power_of_two() || n < 2 {
        return Vec::new();
    }
    let bits = n.trailing_zeros();
    // The samples in bit-reversed order.
    let mut re: Vec<f64> = (0..n)
        .map(|i| {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            signal.get(j).copied().map_or(0.0, f64::from)
        })
        .collect();
    let mut im = vec![0.0; n];
    let mut size = 2;
    while size <= n {
        #[expect(clippy::cast_precision_loss, reason = "a power of two below 2^32")]
        let angle = -2.0 * PI / size as f64;
        for (re_block, im_block) in re.chunks_exact_mut(size).zip(im.chunks_exact_mut(size)) {
            let (re_a, re_b) = re_block.split_at_mut(size / 2);
            let (im_a, im_b) = im_block.split_at_mut(size / 2);
            let pairs = re_a
                .iter_mut()
                .zip(re_b.iter_mut())
                .zip(im_a.iter_mut().zip(im_b.iter_mut()));
            for (k, ((ar, br), (ai, bi))) in pairs.enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "an index below 2^32")]
                let (sin, cos) = (angle * k as f64).sin_cos();
                let (tr, ti) = (*br * cos - *bi * sin, *br * sin + *bi * cos);
                (*ar, *br) = (*ar + tr, *ar - tr);
                (*ai, *bi) = (*ai + ti, *ai - ti);
            }
        }
        size *= 2;
    }
    re.iter()
        .zip(&im)
        .take(n / 2 + 1)
        .map(|(r, i)| r * r + i * i)
        .collect()
}

/// The level in dB of a signal's energy relative to that of a unit impulse.
#[must_use]
pub fn energy_db(signal: &[f32]) -> f32 {
    let energy: f32 = signal.iter().map(|x| x * x).sum();
    10.0 * energy.max(1e-30).log10()
}

#[cfg(test)]
mod tests {
    use super::{
        decay_by_band, energy_db, energy_decay_db, impulse_response, octave_band, power_spectrum,
        reverberation_time,
    };
    use crate::reverb::Settings;

    /// White noise from a xorshift generator, decaying by 60 dB in `t60` seconds.
    fn decaying_noise(t60: f32, sample_rate: f32, seconds: f32) -> Vec<f32> {
        let mut state: u32 = 0x1234_5678;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "test signals"
        )]
        (0..(seconds * sample_rate) as usize)
            .map(|n| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let noise = state as f32 / u32::MAX as f32 * 2.0 - 1.0;
                noise * 10f32.powf(-3.0 * n as f32 / sample_rate / t60)
            })
            .collect()
    }

    #[test]
    fn decaying_noise_has_its_reverberation_time_in_every_band() {
        let rate = 48_000.0;
        let noise = decaying_noise(0.8, rate, 1.5);
        let t60 = reverberation_time(&noise, rate).unwrap();
        assert!((t60 - 0.8).abs() < 0.02, "{t60}");
        let bands = decay_by_band(&noise, rate);
        // All eight octaves fit below 24 kHz; at 44.1 kHz the top one doesn't.
        assert_eq!(bands.len(), 8);
        assert_eq!(decay_by_band(&noise, 44_100.0).len(), 7);
        for (centre, t60) in bands {
            // The lowest octave holds the fewest independent samples, so its estimate varies most.
            let tolerance = if centre < 200.0 { 0.15 } else { 0.05 };
            assert!((t60 - 0.8).abs() < tolerance, "{t60} at {centre}");
        }
    }

    #[test]
    fn a_band_keeps_its_centre_and_drops_the_others() {
        let rate = 48_000.0;
        let tone = |frequency: f32| -> Vec<f32> {
            #[expect(clippy::cast_precision_loss, reason = "a test index")]
            (0..48_000)
                .map(|n| (2.0 * core::f32::consts::PI * frequency * n as f32 / rate).sin())
                .collect()
        };
        let pass = energy_db(&octave_band(&tone(1_000.0), 1_000.0, rate));
        let stop = energy_db(&octave_band(&tone(8_000.0), 1_000.0, rate));
        assert!((pass - energy_db(&tone(1_000.0))).abs() < 0.5, "{pass}");
        assert!(pass - stop > 30.0, "{pass} {stop}");
    }

    #[test]
    fn silence_and_signals_without_decay_have_no_reverberation_time() {
        assert_eq!(energy_decay_db(&[0.0; 16]), [] as [f32; 0]);
        assert!(reverberation_time(&[0.0; 16], 48_000.0).is_none());
        // A single sample falls from 0 dB straight to nothing, with no point in the range.
        assert!(reverberation_time(&[1.0], 48_000.0).is_none());
        // A rising signal has its energy at the end: the curve falls, but only at the very end.
        let rising: Vec<f32> = (0..100).map(|n| if n == 99 { 1.0 } else { 0.0 }).collect();
        assert!(reverberation_time(&rising, 48_000.0).is_none());
        assert!(energy_db(&[]) < -290.0);
    }

    #[test]
    fn the_spectrum_of_a_tone_is_one_bin() {
        let n = 1_024;
        #[expect(clippy::cast_precision_loss, reason = "test indices")]
        let tone: Vec<f32> = (0..n)
            .map(|i| (2.0 * core::f32::consts::PI * 64.0 * i as f32 / n as f32).cos())
            .collect();
        let spectrum = power_spectrum(&tone);
        assert_eq!(spectrum.len(), n / 2 + 1);
        // (N/2)² at the tone's bin, nothing elsewhere.
        assert!((spectrum[64] / (512.0 * 512.0) - 1.0).abs() < 1e-6);
        let rest: f64 = spectrum
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != 64)
            .map(|(_, p)| p)
            .sum();
        // Only the rounding of the f32 tone, 140 dB down.
        assert!(rest < 1e-3, "{rest}");
        assert_eq!(power_spectrum(&tone[..1_000]), [] as [f64; 0]);
        assert_eq!(power_spectrum(&[]), [] as [f64; 0]);
    }

    #[test]
    fn the_impulse_response_has_both_channels() {
        let settings = Settings {
            mix: 1.0,
            ..Settings::default()
        };
        let [left, right] = impulse_response(&settings, 48_000.0, 0.5);
        assert_eq!(left.len(), 24_000);
        assert_eq!(right.len(), 24_000);
        assert!(energy_db(&left) > -40.0);
    }
}
