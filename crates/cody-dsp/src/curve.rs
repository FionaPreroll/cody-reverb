//! Curves of segments, e.g. the pitch or the level of a drum over time: a value at the start, then
//! points, each reached from the one before in a time in seconds, along a bend, which a window can
//! draw and drag. After its last point, a curve keeps that point's value.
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

#[cfg(test)]
mod tests {
    use super::{Point, bend, length, value_at};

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
}
