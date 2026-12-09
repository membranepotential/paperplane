//! How a beam held at one end answers its load. Everything here is linear in
//! the load, so it is worked out once per plane as matrices; a check during a
//! flight only multiplies them with the current load.
//!
//! The load is the **pressure** on each aerodynamic surface, three numbers:
//! the force along the surface normal, and its first moment about the
//! surface centre along the two surface axes. Between them the pressure is
//! linear across the surface. These are all that the force model's
//! `SurfaceLoad` says about how the force spreads over a surface. The
//! inertial loads that the pressure causes come with it; see [`Relief`].

use paper_geom::{ConvexPolygon, DMat2, DMat3, DVec2, DVec3};

use super::joints::Joint;
use super::panel::PanelFrame;
use super::section::{Layers, Material, Section, outer, section, skew};

/// Load points lie about this far apart, metres. Sections are exact; only
/// the load is sampled.
const POINT_SPACING: f64 = 0.003;

/// The beam is cut into this many stations between the support and its far
/// end. Midpoint rule.
const STATIONS: usize = 48;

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
    /// The number of layers of its surface that lie on each other here.
    pub layers: usize,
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
            layers,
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

/// A vector that depends linearly on the air load.
#[derive(Debug, Clone)]
pub(super) struct Linear {
    /// For each surface that loads the beam: the matrix that turns its three
    /// pressure numbers into the vector.
    pub air: Vec<(usize, DMat3)>,
}

impl Linear {
    pub fn apply(&self, pressure: &[DVec3]) -> DVec3 {
        self.air.iter().map(|(s, m)| *m * pressure[*s]).sum()
    }

    /// From one matrix per surface; surfaces that do not load the beam are
    /// left out.
    fn new(air: Vec<DMat3>) -> Linear {
        Linear { air: air.into_iter().enumerate().filter(|(_, m)| *m != DMat3::ZERO).collect() }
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
    /// Per surface: how the plane accelerates under its pressure.
    pub relief: &'a [Relief],
    pub material: &'a Material,
    /// The thickness of the thickest stack of layers, metres.
    pub stack: f64,
}

/// How the whole plane accelerates under the pressure on one surface, per
/// unit of each pressure number: its centre of mass (`linear`, m/s²) and its
/// rotation about it (`angular`, rad/s²).
///
/// A plane in flight is free. The air accelerates it, and every piece of
/// paper carries the inertial load `−m·(a + α × r)`; together with the air
/// load these balance, so only how the air load is spread against the mass
/// bends the paper. Gravity pulls every gram alike, as the inertial load of
/// a free fall does, so it bends nothing: a plane falling without air keeps
/// its shape. Only the inertia of the paper counts, not the air that moves
/// with it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Relief {
    pub linear: DMat3,
    pub angular: DMat3,
}

/// The [`Relief`] of each surface. Positions are relative to the centre of
/// mass, so a linear acceleration has no moment about it.
pub(super) fn relief(points: &[LoadPoint], surfaces: &[SurfaceFrame], inertia: DMat3) -> Vec<Relief> {
    let mass: f64 = points.iter().map(|p| p.mass).sum();
    let mut force = vec![DMat3::ZERO; surfaces.len()];
    let mut torque = vec![DMat3::ZERO; surfaces.len()];
    for point in points {
        if let Some((s, per_unit)) = point.air {
            let push = outer(surfaces[s].normal, per_unit);
            force[s] += push;
            torque[s] += skew(point.position) * push;
        }
    }
    let inverse = inertia.inverse();
    force.into_iter().zip(torque).map(|(f, t)| Relief { linear: f / mass, angular: inverse * t }).collect()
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
    /// inertial loads that this pressure causes, per unit of each pressure
    /// number.
    fn moment(&self, s: usize, centre: DVec3, normal: DVec3, relief: &Relief) -> DMat3 {
        let column = |m: usize| (self.first[s].col(m) - centre * self.force[s][m]).cross(normal);
        let pressure = DMat3::from_cols(column(0), column(1), column(2));
        // Σ (r − c) × (−m·a) = −[Σ m·r − c·Σ m]×·a
        let moving = -skew(self.mass_moment - centre * self.mass) * relief.linear;
        // Σ m·(r − c) × (r × α) = (Σ m·[r]×[r]× − [c]×[Σ m·r]×)·α
        let turning = (self.mass_turning - skew(centre) * skew(self.mass_moment)) * relief.angular;
        pressure + moving + turning
    }
}

