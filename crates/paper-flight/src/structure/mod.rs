//! The stiffness check, step 1 of decision D17: how much the parts of a
//! shaped plane bend in flight, and at which air load the plane folds up. A
//! static calculation with beam formulas; the flight itself stays a rigid
//! body. See the crate README, section "Stiffness check", for the rules and
//! assumptions.
//!
//! Two kinds of **member** bend:
//!
//! - **Parts.** Every fold line where the paper turns at an angle holds the
//!   paper on one side of it, like a shelf on a wall: the part. The part
//!   turns about the fold line against the stiffness of its creases and
//!   bends as a beam that runs away from the line.
//! - **Halves.** The whole plane is a beam along its length and across it,
//!   held at the section through its centre of mass. Each of the four halves
//!   (nose, tail, left, right) bends under the load beyond that section.
//!
//! Nothing here knows what a wing or a keel is. The members follow from the
//! folds; the stiffness of every section follows from the paper it cuts.
//!
//! This file holds [`Structure`], which works out the stiffness of a plane
//! once and answers any load with it.
//!
//! - [`input`]: the numbers of the check, their limits, and why it cannot
//!   answer.
//! - [`condition`]: the steady flight in which the check loads a plane.
//! - [`members`]: the members that bend and how they fare under a load.
//! - `parts`, `joints`, `panel`, `section` and `response`: the parts that
//!   hang from fold lines, the joints between panels, the sections of a
//!   beam, and how a member answers a load.

mod condition;
mod input;
pub(crate) mod joints;
mod members;
pub(crate) mod panel;
mod parts;
pub(crate) use parts::FOLD_LINE_REACH;
mod response;
mod section;

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};

use crate::surface::stack_gap;
use crate::{AeroParams, Environment, FlightModel, Simulation, SurfaceLoad};

pub use condition::FlightCondition;
pub use input::{MachineDirection, StiffnessError, StiffnessParams, StiffnessQuantity};
pub use members::{
    Bend, Bending, Half, Limit, LoadLimit, Member, MemberReport, MemberState, StiffnessReport, Threshold, Verdict,
};

use condition::{REFERENCE_SPEED, air_loads};
use input::check_params;
use joints::joints;
use panel::PanelFrame;
use parts::{fold_lines, hanging, plates};
use response::{Beam, LoadPoint, Plane, Response, SurfaceFrame, load_points, relief, surface_outlines};
use section::{Layers, Material};

/// A panel and a surface whose normals lie closer than this cosine are
/// parallel. Matches the half degree within which the surfaces group panels.
const PARALLEL: f64 = 0.99996;

/// The paper that hangs from one fold line.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    panels: Vec<usize>,
    fold: [DVec3; 2],
    tip: DVec3,
    length: f64,
    mass: f64,
}

impl Part {
    /// The panels of the part, indices into [`PlaneGeometry::panels`].
    pub fn panels(&self) -> &[usize] {
        &self.panels
    }

    /// The two ends of the fold line, in the plane frame of the geometry.
    pub fn fold(&self) -> [DVec3; 2] {
        self.fold
    }

    /// The point of the part that lies furthest from the fold line, on the
    /// line from the middle of the fold straight across it; plane frame.
    /// Its displacement is the part's sag.
    pub fn tip(&self) -> DVec3 {
        self.tip
    }

    /// How far the part reaches from its fold line, metres.
    pub fn length(&self) -> f64 {
        self.length
    }

    /// kg.
    pub fn mass(&self) -> f64 {
        self.mass
    }
}

/// The bends of one member with loose and with glued layers.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    loose: Bend,
    glued: Bend,
}

impl Bounds {
    /// The bend that turns less and the one that turns further.
    fn least_and_most(&self) -> (Bend, Bend) {
        if self.loose.angle() >= self.glued.angle() { (self.glued, self.loose) } else { (self.loose, self.glued) }
    }

    fn state(&self, fold_limit: Angle) -> MemberState {
        let (least, most) = self.least_and_most();
        if most.angle() <= fold_limit {
            MemberState::Holds(most)
        } else if least.angle() > fold_limit {
            MemberState::FoldsUp
        } else {
            MemberState::Undecided
        }
    }
}

