//! Curves that a plugin keeps beside its parameters, e.g. the pitch and the level of a kick over
//! time, which a window edits point by point: what each may hold ([`CurveSpec`]), how presets and
//! the saved state write them ([`Saved`]), and a [`Store`] that the window and a restored state
//! write and the audio thread reads without locks.
//!
//! A curve's points are no host parameters: a curve may have any number of them up to
//! [`MAX_POINTS`], which parameters, whose IDs never change, could not. Hosts automate a plugin's
//! parameters, which may act on its curves, but not the points themselves.

use core::sync::atomic::{AtomicU32, Ordering, fence};
use std::collections::BTreeMap;

use cody_dsp::curve::{Curve, MAX_POINTS, Point};
use serde::{Deserialize, Serialize};

use crate::spec::{Scale, Spec, Unit};

/// What a curve of a plugin may hold, and what it holds at first.
#[derive(Debug, Clone, Copy)]
pub struct CurveSpec {
    /// The ID presets and the saved state know the curve by; it never changes.
    pub id: &'static str,
    /// The lowest value of the start and the points.
    pub min: f32,
    /// The highest value of the start and the points.
    pub max: f32,
    /// The unit of the values, e.g. semitones or a share, for the window.
    pub unit: Unit,
    /// The step of the lines across the window's editor, in the units of the values.
    pub step: f32,
    /// The value of the start if it is fixed, e.g. silence for a level.
    pub fixed_start: Option<f32>,
    /// The value of the last point if it is fixed, e.g. silence for a level, so it ends quietly.
    pub fixed_end: Option<f32>,
    /// The shortest time from one point to the next, in seconds.
    pub min_seconds: f32,
    /// The longest time from one point to the next, in seconds.
    pub max_seconds: f32,
    /// The fewest points the curve has; one with fewer is the default.
    pub min_points: usize,
    /// The start of a new curve.
    pub start: f32,
    /// The points of a new curve.
    pub points: &'static [Point],
}

impl CurveSpec {
    /// The curve a new instance of the plugin starts with, within the spec.
    #[must_use]
    pub fn default_curve(&self) -> Curve {
        self.clamp_points(&Curve::new(self.start, self.points))
    }

    /// The spec of the start's and the points' values, e.g. to show and type them as a
    /// parameter's.
    #[must_use]
    pub const fn values(&self) -> Spec {
        Spec::new(
            self.id,
            self.min,
            self.max,
            self.start,
            self.unit,
            Scale::Linear,
        )
    }

    /// The spec of the time from one point to the next, in milliseconds.
    #[must_use]
    pub const fn milliseconds(&self) -> Spec {
        let (min, max) = (self.min_seconds * 1_000.0, self.max_seconds * 1_000.0);
        Spec::new(
            self.id,
            min,
            max,
            min,
            Unit::Milliseconds,
            Scale::Logarithmic,
        )
    }

    /// The spec of a bend, from -1 to 1, shown as a percentage.
    #[must_use]
    pub const fn bends(&self) -> Spec {
        Spec::new(self.id, -1.0, 1.0, 0.0, Unit::Percent, Scale::Linear)
    }

    /// A curve within the spec: values, times and bends clamped to their ranges, NaN to their
    /// lowest or, for bends, to straight; the start and the end fixed where the spec fixes them;
    /// the default curve for one with too few points.
    #[must_use]
    pub fn clamp(&self, curve: &Curve) -> Curve {
        if curve.points().len() < self.min_points.max(1) {
            return self.default_curve();
        }
        self.clamp_points(curve)
    }

