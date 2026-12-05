//! Samples for the punch: the sound of a WAV file, decoded from its bytes into one channel, which
//! the engine plays at its own pitch, at every sample rate.
//!
//! The plugin reads the file on a thread of its own and hands the bytes here: this module does no
//! I/O. It reads PCM of 8 to 32 bits and 32-bit floats, with up to 32 channels, which it mixes
//! down, at 8 to 384 kHz, and keeps the first [`MAX_SECONDS`] of it; a file cut short keeps what
//! came before the cut. Floats beyond full scale are clipped to it, and those that aren't numbers
//! read as silence, so no file can make the plugin's output overflow.
//!
//! ```
//! use cody_kick_core::sample::Sample;
//!
//! // A WAV file of one channel at 48 kHz, 16 bits: two frames, the first at half the level.
//! let mut bytes = Vec::new();
//! bytes.extend_from_slice(b"RIFF");
//! bytes.extend_from_slice(&40_u32.to_le_bytes());
//! bytes.extend_from_slice(b"WAVEfmt ");
//! bytes.extend_from_slice(&16_u32.to_le_bytes());
//! bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
//! bytes.extend_from_slice(&1_u16.to_le_bytes()); // channels
//! bytes.extend_from_slice(&48_000_u32.to_le_bytes());
//! bytes.extend_from_slice(&96_000_u32.to_le_bytes());
//! bytes.extend_from_slice(&2_u16.to_le_bytes());
//! bytes.extend_from_slice(&16_u16.to_le_bytes());
//! bytes.extend_from_slice(b"data");
//! bytes.extend_from_slice(&4_u32.to_le_bytes());
//! bytes.extend_from_slice(&16_384_i16.to_le_bytes());
//! bytes.extend_from_slice(&0_i16.to_le_bytes());
//!
//! let sample = Sample::decode(&bytes)?;
//! assert_eq!(sample.rate(), 48_000.0);
//! assert_eq!(sample.frames(), &[0.5, 0.0]);
//! assert_eq!(sample.at(0.5), 0.25);
//! # Ok::<(), cody_kick_core::i18n::SampleError>(())
//! ```

use std::io::Cursor;

use hound::{SampleFormat, WavReader};

use crate::i18n::SampleError;

/// The largest file read, in bytes: 64 MiB, a minute of eight channels at 96 kHz in 32 bits.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/// The longest sound kept of a file, in seconds: a punch is far shorter.
pub const MAX_SECONDS: f32 = 2.0;

/// The extension of the files the dialog offers.
pub const EXTENSIONS: [&str; 2] = ["wav", "wave"];

/// The lowest and highest sample rates read, in Hz.
const RATES: (u32, u32) = (8_000, 384_000);

/// The most channels read.
const MAX_CHANNELS: u16 = 32;

/// A sample: its frames, mixed down to one channel, and its sample rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    frames: Vec<f32>,
    rate: f32,
}

impl Sample {
    /// Decodes the bytes of a WAV file, at most [`MAX_BYTES`] of them.
    ///
    /// # Errors
    ///
    /// If the bytes are too many, aren't a WAV file, have a format it doesn't read, or hold no
    /// sound.
    pub fn decode(bytes: &[u8]) -> Result<Self, SampleError> {
        if bytes.len() > MAX_BYTES {
            return Err(SampleError::TooLarge);
        }
        let reader = WavReader::new(Cursor::new(bytes)).map_err(|error| match error {
            hound::Error::Unsupported => SampleError::Unsupported,
            _ => SampleError::NotWav,
        })?;
        let spec = reader.spec();
        if spec.channels == 0
            || spec.channels > MAX_CHANNELS
            || !(RATES.0..=RATES.1).contains(&spec.sample_rate)
        {
            return Err(SampleError::Unsupported);
        }
        #[expect(clippy::cast_precision_loss, reason = "at most 384 kHz")]
        let rate = spec.sample_rate as f32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at most 768 000 frames"
        )]
        let most = (MAX_SECONDS * rate) as usize;
        let channels = usize::from(spec.channels);
        // hound reads floats of 32 bits and integers of up to 32; samples it can't read end the
        // sound where they begin.
        let frames = if spec.sample_format == SampleFormat::Float {
            mix(&mut reader.into_samples::<f32>(), channels, most)
        } else {
            let scale = 0.5_f32.powi(i32::from(spec.bits_per_sample) - 1);
            #[expect(clippy::cast_precision_loss, reason = "a sample of up to 32 bits")]
            let mut samples = reader
                .into_samples::<i32>()
                .map(|sample| sample.map(|value| value as f32 * scale));
            mix(&mut samples, channels, most)
        };
        if frames.is_empty() {
            return Err(SampleError::Empty);
        }
        Ok(Self { frames, rate })
    }

    /// Its frames, one channel.
    #[must_use]
    pub fn frames(&self) -> &[f32] {
        &self.frames
    }

    /// Its sample rate, in Hz.
    #[must_use]
    pub const fn rate(&self) -> f32 {
        self.rate
    }

    /// How long it lasts, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "at most 768 000 frames")]
        let frames = self.frames.len() as f32;
        frames / self.rate
    }

    /// Its sound at a position in frames, along a straight line between two frames, and 0 before
    /// the first, after the last and at positions that aren't finite.
    #[must_use]
    pub fn at(&self, position: f64) -> f32 {
        if !position.is_finite() || position < 0.0 {
            return 0.0;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a position at or after 0, as an index"
        )]
        let index = position.floor() as usize;
        #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
        let share = (position - position.floor()) as f32;
        let here = self.frames.get(index).copied().unwrap_or(0.0);
        let next = self
            .frames
            .get(index.saturating_add(1))
            .copied()
            .unwrap_or(0.0);
        here + (next - here) * share
    }
}

