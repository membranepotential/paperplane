//! Rigid motions of the plane: where a facet of folded paper lies.
//!
//! Invariant: the linear part of an [`Isometry2`] is orthogonal, up to
//! rounding. Its fields are private and the only ways to build one are the
//! identity, a mirror across a [`Line2`], composition and inversion, which all
//! keep it orthogonal. A motion therefore keeps lengths and areas.

use crate::{DMat2, DVec2, Line2};

/// A rigid motion of the plane: a rotation, optionally a mirror, and a shift.
///
/// A facet of folded paper keeps its shape, so its position in the folded
/// packet is fully described by one of these: it maps sheet coordinates to
/// packet coordinates, both in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Isometry2 {
    /// Orthogonal. Determinant +1 (rotation) or -1 (rotation and mirror).
    linear: DMat2,
    translation: DVec2,
}

impl Isometry2 {
    /// The motion that changes nothing.
    pub const IDENTITY: Isometry2 = Isometry2 { linear: DMat2::IDENTITY, translation: DVec2::ZERO };

    /// The mirror image across `line`.
    pub fn reflection(line: &Line2) -> Self {
        let d = line.dir();
        // Householder matrix 2·d·dᵀ − 1 mirrors vectors across the direction d.
        let linear = DMat2::from_cols(
            DVec2::new(2.0 * d.x * d.x - 1.0, 2.0 * d.x * d.y),
            DVec2::new(2.0 * d.x * d.y, 2.0 * d.y * d.y - 1.0),
        );
        Isometry2 { linear, translation: line.point() - linear * line.point() }
    }

    /// The motion that first applies `self` and then `next`.
    pub fn then(&self, next: &Isometry2) -> Self {
        Isometry2 { linear: next.linear * self.linear, translation: next.linear * self.translation + next.translation }
    }

    /// The motion that undoes `self`: `self.then(&self.inverse())` is the
    /// identity, up to rounding.
    pub fn inverse(&self) -> Self {
        // The inverse of an orthogonal matrix is its transpose.
        let linear = self.linear.transpose();
        Isometry2 { linear, translation: -(linear * self.translation) }
    }

    /// Moves the point `p`: rotation and mirror, then the shift.
    pub fn apply(&self, p: DVec2) -> DVec2 {
        self.linear * p + self.translation
    }

    /// Rotates and mirrors the direction `v`, without the shift. A unit
    /// vector stays a unit vector, up to rounding.
    pub fn apply_dir(&self, v: DVec2) -> DVec2 {
        self.linear * v
    }

    /// True if the motion contains a mirror, i.e. the paper lies face down.
    pub fn is_mirrored(&self) -> bool {
        self.linear.determinant() < 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-12
    }

    #[test]
    fn reflection_matches_line_reflect() {
        let line = Line2::new(DVec2::new(0.3, -0.1), DVec2::new(1.0, 2.0)).unwrap();
        let mirror = Isometry2::reflection(&line);
        let p = DVec2::new(0.7, 0.2);
        assert!(close(mirror.apply(p), line.reflect(p)));
        assert!(mirror.is_mirrored());
        assert!(!mirror.then(&mirror).is_mirrored());
        assert!(close(mirror.then(&mirror).apply(p), p));
    }

    #[test]
    fn then_applies_left_to_right() {
        let a = Isometry2::reflection(&Line2::new(DVec2::ZERO, DVec2::X).unwrap());
        let b = Isometry2::reflection(&Line2::new(DVec2::new(1.0, 0.0), DVec2::Y).unwrap());
        let p = DVec2::new(0.25, 0.5);
        assert!(close(a.then(&b).apply(p), b.apply(a.apply(p))));
    }

    #[test]
    fn inverse_undoes() {
        let a = Isometry2::reflection(&Line2::new(DVec2::new(0.2, 0.1), DVec2::new(1.0, 1.0)).unwrap());
        let b = Isometry2::reflection(&Line2::new(DVec2::new(-0.4, 0.3), DVec2::new(2.0, -1.0)).unwrap());
        let motion = a.then(&b);
        let p = DVec2::new(0.6, -0.9);
        assert!(close(motion.inverse().apply(motion.apply(p)), p));
    }
}
