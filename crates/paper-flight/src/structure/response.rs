//! How a beam held at one end answers its load. Everything here is linear in
//! the load, so it is worked out once per plane as matrices; a check during a
//! flight only multiplies them with the current load.
//!
//! The load has two kinds of input:
//!
//! - **Pressure** on each aerodynamic surface, three numbers: the force along
//!   the surface normal, and its first moment about the surface centre along
//!   the two surface axes. Between them the pressure is linear across the
//!   surface. These are all that the force model's `SurfaceLoad` says about
//!   how the force spreads over a surface.
//! - **Gravity** in the body frame.

use paper_geom::{ConvexPolygon, DMat2, DMat3, DVec2, DVec3};

use super::joints::Joint;
use super::panel::PanelFrame;
use super::section::{Material, Section, outer, section, skew};

/// Load points lie about this far apart, metres. Sections are exact; only
/// the load is sampled.
const POINT_SPACING: f64 = 0.003;

/// The beam is cut into this many stations between the support and its far
/// end. Midpoint rule.
const STATIONS: usize = 48;

/// Where a section cuts no paper, or the paper of a section is almost
/// nothing, the section is given the stiffness of this much width of one
/// layer, metres, so that the numbers stay finite. Such a beam bends
/// enormously, which is the honest answer.
const LEAST_WIDTH: f64 = 0.001;

/// An aerodynamic surface as the load sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct SurfaceFrame {
    /// Body frame.
    pub centre: DVec3,
    pub normal: DVec3,
    /// Surface coordinates `(a, b)` stand for `centre + a·axes[0] + b·axes[1]`.
    pub axes: [DVec3; 2],
}

/// A small piece of paper that carries load.
#[derive(Debug, Clone, Copy)]
pub(super) struct LoadPoint {
    pub panel: usize,
    /// Body frame.
    pub position: DVec3,
    /// kg.
    pub mass: f64,
    /// The surface whose pressure acts here, and the force on this point
    /// along the surface normal per unit of each of its three pressure
    /// numbers.
    pub air: Option<(usize, DVec3)>,
}

/// Cuts every panel into small triangles, one load point each.
///
/// The air pushes on the outline of a surface, not on each layer, so a point
/// where `n` layers lie on each other carries `1/n` of its area as air load.
/// `outlines` are the panel outlines from [`surface_outlines`], to count the
/// layers at a point.
pub(super) fn load_points(
    frames: &[PanelFrame],
    surface_of: &[Option<usize>],
    surfaces: &[SurfaceFrame],
    outlines: &[Option<ConvexPolygon>],
    mass_per_area: f64,
) -> Vec<LoadPoint> {
    // Points with their area and the number of layers there.
    let mut raw: Vec<(usize, DVec3, f64, usize)> = Vec::new();
    for (panel, frame) in frames.iter().enumerate() {
        for [a, b, c] in frame.triangles() {
            for (position, area) in subdivide(a, b, c) {
                let layers = surface_of[panel].map_or(1, |s| {
                    let q = plane_coordinates(&surfaces[s], position);
                    let covering = (0..frames.len()).filter(|&other| {
                        surface_of[other] == Some(s) && outlines[other].as_ref().is_some_and(|o| o.contains(q))
                    });
                    covering.count().max(1)
                });
                raw.push((panel, position, area, layers));
            }
        }
    }

    // The pressure of each surface: a constant part and a part linear across
    // the surface, fitted to its force and first moment over the area the
    // air sees.
    let weights: Vec<Option<PressureFit>> =
        (0..surfaces.len())
            .map(|s| {
                let on_s = raw.iter().filter(|p| surface_of[p.0] == Some(s));
                PressureFit::new(on_s.map(|&(_, position, area, layers)| {
                    (plane_coordinates(&surfaces[s], position), area / layers as f64)
                }))
            })
            .collect();

    raw.into_iter()
        .map(|(panel, position, area, layers)| LoadPoint {
            panel,
            position,
            mass: mass_per_area * area,
            air: surface_of[panel].and_then(|s| {
                let fit = weights[s].as_ref()?;
                let air_area = area / layers as f64;
                Some((s, fit.per_unit(plane_coordinates(&surfaces[s], position)) * air_area))
            }),
        })
        .collect()
}

/// Each panel's outline in the coordinates of its surface; `None` for a
/// panel without a surface.
pub(super) fn surface_outlines(
    frames: &[PanelFrame],
    surface_of: &[Option<usize>],
    surfaces: &[SurfaceFrame],
) -> Vec<Option<ConvexPolygon>> {
    frames
        .iter()
        .zip(surface_of)
        .map(|(frame, surface)| {
            let s = &surfaces[(*surface)?];
            ConvexPolygon::new(frame.corners.iter().map(|&c| plane_coordinates(s, c)).collect()).ok()
        })
        .collect()
}

