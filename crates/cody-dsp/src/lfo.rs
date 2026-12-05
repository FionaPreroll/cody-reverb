//! Low-frequency oscillators for the modulation of the reverb: a smooth random LFO for each delay
//! line, so the lines drift independently, and a sine LFO for slow rotations.
//!
//! ```
//! use cody_dsp::lfo::RandomLfo;
//!
//! let mut lfo = RandomLfo::new(7);
//! lfo.set_rate(2.0, 48_000.0);
//! for _ in 0..48_000 {
//!     let value = lfo.next_value();
//!     assert!((-1.0..=1.0).contains(&value));
//! }
//! ```

/// A small pseudo-random generator (xorshift32): fast, reproducible from its seed, and good enough
/// for modulation, not for cryptography.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng {
    state: u32,
}

impl Rng {
    /// A generator from a seed; 0, which xorshift can't leave, becomes 1.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self { state: seed.max(1) }
    }

    /// The next number, from −1 to 1.
    pub fn next_bipolar(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        // The upper 24 bits, which f32 holds exactly.
        let upper = x >> 8;
        #[expect(
            clippy::cast_precision_loss,
            reason = "24 bits, which f32 holds exactly"
        )]
        let unit = upper as f32 / 16_777_215.0;
        unit * 2.0 - 1.0
    }

    /// The next number, from 0 to 1.
    pub fn next_unit(&mut self) -> f32 {
        f32::midpoint(self.next_bipolar(), 1.0)
    }

    /// The next whole number from 0 to one below `count`, or 0 if `count` is 0.
    pub fn below(&mut self, count: u32) -> u32 {
        // The upper bits are the better ones of xorshift: the share of the range they reach.
        self.next_bipolar();
        let wide = u64::from(self.state) * u64::from(count);
        // The product's upper 32 bits, below count.
        (wide >> 32) as u32
    }

    /// Whether a chance from 0 to 1 comes true.
    pub fn chance(&mut self, chance: f32) -> bool {
        self.next_unit() < chance
    }
}

/// A random LFO: moves from one random value from −1 to 1 to the next in each period, along a
/// smoothstep curve, so neither the value nor its slope jumps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RandomLfo {
    rng: Rng,
    phase: f32,
    step: f32,
    from: f32,
    to: f32,
}

impl RandomLfo {
    /// An LFO from a seed, at rest until its rate is set.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let from = rng.next_bipolar();
        let to = rng.next_bipolar();
        Self {
            rng,
            phase: 0.0,
            step: 0.0,
            from,
            to,
        }
    }

    /// Sets how many new values per second the LFO moves to, at a sample rate in Hz.
    pub fn set_rate(&mut self, rate: f32, sample_rate: f32) {
        let step = if sample_rate > 0.0 {
            rate / sample_rate
        } else {
            0.0
        };
        self.step = if step.is_finite() {
            step.clamp(0.0, 0.5)
        } else {
            0.0
        };
    }

    /// Moves one sample on and returns the new value.
    pub fn next_value(&mut self) -> f32 {
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from = self.to;
            self.to = self.rng.next_bipolar();
        }
        let t = self.phase;
        let smooth = t * t * (3.0 - 2.0 * t);
        self.from + (self.to - self.from) * smooth
    }
}

/// A sine LFO whose phase moves by whole steps of time, e.g. once per block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SineLfo {
    /// The phase in turns, from 0 to 1.
    phase: f32,
}

impl SineLfo {
    /// An LFO that starts at a phase in turns, e.g. 0.25 for a quarter of a period.
    #[must_use]
    pub fn new(phase: f32) -> Self {
        Self {
            phase: phase.rem_euclid(1.0),
        }
    }

    /// Moves the phase on by `seconds` at a rate in Hz and returns the sine of the new phase.
    pub fn advance(&mut self, rate: f32, seconds: f32) -> f32 {
        let phase = (self.phase + rate * seconds).rem_euclid(1.0);
        self.phase = if phase.is_finite() { phase } else { 0.0 };
        (std::f32::consts::TAU * self.phase).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::{RandomLfo, Rng, SineLfo};

    #[test]
    fn random_numbers_cover_the_range_and_repeat_from_a_seed() {
        let mut a = Rng::new(1234);
        let mut b = Rng::new(1234);
        let (mut low, mut high) = (0.0_f32, 0.0_f32);
        for _ in 0..10_000 {
            let x = a.next_bipolar();
            assert!((x - b.next_bipolar()).abs() < f32::EPSILON);
            assert!((-1.0..=1.0).contains(&x));
            low = low.min(x);
            high = high.max(x);
        }
        assert!(low < -0.99 && high > 0.99);
        assert_eq!(Rng::new(0), Rng::new(1));
    }

    #[test]
    fn whole_numbers_and_chances_from_a_seed() {
        let mut rng = Rng::new(3);
        let mut seen = [0_u32; 5];
        for _ in 0..5_000 {
            let n = rng.below(5);
            assert!(n < 5);
            seen[n as usize] += 1;
            let unit = rng.next_unit();
            assert!((0.0..=1.0).contains(&unit));
        }
        // Each number comes up about as often as the others.
        assert!(
            seen.iter().all(|count| (800..1_200).contains(count)),
            "{seen:?}"
        );
        assert_eq!(rng.below(0), 0);
        let hits = (0..10_000).filter(|_| rng.chance(0.25)).count();
        assert!((2_200..2_800).contains(&hits), "{hits}");
        assert!(!rng.chance(0.0));
        assert!(rng.chance(1.01));
    }

    #[test]
    fn the_random_lfo_moves_smoothly() {
        let mut lfo = RandomLfo::new(3);
        lfo.set_rate(10.0, 1_000.0);
        let mut previous = lfo.next_value();
        for _ in 0..10_000 {
            let value = lfo.next_value();
            // At 100 samples per value, no step is larger than a few percent of the range.
            assert!((value - previous).abs() < 0.04);
            previous = value;
        }
    }

    #[test]
    fn rates_are_bounded() {
        let mut lfo = RandomLfo::new(5);
        lfo.set_rate(10.0, 0.0);
        let rest = lfo.next_value();
        assert!((lfo.next_value() - rest).abs() < f32::EPSILON);
        lfo.set_rate(f32::NAN, 48_000.0);
        assert!((lfo.next_value() - rest).abs() < f32::EPSILON);
        lfo.set_rate(1e9, 48_000.0);
        assert!(lfo.next_value().is_finite());
    }

    #[test]
    fn the_sine_lfo_turns() {
        let mut lfo = SineLfo::new(0.0);
        assert!((lfo.advance(1.0, 0.25) - 1.0).abs() < 1e-5);
        assert!(lfo.advance(1.0, 0.25).abs() < 1e-5);
        assert!((SineLfo::new(1.75).advance(0.0, 1.0) + 1.0).abs() < 1e-5);
        assert!(lfo.advance(f32::INFINITY, 1.0).abs() < 1e-5);
    }
}
