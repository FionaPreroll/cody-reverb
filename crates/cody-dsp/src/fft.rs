//! The discrete Fourier transform of a block of samples, by the iterative radix-2 algorithm of
//! Cooley and Tukey: what an onset detector needs of the spectrum. Its tables are made once for its
//! size, so the transform itself allocates nothing.
//!
//! ```
//! use cody_dsp::fft::Fft;
//!
//! let fft = Fft::new(8);
//! // A cosine of one period in the block: bins 1 and 7, each half of the block.
//! let mut re: Vec<f32> = (0..8)
//!     .map(|n| (core::f32::consts::TAU * n as f32 / 8.0).cos())
//!     .collect();
//! let mut im = vec![0.0; 8];
//! fft.forward(&mut re, &mut im);
//! assert!((re[1] - 4.0).abs() < 1e-5 && (re[7] - 4.0).abs() < 1e-5);
//! assert!(re[0].abs() < 1e-5 && im[1].abs() < 1e-5);
//! ```

use core::f64::consts::TAU;

/// The tables of a transform of one size, a power of two.
#[derive(Debug, Clone, PartialEq)]
pub struct Fft {
    size: usize,
    /// The twiddle factors of the size, e^(−2πik/size) for k below half the size.
    cos: Vec<f32>,
    sin: Vec<f32>,
    /// The pairs of positions that the bit reversal swaps, the first below the second.
    swaps: Vec<(usize, usize)>,
}

impl Fft {
    /// The tables for blocks of `size` samples, rounded up to a power of two, at least 2.
    #[must_use]
    pub fn new(size: usize) -> Self {
        let size = size.max(2).next_power_of_two();
        let bits = size.trailing_zeros();
        #[expect(clippy::cast_precision_loss, reason = "sizes far below 2^52")]
        let turn = |k: usize| TAU * k as f64 / size as f64;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a twiddle factor, from −1 to 1"
        )]
        let (cos, sin) = (0..size / 2)
            .map(|k| (turn(k).cos() as f32, -turn(k).sin() as f32))
            .unzip();
        let swaps = (0..size)
            .map(|i| (i, i.reverse_bits() >> (usize::BITS - bits)))
            .filter(|(i, j)| i < j)
            .collect();
        Self {
            size,
            cos,
            sin,
            swaps,
        }
    }

    /// The size of the blocks it transforms.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Transforms a block in place, its real parts in `re` and its imaginary parts in `im`, with
    /// the sign of the exponent negative and without scaling: a cosine of amplitude 1 has half the
    /// size in each of its two bins. Blocks of another length than the size stay as they are.
    pub fn forward(&self, re: &mut [f32], im: &mut [f32]) {
        if re.len() != self.size || im.len() != self.size {
            return;
        }
        for &(i, j) in &self.swaps {
            swap(re, i, j);
            swap(im, i, j);
        }
        let mut length = 2;
        while length <= self.size {
            let half = length / 2;
            let stride = self.size / length;
            for (block_re, block_im) in re.chunks_exact_mut(length).zip(im.chunks_exact_mut(length))
            {
                let (a_re, b_re) = block_re.split_at_mut(half);
                let (a_im, b_im) = block_im.split_at_mut(half);
                let twiddles = self.cos.iter().zip(&self.sin).step_by(stride);
                for ((((a_re, a_im), b_re), b_im), (w_re, w_im)) in a_re
                    .iter_mut()
                    .zip(a_im.iter_mut())
                    .zip(b_re.iter_mut())
                    .zip(b_im.iter_mut())
                    .zip(twiddles)
                {
                    let t_re = *b_re * w_re - *b_im * w_im;
                    let t_im = *b_re * w_im + *b_im * w_re;
                    *b_re = *a_re - t_re;
                    *b_im = *a_im - t_im;
                    *a_re += t_re;
                    *a_im += t_im;
                }
            }
            length *= 2;
        }
    }
}

/// Swaps the values at two positions of a slice, the first below the second; positions past its
/// end leave it as it is.
fn swap(values: &mut [f32], first: usize, second: usize) {
    let (low, high) = values.split_at_mut(second.min(values.len()));
    for (a, b) in low
        .iter_mut()
        .skip(first)
        .take(1)
        .zip(high.iter_mut().take(1))
    {
        core::mem::swap(a, b);
    }
}

#[cfg(test)]
#[expect(clippy::cast_precision_loss, reason = "small numbers in tests")]
mod tests {
    use super::Fft;

    /// The transform by its definition, slowly.
    fn naive(re: &[f32], im: &[f32]) -> (Vec<f64>, Vec<f64>) {
        let n = re.len();
        (0..n)
            .map(|k| {
                (0..n).fold((0.0, 0.0), |(sum_re, sum_im), t| {
                    let angle = -core::f64::consts::TAU * (k * t) as f64 / n as f64;
                    let (x_re, x_im) = (f64::from(re[t]), f64::from(im[t]));
                    (
                        sum_re + x_re * angle.cos() - x_im * angle.sin(),
                        sum_im + x_re * angle.sin() + x_im * angle.cos(),
                    )
                })
            })
            .unzip()
    }

    #[test]
    fn it_matches_the_definition() {
        for size in [2, 4, 8, 64, 512] {
            let fft = Fft::new(size);
            assert_eq!(fft.size(), size);
            let mut re: Vec<f32> = (0..size).map(|i| ((i * 7919) % 13) as f32 - 6.0).collect();
            let mut im: Vec<f32> = (0..size)
                .map(|i| ((i * 104_729) % 5) as f32 - 2.0)
                .collect();
            let (want_re, want_im) = naive(&re, &im);
            fft.forward(&mut re, &mut im);
            for k in 0..size {
                let tolerance = 1e-4 * size as f64;
                assert!(
                    (f64::from(re[k]) - want_re[k]).abs() < tolerance,
                    "{size}: {k}"
                );
                assert!(
                    (f64::from(im[k]) - want_im[k]).abs() < tolerance,
                    "{size}: {k}"
                );
            }
        }
    }

    #[test]
    fn sizes_round_up_and_other_lengths_stay() {
        assert_eq!(Fft::new(0).size(), 2);
        assert_eq!(Fft::new(1_000).size(), 1_024);
        let fft = Fft::new(4);
        let (mut re, mut im) = (vec![1.0; 3], vec![0.0; 3]);
        fft.forward(&mut re, &mut im);
        assert_eq!(re, [1.0; 3]);
        let (mut re, mut im) = (vec![1.0; 4], vec![0.0; 3]);
        fft.forward(&mut re, &mut im);
        assert_eq!(re, [1.0; 4]);
        // An impulse has every frequency.
        let (mut re, mut im) = (vec![1.0, 0.0, 0.0, 0.0], vec![0.0; 4]);
        fft.forward(&mut re, &mut im);
        assert_eq!((re, im), (vec![1.0; 4], vec![0.0; 4]));
        let mut values = [1.0, 2.0];
        super::swap(&mut values, 0, 5);
        assert_eq!(values, [1.0, 2.0]);
    }
}