fn plane_coordinates(surface: &SurfaceFrame, point: DVec3) -> DVec2 {
    let offset = point - surface.centre;
    DVec2::new(offset.dot(surface.axes[0]), offset.dot(surface.axes[1]))
}

/// Small triangles that cover the triangle `a b c`: their centroids and areas.
fn subdivide(a: DVec3, b: DVec3, c: DVec3) -> impl Iterator<Item = (DVec3, f64)> {
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let n = ((longest / POINT_SPACING).ceil() as usize).max(1);
    let area = (b - a).cross(c - a).length() / 2.0 / (n * n) as f64;
    let (u, v) = ((b - a) / n as f64, (c - a) / n as f64);
    (0..n).flat_map(move |i| {
        (0..n - i).flat_map(move |j| {
            let corner = a + u * i as f64 + v * j as f64;
            // The triangle pointing up, and for all but the last of a row the
            // one pointing down.
            let up = corner + (u + v) / 3.0;
            let down = corner + (u + v) * (2.0 / 3.0);
            std::iter::once((up, area)).chain((j + 1 < n - i).then_some((down, area)))
        })
    })
}

/// A pressure field `p(ξ) = F/A + γ·(ξ − ξ̄)` over the area the air sees, with
/// the force `F` and the gradient `γ` chosen to match the force and the first
/// moment about the surface centre.
#[derive(Debug, Clone, Copy)]
struct PressureFit {
    area: f64,
    centroid: DVec2,
    /// Inverse of the second moment of the area about its centroid.
    inverse: DMat2,
}

impl PressureFit {
    fn new(points: impl Iterator<Item = (DVec2, f64)>) -> Option<PressureFit> {
        let points: Vec<(DVec2, f64)> = points.collect();
        let area: f64 = points.iter().map(|p| p.1).sum();
        if area <= 0.0 {
            return None;
        }
        let centroid = points.iter().map(|&(q, a)| q * a).sum::<DVec2>() / area;
        let second = points.iter().fold(DMat2::ZERO, |sum, &(q, a)| {
            let d = q - centroid;
            sum + DMat2::from_cols(d * d.x, d * d.y) * a
        });
        Some(PressureFit { area, centroid, inverse: pseudo_inverse(second) })
    }

    /// The pressure at `q` per unit of force and of each first moment.
    ///
    /// `∫p = F` and `∫ξ·p = F·ξ̄ + J·γ = μ` give `γ = J⁻¹(μ − F·ξ̄)`, so
    /// `p(ξ) = F·(1/A − (ξ − ξ̄)ᵀJ⁻¹ξ̄) + (ξ − ξ̄)ᵀJ⁻¹μ`.
    fn per_unit(&self, q: DVec2) -> DVec3 {
        let gradient = self.inverse * (q - self.centroid);
        DVec3::new(1.0 / self.area - gradient.dot(self.centroid), gradient.x, gradient.y)
    }
}

/// The inverse of a symmetric 2×2 matrix that is positive semidefinite, with
/// directions of almost no spread left out. A surface as thin as a line
/// gets no gradient across itself.
fn pseudo_inverse(m: DMat2) -> DMat2 {
    let (a, b, d) = (m.x_axis.x, m.x_axis.y, m.y_axis.y);
    let mean = (a + d) / 2.0;
    let spread = (((a - d) / 2.0).powi(2) + b * b).sqrt();
    let values = [mean + spread, mean - spread];
    let first = if b.abs() > 1e-300 {
        DVec2::new(values[0] - d, b).normalize()
    } else if a >= d {
        DVec2::X
    } else {
        DVec2::Y
    };
    let vectors = [first, first.perp()];
    let cutoff = values[0] * 1e-9;
    values
        .iter()
        .zip(vectors)
        .filter(|(value, _)| **value > cutoff)
        .fold(DMat2::ZERO, |sum, (value, v)| sum + DMat2::from_cols(v * v.x, v * v.y) / *value)
}

/// A vector that depends linearly on the load.
#[derive(Debug, Clone)]
pub(super) struct Linear {
    /// For each surface that loads the beam: the matrix that turns its three
    /// pressure numbers into the vector.
    pub air: Vec<(usize, DMat3)>,
    /// The matrix that turns gravity, body frame, into the vector.
    pub weight: DMat3,
}

impl Linear {
    pub const ZERO: Linear = Linear { air: Vec::new(), weight: DMat3::ZERO };

