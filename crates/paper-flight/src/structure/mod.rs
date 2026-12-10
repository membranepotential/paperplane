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

pub(crate) mod joints;
pub(crate) mod panel;
mod parts;
pub(crate) use parts::FOLD_LINE_REACH;
mod response;
mod section;

use paper_fold::{PlaneGeometry, SheetSize};
use paper_geom::{Angle, DVec2, DVec3};
use serde::Serialize;

use crate::surface::stack_gap;
use crate::{AeroParams, Environment, FlightModel, Hall, Simulation, SimulationError, SurfaceLoad, ThrowParams};

use joints::joints;
use panel::PanelFrame;
use parts::{fold_lines, hanging, plates};
use response::{Beam, LoadPoint, Plane, Response, SurfaceFrame, load_points, relief, surface_outlines};
use section::{Layers, Material};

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
    /// value 30°). At most 45°: the beam formulas take the shape of a member
    /// as unchanged, which is far from true beyond that.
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
    pub(crate) fn axis(self, size: SheetSize) -> DVec2 {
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
        let loads = air_loads(model, &level, environment, aero)?;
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
            StiffnessQuantity::FoldLimit => "above 0° and at most 45°",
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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

    fn scaled(&self, factor: f64) -> Bend {
        Bend { deflection: self.deflection * factor, rotation: self.rotation * factor, hinge: self.hinge * factor }
    }
}

/// How a member fares under one load.
///
/// The check works out every member twice: with the layers of each stack
/// free to slip against each other, the softest they can be, and glued into
/// one, the stiffest. Real stacks lie between: friction and later folds that
/// lock a stack stiffen it. The beam formulas hold only while the member
/// stays close to its shape, so a member that turns beyond the fold limit
/// gets no numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MemberState {
    /// The member keeps its shape either way and bends by at most this much:
    /// of the two bends, the one that turns further.
    Holds(Bend),
    /// One way the member turns beyond the fold limit, the other way it does
    /// not. Whether it folds up depends on how firmly its layers grip each
    /// other, which the check cannot tell: it is not valid here.
    Undecided,
    /// The member turns beyond the fold limit either way: it folds up.
    FoldsUp,
}

impl MemberState {
    /// The bend, for a member that holds.
    pub fn bend(&self) -> Option<&Bend> {
        match self {
            MemberState::Holds(bend) => Some(bend),
            MemberState::Undecided | MemberState::FoldsUp => None,
        }
    }
}

/// How every member fares under one load.
#[derive(Debug, Clone, PartialEq)]
pub struct Bending {
    /// One per [`Structure::parts`], in the same order.
    pub parts: Vec<MemberState>,
    /// In the order of [`Half::ALL`].
    pub halves: [MemberState; 4],
}

impl Bending {
    /// Every member with its state.
    pub fn members(&self) -> impl Iterator<Item = (Member, &MemberState)> {
        let parts = self.parts.iter().enumerate().map(|(i, state)| (Member::Part(i), state));
        parts.chain(Half::ALL.into_iter().zip(&self.halves).map(|(half, state)| (Member::Half(half), state)))
    }
}

/// The load on a plane, as the speed at the attitude of a flight condition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threshold {
    /// m/s.
    pub speed: f64,
    /// The total air force at that speed divided by the weight of the plane:
    /// "the wing folds up at 3 g". Infinite without gravity.
    pub load_factor: f64,
}

/// The load at which a member folds up as the plane flies faster at the
/// attitude of a flight condition: with loose or with glued layers,
/// whichever comes first and last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    /// Below this load the member holds for certain.
    pub holds_below: Threshold,
    /// Above this load it folds up for certain. `None` if one of the two
    /// ways it does not bend at all.
    pub folds_above: Option<Threshold>,
}

/// The weakest member and its limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadLimit {
    pub member: Member,
    pub limit: Limit,
}

/// How one member fares in a flight condition.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberReport {
    pub member: Member,
    pub state: MemberState,
    /// `None`: the air does not bend the member at this attitude.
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
    /// The member that can fold up first as the plane flies faster at the
    /// attitude of the condition, by [`Limit::holds_below`]. `None` if the
    /// air bends no member.
    pub load_limit: Option<LoadLimit>,
}

impl StiffnessReport {
    /// The part that fares worst: one that folds up, else one that is
    /// undecided, else the one whose tip moves furthest.
    pub fn worst_part(&self) -> Option<&MemberReport> {
        let badness = |report: &&MemberReport| match report.state {
            MemberState::FoldsUp => f64::INFINITY,
            MemberState::Undecided => f64::MAX,
            MemberState::Holds(bend) => bend.sag(),
        };
        self.parts.iter().max_by(|a, b| badness(a).total_cmp(&badness(b)))
    }

    /// Every member.
    pub fn members(&self) -> impl Iterator<Item = &MemberReport> {
        self.parts.iter().chain(&self.halves)
    }
}

/// Whether the plane keeps its shape under one load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Holds,
    /// No member folds up for certain, but this one may: see
    /// [`MemberState::Undecided`]. A flight should go on.
    Undecided {
        member: Member,
    },
    /// This member folds up: of those that do, the one that turns furthest.
    FoldsUp {
        member: Member,
    },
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

/// The largest fold limit. Beyond it a member has turned so far that the
/// beam formulas, which take its shape as unchanged, say nothing.
const LARGEST_FOLD_LIMIT: Angle = Angle::from_degrees(45.0);

fn check_params(params: &StiffnessParams) -> Result<(), StiffnessError> {
    let limit = params.fold_limit;
    let checks = [
        (StiffnessQuantity::ModulusMachine, params.modulus_machine, params.modulus_machine > 0.0),
        (StiffnessQuantity::ModulusCross, params.modulus_cross, params.modulus_cross > 0.0),
        (StiffnessQuantity::CreaseStiffness, params.crease_stiffness, params.crease_stiffness > 0.0),
        (StiffnessQuantity::FoldLimit, limit.radians(), limit > Angle::ZERO && limit <= LARGEST_FOLD_LIMIT),
    ];
    match checks.iter().find(|(_, value, in_range)| !(value.is_finite() && *in_range)) {
        Some(&(quantity, value, _)) => Err(StiffnessError::OutOfRange { quantity, value }),
        None => Ok(()),
    }
}

/// The air load on every surface in a steady flight, from the force model.
fn air_loads(
    model: &FlightModel,
    condition: &FlightCondition,
    environment: &Environment,
    aero: &AeroParams,
) -> Result<Vec<SurfaceLoad>, StiffnessError> {
    let throw = ThrowParams {
        speed: condition.speed,
        elevation: condition.flight_path,
        pitch_offset: condition.angle_of_attack,
        ..ThrowParams::default()
    };
    // The hall plays no part; the default one has room for any plane.
    let environment = Environment { hall: Hall::default(), ..*environment };
    Ok(Simulation::new(model.clone(), throw, environment, *aero)?.surface_loads())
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

    #[test]
    fn the_machine_direction_follows_the_long_side() {
        assert_eq!(MachineDirection::LongSide.axis(SheetSize::A4), DVec2::Y);
        assert_eq!(MachineDirection::ShortSide.axis(SheetSize::A4), DVec2::X);
        let landscape = SheetSize { width: 0.297, height: 0.21 };
        assert_eq!(MachineDirection::LongSide.axis(landscape), DVec2::X);
    }
}