/// How one member answers any load, with loose and with glued layers.
#[derive(Debug, Clone)]
struct Responses {
    loose: Response,
    glued: Response,
}

/// The stiffness of a plane, worked out once: its parts, and how each member
/// answers any load. Answering a load is then a few small matrix products.
#[derive(Debug, Clone)]
pub struct Structure {
    model: FlightModel,
    params: StiffnessParams,
    surfaces: Vec<SurfaceFrame>,
    parts: Vec<Part>,
    /// The parts, then the halves in the order of [`Half::ALL`].
    responses: Vec<Responses>,
}

impl Structure {
    /// `model` must be the flight model of `plane`.
    pub fn new(
        plane: &PlaneGeometry,
        model: &FlightModel,
        params: StiffnessParams,
    ) -> Result<Structure, StiffnessError> {
        check_params(&params)?;
        let center_of_mass = model.center_of_mass();
        let paper = plane.paper();
        let material = Material {
            machine: params.modulus_machine,
            cross: params.modulus_cross,
            machine_axis: params.machine_direction.axis(paper.size),
            thickness: paper.thickness.metres(),
        };
        let frames: Vec<PanelFrame> = plane.panels().iter().map(|p| PanelFrame::new(p, center_of_mass)).collect();
        let surfaces: Vec<SurfaceFrame> = model
            .surfaces()
            .iter()
            .map(|s| SurfaceFrame { centre: s.centre(), normal: s.normal(), axes: s.axes() })
            .collect();

        // Each panel belongs to the surface that covers it. A panel that no
        // surface covers (the surfaces drop panels of almost no area) carries
        // no air load.
        let gap = stack_gap(material.thickness);
        let surface_of: Vec<Option<usize>> = frames
            .iter()
            .map(|f| {
                model
                    .surfaces()
                    .iter()
                    .position(|s| s.normal().dot(f.normal).abs() > PARALLEL && s.covers(f.centroid, gap))
            })
            .collect();
        let outlines = surface_outlines(&frames, &surface_of, &surfaces);
        let joints = joints(&frames);
        let (plate_of, plates) = plates(&surface_of, &outlines, &joints);
        let mass_per_area = paper.grammage.kg_per_m2();
        let mut plate_mass = vec![0.0; plates];
        for (frame, &plate) in frames.iter().zip(&plate_of) {
            plate_mass[plate] += frame.area * mass_per_area;
        }

        let points: Vec<LoadPoint> = load_points(&frames, &surface_of, &surfaces, &outlines, mass_per_area);
        let relief = relief(&points, &surfaces, model.inertia());
        let stack = points.iter().map(|p| p.layers).max().unwrap_or(1) as f64 * material.thickness;
        let problem = Plane {
            frames: &frames,
            joints: &joints,
            points: &points,
            surfaces: &surfaces,
            relief: &relief,
            material: &material,
            stack,
        };
        let responses_of = |beam: &Beam| {
            let (loose, length) = beam.response(&problem, Layers::Loose);
            let (glued, _) = beam.response(&problem, Layers::Glued { reach: stack });
            (Responses { loose, glued }, length)
        };
        let lines = fold_lines(&joints, &plate_of);
        let mut parts = Vec::new();
        let mut responses = Vec::new();
        for hang in hanging(&lines, &plate_mass) {
            let line = &lines[hang.fold];
            let member: Vec<bool> = plate_of.iter().map(|&plate| hang.plates[plate]).collect();
            let panels: Vec<usize> = (0..frames.len()).filter(|&i| member[i]).collect();
            // The beam runs from the fold line into the plate next to it,
            // straight across the line.
            let next_to_line: Vec<&PanelFrame> = line
                .joints
                .iter()
                .flat_map(|&j| joints[j].panels)
                .filter(|&p| plate_of[p] == hang.adjacent)
                .map(|p| &frames[p])
                .collect();
            let Some(first) = next_to_line.first() else { continue };
            let origin = (line.ends[0] + line.ends[1]) / 2.0;
            let across = first.normal.cross(line.axis).normalize();
            let inside = next_to_line.iter().map(|f| (f.centroid - origin).dot(across) * f.area).sum::<f64>();
            let axis = if inside < 0.0 { -across } else { across };
            let hinge = (line.axis, params.crease_stiffness * line.crease_length);
            let beam = Beam { origin, axis, panels: &panels, member: &member, hinge: Some(hinge) };
            let (response, length) = responses_of(&beam);
            parts.push(Part {
                mass: panels.iter().map(|&i| frames[i].area * mass_per_area).sum(),
                fold: line.ends.map(|end| end + center_of_mass),
                tip: origin + axis * length + center_of_mass,
                length,
                panels,
            });
            responses.push(response);
        }
        let everything: Vec<usize> = (0..frames.len()).collect();
        let all = vec![true; frames.len()];
        for half in Half::ALL {
            let beam =
                Beam { origin: DVec3::ZERO, axis: half.direction(), panels: &everything, member: &all, hinge: None };
            responses.push(responses_of(&beam).0);
        }
        Ok(Structure { model: model.clone(), params, surfaces, parts, responses })
    }