    pub fn apply(&self, pressure: &[DVec3], gravity: DVec3) -> DVec3 {
        self.air.iter().map(|(s, m)| *m * pressure[*s]).sum::<DVec3>() + self.weight * gravity
    }

    /// From one matrix per surface; surfaces that do not load the beam are
    /// left out.
    fn new(air: Vec<DMat3>, weight: DMat3) -> Linear {
        let air = air.into_iter().enumerate().filter(|(_, m)| *m != DMat3::ZERO).collect();
        Linear { air, weight }
    }
}

/// How a beam answers its load: the rotation and displacement of its far
/// end, and the part of the rotation that happens at the fold line.
#[derive(Debug, Clone)]
pub(super) struct Response {
    pub rotation: Linear,
    pub deflection: Linear,
    pub hinge: Linear,
}

/// A beam held at the section through `origin` across `axis`, and the load
/// beyond that section bending it.
#[derive(Debug, Clone)]
pub(super) struct Beam<'a> {
    pub origin: DVec3,
    /// Unit vector from the support toward the far end.
    pub axis: DVec3,
    /// The panels of the beam.
    pub panels: &'a [usize],
    /// One flag per panel: the panel belongs to the beam.
    pub member: &'a [bool],
    /// A fold line at the support, as a hinge: its unit axis and its
    /// stiffness in N·m per radian.
    pub hinge: Option<(DVec3, f64)>,
}

/// The parts of the problem that do not depend on the beam.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plane<'a> {
    pub frames: &'a [PanelFrame],
    pub joints: &'a [Joint],
    pub points: &'a [LoadPoint],
    pub surfaces: &'a [SurfaceFrame],
    /// Per surface: the angular acceleration of the plane, rad/s², per unit
    /// of each pressure number. See [`turning`].
    pub turning: &'a [DMat3],
    pub material: &'a Material,
}

/// The angular acceleration that the pressure on each surface gives the
/// paper, per unit of each pressure number: `I⁻¹` times the torque about the
/// centre of mass.
///
/// The stiffness check holds the plane at its centre of mass against the net
/// force, but lets it turn: a moment that the plane is not trimmed against
/// turns it and does not bend it. Every piece of paper then carries the
/// inertial load `−m·(α × r)`, and the loads on the paper balance about the
/// centre of mass. Only the inertia of the paper counts, not the air that
/// moves with it.
pub(super) fn turning(points: &[LoadPoint], surfaces: &[SurfaceFrame], inertia: DMat3) -> Vec<DMat3> {
    let mut torque = vec![DMat3::ZERO; surfaces.len()];
    for point in points {
        if let Some((s, per_unit)) = point.air {
            torque[s] += skew(point.position) * outer(surfaces[s].normal, per_unit);
        }
    }
    let inverse = inertia.inverse();
    torque.into_iter().map(|t| inverse * t).collect()
}

/// The load beyond a section, summed so that its moment about any point
/// follows without a second pass over the points.
#[derive(Debug, Clone)]
struct Beyond {
    /// Per surface: the force along the normal per unit of each pressure
    /// number.
    force: Vec<DVec3>,
    /// Per surface, column `m`: the sum of position times that force.
    first: Vec<DMat3>,
    mass: f64,
    /// Σ m·r.
    mass_moment: DVec3,
    /// Σ m·[r]×[r]×: the moment about the origin of the inertial loads
    /// `m·r × α` is this matrix times `α`.
    mass_turning: DMat3,
}

impl Beyond {
    fn new(surfaces: usize) -> Beyond {
        Beyond {
            force: vec![DVec3::ZERO; surfaces],
            first: vec![DMat3::ZERO; surfaces],
            mass: 0.0,
            mass_moment: DVec3::ZERO,
            mass_turning: DMat3::ZERO,
        }
    }

    fn add(&mut self, point: &LoadPoint) {
        let r = point.position;
        self.mass += point.mass;
        self.mass_moment += r * point.mass;
        self.mass_turning += skew(r) * skew(r) * point.mass;
        if let Some((s, per_unit)) = point.air {
            self.force[s] += per_unit;
            self.first[s] += outer(r, per_unit);
        }
    }

    /// The moment about `centre` of the pressure on surface `s` and of the
    /// inertial load that this pressure causes, per unit of each pressure
    /// number.
    fn air_moment(&self, s: usize, centre: DVec3, normal: DVec3, turning: DMat3) -> DMat3 {
        let column = |m: usize| (self.first[s].col(m) - centre * self.force[s][m]).cross(normal);
        let pressure = DMat3::from_cols(column(0), column(1), column(2));
        // Σ m·(r − c) × (r × α) = (Σ m·[r]×[r]× − [c]×[Σ m·r]×)·α
        let inertial = self.mass_turning - skew(centre) * skew(self.mass_moment);
        pressure + inertial * turning
    }

