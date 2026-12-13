//! How far the paper of a bending plane bends, in the two numbers a reader
//! is told (weakness 161): the turn of a part at its fold line, and the bend
//! of the paper between the folds, where the picture draws each panel as one
//! flat piece. [`FlexModel::bend`](super::FlexModel::bend) gives both; the
//! result card, the flight panel, the session log and `paper-cli` read them
//! from there.

use paper_geom::{Angle, DVec3};

use super::{Mode, RigidMotion};

/// How far the paper of a bending plane is bent in one shape, or at most
/// over a flight ([`PaperBend::most`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperBend {
    at_fold: Option<Angle>,
    between_folds: Angle,
}

impl PaperBend {
    /// The largest turn of a part against the paper across its fold line;
    /// `None` for a plane without a fold, such as a blank sheet.
    pub fn at_fold(&self) -> Option<Angle> {
        self.at_fold
    }

    /// The steepest angle between the paper and the flat piece of its panel
    /// as the panel turns with the shape: how far the paper bends where the
    /// picture draws it flat.
    pub fn between_folds(&self) -> Angle {
        self.between_folds
    }

    /// The larger of the two numbers.
    pub fn largest(&self) -> Angle {
        let fold = self.at_fold.map_or(0.0, Angle::radians);
        Angle::from_radians(fold.max(self.between_folds.radians()))
    }

    /// Each number the larger of `self` and `other`: the most over two
    /// shapes of one plane.
    pub fn most(self, other: PaperBend) -> PaperBend {
        let larger = |a: Angle, b: Angle| if b.radians() > a.radians() { b } else { a };
        PaperBend {
            at_fold: match (self.at_fold, other.at_fold) {
                (Some(a), Some(b)) => Some(larger(a, b)),
                (a, b) => a.or(b),
            },
            between_folds: larger(self.between_folds, other.between_folds),
        }
    }

    pub(crate) fn new(at_fold: Option<Angle>, between_folds: Angle) -> PaperBend {
        PaperBend { at_fold, between_folds }
    }
}

/// The bend of the paper between the folds, worked out once per plane.
///
/// The mesh bends to first order: a point moves by the sum of its modes'
/// patterns times their sizes. So, to first order, the normal of each
/// triangle tilts by a vector linear in the sizes, and the panel's flat
/// piece, turned by a rotation vector linear in the sizes, tilts its normal
/// by that rotation crossed with the normal. Their difference is again
/// linear in the sizes and lies in the plane of the triangle: two numbers
/// per triangle and mode, kept here. A panel that only turns, about any
/// axis, reads zero, as like is compared with like. The angle is the arc
/// tangent of the tilt's length, so it grows without bound only as the
/// bend does.
#[derive(Debug, Clone, Default)]
pub(crate) struct BetweenFolds {
    modes: usize,
    /// Per triangle, per mode: the tilt of its normal against its panel's,
    /// per metre of mode size, in two directions of the triangle's plane.
    tilts: Vec<[f64; 2]>,
}

impl BetweenFolds {
    /// The tilts of `triangles` (corners into `rest`, and the panel) for
    /// `modes`, whose panels move by `panel_motions` (per panel, per mode).
    pub(crate) fn new(
        triangles: impl IntoIterator<Item = ([usize; 3], usize)>,
        rest: &[DVec3],
        modes: &[Mode],
        panel_motions: &[Vec<RigidMotion>],
    ) -> BetweenFolds {
        let mut tilts = Vec::new();
        for ([a, b, c], panel) in triangles {
            let (e1, e2) = (rest[b] - rest[a], rest[c] - rest[a]);
            let normal = e1.cross(e2);
            let area = normal.length();
            let fallback = || std::iter::repeat_n([0.0; 2], modes.len());
            if area <= 0.0 || !area.is_finite() {
                tilts.extend(fallback());
                continue;
            }
            let n = normal / area;
            let u = e1.normalize();
            let v = n.cross(u);
            for (k, mode) in modes.iter().enumerate() {
                let p = &mode.pattern;
                let (d1, d2) = (p[b] - p[a], p[c] - p[a]);
                // The first-order change of the unit normal: of `e1 × e2`,
                // without its part along the normal, which only scales it.
                let change = (d1.cross(e2) + e1.cross(d2)) / area;
                let turn = panel_motions[panel].get(k).map_or(DVec3::ZERO, |motion| motion.turn);
                let tilt = change - turn.cross(n);
                tilts.push([tilt.dot(u), tilt.dot(v)]);
            }
        }
        BetweenFolds { modes: modes.len(), tilts }
    }

    /// The steepest triangle against its panel for the mode sizes `sizes`.
    pub(crate) fn steepest(&self, sizes: &[f64]) -> Angle {
        if self.modes == 0 {
            return Angle::ZERO;
        }
        let most = self
            .tilts
            .chunks_exact(self.modes)
            .map(|triangle| {
                let (mut x, mut y) = (0.0, 0.0);
                for ([tu, tv], size) in triangle.iter().zip(sizes) {
                    x += tu * size;
                    y += tv * size;
                }
                x * x + y * y
            })
            .fold(0.0, f64::max);
        Angle::from_radians(most.sqrt().atan())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One flat square panel of two triangles that only turns about its
    /// fold line, the X axis, as a rigid piece: one mode whose pattern is
    /// that turn. Review finding M1: the paper reads no bend between the
    /// folds at any turn, as the panel and its paper turn alike.
    #[test]
    fn a_flat_panel_that_only_turns_at_its_fold_reads_no_bend_between_folds() {
        let rest = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 0.0, 1.0), DVec3::Z];
        let triangles = [([0, 2, 1], 0), ([0, 3, 2], 0)];
        let turn = DVec3::X;
        let pattern = rest.iter().map(|&point| turn.cross(point)).collect();
        let mode = Mode { stiffness: 1.0, pattern, mass: 1.0 };
        let motion = RigidMotion { centre: DVec3::ZERO, shift: DVec3::ZERO, turn };
        let between = BetweenFolds::new(triangles, &rest, &[mode], &[vec![motion]]);
        for degrees in [13.0, 26.0, 45.0] {
            let bent = between.steepest(&[Angle::from_degrees(degrees).radians()]);
            assert!(bent.degrees().abs() < 1e-9, "a {degrees}° turn reads {:.3}°", bent.degrees());
        }
    }

    /// The same panel bent along its diagonal: the corner off the fold
    /// rises, the others stay, and the panel's fitted turn is zero. It
    /// reads the angle of the diagonal crease to first order.
    #[test]
    fn paper_bent_inside_its_panel_reads_its_bend() {
        let rest = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 0.0, 1.0), DVec3::Z];
        let triangles = [([0, 2, 1], 0), ([0, 3, 2], 0)];
        let pattern = vec![DVec3::ZERO, DVec3::Y, DVec3::ZERO, DVec3::ZERO];
        let mode = Mode { stiffness: 1.0, pattern, mass: 1.0 };
        let motion = RigidMotion { centre: DVec3::ZERO, shift: DVec3::ZERO, turn: DVec3::ZERO };
        let between = BetweenFolds::new(triangles, &rest, &[mode], &[vec![motion]]);
        // The corner (1, 0, 0) rises by 0.1: its triangle tilts by
        // atan(0.1 / (√2 / 2)) about the diagonal, the other not at all.
        let bent = between.steepest(&[0.1]);
        let expected = (0.1 * 2.0_f64.sqrt()).atan();
        assert!((bent.radians() - expected).abs() < 1e-12, "{bent:?}, {expected}");
    }
}
