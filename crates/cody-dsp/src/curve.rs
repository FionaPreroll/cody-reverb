//! Curves of segments, e.g. the pitch or the level of a drum over time: a value at the start, then
//! points, each reached from the one before in a time in seconds, along a bend, which a window can
//! draw and drag. After its last point, a curve keeps that point's value.
//!
//! [`value_at`] and [`length`] read the points of any slice; a [`Curve`] holds up to
//! [`MAX_POINTS`] of them in place, so the audio thread can take and keep one without allocating,
//! and a window can insert and remove points.
//!
//! ```
//! use cody_dsp::curve::{Point, value_at};
//!
//! // From 48 semitones down to 12 in 10 ms, then to 0 in 90 ms more.
//! let points = [
//!     Point { seconds: 0.01, value: 12.0, bend: 0.5 },
//!     Point { seconds: 0.09, value: 0.0, bend: 0.0 },
//! ];
//! assert_eq!(value_at(48.0, &points, 0.0), 48.0);
//! assert_eq!(value_at(48.0, &points, 0.01), 12.0);
//! assert!((value_at(48.0, &points, 0.055) - 6.0).abs() < 1e-4);
//! assert_eq!(value_at(48.0, &points, 1.0), 0.0);
//! ```

/// How far a bend bends: the share of a segment's way at a share `x` of its time is `x` to the
/// power of this to the minus bend, from `x^(1/8)` at a bend of 1 to `x^8` at −1.
pub const BEND_RANGE: f32 = 8.0;

/// A point of a curve, reached from the point before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// The time from the point before, in seconds; 0 jumps.
    pub seconds: f32,
    /// The value at the point.
    pub value: f32,
    /// The bend of the way from the point before, from −1 to 1: 0 is straight, positive bends
    /// move fast at first and slow down, as a drum's pitch falls, negative ones the other way.
    pub bend: f32,
}

/// The share of a segment's way at a share `x` of its time, both from 0 to 1, along a bend from
/// −1 to 1, see [`Point::bend`]. NaN counts as 0.
#[must_use]
pub fn bend(x: f32, bend: f32) -> f32 {
    let x = if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
    let bend = if bend.is_nan() {
        0.0
    } else {
        bend.clamp(-1.0, 1.0)
    };
    x.powf(BEND_RANGE.powf(-bend))
}

/// The value of a curve at a time in seconds from its start: `start` at 0, and the last point's
/// value from its time on. Negative or NaN times and lengths count as 0.
#[must_use]
pub fn value_at(start: f32, points: &[Point], seconds: f32) -> f32 {
    let mut from = start;
    let mut time = if seconds.is_nan() {
        0.0
    } else {
        seconds.max(0.0)
    };
    for point in points {
        let length = if point.seconds.is_nan() {
            0.0
        } else {
            point.seconds.max(0.0)
        };
        if time < length {
            return from + (point.value - from) * bend(time / length, point.bend);
        }
        time -= length;
        from = point.value;
    }
    from
}

/// The length of a curve in seconds: until its last point.
#[must_use]
pub fn length(points: &[Point]) -> f32 {
    points
        .iter()
        .map(|point| {
            if point.seconds.is_nan() {
                0.0
            } else {
                point.seconds.max(0.0)
            }
        })
        .sum()
}

/// The most points a [`Curve`] holds.
pub const MAX_POINTS: usize = 32;

/// A point at time 0 with value 0, straight: what the unused places of a [`Curve`] hold.
const NO_POINT: Point = Point {
    seconds: 0.0,
    value: 0.0,
    bend: 0.0,
};

/// A curve: its value at the start and up to [`MAX_POINTS`] points, held in place, without
/// allocating.
///
/// ```
/// use cody_dsp::curve::{Curve, Point};
///
/// let mut curve = Curve::new(1.0, &[Point { seconds: 0.1, value: 0.0, bend: 0.0 }]);
/// assert_eq!(curve.insert(0.05), Some(0));
/// assert_eq!(curve.points().len(), 2);
/// assert!((curve.value_at(0.05) - 0.5).abs() < 1e-6);
/// assert!(curve.remove(0));
/// assert!((curve.length() - 0.1).abs() < 1e-6);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    /// The value at the start.
    pub start: f32,
    points: [Point; MAX_POINTS],
    count: usize,
}

impl Default for Curve {
    /// A curve without points, which stays at 0.
    fn default() -> Self {
        Self::new(0.0, &[])
    }
}

