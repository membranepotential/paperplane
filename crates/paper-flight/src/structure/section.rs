//! Cross-sections: all paper that a plane cuts, and how stiffly it resists
//! bending. See research note 07, "How a crease stiffens a beam".
//!
//! Each panel that the plane cuts gives a **wall**: a thin rectangle, as
//! long as the cut and one paper thickness thick. Walls whose paper runs into
//! each other across the cut form one **chain**, a thin-walled section such
//! as an L, a T or a V; its walls bend together about the chain's own
//! centroid, so depth counts with its square. Different chains slip against
//! each other, so their stiffnesses only add: loose layers and layers folded
//! back onto each other count `n · D`, not `n³ · D`.

use paper_geom::{DMat3, DVec2, DVec3};

use super::joints::Joint;
use super::panel::PanelFrame;

/// A panel whose normal lies closer than this cosine to the beam axis is
/// almost parallel to the cut, like a bulkhead. Its cut is no wall that runs
/// along the beam, and it is left out. This errs on the safe side.
const BULKHEAD: f64 = 0.9;

/// The paper: its bending modulus in each direction and its thickness.
#[derive(Debug, Clone, Copy)]
pub(super) struct Material {
    /// Pa.
    pub machine: f64,
    /// Pa.
    pub cross: f64,
    /// Unit vector of the machine direction on the unfolded sheet.
    pub machine_axis: DVec2,
    /// Metres.
    pub thickness: f64,
}

impl Material {
    /// The modulus for stress along `direction`, a direction in space in
    /// the plane of the panel.
    ///
    /// The off-axis modulus of an orthotropic sheet is
    /// `1/E(θ) = cos⁴θ/E₁ + sin⁴θ/E₂ + (1/G − 2ν₁₂/E₁)·cos²θ·sin²θ`. With
    /// Huber's approximation for the shear modulus, which is common for paper
    /// (`G = √(E₁E₂) / (2(1 + √(ν₁₂ν₂₁)))`), the bracket is exactly
    /// `2/√(E₁E₂)`, so `1/√E(θ) = cos²θ/√E₁ + sin²θ/√E₂`. For the copy paper
    /// of research note 07 (6.6 and 2.6 GPa) this gives 3.9 GPa at 45°; the
    /// measured value is 4.1 GPa.
    pub fn modulus(&self, frame: &PanelFrame, direction: DVec3) -> f64 {
        let on_paper = frame.to_paper(direction);
        let length = on_paper.length();
        if length < 1e-12 {
            return self.machine.min(self.cross);
        }
        let cos2 = (on_paper.dot(self.machine_axis) / length).powi(2);
        let root = cos2 / self.machine.sqrt() + (1.0 - cos2) / self.cross.sqrt();
        1.0 / (root * root)
    }

    /// Bending stiffness per width of one layer that bends along `direction`,
    /// N·m.
    pub fn layer_stiffness(&self, modulus: f64) -> f64 {
        modulus * self.thickness.powi(3) / 12.0
    }
}

/// A cross-section of a beam.
#[derive(Debug, Clone, Copy)]
pub(super) struct Section {
    /// The centroid of all walls, weighted by modulus and area. Body frame.
    pub centroid: DVec3,
    /// Bending stiffness: the moment about the centroid, in N·m, is this
    /// matrix times the curvature, a rotation per length about an axis in the
    /// section. Units N·m².
    pub stiffness: DMat3,
}

#[derive(Debug, Clone, Copy)]
struct Wall {
    panel: usize,
    start: DVec3,
    end: DVec3,
    modulus: f64,
    /// Unit vector across the wall, in the section plane.
    normal: DVec3,
}

