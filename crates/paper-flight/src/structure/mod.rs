//! The stiffness check, step 1 of decision D17: how much the parts of a
//! shaped plane bend under the air load and their weight, and at which air
//! load the plane folds up. A static calculation with beam formulas; the
//! flight itself stays a rigid body. See the crate README, section
//! "Stiffness check", for the rules and assumptions.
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

mod joints;
mod panel;
mod parts;
mod response;
mod section;

use paper_fold::{PlaneGeometry, SheetSize};
use paper_geom::{Angle, DVec2, DVec3};

use crate::surface::stack_gap;
use crate::{AeroParams, Environment, FlightModel, Hall, Simulation, SimulationError, SurfaceLoad, ThrowParams};

use joints::joints;
use panel::PanelFrame;
use parts::{fold_lines, hanging, plates};
use response::{Beam, LoadPoint, Plane, Response, SurfaceFrame, load_points, surface_outlines, turning};
use section::Material;

/// The air loads of a [`StiffnessReport`] are computed at this speed, m/s,
/// and scaled with the square of the speed. The force along each surface
/// normal grows exactly so without rotation; only the friction along the
/// paper does not, and it does not bend the paper.
const REFERENCE_SPEED: f64 = 10.0;

/// A panel and a surface whose normals lie closer than this cosine are
/// parallel. Matches the half degree within which the surfaces group panels.
const PARALLEL: f64 = 0.99996;

/// The numbers of the stiffness check, with their sources. The defaults are
/// for copy paper of 80 g/m².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StiffnessParams {
    /// Apparent bending modulus `12·D/t³` along the machine direction, Pa.
    /// The bending stiffness of one layer is `D = E·t³/12` with the
    /// thickness `t` of the [`paper_fold::Paper`]. Research note 07 converts
    /// data sheets of 80 g/m² copy paper to `D` = 3.7e-4 N·m (machine) and
    /// 1.8e-4 N·m (cross); this modulus gives that `D` for the 0.1 mm of
    /// [`paper_fold::Paper::A4_80`]. Heavier paper is thicker and stiffer
    /// with the cube of its thickness: 0.125 mm gives 7.2e-4 N·m, while the
    /// only 100 g/m² data sheet says at least 5.7e-4 N·m.
    pub modulus_machine: f64,
    /// Apparent bending modulus across the machine direction, Pa. See
    /// [`StiffnessParams::modulus_machine`].
    pub modulus_cross: f64,
    /// Which side of the sheet the fibres run along. Research note 07: most
    /// A4 copy paper is "long grain".
    pub machine_direction: MachineDirection,
    /// Stiffness of a crease in one layer, N: torque per radian per metre of
    /// crease. Research note 07 proposes 0.015 N for copy paper (range 0.01
    /// to 0.05 N), from one measurement on paper (Pradier et al. 2016, via
    /// Filipov et al. 2017). A fold line through `n` layers has `n` creases.
    pub crease_stiffness: f64,
    /// A member whose far end turns further than this folds up (D17, start
    /// value 30°).
    pub fold_limit: Angle,
}

impl Default for StiffnessParams {
    fn default() -> Self {
        StiffnessParams {
            modulus_machine: 3.7e-4 * 12.0 / 1e-12,
            modulus_cross: 1.8e-4 * 12.0 / 1e-12,
            machine_direction: MachineDirection::LongSide,
            crease_stiffness: 0.015,
            fold_limit: Angle::from_degrees(30.0),
        }
    }
}

/// The machine direction of the sheet: the direction in which the fibres
/// mostly lie and the paper is stiffest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineDirection {
    /// Along the long side of the sheet ("long grain").
    LongSide,
    /// Along the short side ("short grain").
    ShortSide,
}

impl MachineDirection {
    /// Unit vector on the unfolded sheet.
    fn axis(self, size: SheetSize) -> DVec2 {
        let height_is_long = size.height >= size.width;
        match (self, height_is_long) {
            (MachineDirection::LongSide, true) | (MachineDirection::ShortSide, false) => DVec2::Y,
            _ => DVec2::X,
        }
    }
}

/// A steady flight: the plane moves straight at constant speed, without
/// rotation, sideslip or bank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightCondition {
    /// Air speed, m/s.
    pub speed: f64,
    /// Angle of the nose above the flight path.
    pub angle_of_attack: Angle,
    /// Angle of the flight path above the horizon; negative in a glide.
    pub flight_path: Angle,
}