impl Curve {
    /// A curve from its start and points; those past [`MAX_POINTS`] are left out.
    #[must_use]
    pub fn new(start: f32, points: &[Point]) -> Self {
        let mut curve = Self {
            start,
            points: [NO_POINT; MAX_POINTS],
            count: 0,
        };
        for (place, point) in curve.points.iter_mut().zip(points) {
            *place = *point;
            curve.count += 1;
        }
        curve
    }

    /// Its points, in their order.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        self.points.get(..self.count).unwrap_or(&[])
    }

    /// Its points, to change in place.
    pub fn points_mut(&mut self) -> &mut [Point] {
        self.points.get_mut(..self.count).unwrap_or(&mut [])
    }

    /// Its value at a time in seconds from its start, see [`value_at`].
    #[must_use]
    pub fn value_at(&self, seconds: f32) -> f32 {
        value_at(self.start, self.points(), seconds)
    }

    /// Its length in seconds: until its last point.
    #[must_use]
    pub fn length(&self) -> f32 {
        length(self.points())
    }

    /// Inserts a point on the curve at a time in seconds from its start, which splits the segment
    /// there into two with the segment's bend; the points after it keep their times. Returns the
    /// new point's index, or None if the curve is full or the time is not before its last point.
    pub fn insert(&mut self, seconds: f32) -> Option<usize> {
        if self.count >= MAX_POINTS || seconds.is_nan() || seconds < 0.0 {
            return None;
        }
        let value = self.value_at(seconds);
        let mut before = 0.0;
        let (index, after) = self
            .points()
            .iter()
            .enumerate()
            .find_map(|(index, point)| {
                let length = point.seconds.max(0.0);
                let end = before + length;
                let found = (seconds < end).then_some((index, seconds - before));
                before = end;
                found
            })?;
        let tail = self.points.get_mut(index..=self.count)?;
        tail.rotate_right(1);
        // The tail holds at least the spare place and the point found.
        if let [new, old, ..] = tail {
            *new = Point {
                seconds: after,
                value,
                bend: old.bend,
            };
            old.seconds = (old.seconds - after).max(0.0);
        }
        self.count += 1;
        Some(index)
    }

    /// Removes the point at an index; the points after it keep their times. Returns whether there
    /// was one.
    pub fn remove(&mut self, index: usize) -> bool {
        let Some(removed) = self.points().get(index).copied() else {
            return false;
        };
        if let Some(next) = self.points_mut().get_mut(index + 1) {
            next.seconds += removed.seconds.max(0.0);
        }
        if let Some(tail) = self.points.get_mut(index..self.count) {
            tail.rotate_left(1);
        }
        self.count -= 1;
        if let Some(spare) = self.points.get_mut(self.count) {
            *spare = NO_POINT;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Curve, MAX_POINTS, Point, bend, length, value_at};

    #[test]
    fn bends_bend_both_ways() {
        assert!((bend(0.5, 0.0) - 0.5).abs() < 1e-6);
        assert!(bend(0.5, 1.0) > 0.9);
        assert!(bend(0.5, -1.0) < 0.01);
        assert!((bend(0.5, 0.5) - 0.5_f32.powf(8.0_f32.powf(-0.5))).abs() < 1e-6);
        for b in [-1.0, -0.3, 0.0, 0.7, 1.0, 5.0, f32::NAN] {
            assert!(bend(0.0, b).abs() < 1e-6, "{b}");
            assert!((bend(1.0, b) - 1.0).abs() < 1e-6, "{b}");
        }
        assert!(bend(f32::NAN, 0.5).abs() < 1e-6);
        assert!((bend(7.0, 0.5) - 1.0).abs() < 1e-6);
        assert!((bend(0.5, f32::NAN) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_curve_runs_through_its_points() {
        let points = [
            Point {
                seconds: 0.0,
                value: 10.0,
                bend: 0.0,
            },
            Point {
                seconds: 0.2,
                value: 20.0,
                bend: 0.0,
            },
            Point {
                seconds: f32::NAN,
                value: 5.0,
                bend: 0.0,
            },
            Point {
                seconds: 0.1,
                value: 0.0,
                bend: -1.0,
            },
        ];
        // A time of 0 jumps; NaN as well.
        assert!((value_at(1.0, &points, 0.0) - 10.0).abs() < 1e-6);
        assert!((value_at(1.0, &points, 0.1) - 15.0).abs() < 1e-5);
        assert!((value_at(1.0, &points, 0.2) - 5.0).abs() < 1e-5);
        // Bent down: slow at first.
        assert!(value_at(1.0, &points, 0.25) > 4.9);
        assert!(value_at(1.0, &points, 0.3).abs() < 1e-6);
        assert!(value_at(1.0, &points, 9.0).abs() < 1e-6);
        assert!((value_at(1.0, &points, -1.0) - 10.0).abs() < 1e-6);
        assert!((value_at(1.0, &points, f32::NAN) - 10.0).abs() < 1e-6);
        assert!((value_at(3.0, &[], 1.0) - 3.0).abs() < 1e-6);
        assert!((length(&points) - 0.3).abs() < 1e-6);
    }

    fn point(seconds: f32, value: f32, bend: f32) -> Point {
        Point {
            seconds,
            value,
            bend,
        }
    }

    #[test]
    fn a_curve_holds_its_points_in_place() {
        let points = [point(0.01, 12.0, 0.5), point(0.09, 0.0, 0.0)];
        let curve = Curve::new(48.0, &points);
        assert_eq!(curve.points(), &points);
        assert!((curve.value_at(0.055) - value_at(48.0, &points, 0.055)).abs() < 1e-6);
        assert!((curve.length() - 0.1).abs() < 1e-6);
        // Those past the most it holds are left out.
        let many = [point(0.001, 1.0, 0.0); MAX_POINTS + 3];
        assert_eq!(Curve::new(0.0, &many).points().len(), MAX_POINTS);
        let empty = Curve::default();
        assert_eq!(empty.points(), []);
        assert!(empty.value_at(1.0).abs() < 1e-6);
        let mut changed = curve;
        if let Some(first) = changed.points_mut().first_mut() {
            first.value = 6.0;
        }
        assert!((changed.value_at(0.01) - 6.0).abs() < 1e-6);
    }

    #[test]
    fn inserting_a_point_keeps_the_curve_elsewhere() {
        let mut curve = Curve::new(1.0, &[point(0.1, 0.0, 0.6), point(0.2, 0.5, -0.3)]);
        let before = curve;
        assert_eq!(curve.insert(0.04), Some(0));
        assert_eq!(curve.points().len(), 3);
        // The new point lies on the curve; the points after it keep their times.
        assert!((curve.value_at(0.04) - before.value_at(0.04)).abs() < 1e-6);
        assert!((curve.length() - before.length()).abs() < 1e-6);
        for seconds in [0.1, 0.15, 0.25, 0.3, 1.0] {
            assert!(
                (curve.value_at(seconds) - before.value_at(seconds)).abs() < 1e-6,
                "{seconds}"
            );
        }
        // Into the last segment, at its very start.
        assert_eq!(curve.insert(0.1), Some(2));
        assert!((curve.length() - before.length()).abs() < 1e-6);
        // Not at or after the end, nor at odd times.
        for seconds in [0.3, 0.5, -0.1, f32::NAN] {
            assert_eq!(curve.insert(seconds), None, "{seconds}");
        }
        // Not into a full curve.
        let mut full = Curve::new(0.0, &[point(0.01, 1.0, 0.0); MAX_POINTS]);
        assert_eq!(full.insert(0.005), None);
    }

    #[test]
    fn removing_a_point_keeps_the_times_after_it() {
        let mut curve = Curve::new(
            0.0,
            &[
                point(0.01, 1.0, 0.0),
                point(0.05, 0.8, 0.0),
                point(0.2, 0.0, 0.3),
            ],
        );
        let before = curve;
        assert!(curve.remove(1));
        assert_eq!(curve.points().len(), 2);
        assert!((curve.length() - before.length()).abs() < 1e-6);
        assert!((curve.value_at(0.26) - before.value_at(0.26)).abs() < 1e-6);
        // The last point, then the others.
        assert!(curve.remove(1));
        assert!((curve.length() - 0.01).abs() < 1e-6);
        assert!(!curve.remove(1));
        assert!(curve.remove(0));
        assert_eq!(curve.points(), []);
        assert!(!curve.remove(0));
        // A full curve makes room.
        let mut full = Curve::new(0.0, &[point(0.01, 1.0, 0.0); MAX_POINTS]);
        assert!(full.remove(MAX_POINTS - 1));
        assert_eq!(full.insert(0.005), Some(0));
    }
}
