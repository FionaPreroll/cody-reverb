//! Where the host's transport stood at the end of the last block, for the window: the audio thread
//! writes it, the window reads it, both without locks or waiting.

use std::sync::atomic::{AtomicU64, Ordering};

/// The position in beats and the length of a bar, as the bits of `f64`s in atomics.
#[derive(Debug)]
pub struct Playhead {
    /// NaN while the transport doesn't run.
    beats: AtomicU64,
    bar_beats: AtomicU64,
}

impl Default for Playhead {
    /// A transport that doesn't run, in 4/4.
    fn default() -> Self {
        Self {
            beats: AtomicU64::new(f64::NAN.to_bits()),
            bar_beats: AtomicU64::new(4.0_f64.to_bits()),
        }
    }
}

impl Playhead {
    /// Sets where the transport stands in beats, None while it doesn't run, and the length of a
    /// bar in beats.
    pub fn set(&self, beats: Option<f64>, bar_beats: f64) {
        let beats = beats.unwrap_or(f64::NAN);
        self.beats.store(beats.to_bits(), Ordering::Relaxed);
        self.bar_beats.store(bar_beats.to_bits(), Ordering::Relaxed);
    }

    /// Where the transport stands in beats, None while it doesn't run, and the length of a bar in
    /// beats.
    #[must_use]
    pub fn get(&self) -> (Option<f64>, f64) {
        let beats = f64::from_bits(self.beats.load(Ordering::Relaxed));
        let bar_beats = f64::from_bits(self.bar_beats.load(Ordering::Relaxed));
        ((!beats.is_nan()).then_some(beats), bar_beats)
    }
}

#[cfg(test)]
mod tests {
    use super::Playhead;

    #[test]
    fn it_tells_what_was_set() {
        let playhead = Playhead::default();
        assert_eq!(playhead.get(), (None, 4.0));
        playhead.set(Some(17.25), 3.0);
        assert_eq!(playhead.get(), (Some(17.25), 3.0));
        playhead.set(None, 3.0);
        assert_eq!(playhead.get(), (None, 3.0));
        assert!(format!("{playhead:?}").contains("Playhead"));
    }
}