impl FlightCondition {
    /// The steady glide at `angle_of_attack`: the speed and the flight path
    /// at which the air force balances the weight. Only the forces balance;
    /// the plane need not be trimmed at this angle of attack.
    pub fn glide(
        model: &FlightModel,
        angle_of_attack: Angle,
        environment: &Environment,
        aero: &AeroParams,
    ) -> Result<FlightCondition, StiffnessError> {
        let level = FlightCondition { speed: REFERENCE_SPEED, angle_of_attack, flight_path: Angle::ZERO };
        let (loads, _) = air_loads(model, &level, environment, aero)?;
        let force: DVec3 = loads.iter().map(|load| load.force).sum();
        // In the body frame the air comes from ahead and below the nose, so
        // it flows backwards and up.
        let air = DVec3::new(-angle_of_attack.cos(), angle_of_attack.sin(), 0.0);
        let (drag, lift) = (force.dot(air), force.dot(air.cross(DVec3::Z)));
        let weight = model.mass() * environment.gravity;
        if lift <= 0.0 || !lift.is_finite() {
            return Err(StiffnessError::NoLift { angle_of_attack });
        }
        let speed = REFERENCE_SPEED * (weight / lift.hypot(drag)).sqrt();
        Ok(FlightCondition { speed, angle_of_attack, flight_path: Angle::from_radians(-drag.atan2(lift)) })
    }
}

/// A number of the stiffness check that lies outside its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StiffnessQuantity {
    ModulusMachine,
    ModulusCross,
    CreaseStiffness,
    FoldLimit,
    Speed,
}

impl StiffnessQuantity {
    /// The range the quantity must lie in, for messages.
    pub fn expected(self) -> &'static str {
        match self {
            StiffnessQuantity::FoldLimit => "above 0° and below 180°",
            StiffnessQuantity::Speed => "0 m/s or more",
            _ => "above zero",
        }
    }
}

impl std::fmt::Display for StiffnessQuantity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StiffnessQuantity::ModulusMachine => "the bending modulus along the machine direction",
            StiffnessQuantity::ModulusCross => "the bending modulus across the machine direction",
            StiffnessQuantity::CreaseStiffness => "the crease stiffness",
            StiffnessQuantity::FoldLimit => "the fold limit",
            StiffnessQuantity::Speed => "the speed",
        })
    }
}

/// Why the stiffness check cannot answer.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum StiffnessError {
    /// A number is not finite or lies outside its range. `value` is in SI
    /// units and radians.
    #[error("{quantity} is {value}; it must be {}", .quantity.expected())]
    OutOfRange { quantity: StiffnessQuantity, value: f64 },
    /// The force model refused the flight condition.
    #[error(transparent)]
    Flight(#[from] SimulationError),
    /// There is no glide at this angle of attack: the air pushes the plane
    /// down or not at all.
    #[error("the plane has no lift at an angle of attack of {:.1}°", .angle_of_attack.degrees())]
    NoLift { angle_of_attack: Angle },
    /// The air loads do not belong to the plane of the structure.
    #[error("{given} surface loads for a plane with {expected} surfaces")]
    LoadCount { expected: usize, given: usize },
}

/// One of the four halves of the whole plane as a beam, held at the section
/// through the centre of mass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    /// Ahead of the centre of mass (`+x`).
    Nose,
    /// Behind it (`−x`).
    Tail,
    /// To its left (`−z`).
    Left,
    /// To its right (`+z`).
    Right,
}

impl Half {
    pub const ALL: [Half; 4] = [Half::Nose, Half::Tail, Half::Left, Half::Right];

    /// Unit vector of the body frame from the centre of mass into the half.
    pub fn direction(self) -> DVec3 {
        match self {
            Half::Nose => DVec3::X,
            Half::Tail => DVec3::NEG_X,
            Half::Left => DVec3::NEG_Z,
            Half::Right => DVec3::Z,
        }
    }
}

/// Something that bends: a part that hangs from a fold line, or a half of
/// the whole plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    /// Index into [`Structure::parts`] and [`Bending::parts`].
    Part(usize),
    Half(Half),
}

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

/// How far a member bends under one load.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bend {
    /// How far the far end of the member moves, metres, body frame. For a
    /// part this is its [`Part::tip`].
    pub deflection: DVec3,
    /// How far the far end turns: a rotation vector, radians, body frame.
    pub rotation: DVec3,
    /// The share of [`Bend::rotation`] that happens in the creases of the
    /// fold line. Zero for a half.
    pub hinge: DVec3,
}