    /// The moment about `centre` of the weight, per unit of gravity.
    fn weight_moment(&self, centre: DVec3) -> DMat3 {
        skew(self.mass_moment - centre * self.mass)
    }
}

impl<'a> Beam<'a> {
    /// The response, and the length of the beam in metres: how far its
    /// paper reaches beyond the support.
    pub fn response(&self, plane: &Plane<'a>) -> (Response, f64) {
        let along = |p: DVec3| (p - self.origin).dot(self.axis);
        let mut points: Vec<(f64, &LoadPoint)> =
            plane.points.iter().filter(|p| self.member[p.panel]).map(|p| (along(p.position), p)).collect();
        points.sort_by(|a, b| b.0.total_cmp(&a.0));
        let corners = self.panels.iter().flat_map(|&i| &plane.frames[i].corners);
        let length = corners.map(|&c| along(c)).fold(0.0, f64::max);

        let joints: Vec<&Joint> = plane
            .joints
            .iter()
            .filter(|j| j.joins_walls() && self.member[j.panels[0]] && self.member[j.panels[1]])
            .collect();
        let floor = plane.material.layer_stiffness(plane.material.machine.min(plane.material.cross)) * LEAST_WIDTH;
        let across = DMat3::IDENTITY - outer(self.axis, self.axis);
        let turn_to_shift = -skew(self.axis); // κ ↦ κ × axis

        let surfaces = plane.surfaces.len();
        let mut beyond = Beyond::new(surfaces);
        let mut rotation = vec![DMat3::ZERO; surfaces];
        let mut deflection = vec![DMat3::ZERO; surfaces];
        let (mut weight_rotation, mut weight_deflection) = (DMat3::ZERO, DMat3::ZERO);
        let mut next = 0;

        let step = length / STATIONS as f64;
        if step > 0.0 {
            for station in (0..STATIONS).rev() {
                let position = (station as f64 + 0.5) * step;
                while next < points.len() && points[next].0 > position {
                    beyond.add(points[next].1);
                    next += 1;
                }
                let cut =
                    section(plane.frames, self.panels, &joints, (self.origin, self.axis), position, plane.material)
                        .unwrap_or(Section { centroid: self.origin + self.axis * position, stiffness: DMat3::ZERO });
                let stiffness =
                    cut.stiffness + outer(self.axis, self.axis) * (trace(cut.stiffness) + floor) + across * floor;
                // Curvature per moment, in the plane of the section only.
                let compliance = stiffness.inverse() * across;
                let lever = length - position;
                for s in 0..surfaces {
                    let moment = beyond.air_moment(s, cut.centroid, plane.surfaces[s].normal, plane.turning[s]);
                    let turn = compliance * moment * step;
                    rotation[s] += turn;
                    deflection[s] += turn_to_shift * turn * lever;
                }
                let turn = compliance * beyond.weight_moment(cut.centroid) * step;
                weight_rotation += turn;
                weight_deflection += turn_to_shift * turn * lever;
            }
        }

        let mut hinge = Linear::ZERO;
        if let Some((hinge_axis, hinge_stiffness)) = self.hinge {
            for point in &points[next..] {
                beyond.add(point.1);
            }
            // The part turns about the fold line by the moment about the line
            // over the stiffness of its creases; its far end swings with it.
            let turn_per_moment = outer(hinge_axis, hinge_axis) / hinge_stiffness;
            let swing_per_moment = outer(hinge_axis.cross(self.axis * length), hinge_axis) / hinge_stiffness;
            let mut hinge_air = vec![DMat3::ZERO; surfaces];
            for s in 0..surfaces {
                let moment = beyond.air_moment(s, self.origin, plane.surfaces[s].normal, plane.turning[s]);
                hinge_air[s] = turn_per_moment * moment;
                rotation[s] += hinge_air[s];
                deflection[s] += swing_per_moment * moment;
            }
            let moment = beyond.weight_moment(self.origin);
            weight_rotation += turn_per_moment * moment;
            weight_deflection += swing_per_moment * moment;
            hinge = Linear::new(hinge_air, turn_per_moment * moment);
        }

        let response = Response {
            rotation: Linear::new(rotation, weight_rotation),
            deflection: Linear::new(deflection, weight_deflection),
            hinge,
        };
        (response, length)
    }
}

fn trace(m: DMat3) -> f64 {
    m.x_axis.x + m.y_axis.y + m.z_axis.z
}