/// The section of the panels `members` at `position` along `axis` from
/// `origin`. `joints` are the joints that join walls. `None` if the plane cuts
/// no panel.
pub(super) fn section(
    frames: &[PanelFrame],
    members: &[usize],
    joints: &[&Joint],
    (origin, axis): (DVec3, DVec3),
    position: f64,
    material: &Material,
) -> Option<Section> {
    let height = |p: DVec3| (p - origin).dot(axis) - position;
    let walls: Vec<Wall> =
        members.iter().filter_map(|&panel| wall(&frames[panel], panel, axis, material, height)).collect();
    if walls.is_empty() {
        return None;
    }

    // Chains: walls joined by a joint that the plane cuts.
    let mut chain: Vec<usize> = (0..walls.len()).collect();
    fn root(chain: &mut [usize], mut i: usize) -> usize {
        while chain[i] != i {
            chain[i] = chain[chain[i]];
            i = chain[i];
        }
        i
    }
    let wall_of = |panel: usize| walls.iter().position(|w| w.panel == panel);
    for joint in joints {
        if height(joint.ends[0]) * height(joint.ends[1]) > 0.0 {
            continue;
        }
        if let (Some(a), Some(b)) = (wall_of(joint.panels[0]), wall_of(joint.panels[1])) {
            let (ra, rb) = (root(&mut chain, a), root(&mut chain, b));
            chain[ra.max(rb)] = ra.min(rb);
        }
    }

    let t = material.thickness;
    let weight = |w: &Wall| w.modulus * t * w.start.distance(w.end);
    let middle = |w: &Wall| (w.start + w.end) / 2.0;
    let total: f64 = walls.iter().map(weight).sum();
    let centroid = walls.iter().map(|w| middle(w) * weight(w)).sum::<DVec3>() / total;
    let to_bending = skew(axis);
    let mut stiffness = DMat3::ZERO;
    for leader in 0..walls.len() {
        if root(&mut chain, leader) != leader {
            continue;
        }
        let members: Vec<&Wall> =
            (0..walls.len()).filter(|&i| root(&mut chain, i) == leader).map(|i| &walls[i]).collect();
        let chain_weight: f64 = members.iter().map(|w| weight(w)).sum();
        let chain_centroid = members.iter().map(|w| middle(w) * weight(w)).sum::<DVec3>() / chain_weight;
        // Modulus times the second moment of area, Σ E ∫ y yᵀ dA, with `y`
        // measured from the chain's centroid.
        let second: DMat3 = members
            .iter()
            .map(|w| {
                let length = w.start.distance(w.end);
                let offset = middle(w) - chain_centroid;
                let along = w.end - w.start;
                (outer(offset, offset) * (t * length)
                    + outer(along, along) * (t * length / 12.0)
                    + outer(w.normal, w.normal) * (length * t.powi(3) / 12.0))
                    * w.modulus
            })
            .fold(DMat3::ZERO, |sum, m| sum + m);
        stiffness += to_bending * second * to_bending.transpose();
    }
    Some(Section { centroid, stiffness })
}

/// The wall that the plane `height = 0` cuts from a panel.
fn wall(
    frame: &PanelFrame,
    panel: usize,
    axis: DVec3,
    material: &Material,
    height: impl Fn(DVec3) -> f64,
) -> Option<Wall> {
    let along_axis = frame.normal.dot(axis);
    if along_axis.abs() > BULKHEAD {
        return None;
    }
    let n = frame.corners.len();
    let heights: Vec<f64> = frame.corners.iter().map(|&c| height(c)).collect();
    let mut crossings = (0..n).filter_map(|k| {
        let (h0, h1) = (heights[k], heights[(k + 1) % n]);
        ((h0 > 0.0) != (h1 > 0.0))
            .then(|| frame.corners[k] + (frame.corners[(k + 1) % n] - frame.corners[k]) * (h0 / (h0 - h1)))
    });
    let (start, end) = (crossings.next()?, crossings.next()?);
    if start.distance(end) < 1e-12 {
        return None;
    }
    let in_panel = (axis - frame.normal * along_axis).normalize();
    Some(Wall {
        panel,
        start,
        end,
        modulus: material.modulus(frame, in_panel),
        normal: (frame.normal - axis * along_axis).normalize(),
    })
}

/// The matrix of `v ×`.
pub(super) fn skew(v: DVec3) -> DMat3 {
    DMat3::from_cols(v.cross(DVec3::X), v.cross(DVec3::Y), v.cross(DVec3::Z))
}

/// The matrix `u vᵀ`.
pub(super) fn outer(u: DVec3, v: DVec3) -> DMat3 {
    DMat3::from_cols(u * v.x, u * v.y, u * v.z)
}