impl<'a> Beam<'a> {
    /// The response with the layers of every stack loose or glued, and the
    /// length of the beam in metres: how far its paper reaches beyond the
    /// support.
    pub fn response(&self, plane: &Plane<'a>, layers: Layers) -> (Response, f64) {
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
        let across = DMat3::IDENTITY - outer(self.axis, self.axis);
        let cut_at = |position: f64| {
            let line = (self.origin, self.axis);
            section(plane.frames, self.panels, &joints, line, position, plane.material, layers)
                .map(|cut| (position, cut))
        };
        // How stiffly a section resists bending in both directions at once.
        let fullness = |cut: &Section| (cut.stiffness + outer(self.axis, self.axis)).determinant();
        let turn_to_shift = -skew(self.axis); // κ ↦ κ × axis

        let surfaces = plane.surfaces.len();
        let mut beyond = Beyond::new(surfaces);
        let mut rotation = vec![DMat3::ZERO; surfaces];
        let mut deflection = vec![DMat3::ZERO; surfaces];
        let mut next = 0;

        let step = length / STATIONS as f64;
        if step > 0.0 {
            for station in (0..STATIONS).rev() {
                let position = (station as f64 + 0.5) * step;
                while next < points.len() && points[next].0 > position {
                    beyond.add(points[next].1);
                    next += 1;
                }
                // The layers of a stack turn around each other at a crease,
                // so their edges lie up to the thickness of the stack apart
                // along the beam, although the paper runs on. Within that
                // distance the fullest section stands for the paper there. A
                // station with no paper at all, only panels across the beam,
                // does not bend.
                let Some((at, cut)) = [position - plane.stack, position, position + plane.stack]
                    .into_iter()
                    .filter_map(cut_at)
                    .max_by(|a, b| fullness(&a.1).total_cmp(&fullness(&b.1)))
                else {
                    continue;
                };
                // The moment acts about the section at this station.
                let centroid = cut.centroid + self.axis * (position - at);
                let stiffness = cut.stiffness + outer(self.axis, self.axis) * trace(cut.stiffness);
                // Curvature per moment, in the plane of the section only.
                let compliance = stiffness.inverse() * across;
                let lever = length - position;
                for s in 0..surfaces {
                    let moment = beyond.moment(s, centroid, plane.surfaces[s].normal, &plane.relief[s]);
                    let turn = compliance * moment * step;
                    rotation[s] += turn;
                    deflection[s] += turn_to_shift * turn * lever;
                }
            }
        }

        let mut hinge = vec![DMat3::ZERO; surfaces];
        if let Some((hinge_axis, hinge_stiffness)) = self.hinge {
            for point in &points[next..] {
                beyond.add(point.1);
            }
            // The part turns about the fold line by the moment about the line
            // over the stiffness of its creases; its far end swings with it.
            let turn_per_moment = outer(hinge_axis, hinge_axis) / hinge_stiffness;
            let swing_per_moment = outer(hinge_axis.cross(self.axis * length), hinge_axis) / hinge_stiffness;
            for s in 0..surfaces {
                let moment = beyond.moment(s, self.origin, plane.surfaces[s].normal, &plane.relief[s]);
                hinge[s] = turn_per_moment * moment;
                rotation[s] += hinge[s];
                deflection[s] += swing_per_moment * moment;
            }
        }

        let response = Response {
            rotation: Linear::new(rotation),
            deflection: Linear::new(deflection),
            hinge: Linear::new(hinge),
        };
        (response, length)
    }
}

fn trace(m: DMat3) -> f64 {
    m.x_axis.x + m.y_axis.y + m.z_axis.z
}

#[cfg(test)]
mod tests {
    use paper_fold::Panel;

    use super::*;

    /// Width of the test strip along its fold line, and how far it sticks
    /// out, metres.
    const WIDTH: f64 = 0.05;
    const REACH: f64 = 0.08;
    /// Paper thickness, metres.
    const T: f64 = 1e-4;

    fn material() -> Material {
        // 80 g/m² copy paper (research note 07); the strip runs along the
        // machine direction.
        Material {
            machine: 3.7e-4 * 12.0 / T.powi(3),
            cross: 1.8e-4 * 12.0 / T.powi(3),
            machine_axis: DVec2::Y,
            thickness: T,
        }
    }

