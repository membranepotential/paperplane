//! Directed lines in the plane, and on which side of one a point lies.
//!
//! Invariant: a [`Line2`] has a finite point and a finite direction of unit
//! length. Its fields are private and every constructor checks this, so code
//! that holds a `Line2` never divides by the length of its direction.
//!
//! Points and lengths are in metres, in whatever plane frame the caller works
//! in: `paper-fold` uses the sheet and the folded packet.

use crate::{DVec2, Isometry2, LENGTH_EPS};

/// A directed, infinite line in the plane.
///
/// The direction gives the line a left and a right side: standing on the line
/// and looking along its direction, the left side is to the left. Fold code
/// relies on this: the paper on the left of a fold line moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line2 {
    point: DVec2,
    /// Unit length.
    dir: DVec2,
}

/// Where a point lies relative to a [`Line2`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    /// Closer to the line than [`LENGTH_EPS`].
    On,
    Right,
}

impl Line2 {
    /// The line through `point` along `dir`; `dir` need not have unit length.
    /// `None` if `dir` has no length or a coordinate is not finite.
    pub fn new(point: DVec2, dir: DVec2) -> Option<Self> {
        let dir = dir.try_normalize()?;
        (point.is_finite() && dir.is_finite()).then_some(Line2 { point, dir })
    }

    /// The line from `a` toward `b`. `None` if the points are closer than
    /// [`LENGTH_EPS`] or a coordinate is not finite.
    pub fn through(a: DVec2, b: DVec2) -> Option<Self> {
        if a.distance(b) < LENGTH_EPS {
            return None;
        }
        Line2::new(a, b - a)
    }

    /// The line of points that are equally far from both points: folding along
    /// it puts `moving` onto `target`. `moving` lies on the left side.
    /// `None` if the points are closer than [`LENGTH_EPS`] or a coordinate is
    /// not finite.
    pub fn bisector(moving: DVec2, target: DVec2) -> Option<Self> {
        if moving.distance(target) < LENGTH_EPS {
            return None;
        }
        // Rotating `target - moving` by +90° puts `moving` on the left.
        Line2::new((moving + target) / 2.0, (target - moving).perp())
    }

    /// The point the line was built through, in metres. Positions along the
    /// line ([`Line2::param`]) are measured from it.
    pub fn point(&self) -> DVec2 {
        self.point
    }

    /// Unit vector along the line.
    pub fn dir(&self) -> DVec2 {
        self.dir
    }

    /// Unit vector that points to the left side.
    pub fn left_normal(&self) -> DVec2 {
        self.dir.perp()
    }

    /// The same line with left and right swapped.
    pub fn reversed(&self) -> Self {
        Line2 { point: self.point, dir: -self.dir }
    }

    /// Distance of `p` from the line in metres: positive on the left, negative
    /// on the right.
    pub fn signed_distance(&self, p: DVec2) -> f64 {
        self.left_normal().dot(p - self.point)
    }

    /// Where `p` lies: [`Side::On`] if it is closer to the line than
    /// [`LENGTH_EPS`], otherwise the side its signed distance points to.
    pub fn side(&self, p: DVec2) -> Side {
        let d = self.signed_distance(p);
        if d > LENGTH_EPS {
            Side::Left
        } else if d < -LENGTH_EPS {
            Side::Right
        } else {
            Side::On
        }
    }

    /// Position of `p` along the line in metres, measured from
    /// [`Line2::point`] in the direction of [`Line2::dir`].
    pub fn param(&self, p: DVec2) -> f64 {
        self.dir.dot(p - self.point)
    }

    /// The point at position `t` along the line. Inverse of [`Line2::param`].
    pub fn at(&self, t: f64) -> DVec2 {
        self.point + t * self.dir
    }

    /// The mirror image of `p` across the line.
    pub fn reflect(&self, p: DVec2) -> DVec2 {
        p - 2.0 * self.signed_distance(p) * self.left_normal()
    }

    /// The line moved by `motion`: its point moved, its direction turned.
    /// A mirror swaps left and right: what lay on the left of `self` lies on
    /// the left of the result only if `motion` is not mirrored.
    ///
    /// `None` only if the moved point is too far away to compute with.
    pub fn transformed(&self, motion: &Isometry2) -> Option<Line2> {
        Line2::new(motion.apply(self.point), motion.apply_dir(self.dir))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_is_left() {
        let x_axis = Line2::through(DVec2::ZERO, DVec2::X).unwrap();
        assert_eq!(x_axis.side(DVec2::new(3.0, 1.0)), Side::Left);
        assert_eq!(x_axis.side(DVec2::new(3.0, -1.0)), Side::Right);
        assert_eq!(x_axis.side(DVec2::new(3.0, 0.0)), Side::On);
        assert_eq!(x_axis.reversed().side(DVec2::new(3.0, 1.0)), Side::Right);
    }

    #[test]
    fn bisector_maps_moving_onto_target() {
        let moving = DVec2::new(0.1, 0.3);
        let target = DVec2::new(-0.2, 0.05);
        let fold = Line2::bisector(moving, target).unwrap();
        assert_eq!(fold.side(moving), Side::Left);
        assert!(fold.reflect(moving).distance(target) < 1e-12);
    }

    #[test]
    fn degenerate_lines_are_rejected() {
        assert!(Line2::through(DVec2::ONE, DVec2::ONE).is_none());
        assert!(Line2::new(DVec2::ZERO, DVec2::ZERO).is_none());
        assert!(Line2::bisector(DVec2::X, DVec2::X).is_none());
    }

    /// A moved line runs through the moved points: mapping first and taking
    /// the line, or taking the line and mapping it, give the same line.
    #[test]
    fn a_moved_line_runs_through_the_moved_points() {
        let mirror = Isometry2::reflection(&Line2::new(DVec2::new(0.2, 0.0), DVec2::new(1.0, 3.0)).unwrap());
        let motion = mirror.then(&Isometry2::reflection(&Line2::new(DVec2::ZERO, DVec2::X).unwrap()));
        let (a, b) = (DVec2::new(0.1, 0.4), DVec2::new(-0.3, 0.25));
        let line = Line2::through(a, b).unwrap();
        for motion in [mirror, motion] {
            let moved = line.transformed(&motion).unwrap();
            assert!(moved.signed_distance(motion.apply(a)).abs() < 1e-12);
            assert!(moved.signed_distance(motion.apply(b)).abs() < 1e-12);
            assert!(moved.dir().distance(motion.apply_dir(line.dir())) < 1e-12);
            // A point on the left stays on the left unless the motion mirrors.
            let left = line.at(0.1) + line.left_normal() * 0.05;
            let still_left = moved.side(motion.apply(left)) == Side::Left;
            assert_eq!(still_left, !motion.is_mirrored());
        }
        assert_eq!(line.transformed(&Isometry2::IDENTITY), Line2::new(line.point(), line.dir()));
    }

    #[test]
    fn param_and_at_are_inverse() {
        let line = Line2::new(DVec2::new(1.0, 2.0), DVec2::new(3.0, 4.0)).unwrap();
        assert!((line.param(line.at(0.7)) - 0.7).abs() < 1e-12);
    }
}