#[cfg(test)]
impl Sample {
    /// A sample of frames at a rate, for the tests of the engine.
    pub(crate) const fn new(frames: Vec<f32>, rate: f32) -> Self {
        Self { frames, rate }
    }
}

/// Mixes the samples of interleaved channels down to one, the mean of each frame, for at most a
/// number of frames, until the samples end or fail; a frame cut short is left out. Samples beyond
/// full scale are clipped, and those that aren't finite count as 0. It takes a trait object, not a
/// generic iterator: the coverage of a generic function counts only its best instantiation.
fn mix(
    samples: &mut dyn Iterator<Item = Result<f32, hound::Error>>,
    channels: usize,
    most: usize,
) -> Vec<f32> {
    #[expect(clippy::cast_precision_loss, reason = "at most 32 channels")]
    let share = 1.0 / channels as f32;
    let mut frames = Vec::new();
    let mut sum = 0.0;
    let mut count = 0;
    for sample in samples.map_while(Result::ok) {
        sum += if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        count += 1;
        if count == channels {
            frames.push(sum * share);
            if frames.len() >= most {
                break;
            }
            sum = 0.0;
            count = 0;
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "test signals"
    )]

    use std::io::Cursor;

    use hound::{SampleFormat, WavSpec, WavWriter};

    use super::{MAX_BYTES, MAX_SECONDS, Sample};
    use crate::i18n::SampleError;

    /// A WAV file of a format, with the samples a function gives for each index.
    fn wav(spec: WavSpec, count: usize, sample: impl Fn(usize) -> f64) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = WavWriter::new(&mut bytes, spec).unwrap();
        for index in 0..count {
            let value = sample(index);
            match (spec.sample_format, spec.bits_per_sample) {
                (SampleFormat::Float, _) => writer.write_sample(value as f32).unwrap(),
                (_, bits) => {
                    let full = f64::from(1_u32 << (bits - 1)) - 1.0;
                    writer.write_sample((value * full).round() as i32).unwrap();
                }
            }
        }
        writer.finalize().unwrap();
        bytes.into_inner()
    }

    fn spec(channels: u16, rate: u32, bits: u16, format: SampleFormat) -> WavSpec {
        WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: bits,
            sample_format: format,
        }
    }

    #[test]
    fn every_format_reads_as_the_same_levels() {
        for (bits, format) in [
            (8, SampleFormat::Int),
            (16, SampleFormat::Int),
            (24, SampleFormat::Int),
            (32, SampleFormat::Int),
            (32, SampleFormat::Float),
        ] {
            let bytes = wav(spec(1, 44_100, bits, format), 4, |index| {
                [0.5, -0.5, 0.25, 0.0][index]
            });
            let sample = Sample::decode(&bytes).unwrap();
            assert!((sample.rate() - 44_100.0).abs() < 1e-3);
            let tolerance = if bits == 8 { 0.01 } else { 1e-4 };
            for (got, want) in sample.frames().iter().zip([0.5, -0.5, 0.25, 0.0]) {
                assert!((got - want).abs() < tolerance, "{bits} {format:?}: {got}");
            }
        }
    }

    #[test]
    fn floats_beyond_full_scale_are_clipped_and_others_silent() {
        let bytes = wav(spec(1, 48_000, 32, SampleFormat::Float), 4, |index| {
            [2.0, -3.0, f64::NAN, f64::INFINITY][index]
        });
        let sample = Sample::decode(&bytes).unwrap();
        assert_eq!(sample.frames(), &[1.0, -1.0, 0.0, 0.0]);
    }

    #[test]
    fn channels_mix_down_to_one() {
        // Left at 0.5, right at 0.25: the mean.
        let bytes = wav(spec(2, 48_000, 16, SampleFormat::Int), 6, |index| {
            if index % 2 == 0 { 0.5 } else { 0.25 }
        });
        let sample = Sample::decode(&bytes).unwrap();
        assert_eq!(sample.frames().len(), 3);
        assert!(sample.frames().iter().all(|x| (x - 0.375).abs() < 1e-4));
        assert!((sample.seconds() - 3.0 / 48_000.0).abs() < 1e-9);
    }

    #[test]
    fn long_files_keep_their_start() {
        let rate = 8_000;
        let bytes = wav(spec(1, rate, 16, SampleFormat::Int), 3 * 8_000, |_| 0.1);
        let sample = Sample::decode(&bytes).unwrap();
        assert!((sample.seconds() - MAX_SECONDS).abs() < 1e-6);
    }

    #[test]
    fn a_file_cut_short_keeps_what_came_before() {
        let mut bytes = wav(spec(1, 48_000, 16, SampleFormat::Int), 100, |_| 0.5);
        bytes.truncate(bytes.len() - 51);
        let sample = Sample::decode(&bytes).unwrap();
        assert_eq!(sample.frames().len(), 74);
        // Cut within the first frame: nothing.
        let mut bytes = wav(spec(2, 48_000, 16, SampleFormat::Int), 2, |_| 0.5);
        bytes.truncate(bytes.len() - 2);
        assert_eq!(Sample::decode(&bytes), Err(SampleError::Empty));
    }

    #[test]
    fn what_it_refuses() {
        assert_eq!(Sample::decode(b"not a wave"), Err(SampleError::NotWav));
        assert_eq!(Sample::decode(&[]), Err(SampleError::NotWav));
        assert_eq!(
            Sample::decode(&vec![0; MAX_BYTES + 1]),
            Err(SampleError::TooLarge)
        );
        let empty = wav(spec(1, 48_000, 16, SampleFormat::Int), 0, |_| 0.0);
        assert_eq!(Sample::decode(&empty), Err(SampleError::Empty));
        // Rates it doesn't read.
        for rate in [4_000, 768_000] {
            let bytes = wav(spec(1, rate, 16, SampleFormat::Int), 4, |_| 0.0);
            assert_eq!(Sample::decode(&bytes), Err(SampleError::Unsupported));
        }
        let many = wav(spec(33, 48_000, 16, SampleFormat::Int), 33, |_| 0.0);
        assert_eq!(Sample::decode(&many), Err(SampleError::Unsupported));
        // A compressed format, ADPCM, by its tag in the header, which hound doesn't read; a header
        // that doesn't add up isn't a WAV file.
        let mut compressed = wav(spec(1, 48_000, 16, SampleFormat::Int), 2, |_| 0.0);
        compressed[20] = 2;
        assert_eq!(Sample::decode(&compressed), Err(SampleError::Unsupported));
        compressed[34] = 64;
        assert_eq!(Sample::decode(&compressed), Err(SampleError::NotWav));
    }

    #[test]
    fn positions_between_frames_lie_on_a_line() {
        let bytes = wav(spec(1, 48_000, 32, SampleFormat::Float), 3, |index| {
            [0.0, 1.0, 0.5][index]
        });
        let sample = Sample::decode(&bytes).unwrap();
        assert!((sample.at(0.25) - 0.25).abs() < 1e-6);
        assert!((sample.at(1.5) - 0.75).abs() < 1e-6);
        // After the last frame, it falls to 0.
        assert!((sample.at(2.5) - 0.25).abs() < 1e-6);
        assert!(sample.at(3.0).abs() < 1e-6);
        assert!(sample.at(-0.5).abs() < 1e-6);
        assert!(sample.at(f64::NAN).abs() < 1e-6);
        assert!(sample.at(f64::INFINITY).abs() < 1e-6);
        assert!(sample.at(1e300).abs() < 1e-6);
    }
}
