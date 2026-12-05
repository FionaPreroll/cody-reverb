//! A stereo recording of the last seconds of a signal, read at any position since, between samples
//! too: what a cutter replays, or a sampler holds.
//!
//! Positions count the samples pushed since the recorder was made or cleared, as f64, which holds
//! whole numbers exactly up to 2^53: years of audio, where an f32 delay would lose the fractions
//! of a sample after a few seconds at 192 kHz.
//!
//! ```
//! use cody_dsp::record::Recorder;
//!
//! let mut recorder = Recorder::new(16);
//! for x in [0.0, 1.0, 2.0, 3.0] {
//!     recorder.push(x, -x);
//! }
//! assert_eq!(recorder.newest(), 3.0);
//! assert_eq!(recorder.read(2.0), (2.0, -2.0));
//! assert!((recorder.read(1.5).0 - 1.5).abs() < 1e-6);
//! ```

/// A stereo recording of the last samples pushed, allocated once for its length.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorder {
    left: Vec<f32>,
    right: Vec<f32>,
    /// The length less 1, a power of two less 1.
    mask: usize,
    /// The number of samples pushed since it was made or cleared.
    written: u64,
}

impl Recorder {
    /// A recorder that holds at least `capacity` samples of each channel, and at least 4: the next
    /// power of two.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let length = capacity.max(4).next_power_of_two();
        Self {
            left: vec![0.0; length],
            right: vec![0.0; length],
            mask: length - 1,
            written: 0,
        }
    }

    /// Forgets everything recorded, e.g. when the host resets the plugin.
    pub fn clear(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.written = 0;
    }

    /// Records the next sample of each channel.
    pub fn push(&mut self, left: f32, right: f32) {
        let slot = self.slot(self.written);
        // The slot is always there: the position is masked to the length.
        for sample in self.left.iter_mut().skip(slot).take(1) {
            *sample = super::flush(left);
        }
        for sample in self.right.iter_mut().skip(slot).take(1) {
            *sample = super::flush(right);
        }
        self.written += 1;
    }

    /// The position of the sample pushed last, or −1 before the first.
    #[must_use]
    pub fn newest(&self) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "exact below 2^53 samples")]
        let written = self.written as f64;
        written - 1.0
    }

    /// The position of the oldest sample still held.
    #[must_use]
    pub fn oldest(&self) -> f64 {
        let held = self.mask as u64 + 1;
        #[expect(clippy::cast_precision_loss, reason = "exact below 2^53 samples")]
        let oldest = self.written.saturating_sub(held) as f64;
        oldest
    }

    /// The slot of a position.
    fn slot(&self, position: u64) -> usize {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "masked to the length, which is a usize"
        )]
        let slot = (position & self.mask as u64) as usize;
        slot
    }

    /// Both channels at a whole position, which must be held.
    fn tap(&self, position: u64) -> (f32, f32) {
        let slot = self.slot(position);
        (
            self.left.get(slot).copied().unwrap_or(0.0),
            self.right.get(slot).copied().unwrap_or(0.0),
        )
    }

    /// Both channels at a position, interpolated with a cubic Hermite spline between whole
    /// samples. Positions beyond what is held, before or after, and NaN, read the nearest sample
    /// held; before the first sample is pushed, everything reads 0.
    #[must_use]
    pub fn read(&self, position: f64) -> (f32, f32) {
        let newest = self.newest();
        if newest < 0.0 {
            return (0.0, 0.0);
        }
        let position = if position.is_nan() {
            newest
        } else {
            position.clamp(self.oldest(), newest)
        };
        let floor = position.floor();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the fraction of a sample, from 0 to 1"
        )]
        let t = (position - floor) as f32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a position from 0 to the newest, below 2^53"
        )]
        let i = floor as u64;
        // The neighbours past the ends stand in for the samples not held.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positions from 0 to the newest, below 2^53"
        )]
        let (first, last) = (self.oldest() as u64, newest as u64);
        let at = |p: u64| self.tap(p.clamp(first, last));
        let older = at(i.saturating_sub(1));
        let (y0, y1, y2) = (at(i), at(i + 1), at(i + 2));
        let hermite = |ym: f32, y0: f32, y1: f32, y2: f32| {
            let c1 = 0.5 * (y1 - ym);
            let c2 = ym - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
            let c3 = 0.5 * (y2 - ym) + 1.5 * (y0 - y1);
            ((c3 * t + c2) * t + c1) * t + y0
        };
        (
            hermite(older.0, y0.0, y1.0, y2.0),
            hermite(older.1, y0.1, y1.1, y2.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Recorder;

    #[test]
    fn it_reads_what_was_pushed_and_between_it() {
        let mut recorder = Recorder::new(64);
        assert_eq!(recorder.read(0.0), (0.0, 0.0));
        assert!((recorder.newest() + 1.0).abs() < f64::EPSILON);
        // A line is read exactly between its samples, too.
        for i in 0..40_u8 {
            let x = f32::from(i);
            recorder.push(x, 2.0 * x);
        }
        assert!((recorder.newest() - 39.0).abs() < f64::EPSILON);
        for position in [10.0, 10.25, 20.5, 33.75] {
            let (left, right) = recorder.read(position);
            #[expect(clippy::cast_possible_truncation, reason = "a small position")]
            let expected = position as f32;
            assert!((left - expected).abs() < 1e-4, "{position}: {left}");
            assert!((right - 2.0 * expected).abs() < 1e-4);
        }
        // Past the newest, the newest; NaN too.
        assert_eq!(recorder.read(100.0), (39.0, 78.0));
        assert_eq!(recorder.read(f64::NAN), (39.0, 78.0));
    }

    #[test]
    fn it_holds_only_the_last_samples() {
        let mut recorder = Recorder::new(16);
        for i in 0..100_u8 {
            recorder.push(f32::from(i), 0.0);
        }
        // 16 slots: the oldest held is 100 − 16, and earlier positions read it.
        assert!((recorder.oldest() - 84.0).abs() < f64::EPSILON);
        assert_eq!(recorder.read(0.0).0, 84.0);
        assert_eq!(recorder.read(90.0).0, 90.0);
        recorder.clear();
        assert_eq!(recorder.read(90.0), (0.0, 0.0));
        assert!(recorder.oldest().abs() < f64::EPSILON);
    }

    #[test]
    fn tiny_values_are_flushed() {
        let mut recorder = Recorder::new(4);
        recorder.push(1e-30, -1e-30);
        assert_eq!(recorder.read(0.0), (0.0, 0.0));
    }
}
