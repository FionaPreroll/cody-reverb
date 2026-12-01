//! The EQs before and after the effects: a low cut, a bass and a treble shelf, and a high cut, each
//! a matched biquad (see [`crate::dsp::biquad`]), so they sound the same at every sample rate. Like
//! an effect, an EQ has a switch that fades.
//!
//! Its settings are smoothed, frequencies as their logarithms, and the biquads are designed anew
//! every [`crate::reverb::CONTROL_SECONDS`] while they move, their coefficients ramping in between.
//! At the ends of their ranges, [`LOW_CUT_OFF`] and [`HIGH_CUT_OFF`], the cuts are off, so a flat
//! EQ passes every frequency unchanged; over the last third of an octave before an end, the cut
//! fades out (see [`cut_share`]), so moving it there doesn't switch it off with a click.

use crate::dsp::biquad::{Biquad, Coefficients, Kind};
use crate::dsp::smooth::Smoother;
use crate::dsp::{capacity, samples};
use crate::effects::{Effect, Switch};
use crate::i18n::Param;
use crate::reverb::{CONTROL_SECONDS, SMOOTH_SECONDS};

/// The low cut's frequency at which it is off, the lowest of its range, in Hz.
pub const LOW_CUT_OFF: f32 = 20.0;
/// The high cut's frequency at which it is off, the highest of its range, in Hz.
pub const HIGH_CUT_OFF: f32 = 20_000.0;

/// How much of a cut's output is heard, against its input, for its frequency in Hz: 0 at the end
/// of its range, where it is off, rising to 1 a third of an octave away from it. `above` says the
/// cut's range lies above its end, as for the low cut.
#[must_use]
pub fn cut_share(frequency: f64, end: f32, above: bool) -> f64 {
    let octaves = (frequency / f64::from(end)).log2();
    let distance = if above { octaves } else { -octaves };
    (3.0 * distance).clamp(0.0, 1.0)
}

/// The settings of an EQ, in the units of its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Switched on.
    pub on: bool,
    /// The low cut, a 12 dB highpass, in Hz.
    pub low_cut: f32,
    /// The frequency of the bass shelf, in Hz.
    pub bass_frequency: f32,
    /// The gain of the bass shelf, in dB.
    pub bass: f32,
    /// The frequency of the treble shelf, in Hz.
    pub treble_frequency: f32,
    /// The gain of the treble shelf, in dB.
    pub treble: f32,
    /// The high cut, a 12 dB lowpass, in Hz.
    pub high_cut: f32,
}

/// Which of the two EQs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Before the effects.
    Pre,
    /// After the effects.
    Post,
}

impl Settings {
    /// The settings of an EQ from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(place: Place, value: &dyn Fn(Param) -> f32) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        let params = match place {
            Place::Pre => [
                Param::PreEqOn,
                Param::PreLowCut,
                Param::PreBassFrequency,
                Param::PreBass,
                Param::PreTrebleFrequency,
                Param::PreTreble,
                Param::PreHighCut,
            ],
            Place::Post => [
                Param::PostEqOn,
                Param::PostLowCut,
                Param::PostBassFrequency,
                Param::PostBass,
                Param::PostTrebleFrequency,
                Param::PostTreble,
                Param::PostHighCut,
            ],
        };
        let [
            on,
            low_cut,
            bass_frequency,
            bass,
            treble_frequency,
            treble,
            high_cut,
        ] = params.map(get);
        Self {
            on: on >= 0.5,
            low_cut,
            bass_frequency,
            bass,
            treble_frequency,
            treble,
            high_cut,
        }
    }
}

/// The response in dB of an EQ with settings at a frequency, both in Hz, as the window draws it:
/// that of its four filters, with the cuts fading out at the ends of their ranges, or 0 dB while
/// it is off.
#[must_use]
pub fn response_db(settings: &Settings, frequency: f64, sample_rate: f64) -> f64 {
    if !settings.on {
        return 0.0;
    }
    let low_cut = f64::from(settings.low_cut);
    let high_cut = f64::from(settings.high_cut);
    let filters = [
        (
            Coefficients::design(Kind::HighPass, low_cut, sample_rate),
            cut_share(low_cut, LOW_CUT_OFF, true),
        ),
        (
            Coefficients::design(
                Kind::LowShelf {
                    gain_db: f64::from(settings.bass),
                },
                f64::from(settings.bass_frequency),
                sample_rate,
            ),
            1.0,
        ),
        (
            Coefficients::design(
                Kind::HighShelf {
                    gain_db: f64::from(settings.treble),
                },
                f64::from(settings.treble_frequency),
                sample_rate,
            ),
            1.0,
        ),
        (
            Coefficients::design(Kind::LowPass, high_cut, sample_rate),
            cut_share(high_cut, HIGH_CUT_OFF, false),
        ),
    ];
    filters
        .iter()
        .map(|(c, share)| {
            // A cut fading out is its output blended with its input; at the frequencies where
            // the window looks, the blend of the magnitudes is close to that of the signals.
            let gain = 1.0 + share * (c.response(frequency, sample_rate) - 1.0);
            20.0 * gain.max(1e-6).log10()
        })
        .sum()
}