impl Bend {
    /// The length of [`Bend::deflection`], metres: "this wing sags 12 mm".
    pub fn sag(&self) -> f64 {
        self.deflection.length()
    }

    /// The angle by which the far end turns.
    pub fn angle(&self) -> Angle {
        Angle::from_radians(self.rotation.length())
    }
}

/// How far every member bends under one load.
#[derive(Debug, Clone, PartialEq)]
pub struct Bending {
    /// One per [`Structure::parts`], in the same order.
    pub parts: Vec<Bend>,
    /// In the order of [`Half::ALL`].
    pub halves: [Bend; 4],
}

impl Bending {
    /// Every member with its bend.
    pub fn members(&self) -> impl Iterator<Item = (Member, &Bend)> {
        let parts = self.parts.iter().enumerate().map(|(i, bend)| (Member::Part(i), bend));
        parts.chain(Half::ALL.into_iter().zip(&self.halves).map(|(half, bend)| (Member::Half(half), bend)))
    }
}

/// The air load at which a member folds up, at the attitude of a flight
/// condition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// The member turns further than the fold limit at every speed at this
    /// attitude.
    Always,
    /// The member folds up once the plane flies faster than `speed`, m/s.
    ///
    /// Below that speed it holds, except perhaps when the plane is very
    /// slow: the check holds the plane at its centre of mass against the net
    /// force, so a slow plane carries its weight as if held there.
    Speed {
        speed: f64,
        /// The total air force at that speed divided by the weight of the
        /// plane. Infinite without gravity.
        load_factor: f64,
    },
}

impl Limit {
    /// The speed above which the member folds up; zero for [`Limit::Always`].
    pub fn speed(self) -> f64 {
        match self {
            Limit::Always => 0.0,
            Limit::Speed { speed, .. } => speed,
        }
    }
}

/// The weakest member and its limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadLimit {
    pub member: Member,
    pub limit: Limit,
}

/// The bending of one member in a flight condition.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberReport {
    pub member: Member,
    pub bend: Bend,
    /// `None`: no speed at this attitude folds the member.
    pub limit: Option<Limit>,
}

/// What the stiffness check says about a plane in a flight condition.
#[derive(Debug, Clone, PartialEq)]
pub struct StiffnessReport {
    pub condition: FlightCondition,
    /// The parts, in the order of [`Structure::parts`].
    pub parts: Vec<MemberReport>,
    /// In the order of [`Half::ALL`].
    pub halves: [MemberReport; 4],
    /// The member that folds up first as the plane flies faster at the
    /// attitude of the condition. `None` if no speed folds any member.
    pub load_limit: Option<LoadLimit>,
}

impl StiffnessReport {
    /// The part whose tip moves furthest.
    pub fn worst_part(&self) -> Option<&MemberReport> {
        self.parts.iter().max_by(|a, b| a.bend.sag().total_cmp(&b.bend.sag()))
    }

    /// Every member.
    pub fn members(&self) -> impl Iterator<Item = &MemberReport> {
        self.parts.iter().chain(&self.halves)
    }
}

