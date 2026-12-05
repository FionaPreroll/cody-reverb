//! The host's musical time and notes as plain values: where its transport stands at the start of
//! a block, at which tempo, and the notes that start or end within the block. The plugins
//! translate what their host sends into these, so their cores can be tested with tempo changes,
//! loops and notes at every sample rate, without a host.
//!
//! ```
//! use cody_dsp::time::Transport;
//!
//! let transport = Transport::playing(120.0, 8.0, 4.0);
//! // At 120 beats per minute, a second is two beats.
//! assert_eq!(transport.beats_at(48_000, 48_000.0), Some(10.0));
//! assert_eq!(Transport::STOPPED.beats_at(0, 48_000.0), None);
//! ```

/// The slowest tempo the plugins follow, in beats per minute; below it, they play as if stopped.
pub const MIN_TEMPO: f64 = 20.0;

/// The fastest tempo the plugins follow, in beats per minute; above it, they play as if stopped.
pub const MAX_TEMPO: f64 = 999.0;

/// Where the host's transport stands at the first sample of a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    /// The tempo in beats, quarter notes, per minute.
    pub tempo: f64,
    /// The position of the first sample in beats since the start of the song, if the host says.
    pub beats: Option<f64>,
    /// Whether the transport plays.
    pub playing: bool,
    /// The length of a bar in beats, e.g. 4 for 4/4 and 3 for 6/8.
    pub bar_beats: f64,
}

impl Transport {
    /// A transport that stands still, at 120 beats per minute in 4/4.
    pub const STOPPED: Self = Self {
        tempo: 120.0,
        beats: None,
        playing: false,
        bar_beats: 4.0,
    };

    /// A transport that plays at a tempo, from a position in beats, with bars of a length in beats.
    #[must_use]
    pub const fn playing(tempo: f64, beats: f64, bar_beats: f64) -> Self {
        Self {
            tempo,
            beats: Some(beats),
            playing: true,
            bar_beats,
        }
    }

    /// The transport as a host tells it, each part if it does: whether it plays, its tempo, the
    /// position of the block's first sample in beats, and the time signature, as numerator and
    /// denominator. Without a tempo, 120 beats per minute; without a valid signature, 4/4.
    #[must_use]
    pub fn from_host(
        playing: bool,
        tempo: Option<f64>,
        beats: Option<f64>,
        signature: Option<(i32, i32)>,
    ) -> Self {
        let bar_beats = signature
            .filter(|(numerator, denominator)| *numerator > 0 && *denominator > 0)
            .map_or(4.0, |(numerator, denominator)| {
                f64::from(numerator) * 4.0 / f64::from(denominator)
            });
        Self {
            tempo: tempo.unwrap_or(Self::STOPPED.tempo),
            beats,
            playing,
            bar_beats,
        }
    }

    /// Whether the transport plays at a tempo the plugins follow, from a known position.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.playing
            && (MIN_TEMPO..=MAX_TEMPO).contains(&self.tempo)
            && self.beats.is_some_and(f64::is_finite)
            && self.bar_beats.is_finite()
            && self.bar_beats > 0.0
    }

    /// The beats that one sample lasts at a sample rate in Hz.
    #[must_use]
    pub fn beats_per_sample(&self, sample_rate: f32) -> f64 {
        self.tempo / 60.0 / f64::from(sample_rate)
    }

    /// The position in beats of a sample of the block, counted from its first, or None while the
    /// transport doesn't run (see [`Transport::is_running`]).
    #[must_use]
    pub fn beats_at(&self, sample: usize, sample_rate: f32) -> Option<f64> {
        if !self.is_running() {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sample within a block, far below 2^52"
        )]
        let offset = sample as f64 * self.beats_per_sample(sample_rate);
        self.beats.map(|beats| beats + offset)
    }
}

/// A note that starts or ends at a sample of a block, e.g. from a MIDI keyboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    /// The sample of the block, counted from its first.
    pub at: usize,
    /// The key, as MIDI numbers it: 60 is middle C.
    pub key: u8,
    /// How hard the key was struck, from 0 to 1.
    pub velocity: f32,
    /// Whether the note starts; otherwise it ends.
    pub on: bool,
}

/// The frequency in Hz of a key as MIDI numbers it, in equal temperament with A4, key 69, at
/// 440 Hz; fractions of a key are fractions of a semitone.
#[must_use]
pub fn key_frequency(key: f32) -> f32 {
    440.0 * ((key - 69.0) / 12.0).exp2()
}

/// The ratio of frequencies of an interval in semitones: 2 for 12, 0.5 for −12.
#[must_use]
pub fn semitone_ratio(semitones: f32) -> f32 {
    (semitones / 12.0).exp2()
}

#[cfg(test)]
mod tests {
    use super::{Note, Transport, key_frequency, semitone_ratio};

    #[test]
    fn what_hosts_tell() {
        let six_eight = Transport::from_host(true, Some(90.0), Some(3.0), Some((6, 8)));
        assert_eq!(six_eight, Transport::playing(90.0, 3.0, 3.0));
        let unknown = Transport::from_host(false, None, None, Some((0, 4)));
        assert_eq!(unknown, Transport::STOPPED);
        assert!((Transport::from_host(true, None, Some(0.0), None).bar_beats - 4.0).abs() < 1e-12);
    }

    #[test]
    fn the_position_advances_with_the_tempo_at_every_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let transport = Transport::playing(174.0, 16.0, 4.0);
            assert!(transport.is_running());
            // A second later, 2.9 beats have passed at 174 beats per minute.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a rate"
            )]
            let second = rate as usize;
            let beats = transport.beats_at(second, rate).unwrap();
            assert!((beats - 18.9).abs() < 1e-9, "{beats}");
        }
    }

    #[test]
    fn a_transport_runs_only_when_it_plays_at_a_tempo_from_a_position() {
        let base = Transport::playing(120.0, 0.0, 4.0);
        let cases = [
            Transport::STOPPED,
            Transport {
                playing: false,
                ..base
            },
            Transport {
                beats: None,
                ..base
            },
            Transport {
                beats: Some(f64::NAN),
                ..base
            },
            Transport { tempo: 5.0, ..base },
            Transport {
                tempo: 5_000.0,
                ..base
            },
            Transport {
                bar_beats: 0.0,
                ..base
            },
            Transport {
                bar_beats: f64::INFINITY,
                ..base
            },
        ];
        for transport in cases {
            assert!(!transport.is_running(), "{transport:?}");
            assert_eq!(transport.beats_at(10, 48_000.0), None);
        }
        assert!(base.is_running());
    }

    #[test]
    fn keys_and_intervals() {
        assert!((key_frequency(69.0) - 440.0).abs() < 1e-3);
        assert!((key_frequency(57.0) - 220.0).abs() < 1e-3);
        assert!((key_frequency(36.0) - 65.406).abs() < 1e-2);
        assert!((semitone_ratio(12.0) - 2.0).abs() < 1e-6);
        assert!((semitone_ratio(-12.0) - 0.5).abs() < 1e-6);
        let note = Note {
            at: 3,
            key: 36,
            velocity: 1.0,
            on: true,
        };
        assert!(format!("{note:?}").contains("36"));
    }
}