    /// The parts that hang from fold lines.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn params(&self) -> &StiffnessParams {
        &self.params
    }

    /// The flight model the structure was built for.
    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// How every member fares under `loads`, the air load on each surface as
    /// [`Simulation::surface_loads`] gives it for the model of this
    /// structure.
    ///
    /// Only the force along each surface normal and its first moment bend
    /// the paper; the pressure is taken as linear across each surface.
    /// Gravity does not appear: it pulls every gram alike and bends nothing.
    pub fn bending(&self, loads: &[SurfaceLoad]) -> Result<Bending, StiffnessError> {
        self.fits(loads)?;
        let (states, _) = self.assess(loads);
        let (parts, halves) = states.split_at(self.parts.len());
        Ok(Bending { parts: parts.to_vec(), halves: [halves[0], halves[1], halves[2], halves[3]] })
    }

    /// Whether the plane keeps its shape under `loads`; see
    /// [`Structure::bending`]. Cheap enough to call at every step of a
    /// flight.
    pub fn check(&self, loads: &[SurfaceLoad]) -> Result<Verdict, StiffnessError> {
        self.fits(loads)?;
        Ok(self.assess(loads).1)
    }

    /// The state of every member in the order of [`Structure::members`], and
    /// the verdict on the whole plane. `loads` must be the surface loads of
    /// the structure's own model.
    pub(crate) fn assess(&self, loads: &[SurfaceLoad]) -> (Vec<MemberState>, Verdict) {
        let bounds = self.bounds(&self.pressure(loads));
        let states = bounds.iter().map(|b| b.state(self.params.fold_limit)).collect();
        (states, self.verdict(&bounds))
    }

    fn verdict(&self, bounds: &[Bounds]) -> Verdict {
        let members = self.members().zip(bounds);
        let limit = self.params.fold_limit;
        // The member that turns furthest beyond the limit, taking of its two
        // bends the least (`0`) or the most (`1`).
        let worst = |which: usize| {
            let angle = |b: &Bounds| {
                let (least, most) = b.least_and_most();
                [least, most][which].angle().radians()
            };
            let beyond = members.clone().filter(|(_, b)| angle(b) > limit.radians());
            beyond.max_by(|a, b| angle(a.1).total_cmp(&angle(b.1))).map(|m| m.0)
        };
        match (worst(0), worst(1)) {
            (Some(member), _) => Verdict::FoldsUp { member },
            (None, Some(member)) => Verdict::Undecided { member },
            (None, None) => Verdict::Holds,
        }
    }

    /// [`Structure::check`] for the current state of a flight.
    pub fn check_flight(&self, simulation: &Simulation) -> Result<Verdict, StiffnessError> {
        self.check(&simulation.surface_loads())
    }

    /// How every member fares in a steady flight, and the speed at which
    /// each one folds up if the plane flies faster at the same attitude.
    pub fn report(
        &self,
        condition: &FlightCondition,
        environment: &Environment,
        aero: &AeroParams,
    ) -> Result<StiffnessReport, StiffnessError> {
        if !(condition.speed.is_finite() && condition.speed >= 0.0) {
            return Err(StiffnessError::OutOfRange { quantity: StiffnessQuantity::Speed, value: condition.speed });
        }
        let at_reference = FlightCondition { speed: REFERENCE_SPEED, ..*condition };
        let loads = air_loads(&self.model, &at_reference, environment, aero)?;
        let air_force = loads.iter().map(|load| load.force).sum::<DVec3>().length();
        let weight = self.model.mass() * environment.gravity;
        // Bending is linear in the air load, which grows with the square of
        // the speed.
        let scale = (condition.speed / REFERENCE_SPEED).powi(2);
        let fold_limit = self.params.fold_limit;
        let threshold = |bend: &Bend| {
            let turn = bend.angle().radians();
            (turn > 0.0).then(|| {
                let x = fold_limit.radians() / turn;
                let load_factor = if weight > 0.0 { air_force * x / weight } else { f64::INFINITY };
                Threshold { speed: REFERENCE_SPEED * x.sqrt(), load_factor }
            })
        };
        let members: Vec<MemberReport> = self
            .members()
            .zip(self.bounds(&self.pressure(&loads)))
            .map(|(member, at_reference)| {
                let bounds =
                    Bounds { loose: at_reference.loose.scaled(scale), glued: at_reference.glued.scaled(scale) };
                // The bend that turns further reaches the limit first.
                let (least, most) = at_reference.least_and_most();
                let limit = threshold(&most).map(|holds_below| Limit { holds_below, folds_above: threshold(&least) });
                MemberReport { member, state: bounds.state(fold_limit), limit }
            })
            .collect();
        let load_limit = members
            .iter()
            .filter_map(|m| m.limit.map(|limit| LoadLimit { member: m.member, limit }))
            .min_by(|a, b| a.limit.holds_below.speed.total_cmp(&b.limit.holds_below.speed));
        let mut members = members.into_iter();
        let parts = members.by_ref().take(self.parts.len()).collect();
        let halves = [(); 4].map(|_| members.next().expect("four halves"));
        Ok(StiffnessReport { condition: *condition, parts, halves, load_limit })
    }

    /// Every member, in the order of the responses: the parts, then the
    /// halves in the order of [`Half::ALL`].
    pub(crate) fn members(&self) -> impl Iterator<Item = Member> + Clone + use<> {
        (0..self.parts.len()).map(Member::Part).chain(Half::ALL.map(Member::Half))
    }

    /// Whether `loads` has one load per surface of the structure's model.
    fn fits(&self, loads: &[SurfaceLoad]) -> Result<(), StiffnessError> {
        if loads.len() == self.surfaces.len() {
            Ok(())
        } else {
            Err(StiffnessError::LoadCount { expected: self.surfaces.len(), given: loads.len() })
        }
    }

    /// The pressure on each surface: its mean and its two slopes. `loads`
    /// has one load per surface (see [`Structure::fits`]).
    fn pressure(&self, loads: &[SurfaceLoad]) -> Vec<DVec3> {
        self.surfaces
            .iter()
            .zip(loads)
            .map(|(surface, load)| {
                // The moment about the surface centre. Forces along the paper
                // act in its plane, so the parts of this moment along the
                // surface axes come from the pressure alone.
                let moment = load.torque - surface.centre.cross(load.force);
                DVec3::new(load.force.dot(surface.normal), -moment.dot(surface.axes[1]), moment.dot(surface.axes[0]))
            })
            .collect()
    }

    fn bounds(&self, pressure: &[DVec3]) -> Vec<Bounds> {
        let bend = |r: &Response| Bend {
            deflection: r.deflection.apply(pressure),
            rotation: r.rotation.apply(pressure),
            hinge: r.hinge.apply(pressure),
        };
        self.responses.iter().map(|r| Bounds { loose: bend(&r.loose), glued: bend(&r.glued) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turning(degrees: f64) -> Bend {
        Bend { rotation: DVec3::X * degrees.to_radians(), ..Bend::default() }
    }

    #[test]
    fn a_member_folds_up_only_if_glued_layers_fold_too() {
        let limit = Angle::from_degrees(30.0);
        let state = |loose, glued| Bounds { loose: turning(loose), glued: turning(glued) }.state(limit);
        assert_eq!(state(20.0, 5.0), MemberState::Holds(turning(20.0)));
        assert_eq!(state(40.0, 5.0), MemberState::Undecided);
        assert_eq!(state(90.0, 31.0), MemberState::FoldsUp);
    }
}