    /// `layers` layers of a strip that sticks out along `+z` from the line
    /// `z = 0`, lying on each other, under a uniform pressure of one newton
    /// in all, held at that line.
    fn strip(layers: usize, crease: Option<f64>, glued: bool) -> Response {
        let frames: Vec<PanelFrame> = (0..layers)
            .map(|layer| {
                let y = layer as f64 * T;
                let corners = [(0.0, 0.0), (WIDTH, 0.0), (WIDTH, REACH), (0.0, REACH)];
                let outline = corners.iter().map(|&(u, v)| DVec3::new(u, y, v)).collect();
                let paper = corners.iter().map(|&(u, v)| DVec2::new(u, v)).collect();
                PanelFrame::new(&Panel::new(outline, paper, layer as u32).unwrap(), DVec3::ZERO)
            })
            .collect();
        let pieces: Vec<(usize, DVec3, f64)> = frames
            .iter()
            .enumerate()
            .flat_map(|(panel, frame)| {
                frame.triangles().flat_map(move |[a, b, c]| subdivide(a, b, c).map(move |(p, area)| (panel, p, area)))
            })
            .collect();
        let total: f64 = pieces.iter().map(|p| p.2).sum();
        let points: Vec<LoadPoint> = pieces
            .iter()
            .map(|&(panel, position, area)| LoadPoint {
                panel,
                position,
                mass: 0.0,
                layers,
                air: Some((0, DVec3::new(area / total, 0.0, 0.0))),
            })
            .collect();
        let surfaces = [SurfaceFrame { centre: DVec3::ZERO, normal: DVec3::Y, axes: [DVec3::X, DVec3::Z] }];
        // Held, not free: no inertial loads.
        let relief = [Relief { linear: DMat3::ZERO, angular: DMat3::ZERO }];
        let material = material();
        let stack = layers as f64 * T;
        let plane = Plane {
            frames: &frames,
            joints: &[],
            points: &points,
            surfaces: &surfaces,
            relief: &relief,
            material: &material,
            stack,
        };
        let panels: Vec<usize> = (0..layers).collect();
        let member = vec![true; layers];
        let beam = Beam {
            origin: DVec3::new(WIDTH / 2.0, 0.0, 0.0),
            axis: DVec3::Z,
            panels: &panels,
            member: &member,
            hinge: crease.map(|kappa| (DVec3::X, kappa * WIDTH * layers as f64)),
        };
        let layers = if glued { Layers::Glued { reach: stack } } else { Layers::Loose };
        beam.response(&plane, layers).0
    }

    /// Tip rotation and sag under a pressure of `q` N/m².
    fn under(response: &Response, q: f64) -> (f64, f64) {
        let pressure = [DVec3::new(q * WIDTH * REACH, 0.0, 0.0)];
        (response.rotation.apply(&pressure).length(), response.deflection.apply(&pressure).length())
    }

    #[test]
    fn a_strip_under_uniform_pressure_bends_as_the_beam_formulas_say() {
        // The weight of 80 g/m² paper as a pressure: the strip of D17, held
        // level at its fold.
        let q = 0.08 * 9.81;
        let d = 3.7e-4;
        let (turn, sag) = under(&strip(1, None, false), q);
        let (formula_turn, formula_sag) = (q * REACH.powi(3) / (6.0 * d), q * REACH.powi(4) / (8.0 * d));
        assert!((turn / formula_turn - 1.0).abs() < 0.01, "{turn} vs {formula_turn}");
        assert!((sag / formula_sag - 1.0).abs() < 0.01, "{sag} vs {formula_sag}");

        // The crease adds `M / (κ·w)` at the fold, and the strip swings with it.
        let kappa = 0.015;
        let (turn, sag) = under(&strip(1, Some(kappa), false), q);
        let hinge = q * REACH * REACH / (2.0 * kappa);
        assert!((turn / (formula_turn + hinge) - 1.0).abs() < 0.01, "{turn}");
        assert!((sag / (formula_sag + hinge * REACH) - 1.0).abs() < 0.01, "{sag}");
    }

    #[test]
    fn loose_layers_add_their_stiffness_and_glued_ones_their_depth() {
        let turn = |layers, glued| under(&strip(layers, None, glued), 1.0).0;
        let one = turn(1, false);
        // Three loose layers: 3·D. Glued: a laminate three times as thick, 27·D.
        assert!((one / turn(3, false) - 3.0).abs() < 0.01, "{one} vs {}", turn(3, false));
        assert!((one / turn(3, true) - 27.0).abs() < 0.3, "{one} vs {}", turn(3, true));
        // One layer is the same either way.
        assert!((turn(1, true) / one - 1.0).abs() < 1e-9);
    }
}