    fn clamp_points(&self, curve: &Curve) -> Curve {
        let value = |value: f32| {
            if value.is_nan() {
                self.min
            } else {
                value.clamp(self.min, self.max)
            }
        };
        let mut clamped = *curve;
        clamped.start = self.fixed_start.unwrap_or_else(|| value(curve.start));
        for point in clamped.points_mut() {
            point.seconds = if point.seconds.is_nan() {
                self.min_seconds
            } else {
                point.seconds.clamp(self.min_seconds, self.max_seconds)
            };
            point.value = value(point.value);
            point.bend = if point.bend.is_nan() {
                0.0
            } else {
                point.bend.clamp(-1.0, 1.0)
            };
        }
        if let (Some(end), Some(last)) = (self.fixed_end, clamped.points_mut().last_mut()) {
            last.value = end;
        }
        clamped
    }
}

/// A curve as presets and the saved state write it: its start and its points, each its time from
/// the point before in seconds, its value and its bend.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Saved {
    /// The value at the start.
    pub start: f32,
    /// The points: time in seconds, value, bend.
    pub points: Vec<[f32; 3]>,
}

impl Saved {
    /// A curve as written.
    #[must_use]
    pub fn of(curve: &Curve) -> Self {
        Self {
            start: curve.start,
            points: curve
                .points()
                .iter()
                .map(|point| [point.seconds, point.value, point.bend])
                .collect(),
        }
    }

    /// The curve written, within a spec; points past [`MAX_POINTS`] are left out.
    #[must_use]
    pub fn curve(&self, spec: &CurveSpec) -> Curve {
        let points: Vec<Point> = self
            .points
            .iter()
            .take(MAX_POINTS)
            .map(|&[seconds, value, bend]| Point {
                seconds,
                value,
                bend,
            })
            .collect();
        spec.clamp(&Curve::new(self.start, &points))
    }
}

/// A plugin's curves as written, by their IDs.
pub type SavedCurves = BTreeMap<String, Saved>;

/// The curves of specs as written, by their IDs.
#[must_use]
pub fn save(specs: &[CurveSpec], curves: &[Curve]) -> SavedCurves {
    specs
        .iter()
        .zip(curves)
        .map(|(spec, curve)| (spec.id.to_owned(), Saved::of(curve)))
        .collect()
}

/// The curves of specs, in their order, from those written: each within its spec, the default for
/// one that isn't written, and IDs no spec has left out, as a newer version may have added them.
#[must_use]
pub fn read(specs: &[CurveSpec], saved: &SavedCurves) -> Vec<Curve> {
    specs
        .iter()
        .map(|spec| {
            saved
                .get(spec.id)
                .map_or_else(|| spec.default_curve(), |saved| saved.curve(spec))
        })
        .collect()
}

/// A curve in atomics, guarded by a sequence number, which is odd while it is written.
struct Shared {
    sequence: AtomicU32,
    start: AtomicU32,
    count: AtomicU32,
    points: [[AtomicU32; 3]; MAX_POINTS],
}

impl Shared {
    fn new(curve: &Curve) -> Self {
        let shared = Self {
            sequence: AtomicU32::new(0),
            start: AtomicU32::new(0),
            count: AtomicU32::new(0),
            points: core::array::from_fn(|_| core::array::from_fn(|_| AtomicU32::new(0))),
        };
        shared.write(curve);
        shared
    }

    /// Writes a curve, after any other writer, which it waits for.
    fn write(&self, curve: &Curve) {
        let sequence = loop {
            let sequence = self.sequence.load(Ordering::Relaxed);
            if sequence.is_multiple_of(2)
                && self
                    .sequence
                    .compare_exchange_weak(
                        sequence,
                        sequence.wrapping_add(1),
                        Ordering::Acquire,
                        Ordering::Relaxed,
                    )
                    .is_ok()
            {
                break sequence;
            }
            core::hint::spin_loop();
        };
        fence(Ordering::Release);
        self.start.store(curve.start.to_bits(), Ordering::Relaxed);
        let points = curve.points();
        let count = u32::try_from(points.len()).unwrap_or(0);
        self.count.store(count, Ordering::Relaxed);
        for (place, point) in self.points.iter().zip(points) {
            let [seconds, value, bend] = place;
            seconds.store(point.seconds.to_bits(), Ordering::Relaxed);
            value.store(point.value.to_bits(), Ordering::Relaxed);
            bend.store(point.bend.to_bits(), Ordering::Relaxed);
        }
        self.sequence
            .store(sequence.wrapping_add(2), Ordering::Release);
    }