/// The smoothed settings: frequencies as their logarithms, gains in dB.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Controls {
    log_low_cut: Smoother,
    log_bass_frequency: Smoother,
    bass: Smoother,
    log_treble_frequency: Smoother,
    treble: Smoother,
    log_high_cut: Smoother,
}

impl Controls {
    fn all(&mut self) -> [&mut Smoother; 6] {
        [
            &mut self.log_low_cut,
            &mut self.log_bass_frequency,
            &mut self.bass,
            &mut self.log_treble_frequency,
            &mut self.treble,
            &mut self.log_high_cut,
        ]
    }

    fn targets(settings: &Settings) -> [f32; 6] {
        let log = |hz: f32| hz.max(1.0).ln();
        [
            log(settings.low_cut),
            log(settings.bass_frequency),
            settings.bass,
            log(settings.treble_frequency),
            settings.treble,
            log(settings.high_cut),
        ]
    }
}

/// An EQ.
#[derive(Debug, Clone, PartialEq)]
pub struct Eq {
    sample_rate: f32,
    switch: Switch,
    controls: Controls,
    /// The low cut, the bass, the treble and the high cut.
    filters: [Biquad; 4],
    /// The smoothed values the filters were designed for.
    designed: Option<[f32; 6]>,
    control_samples: usize,
    countdown: usize,
}

impl Eq {
    /// A flat EQ that is off, at a sample rate in Hz.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let control_samples = capacity(samples(CONTROL_SECONDS, sample_rate).round());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count of a few hundred samples"
        )]
        let updates = sample_rate / control_samples as f32;
        let smoother = |value: f32| {
            let mut smoother = Smoother::new(value);
            smoother.set_time(SMOOTH_SECONDS, updates);
            smoother
        };
        let flat = Settings {
            on: false,
            low_cut: 20.0,
            bass_frequency: 200.0,
            bass: 0.0,
            treble_frequency: 5_000.0,
            treble: 0.0,
            high_cut: 20_000.0,
        };
        let [
            low_cut,
            bass_frequency,
            bass,
            treble_frequency,
            treble,
            high_cut,
        ] = Controls::targets(&flat);
        let ramp = u16::try_from(control_samples).unwrap_or(u16::MAX);
        let mut filters = [Biquad::default(); 4];
        for filter in &mut filters {
            filter.set_ramp(ramp);
        }
        let mut eq = Self {
            sample_rate,
            switch: Switch::new(sample_rate),
            controls: Controls {
                log_low_cut: smoother(low_cut),
                log_bass_frequency: smoother(bass_frequency),
                bass: smoother(bass),
                log_treble_frequency: smoother(treble_frequency),
                treble: smoother(treble),
                log_high_cut: smoother(high_cut),
            },
            filters,
            designed: None,
            control_samples,
            countdown: 0,
        };
        eq.clear();
        eq
    }

    /// Sets the settings, which it moves to smoothly.
    pub fn set(&mut self, settings: &Settings) {
        self.switch.set(settings.on);
        for (smoother, target) in self
            .controls
            .all()
            .into_iter()
            .zip(Controls::targets(settings))
        {
            smoother.set_target(if target.is_nan() {
                smoother.target()
            } else {
                target
            });
        }
    }

    /// Designs the filters for the smoothed settings, if they moved.
    fn update(&mut self) {
        let mut values = [0.0; 6];
        for (value, smoother) in values.iter_mut().zip(self.controls.all()) {
            *value = smoother.next_value();
        }
        if self.designed == Some(values) {
            return;
        }
        self.designed = Some(values);
        let [
            low_cut,
            bass_frequency,
            bass,
            treble_frequency,
            treble,
            high_cut,
        ] = values.map(f64::from);
        let rate = f64::from(self.sample_rate);
        let (low_cut, high_cut) = (low_cut.exp(), high_cut.exp());
        let designs = [
            (
                Coefficients::design(Kind::HighPass, low_cut, rate),
                cut_share(low_cut, LOW_CUT_OFF, true),
            ),
            (
                Coefficients::design(Kind::LowShelf { gain_db: bass }, bass_frequency.exp(), rate),
                1.0,
            ),
            (
                Coefficients::design(
                    Kind::HighShelf { gain_db: treble },
                    treble_frequency.exp(),
                    rate,
                ),
                1.0,
            ),
            (
                Coefficients::design(Kind::LowPass, high_cut, rate),
                cut_share(high_cut, HIGH_CUT_OFF, false),
            ),
        ];
        for (filter, (design, share)) in self.filters.iter_mut().zip(designs) {
            filter.set_with_share(design, share);
        }
    }
}

impl Effect for Eq {
    fn switch(&mut self) -> &mut Switch {
        &mut self.switch
    }

    fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.countdown == 0 {
            self.update();
            self.countdown = self.control_samples;
        }
        self.countdown = self.countdown.saturating_sub(1);
        self.filters
            .iter_mut()
            .fold((left, right), |(l, r), filter| filter.process(l, r))
    }

    fn clear(&mut self) {
        for smoother in self.controls.all() {
            smoother.snap();
        }
        self.designed = None;
        self.update();
        for filter in &mut self.filters {
            filter.reset();
        }
        self.countdown = self.control_samples;
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test signals, counts and indices"
    )]

    use super::{Eq, Place, Settings};
    use crate::effects::Effect;
    use crate::i18n::Param;

    fn flat() -> Settings {
        Settings::from_params(Place::Pre, &|param| match param {
            Param::PreEqOn => 1.0,
            _ => param.spec().default,
        })
    }

    /// The level of a tone through the EQ, after it settled.
    fn level(eq: &mut Eq, frequency: f32, rate: f32) -> f32 {
        eq.reset();
        let samples = (0.2 * rate) as u32;
        (0..samples)
            .map(|n| {
                let t = n as f32 / rate;
                let x = (2.0 * core::f32::consts::PI * frequency * t).sin();
                eq.process(x, x).0.abs()
            })
            .skip((samples / 2) as usize)
            .fold(0.0, f32::max)
    }

    #[test]
    fn flat_passes_and_the_bands_do_what_they_say_at_every_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut eq = Eq::new(rate);
            eq.set(&flat());
            // Frequencies off the rates' simple fractions, so the samples reach each peak.
            for frequency in [101.0, 997.0, 7_919.0] {
                let got = level(&mut eq, frequency, rate);
                assert!((got - 1.0).abs() < 0.02, "{got} at {frequency}, {rate}");
            }
            eq.set(&Settings {
                bass: 12.0,
                treble: -12.0,
                low_cut: 40.0,
                high_cut: 16_000.0,
                ..flat()
            });
            let bass = level(&mut eq, 101.0, rate);
            let treble = level(&mut eq, 11_987.0, rate);
            let middle = level(&mut eq, 997.0, rate);
            assert!(bass > 3.0 && bass < 4.2, "{bass} at {rate}");
            assert!(treble < 0.3, "{treble} at {rate}");
            assert!((middle - 1.0).abs() < 0.15, "{middle} at {rate}");
            // The cuts take out what lies beyond them.
            assert!(level(&mut eq, 10.0, rate) < 0.5);
        }
    }

    #[test]
    fn the_cuts_are_off_at_the_ends_of_their_ranges() {
        use super::{HIGH_CUT_OFF, LOW_CUT_OFF};
        for param in [Param::PreLowCut, Param::PostLowCut, Param::DistortionLowCut] {
            assert!((param.spec().min - LOW_CUT_OFF).abs() < f32::EPSILON);
        }
        for param in [
            Param::PreHighCut,
            Param::PostHighCut,
            Param::DistortionHighCut,
        ] {
            assert!((param.spec().max - HIGH_CUT_OFF).abs() < f32::EPSILON);
        }
        assert!(super::cut_share(20.0, LOW_CUT_OFF, true).abs() < 1e-12);
        assert!((super::cut_share(40.0, LOW_CUT_OFF, true) - 1.0).abs() < 1e-12);
        assert!((super::cut_share(18_000.0, HIGH_CUT_OFF, false) - 0.456).abs() < 1e-3);
        let mut eq = Eq::new(44_100.0);
        eq.set(&flat());
        // Flat, even 15 Hz and 20 kHz pass unchanged.
        assert!((level(&mut eq, 15.0, 44_100.0) - 1.0).abs() < 0.01);
        assert!((level(&mut eq, 20_000.0, 44_100.0) - 1.0).abs() < 0.01);
    }

    #[test]
    fn the_curve_shows_the_bands() {
        use super::response_db;
        let rate = 48_000.0;
        let off = Settings {
            on: false,
            bass: 12.0,
            ..flat()
        };
        assert!(response_db(&off, 100.0, rate).abs() < 1e-12);
        assert!(response_db(&flat(), 100.0, rate).abs() < 1e-6);
        let shaped = Settings {
            bass: 12.0,
            treble: -6.0,
            low_cut: 30.0,
            high_cut: 10_000.0,
            ..flat()
        };
        assert!(response_db(&shaped, 120.0, rate) > 9.0);
        assert!(response_db(&shaped, 12_000.0, rate) < -6.0);
        // The low cut at 30 Hz takes 10 Hz down by 19 dB from the bass shelf's boost.
        assert!(response_db(&shaped, 10.0, rate) < response_db(&shaped, 120.0, rate) - 15.0);
    }

    #[test]
    fn both_places_and_odd_values() {
        let post = Settings::from_params(Place::Post, &|param| match param {
            Param::PostBass => 6.0,
            _ => param.spec().default,
        });
        assert!(!post.on);
        assert!((post.bass - 6.0).abs() < f32::EPSILON);
        let mut eq = Eq::new(48_000.0);
        eq.set(&Settings {
            low_cut: f32::NAN,
            bass: f32::NAN,
            ..flat()
        });
        eq.reset();
        assert!(eq.process(0.5, 0.5).0.is_finite());
        // Off, the signal passes untouched.
        eq.set(&post);
        eq.reset();
        assert_eq!(eq.process(0.25, -0.25), (0.25, -0.25));
    }
}