/// Whether the plane keeps its shape under one load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    Holds,
    /// The member that turns furthest beyond the fold limit, and how far it
    /// turns.
    FoldsUp {
        member: Member,
        angle: Angle,
    },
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
    responses: Vec<Response>,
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
        let turning = turning(&points, &surfaces, model.inertia());
        let problem = Plane {
            frames: &frames,
            joints: &joints,
            points: &points,
            surfaces: &surfaces,
            turning: &turning,
            material: &material,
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
            let (response, length) = beam.response(&problem);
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
            responses.push(beam.response(&problem).0);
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

    /// How far every member bends under `loads`, the air load on each
    /// surface as [`Simulation::surface_loads`] gives it for the model of
    /// this structure, and `gravity`, m/s², in the body frame.
    ///
    /// Only the force along each surface normal and its first moment bend
    /// the paper; the pressure is taken as linear across each surface.
    pub fn bending(&self, loads: &[SurfaceLoad], gravity: DVec3) -> Result<Bending, StiffnessError> {
        let pressure = self.pressure(loads)?;
        Ok(self.bend_under(&pressure, gravity))
    }

    /// Whether the plane keeps its shape under `loads` and `gravity`; see
    /// [`Structure::bending`]. Cheap enough to call at every step of a
    /// flight.
    pub fn check(&self, loads: &[SurfaceLoad], gravity: DVec3) -> Result<Verdict, StiffnessError> {
        let bending = self.bending(loads, gravity)?;
        let worst = bending.members().max_by(|a, b| a.1.angle().radians().total_cmp(&b.1.angle().radians()));
        Ok(match worst {
            Some((member, bend)) if bend.angle() > self.params.fold_limit => {
                Verdict::FoldsUp { member, angle: bend.angle() }
            }
            _ => Verdict::Holds,
        })
    }

    /// [`Structure::check`] for the current state of a flight. `gravity` is
    /// the acceleration of gravity, m/s², as in [`Environment::gravity`].
    pub fn check_flight(&self, simulation: &Simulation, gravity: f64) -> Result<Verdict, StiffnessError> {
        let to_body = simulation.state().orientation.normalize().inverse();
        self.check(&simulation.surface_loads(), to_body * DVec3::new(0.0, -gravity, 0.0))
    }

    /// The bending of every member in a steady flight, and the speed at
    /// which each one folds up if the plane flies faster at the same
    /// attitude.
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
        let (loads, gravity) = air_loads(&self.model, &at_reference, environment, aero)?;
        let pressure = self.pressure(&loads)?;
        let air_force = loads.iter().map(|load| load.force).sum::<DVec3>().length();
        let weight = self.model.mass() * environment.gravity;

        // Bending is linear in the load: the air part grows with the square
        // of the speed, the weight part stays.
        let by_air = self.bend_under(&pressure, DVec3::ZERO);
        let by_weight = self.bend_under(&vec![DVec3::ZERO; pressure.len()], gravity);
        let scale = (condition.speed / REFERENCE_SPEED).powi(2);
        let limit = self.params.fold_limit.radians();
        let member_report = |member: Member, air: &Bend, own: &Bend| {
            let bend = Bend {
                deflection: air.deflection * scale + own.deflection,
                rotation: air.rotation * scale + own.rotation,
                hinge: air.hinge * scale + own.hinge,
            };
            let limit = match holds(air.rotation, own.rotation, limit) {
                Holds::Always => None,
                Holds::Never => Some(Limit::Always),
                Holds::UpTo(x) => {
                    let load_factor = if weight > 0.0 { air_force * x / weight } else { f64::INFINITY };
                    Some(Limit::Speed { speed: REFERENCE_SPEED * x.sqrt(), load_factor })
                }
            };
            MemberReport { member, bend, limit }
        };
        let members: Vec<MemberReport> = by_air
            .members()
            .zip(by_weight.members())
            .map(|((member, air), (_, own))| member_report(member, air, own))
            .collect();
        let load_limit = members
            .iter()
            .filter_map(|m| m.limit.map(|limit| LoadLimit { member: m.member, limit }))
            .min_by(|a, b| a.limit.speed().total_cmp(&b.limit.speed()));
        let mut members = members.into_iter();
        let parts = members.by_ref().take(self.parts.len()).collect();
        let halves = [(); 4].map(|_| members.next().expect("four halves"));
        Ok(StiffnessReport { condition: *condition, parts, halves, load_limit })
    }

    fn pressure(&self, loads: &[SurfaceLoad]) -> Result<Vec<DVec3>, StiffnessError> {
        if loads.len() != self.surfaces.len() {
            return Err(StiffnessError::LoadCount { expected: self.surfaces.len(), given: loads.len() });
        }
        Ok(self
            .surfaces
            .iter()
            .zip(loads)
            .map(|(surface, load)| {
                // The moment about the surface centre. Forces along the paper
                // act in its plane, so the parts of this moment along the
                // surface axes come from the pressure alone.
                let moment = load.torque - surface.centre.cross(load.force);
                DVec3::new(load.force.dot(surface.normal), -moment.dot(surface.axes[1]), moment.dot(surface.axes[0]))
            })
            .collect())
    }

    fn bend_under(&self, pressure: &[DVec3], gravity: DVec3) -> Bending {
        let bends: Vec<Bend> = self
            .responses
            .iter()
            .map(|r| Bend {
                deflection: r.deflection.apply(pressure, gravity),
                rotation: r.rotation.apply(pressure, gravity),
                hinge: r.hinge.apply(pressure, gravity),
            })
            .collect();
        let (parts, halves) = bends.split_at(self.parts.len());
        Bending { parts: parts.to_vec(), halves: [halves[0], halves[1], halves[2], halves[3]] }
    }
}

