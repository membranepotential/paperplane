//! The rigid motion that fits the displacement of a region of the mesh
//! best: how a panel, a part or a strip of the paper moves and turns in a
//! mode, as a flat piece (D48, the motion `φ_sk`, `ψ_sk` of a strip).

use paper_geom::{DMat3, DVec3};

use crate::linalg::{outer, symmetric_eigen};

/// Directions in which a region spreads less than this share of its
/// largest spread get no turn: a region as thin as a line cannot show a
/// turn about itself.
const THIN: f64 = 1e-9;

/// A small rigid motion: `u(x) = shift + turn × (x − centre)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RigidMotion {
    /// The point the turn is about, body frame, metres.
    pub centre: DVec3,
    /// Displacement of `centre`, metres per metre of mode size.
    pub shift: DVec3,
    /// Rotation vector, radians per metre of mode size, body frame.
    pub turn: DVec3,
}

/// A point of a region and its weight, the mass or area it stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Weighted {
    pub point: usize,
    pub weight: f64,
}

/// The rigid motion that fits `displacement` of the region best: the
/// weighted mean displacement, and the turn that best explains the rest,
/// `J⁻¹ Σ w r × (u − shift)` with `J = Σ w (|r|² 1 − r rᵀ)`. `rest` are the
/// places of all points. `None` for a region without weight.
pub(crate) fn fit(region: &[Weighted], rest: &[DVec3], displacement: &[DVec3]) -> Option<RigidMotion> {
    let total: f64 = region.iter().map(|w| w.weight).sum();
    if total.is_nan() || total <= 0.0 {
        return None;
    }
    let centre = region.iter().map(|w| rest[w.point] * w.weight).sum::<DVec3>() / total;
    let shift = region.iter().map(|w| displacement[w.point] * w.weight).sum::<DVec3>() / total;
    let (mut inertia, mut moment) = (DMat3::ZERO, DVec3::ZERO);
    for w in region {
        let r = rest[w.point] - centre;
        inertia += (DMat3::from_diagonal(DVec3::splat(r.length_squared())) - outer(r, r)) * w.weight;
        moment += r.cross(displacement[w.point] - shift) * w.weight;
    }
    Some(RigidMotion { centre, shift, turn: pseudo_inverse(inertia) * moment })
}

/// The inverse of a symmetric positive semidefinite 3×3 matrix with the
/// directions of almost no stiffness left out.
fn pseudo_inverse(m: DMat3) -> DMat3 {
    let entries: Vec<f64> = (0..9).map(|k| m.col(k % 3)[k / 3]).collect();
    let (values, vectors) = symmetric_eigen(&entries, 3);
    let largest = values.iter().copied().fold(0.0, f64::max);
    (0..3).filter(|&k| values[k] > THIN * largest).fold(DMat3::ZERO, |sum, k| {
        let v = DVec3::new(vectors[k], vectors[3 + k], vectors[6 + k]);
        sum + outer(v, v) / values[k]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rigid_motion_is_fitted_exactly() {
        let rest = [DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::new(0.3, 0.4, 0.2)];
        let (shift, turn) = (DVec3::new(0.1, -0.2, 0.05), DVec3::new(0.01, 0.02, -0.03));
        let centre = DVec3::new(0.2, 0.1, 0.0);
        let displacement: Vec<DVec3> = rest.iter().map(|&x| shift + turn.cross(x - centre)).collect();
        let region: Vec<Weighted> = (0..4).map(|point| Weighted { point, weight: 1.0 + point as f64 }).collect();
        let fitted = fit(&region, &rest, &displacement).unwrap();
        for &x in &rest {
            let again = fitted.shift + fitted.turn.cross(x - fitted.centre);
            assert!(again.distance(shift + turn.cross(x - centre)) < 1e-12);
        }
        assert!(fitted.turn.distance(turn) < 1e-12);
    }

    #[test]
    fn a_line_of_points_shows_no_turn_about_itself() {
        let rest = [DVec3::ZERO, DVec3::X, DVec3::X * 2.0];
        let displacement = [DVec3::Y, DVec3::Y * 2.0, DVec3::Y * 3.0];
        let region: Vec<Weighted> = (0..3).map(|point| Weighted { point, weight: 1.0 }).collect();
        let fitted = fit(&region, &rest, &displacement).unwrap();
        assert!(fitted.turn.distance(DVec3::Z) < 1e-12, "{}", fitted.turn);
    }
}
