//! The orthogonal mixing of the reverb's feedback loop: the normalized Hadamard matrix as a fast
//! Walsh–Hadamard transform, and rotations of pairs of channels. Both keep the energy of the
//! signal, so the loop loses energy only where its filters say so.
//!
//! ```
//! use cody_reverb_core::dsp::hadamard::hadamard;
//!
//! let mut x = [1.0, 0.0, 0.0, 0.0];
//! hadamard(&mut x);
//! assert_eq!(x, [0.5, 0.5, 0.5, 0.5]);
//! ```

/// The unnormalized transform: sums and differences of blocks of 1, 2, 4 and so on.
fn butterfly(x: &mut [f32]) {
    let mut half = 1;
    while half < x.len() {
        for block in x.chunks_exact_mut(2 * half) {
            let (a, b) = block.split_at_mut(half);
            for (u, v) in a.iter_mut().zip(b.iter_mut()) {
                let (sum, difference) = (*u + *v, *u - *v);
                *u = sum;
                *v = difference;
            }
        }
        half *= 2;
    }
}

/// Multiplies `x` in place with the normalized Hadamard matrix of its length, which must be a
/// power of two: `N · log2(N)` additions instead of `N²` multiplications.
pub fn hadamard(x: &mut [f32]) {
    butterfly(x);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the number of channels, at most a few dozen"
    )]
    let scale = 1.0 / (x.len() as f32).sqrt();
    for v in x.iter_mut() {
        *v *= scale;
    }
}

/// Rotates each pair of channels, `x[2k]` and `x[2k + 1]`, by an angle given as its cosine and
/// sine. Pairs without an angle stay as they are.
pub fn rotate_pairs(x: &mut [f32], angles: &[(f32, f32)]) {
    for (pair, &(cos, sin)) in x.chunks_exact_mut(2).zip(angles) {
        if let [a, b] = pair {
            let (u, v) = (*a, *b);
            *a = cos * u - sin * v;
            *b = sin * u + cos * v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{hadamard, rotate_pairs};

    fn energy(x: &[f32]) -> f32 {
        x.iter().map(|v| v * v).sum()
    }

    #[test]
    fn the_transform_keeps_the_energy() {
        let mut x: [f32; 16] =
            core::array::from_fn(|i| f32::from(u8::try_from(i).unwrap()) * 0.37 - 2.0);
        let before = energy(&x);
        hadamard(&mut x);
        assert!((energy(&x) - before).abs() < 1e-3);
        // Applied twice, the normalized matrix gives the input back.
        let original = x;
        hadamard(&mut x);
        hadamard(&mut x);
        for (a, b) in x.iter().zip(original) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn one_channel_stays_and_none_is_fine() {
        let mut one = [3.0];
        hadamard(&mut one);
        assert!((one[0] - 3.0).abs() < 1e-6);
        let mut none: [f32; 0] = [];
        hadamard(&mut none);
    }

    #[test]
    fn rotations_keep_the_energy() {
        let mut x = [1.0, 0.0, 0.0, 2.0, 5.0];
        let quarter = std::f32::consts::FRAC_PI_2;
        rotate_pairs(&mut x, &[(quarter.cos(), quarter.sin()), (1.0, 0.0)]);
        assert!(x[0].abs() < 1e-6 && (x[1] - 1.0).abs() < 1e-6);
        assert!(x[2].abs() < 1e-6 && (x[3] - 2.0).abs() < 1e-6);
        // The odd channel left over has no pair.
        assert!((x[4] - 5.0).abs() < 1e-6);
    }
}