    /// The curve and its sequence number, if no writer wrote while it was read.
    fn read(&self) -> Option<(Curve, u32)> {
        let before = self.sequence.load(Ordering::Acquire);
        if before % 2 == 1 {
            return None;
        }
        let mut curve = Curve::default();
        curve.start = f32::from_bits(self.start.load(Ordering::Relaxed));
        let count = usize::try_from(self.count.load(Ordering::Relaxed)).unwrap_or(0);
        let mut points = [Point {
            seconds: 0.0,
            value: 0.0,
            bend: 0.0,
        }; MAX_POINTS];
        for (point, [seconds, value, bend]) in points.iter_mut().zip(&self.points) {
            point.seconds = f32::from_bits(seconds.load(Ordering::Relaxed));
            point.value = f32::from_bits(value.load(Ordering::Relaxed));
            point.bend = f32::from_bits(bend.load(Ordering::Relaxed));
        }
        fence(Ordering::Acquire);
        let after = self.sequence.load(Ordering::Relaxed);
        curve = Curve::new(curve.start, points.get(..count).unwrap_or(&[]));
        (after == before).then_some((curve, before))
    }
}

/// A plugin's curves, which the window and a restored state write, each within its spec, and the
/// audio thread reads without locking, waiting or allocating: a sequence lock of atomics per
/// curve. Writers wait for each other; a reader that meets a writer keeps the curve it has.
pub struct Store {
    specs: &'static [CurveSpec],
    curves: Vec<Shared>,
}

impl Store {
    /// The curves of specs, at their defaults.
    #[must_use]
    pub fn new(specs: &'static [CurveSpec]) -> Self {
        Self {
            specs,
            curves: specs
                .iter()
                .map(|spec| Shared::new(&spec.default_curve()))
                .collect(),
        }
    }