/// Where a member holds, as `x`, the square of the speed relative to the
/// reference speed: its far end turns by `air·x + own`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Holds {
    /// At every speed.
    Always,
    /// At no speed.
    Never,
    /// Up to this `x`, at least: `|air·x + own|` reaches the limit there and
    /// stays above it for larger `x`.
    UpTo(f64),
}

/// `|air·x + own|² ≤ limit²` is a convex quadratic in `x`, so a member holds
/// on one interval of `x`, or nowhere. Its upper end is the load limit.
fn holds(air: DVec3, own: DVec3, limit: f64) -> Holds {
    let a = air.length_squared();
    let (b, c) = (2.0 * air.dot(own), own.length_squared() - limit * limit);
    if a == 0.0 {
        return if c <= 0.0 { Holds::Always } else { Holds::Never };
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return Holds::Never;
    }
    // Both roots, in the form that does not cancel.
    let q = -0.5 * (b + b.signum() * discriminant.sqrt());
    let roots = if q == 0.0 { [0.0, 0.0] } else { [q / a, c / q] };
    let upper = roots[0].max(roots[1]);
    if upper < 0.0 { Holds::Never } else { Holds::UpTo(upper) }
}

fn check_params(params: &StiffnessParams) -> Result<(), StiffnessError> {
    let limit = params.fold_limit.radians();
    let checks = [
        (StiffnessQuantity::ModulusMachine, params.modulus_machine, params.modulus_machine > 0.0),
        (StiffnessQuantity::ModulusCross, params.modulus_cross, params.modulus_cross > 0.0),
        (StiffnessQuantity::CreaseStiffness, params.crease_stiffness, params.crease_stiffness > 0.0),
        (StiffnessQuantity::FoldLimit, limit, limit > 0.0 && limit < std::f64::consts::PI),
    ];
    match checks.iter().find(|(_, value, in_range)| !(value.is_finite() && *in_range)) {
        Some(&(quantity, value, _)) => Err(StiffnessError::OutOfRange { quantity, value }),
        None => Ok(()),
    }
}

/// The air load on every surface in a steady flight, from the force model,
/// and gravity in the body frame.
fn air_loads(
    model: &FlightModel,
    condition: &FlightCondition,
    environment: &Environment,
    aero: &AeroParams,
) -> Result<(Vec<SurfaceLoad>, DVec3), StiffnessError> {
    let throw = ThrowParams {
        speed: condition.speed,
        elevation: condition.flight_path,
        pitch_offset: condition.angle_of_attack,
        ..ThrowParams::default()
    };
    // The hall plays no part; the default one has room for any plane.
    let environment = Environment { hall: Hall::default(), ..*environment };
    let simulation = Simulation::new(model.clone(), throw, environment, *aero)?;
    let to_body = simulation.state().orientation.inverse();
    Ok((simulation.surface_loads(), to_body * DVec3::new(0.0, -environment.gravity, 0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_where_the_turn_passes_the_limit_angle_for_good() {
        let limit = 0.5;
        let up_to = |air: DVec3, own: DVec3| match holds(air, own, limit) {
            Holds::UpTo(x) => x,
            other => panic!("{other:?}"),
        };
        // Air and weight bend the same way.
        assert!((up_to(DVec3::X * 0.1, DVec3::X * 0.2) - 3.0).abs() < 1e-12);
        // Opposite ways: the air first undoes the sag, then bends the other way.
        assert!((up_to(DVec3::X * 0.1, DVec3::X * -0.2) - 7.0).abs() < 1e-12);
        // The weight alone bends too far; some air load lifts it back.
        assert!((up_to(DVec3::X, DVec3::X * -0.6) - 1.1).abs() < 1e-12);
        // The air bends across the sag and never undoes it.
        assert_eq!(holds(DVec3::X, DVec3::Y * 0.6, limit), Holds::Never);
        assert_eq!(holds(DVec3::ZERO, DVec3::Y * 0.1, limit), Holds::Always);
    }

    #[test]
    fn the_machine_direction_follows_the_long_side() {
        assert_eq!(MachineDirection::LongSide.axis(SheetSize::A4), DVec2::Y);
        assert_eq!(MachineDirection::ShortSide.axis(SheetSize::A4), DVec2::X);
        let landscape = SheetSize { width: 0.297, height: 0.21 };
        assert_eq!(MachineDirection::LongSide.axis(landscape), DVec2::X);
    }
}