    /// The specs of the curves, in their order.
    #[must_use]
    pub const fn specs(&self) -> &'static [CurveSpec] {
        self.specs
    }

    /// The curve at an index, outside the audio thread: it waits for a writer. The default curve
    /// past the last one.
    #[must_use]
    pub fn get(&self, index: usize) -> Curve {
        let Some(shared) = self.curves.get(index) else {
            return Curve::default();
        };
        loop {
            if let Some((curve, _)) = shared.read() {
                return curve;
            }
            core::hint::spin_loop();
        }
    }

    /// Sets the curve at an index, within its spec; nothing past the last one.
    pub fn set(&self, index: usize, curve: &Curve) {
        if let (Some(spec), Some(shared)) = (self.specs.get(index), self.curves.get(index)) {
            shared.write(&spec.clamp(curve));
        }
    }

    /// On the audio thread: puts the curve at an index into `curve` if it changed since the
    /// sequence number `seen`, which it then moves on, without locking, waiting or allocating.
    /// Returns whether it did; while a writer writes, it keeps `curve` as it is. A `seen` of
    /// [`u32::MAX`] takes any curve.
    pub fn take(&self, index: usize, curve: &mut Curve, seen: &mut u32) -> bool {
        let Some(shared) = self.curves.get(index) else {
            return false;
        };
        if shared.sequence.load(Ordering::Relaxed) == *seen {
            return false;
        }
        match shared.read() {
            Some((read, sequence)) => {
                *curve = read;
                *seen = sequence;
                true
            }
            None => false,
        }
    }

    /// The curves as written, e.g. for the saved state.
    #[must_use]
    pub fn save(&self) -> SavedCurves {
        let curves: Vec<Curve> = (0..self.curves.len())
            .map(|index| self.get(index))
            .collect();
        save(self.specs, &curves)
    }

    /// Sets the curves from those written, e.g. from a restored state; see [`read`].
    pub fn restore(&self, saved: &SavedCurves) {
        for (index, curve) in read(self.specs, saved).iter().enumerate() {
            self.set(index, curve);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "curves written and read back must be the very same"
    )]

    use core::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::time::Duration;

    use cody_dsp::curve::{Curve, MAX_POINTS, Point};

    use super::{CurveSpec, Saved, SavedCurves, Store, read, save};
    use crate::i18n::Lang;
    use crate::spec::{Scale, Unit};

    const fn point(seconds: f32, value: f32, bend: f32) -> Point {
        Point {
            seconds,
            value,
            bend,
        }
    }

    /// A pitch with a free start and end, and a level that starts and ends in silence.
    pub(crate) const SPECS: [CurveSpec; 2] = [
        CurveSpec {
            id: "pitch",
            min: -12.0,
            max: 72.0,
            unit: Unit::Semitones,
            step: 12.0,
            fixed_start: None,
            fixed_end: None,
            min_seconds: 0.0,
            max_seconds: 2.0,
            min_points: 1,
            start: 48.0,
            points: &[point(0.01, 12.0, 0.5), point(0.1, 0.0, 0.0)],
        },
        CurveSpec {
            id: "level",
            min: 0.0,
            max: 1.0,
            unit: Unit::Percent,
            step: 0.25,
            fixed_start: Some(0.0),
            fixed_end: Some(0.0),
            min_seconds: 0.000_05,
            max_seconds: 5.0,
            min_points: 2,
            start: 0.0,
            points: &[point(0.001, 1.0, 0.0), point(0.4, 0.0, 0.3)],
        },
    ];

    #[test]
    fn specs_keep_curves_in_their_ranges() {
        let [pitch, level] = SPECS;
        assert_eq!(pitch.default_curve().points().len(), 2);
        let odd = Curve::new(
            f32::NAN,
            &[point(f32::NAN, 99.0, f32::NAN), point(9.0, f32::NAN, -3.0)],
        );
        let clamped = pitch.clamp(&odd);
        assert_eq!(clamped.start, -12.0);
        assert_eq!(
            clamped.points(),
            &[point(0.0, 72.0, 0.0), point(2.0, -12.0, -1.0)]
        );
        // The level starts and ends in silence, and needs two points.
        let clamped = level.clamp(&Curve::new(
            0.5,
            &[point(0.0, 1.0, 0.0), point(0.1, 0.5, 0.0)],
        ));
        assert_eq!(clamped.start, 0.0);
        assert_eq!(
            clamped.points(),
            &[point(0.000_05, 1.0, 0.0), point(0.1, 0.0, 0.0)]
        );
        assert_eq!(
            level.clamp(&Curve::new(0.0, &[point(0.1, 1.0, 0.0)])),
            level.default_curve()
        );
        assert_eq!(pitch.clamp(&Curve::default()), pitch.default_curve());
    }

    #[test]
    fn specs_show_values_times_and_bends() {
        let [pitch, level] = SPECS;
        assert_eq!(pitch.values().format(24.0, Lang::En), "24.0 st");
        assert_eq!(pitch.values().default, pitch.start);
        assert_eq!(level.values().format(0.5, Lang::De), "50\u{a0}%");
        let time = level.milliseconds();
        assert_eq!(time.format(0.5, Lang::En), "0.50 ms");
        assert_eq!(time.parse("9 s"), Some(level.max_seconds * 1_000.0));
        assert_eq!(time.scale, Scale::Logarithmic);
        assert_eq!(pitch.bends().format(-0.3, Lang::En), "-30%");
    }

    #[test]
    fn saved_curves_read_back_as_written() {
        let curves = [
            Curve::new(30.0, &[point(0.003, 7.5, -0.25)]),
            SPECS[1].default_curve(),
        ];
        let saved = save(&SPECS, &curves);
        let json = serde_json::to_string(&saved).unwrap();
        let back: SavedCurves = serde_json::from_str(&json).unwrap();
        assert_eq!(read(&SPECS, &back), curves.to_vec());
        // Missing curves are the defaults; unknown IDs are left out; too many points are cut.
        let mut odd = SavedCurves::new();
        odd.insert("unknown".to_owned(), Saved::default());
        odd.insert(
            "pitch".to_owned(),
            Saved {
                start: 0.0,
                points: vec![[0.01, 1.0, 0.0]; MAX_POINTS + 5],
            },
        );
        let read = read(&SPECS, &odd);
        assert_eq!(read.len(), 2);
        assert_eq!(
            read.first().map(|curve| curve.points().len()),
            Some(MAX_POINTS)
        );
        assert_eq!(read.get(1), Some(&SPECS[1].default_curve()));
    }

    #[test]
    fn a_store_hands_curves_over() {
        let store = Store::new(&SPECS);
        assert_eq!(store.specs().len(), 2);
        assert_eq!(store.get(0), SPECS[0].default_curve());
        assert_eq!(store.get(5), Curve::default());
        // The audio thread takes a curve once, and again when it changed.
        let mut curve = Curve::default();
        let mut seen = u32::MAX;
        assert!(store.take(0, &mut curve, &mut seen));
        assert_eq!(curve, SPECS[0].default_curve());
        assert!(!store.take(0, &mut curve, &mut seen));
        let changed = Curve::new(24.0, &[point(0.02, 3.0, 0.1)]);
        store.set(0, &changed);
        assert!(store.take(0, &mut curve, &mut seen));
        assert_eq!(curve, changed);
        assert!(!store.take(7, &mut curve, &mut seen));
        // Set within the spec; nothing past the last one.
        store.set(
            1,
            &Curve::new(1.0, &[point(0.1, 2.0, 0.0), point(0.1, 1.0, 0.0)]),
        );
        assert_eq!(store.get(1).start, 0.0);
        store.set(9, &changed);
        // Saved and restored.
        let saved = store.save();
        let other = Store::new(&SPECS);
        other.restore(&saved);
        assert_eq!(other.get(0), changed);
        assert_eq!(other.get(1), store.get(1));
    }

    #[test]
    fn readers_and_writers_wait_for_writers() {
        let store = Arc::new(Store::new(&SPECS));
        let shared = store.curves.first().unwrap();
        // As if a writer wrote: the audio thread keeps its curve.
        shared.sequence.fetch_add(1, Ordering::SeqCst);
        let mut curve = Curve::default();
        let mut seen = u32::MAX;
        assert!(!store.take(0, &mut curve, &mut seen));
        assert_eq!(curve, Curve::default());
        // A reader and a writer outside the audio thread wait until it is done.
        let writer = {
            let store = store.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                let shared = store.curves.first().unwrap();
                shared.sequence.fetch_add(1, Ordering::SeqCst);
            })
        };
        let changed = Curve::new(12.0, &[point(0.05, 0.0, 0.0)]);
        store.set(0, &changed);
        assert_eq!(store.get(0), changed);
        writer.join().unwrap();
        let waiting = {
            let store = store.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                let shared = store.curves.first().unwrap();
                shared.sequence.fetch_add(1, Ordering::SeqCst);
            })
        };
        shared.sequence.fetch_add(1, Ordering::SeqCst);
        assert_eq!(store.get(0), changed);
        waiting.join().unwrap();
    }

    #[test]
    fn a_reader_takes_what_changed_since_it_looked() {
        let store = Store::new(&SPECS);
        let shared = store.curves.first().unwrap();
        // A writer wrote since the reader last looked.
        let before = shared.sequence.load(Ordering::SeqCst);
        assert!(shared.read().is_some());
        shared
            .sequence
            .store(before.wrapping_add(2), Ordering::SeqCst);
        let mut curve = Curve::default();
        let mut seen = before;
        assert!(store.take(0, &mut curve, &mut seen));
        assert_eq!(seen, before.wrapping_add(2));
    }
}
