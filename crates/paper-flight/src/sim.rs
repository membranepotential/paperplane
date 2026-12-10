//! Throw, integrator and the end of a flight. See `docs/flight/README.md`,
//! sections "Equations of motion", "D12: Fixed-step integration", "Throw,
//! wind and landing" and "D21: Folded up in the air", and for the flight of
//! a plane that bends `docs/flight/flexible-plane.md`, D46 to D49.

use std::cell::Cell;
use std::fmt;
use std::sync::Arc;

use paper_geom::{DQuat, DVec3};
use serde::Serialize;

use crate::added_mass::{Mat6, apply, inverse};
use crate::aero::{Flow, StripLoad, SurfaceLoad, air_load_and_kept, air_loads};
use crate::flex::{FlexModel, Flexing, ReleaseShape, Shape};
use crate::structure::{Member, MemberState, Structure, Verdict};
use crate::{AeroParams, Environment, FlightModel, Hall, PHYSICS_DT, RigidState, ThrowParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Obstacle {
    Floor,
    Wall,
    Ceiling,
}

impl fmt::Display for Obstacle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Obstacle::Floor => "the floor",
            Obstacle::Wall => "a wall",
            Obstacle::Ceiling => "the ceiling",
        })
    }
}

/// Longest flight [`simulate`] records, in seconds. A trajectory holds one
/// sample per step, so the limit bounds its memory: 600 s are 1.2 million
/// samples. Indoor flights last under 30 s.
pub const MAX_FLIGHT_TIME: f64 = 600.0;

/// Fastest throw the simulation accepts, in m/s. The fixed step of D12 is
/// chosen for throws up to 35 m/s; this limit leaves a margin and keeps the
/// explicit integrator away from speeds where it diverges.
pub const MAX_THROW_SPEED: f64 = 60.0;

/// Fastest spin at release the simulation accepts, in rad/s: 16 turns per
/// second, far above what a hand gives a sheet of paper.
pub const MAX_THROW_SPIN: f64 = 100.0;

/// A member of the plane folds up once the stiffness check has said so
/// without a break for this long, in seconds (D21).
///
/// The check is static: it says how far a load bends a member that has had
/// time to give way. Paper has mass, and a wing needs about a quarter of the
/// period of its own swing to get there. A flap 6 cm deep that turns about
/// its crease (`crease_stiffness` 0.015 N, 80 g/m²) swings with a period of
/// `2π · √(m L³ / 3k)` = 0.12 s; the air that moves with it (`π/4 · ρ c²`
/// per span, about 0.7 of the paper's mass) stretches that to 0.16 s. A
/// quarter of it is 0.04 s. A plane released with its nose above the
/// velocity turns into the wind faster than that: the loads at release of
/// the dart-like presets last 5 to 16 ms.
pub const FOLD_TIME: f64 = 0.04;

/// A checked flight looks at its stiffness after every this many steps,
/// 5 ms apart: an eighth of [`FOLD_TIME`], and short against the 15 ms in
/// which the load of a release dies down. One check costs about as much as
/// half a step, so this adds about 5 % to a flight (see the doc, D21).
const STIFFNESS_CHECK_STEPS: u32 = 10;

/// A number that goes into a flight and is checked before the flight starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Speed,
    Heading,
    Elevation,
    PitchOffset,
    Bank,
    YawOffset,
    Spin,
    ReleaseHeight,
    AirDensity,
    KinematicViscosity,
    Gravity,
    HallLength,
    HallWidth,
    HallHeight,
    ThrowLine,
    StallAngle,
    StallWidth,
    ExtraFriction,
    PressureCentreShift,
    RotationalLift,
    MaxTime,
}

impl Quantity {
    /// The values the quantity may take, in words.
    pub fn expected(self) -> &'static str {
        match self {
            Quantity::Speed => "0 to 60 m/s",
            Quantity::Heading | Quantity::Elevation | Quantity::PitchOffset | Quantity::Bank | Quantity::YawOffset => {
                "a finite angle"
            }
            Quantity::Spin => "at most 100 rad/s",
            Quantity::ReleaseHeight => "a finite height",
            Quantity::AirDensity
            | Quantity::Gravity
            | Quantity::ExtraFriction
            | Quantity::PressureCentreShift
            | Quantity::RotationalLift => "a finite number, not negative",
            Quantity::KinematicViscosity
            | Quantity::HallLength
            | Quantity::HallWidth
            | Quantity::HallHeight
            | Quantity::StallAngle
            | Quantity::StallWidth => "a finite number above zero",
            Quantity::ThrowLine => "above zero and below the length of the hall",
            Quantity::MaxTime => "0 to 600 s",
        }
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Quantity::Speed => "the speed",
            Quantity::Heading => "the heading",
            Quantity::Elevation => "the elevation",
            Quantity::PitchOffset => "the pitch offset",
            Quantity::Bank => "the bank",
            Quantity::YawOffset => "the yaw offset",
            Quantity::Spin => "the spin",
            Quantity::ReleaseHeight => "the release height",
            Quantity::AirDensity => "the air density",
            Quantity::KinematicViscosity => "the kinematic viscosity",
            Quantity::Gravity => "gravity",
            Quantity::HallLength => "the length of the hall",
            Quantity::HallWidth => "the width of the hall",
            Quantity::HallHeight => "the height of the hall",
            Quantity::ThrowLine => "the distance of the throw line from the back wall",
            Quantity::StallAngle => "the stall angle",
            Quantity::StallWidth => "the stall width",
            Quantity::ExtraFriction => "the extra friction",
            Quantity::PressureCentreShift => "the shift of the centre of pressure",
            Quantity::RotationalLift => "the rotational lift",
            Quantity::MaxTime => "the longest flight time",
        })
    }
}

/// Why a flight cannot start.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum SimulationError {
    /// A number is not finite or lies outside its range. `value` is the
    /// number in SI units and radians; for the spin it is the length of the
    /// vector.
    #[error("{quantity} is {value}; it must be {}", .quantity.expected())]
    OutOfRange { quantity: Quantity, value: f64 },
    /// At release a corner of the plane lies on or beyond a side of the hall.
    #[error("the plane does not start inside the hall: a corner lies {depth:.3} m beyond {obstacle}")]
    StartsOutsideHall { obstacle: Obstacle, depth: f64 },
}

/// Checks every number of a flight. The integrator of D12 is only defined for
/// finite input in these ranges.
fn check_input(throw: &ThrowParams, environment: &Environment, params: &AeroParams) -> Result<(), SimulationError> {
    let hall = &environment.hall;
    let (stall_angle, stall_width) = (params.stall_angle.radians(), params.stall_width.radians());
    // Each quantity with its value and whether a finite value is in range.
    let checks = [
        (Quantity::Speed, throw.speed, (0.0..=MAX_THROW_SPEED).contains(&throw.speed)),
        (Quantity::Heading, throw.heading.radians(), true),
        (Quantity::Elevation, throw.elevation.radians(), true),
        (Quantity::PitchOffset, throw.pitch_offset.radians(), true),
        (Quantity::Bank, throw.bank.radians(), true),
        (Quantity::YawOffset, throw.yaw_offset.radians(), true),
        (Quantity::Spin, throw.spin.length(), throw.spin.length() <= MAX_THROW_SPIN),
        (Quantity::ReleaseHeight, throw.release_height, true),
        (Quantity::AirDensity, environment.air_density, environment.air_density >= 0.0),
        (Quantity::KinematicViscosity, environment.kinematic_viscosity, environment.kinematic_viscosity > 0.0),
        (Quantity::Gravity, environment.gravity, environment.gravity >= 0.0),
        (Quantity::HallLength, hall.length, hall.length > 0.0),
        (Quantity::HallWidth, hall.width, hall.width > 0.0),
        (Quantity::HallHeight, hall.height, hall.height > 0.0),
        (Quantity::ThrowLine, hall.throw_line, hall.throw_line > 0.0 && hall.throw_line < hall.length),
        (Quantity::StallAngle, stall_angle, stall_angle > 0.0),
        (Quantity::StallWidth, stall_width, stall_width > 0.0),
        (Quantity::ExtraFriction, params.extra_friction, params.extra_friction >= 0.0),
        (Quantity::PressureCentreShift, params.pressure_centre_shift, params.pressure_centre_shift >= 0.0),
        (Quantity::RotationalLift, params.rotational_lift, params.rotational_lift >= 0.0),
    ];
    match checks.iter().find(|(_, value, in_range)| !(value.is_finite() && *in_range)) {
        Some(&(quantity, value, _)) => Err(SimulationError::OutOfRange { quantity, value }),
        None => Ok(()),
    }
}

/// Checks that every corner of the plane lies inside the hall at release.
/// Reports the corner that lies furthest out.
fn check_start(model: &FlightModel, hall: &Hall, start: &RigidState) -> Result<(), SimulationError> {
    let boundaries = boundaries(hall);
    let deepest = model
        .corners()
        .iter()
        .flat_map(|&corner| boundaries.iter().map(move |b| (b.obstacle, b.depth(start.to_world(corner)))))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match deepest {
        Some((obstacle, depth)) if depth >= 0.0 => Err(SimulationError::StartsOutsideHall { obstacle, depth }),
        _ => Ok(()),
    }
}

/// The first contact with the hall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Landing {
    /// Seconds since release.
    pub time: f64,
    /// First point of contact, world frame.
    pub point: DVec3,
    /// Horizontal distance from the throw line (`X = 0`) to the point of
    /// contact, along the hall. Negative behind the throw line.
    pub distance: f64,
    pub obstacle: Obstacle,
}

/// A member of the plane gave way in the air (D17 step 1, D21), or a part of
/// a flexible plane turned beyond its fold limit (D49). The flight ends
/// there; what the crumpled paper does next is not simulated.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FoldUp {
    /// Seconds since release: [`FOLD_TIME`] after the member began to fold.
    pub time: f64,
    /// Where the centre of mass was, world frame.
    pub position: DVec3,
    /// The member that folded up. A part is an index into
    /// [`Structure::parts`].
    pub member: Member,
    /// The air force on the whole plane at that moment divided by its
    /// weight. Infinite without gravity.
    pub load_factor: f64,
}

/// How a flight ended.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Ending {
    /// A corner of the plane touched the floor, a wall or the ceiling.
    Landed(Landing),
    /// The air load folded the plane up. Only a flight with a stiffness
    /// check ([`CheckedFlight`]), a flexible flight
    /// ([`Simulation::flexible`]) or a stiff flight whose bending is watched
    /// ([`Simulation::stiff_watched`]) can end this way.
    FoldedUp(FoldUp),
}

impl Ending {
    /// Seconds since release.
    pub fn time(&self) -> f64 {
        match self {
            Ending::Landed(landing) => landing.time,
            Ending::FoldedUp(fold_up) => fold_up.time,
        }
    }

    /// Where the flight ended, world frame: the point of first contact, or
    /// the centre of mass of a plane that folded up.
    pub fn point(&self) -> DVec3 {
        match self {
            Ending::Landed(landing) => landing.point,
            Ending::FoldedUp(fold_up) => fold_up.position,
        }
    }

    /// The landing, if the flight ended with one.
    pub fn landing(&self) -> Option<Landing> {
        match self {
            Ending::Landed(landing) => Some(*landing),
            Ending::FoldedUp(_) => None,
        }
    }
}

/// A moment from which the stiffness check found that a member folds up
/// under the load of the moment ([`MemberState::FoldsUp`]), but not yet for
/// [`FOLD_TIME`]: the plane was loaded beyond what it holds, and the load
/// passed before the paper gave way. One record per stretch of such checks;
/// the flight goes on. A member that the check cannot decide
/// ([`MemberState::Undecided`]) is no strain: that the check does not know
/// is not something the plane did.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Strain {
    /// Seconds since release.
    pub time: f64,
    /// The member that bends furthest.
    pub member: Member,
    /// The air force on the whole plane divided by its weight.
    pub load_factor: f64,
}

/// The stiffness check of a flight in progress.
#[derive(Debug, Clone)]
struct Watch {
    structure: Arc<Structure>,
    /// For every member, in the order of [`Structure::members`]: since when
    /// every check has found that it folds up.
    folding_since: Vec<Option<f64>>,
    /// Whether the last check found no member that folds up.
    holds: bool,
    strains: Vec<Strain>,
}

impl Watch {
    fn new(structure: Arc<Structure>) -> Watch {
        let members = structure.members().count();
        Watch { structure, folding_since: vec![None; members], holds: true, strains: Vec::new() }
    }

    /// Looks at the plane under `loads` at `time`. Returns the member that
    /// has now folded up for [`FOLD_TIME`], if any, with the load factor.
    fn check(&mut self, time: f64, loads: &[SurfaceLoad], weight: f64) -> Option<(Member, f64)> {
        let (states, verdict) = self.structure.assess(loads);
        let force = loads.iter().map(|load| load.force).sum::<DVec3>().length();
        let load_factor = if weight > 0.0 { force / weight } else { f64::INFINITY };
        for (since, state) in self.folding_since.iter_mut().zip(&states) {
            *since = if *state == MemberState::FoldsUp { Some(since.unwrap_or(time)) } else { None };
        }
        let worst = match verdict {
            Verdict::Holds => None,
            Verdict::Undecided { member } | Verdict::FoldsUp { member } => Some(member),
        };
        let folding = match verdict {
            Verdict::FoldsUp { member } => Some(member),
            Verdict::Holds | Verdict::Undecided { .. } => None,
        };
        if let (true, Some(member)) = (self.holds, folding) {
            self.strains.push(Strain { time, member, load_factor });
        }
        self.holds = folding.is_none();
        // Half a step of tolerance: the time is a sum of steps.
        let folded = |since: &Option<f64>| since.is_some_and(|since| time - since >= FOLD_TIME - PHYSICS_DT / 2.0);
        let members = self.structure.members().zip(&self.folding_since);
        let mut given_way = members.filter(|(_, since)| folded(since)).map(|(member, _)| member);
        // Of several members, the one that bends furthest.
        let first = given_way.next()?;
        let member = std::iter::once(first).chain(given_way).find(|member| Some(*member) == worst).unwrap_or(first);
        Some((member, load_factor))
    }
}

/// A flight in progress: of a plane that is taken as perfectly stiff
/// ([`Simulation::new`]), of one that bends ([`Simulation::flexible`]), or
/// of a stiff one whose bending is watched for folding up
/// ([`Simulation::stiff_watched`]).
#[derive(Debug, Clone)]
pub struct Simulation {
    model: FlightModel,
    environment: Environment,
    params: AeroParams,
    /// Inverse of the mass matrix of plane and added mass. It acts on force
    /// and torque about the centre of mass, both in the body frame.
    inverse_inertia: Mat6,
    state: RigidState,
    time: f64,
    landing: Option<Landing>,
    guard: GuardActivity,
    /// The bending of a flexible or watched flight; `None` for a stiff one.
    flex: Option<Bending>,
}

/// The bending of a flexible or watched flight, the moments it came close
/// to folding up, and how it ended, if it folded up.
#[derive(Debug, Clone)]
struct Bending {
    flexing: Flexing,
    air: Coupling,
    strains: Vec<Strain>,
    fold_up: Option<FoldUp>,
}

/// Whether the air load of the bent plane moves the rigid body (D68).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coupling {
    /// [`Simulation::flexible`]: the rigid body flies in the air of the bent
    /// plane, and the bent plane's corners touch the hall.
    Flown,
    /// [`Simulation::stiff_watched`]: the rigid body flies as
    /// [`Simulation::new`] flies it; the shape follows the air of the bent
    /// plane without acting back.
    Watched,
}

/// No corner of a bent plane lies further than this many times the reach of
/// the stiff plane from the centre of mass: a part turned by the fold limit
/// of 45° moves its corners by 0.77 times their distance from its fold line
/// (`2 sin 22.5°`), and the flight ends there.
const BENT_REACH: f64 = 2.0;

/// How often and how strongly the guard on the power of the air loads (see
/// the doc, "The blend") acted in a flight so far.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GuardActivity {
    /// The steps in which it scaled a group of loads down in at least one
    /// of the four evaluations of the step.
    pub steps: u32,
    /// The smallest share of a group of loads that it kept: 1 if it never
    /// acted, 0 if it removed a whole group.
    pub least_kept: f64,
}

impl GuardActivity {
    const NONE: GuardActivity = GuardActivity { steps: 0, least_kept: 1.0 };
}

impl Simulation {
    /// A flight at the moment of release. Fails if a number of the input is
    /// not usable or if the plane does not start inside the hall.
    pub fn new(
        model: FlightModel,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        check_input(&throw, &environment, &params)?;
        let state = throw.release();
        check_start(&model, &environment.hall, &state)?;
        let inverse_inertia = inverse(&total_inertia(&model, environment.air_density));
        Ok(Simulation {
            model,
            environment,
            params,
            inverse_inertia,
            state,
            time: 0.0,
            landing: None,
            guard: GuardActivity::NONE,
            flex: None,
        })
    }

    /// A flight of a plane that bends (D46): the rigid body of
    /// [`Simulation::new`] and the shape coordinates of `flex`, in the same
    /// step. The air sees the bent plane (D48), and the flight can end by
    /// folding up (D49). The flight starts in the shape that balances the
    /// air load of the release (D61). With `flex.coordinates() == 0` it is
    /// the flight of `Simulation::new`, bit for bit. Fails like
    /// `Simulation::new`.
    ///
    /// The landing is found with the corners of the bent panels (FX4).
    pub fn flexible(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        Simulation::bending(flex, throw, environment, params, Coupling::Flown)
    }

    /// A flight of the stiff plane that ends by folding up as a flexible
    /// flight does (D68): the rigid body flies as [`Simulation::new`] flies
    /// it, bit for bit, and lands with the stiff plane's corners. Beside it
    /// the shape coordinates of `flex` follow the air load of the bent
    /// plane, as in [`Simulation::flexible`], without acting back on the
    /// rigid body. A part that turns beyond [`FOLD_LIMIT`] for
    /// [`FOLD_TIME`] ends the flight (D49). So "folded up" means the same
    /// with and without bending; only the bending's effect on the flight
    /// differs. [`Simulation::shape`] is `None`: the plane is drawn stiff.
    /// Fails like `Simulation::new`.
    ///
    /// [`FOLD_LIMIT`]: crate::flex::FOLD_LIMIT
    pub fn stiff_watched(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        Simulation::bending(flex, throw, environment, params, Coupling::Watched)
    }

    fn bending(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
        air: Coupling,
    ) -> Result<Self, SimulationError> {
        let mut simulation = Simulation::new(flex.structure().model().clone(), throw, environment, params)?;
        if flex.coordinates() > 0 {
            let flexing = Flexing::new(flex, &simulation.flow(&simulation.state));
            simulation.flex = Some(Bending { flexing, air, strains: Vec::new(), fold_up: None });
        }
        Ok(simulation)
    }

    /// The bending now. `None` for a stiff flight, also for one whose
    /// bending is watched ([`Simulation::stiff_watched`]).
    pub fn shape(&self) -> Option<&Shape> {
        self.flex.as_ref().filter(|bending| bending.air == Coupling::Flown).map(|bending| bending.flexing.shape())
    }

    /// The shape the flight started in (D61). `None` for a stiff flight and
    /// for a plane without shape coordinates.
    pub fn release_shape(&self) -> Option<ReleaseShape> {
        self.flex.as_ref().map(|bending| bending.flexing.release())
    }

    /// The moments so far from which a part of a flexible or watched flight
    /// had turned beyond [`FOLD_LIMIT`](crate::flex::FOLD_LIMIT): one record
    /// per stretch, as [`CheckedFlight::strains`] records them. Empty for a
    /// stiff flight.
    pub fn strains(&self) -> &[Strain] {
        self.flex.as_ref().map_or(&[], |bending| &bending.strains)
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns the landing once the
    /// plane has touched something; further calls change nothing. A
    /// flexible flight that folded up returns `None` and does not move any
    /// more; use [`Simulation::advance`] for it.
    pub fn step(&mut self) -> Option<Landing> {
        if self.flex.is_some() {
            return self.advance().and_then(|ending| ending.landing());
        }
        self.step_by(PHYSICS_DT)
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns how it ended once it
    /// has; further calls change nothing. Only a flexible or watched flight
    /// can end by folding up.
    pub fn advance(&mut self) -> Option<Ending> {
        if self.ending().is_none() {
            if self.flex.is_some() {
                self.step_flexible(PHYSICS_DT);
            } else {
                self.step_by(PHYSICS_DT);
            }
        }
        self.ending()
    }

    /// `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending> {
        let fold_up = self.flex.as_ref().and_then(|bending| bending.fold_up);
        fold_up.map(Ending::FoldedUp).or(self.landing.map(Ending::Landed))
    }

    fn step_by(&mut self, dt: f64) -> Option<Landing> {
        if self.landing.is_some() {
            return self.landing;
        }
        let kept = Cell::new(1.0_f64);
        let next = rk4_step(&self.state, dt, |state| {
            let (rate, share) = self.rate(state);
            kept.set(kept.get().min(share));
            rate
        });
        self.count_guard(kept.get());
        self.landing = self.stiff_contact(&next).map(|contact| contact.at(self.time, dt));
        self.state = next;
        self.time += dt;
        self.landing
    }

    /// One step of a flexible or watched flight (D46, D68): renew the held
    /// change of the air load if it is due, advance the rigid body and the
    /// shape coordinates together, then look for a landing, for a part that
    /// has turned beyond the fold limit and for one that has folded up.
    fn step_flexible(&mut self, dt: f64) {
        let Some(mut bending) = self.flex.take() else { return };
        bending.flexing.renew_if_due(&self.flow(&self.state));
        let shape = bending.flexing.shape();
        let start = Bent { rigid: self.state, sizes: shape.sizes().to_vec(), rates: shape.rates().to_vec() };
        let kept = Cell::new(1.0_f64);
        let next = rk4_step(&start, dt, |state| {
            let (rate, share) = match bending.air {
                Coupling::Flown => self.flexible_rate(&bending.flexing, state),
                Coupling::Watched => self.watched_rate(&bending.flexing, state),
            };
            kept.set(kept.get().min(share));
            rate
        });
        self.count_guard(kept.get());
        let contact = match bending.air {
            Coupling::Flown => self.bent_contact(bending.flexing.model(), (&start.sizes, &next.sizes), &next.rigid),
            Coupling::Watched => self.stiff_contact(&next.rigid),
        };
        self.landing = contact.map(|contact| contact.at(self.time, dt));
        self.state = next.rigid;
        self.time += dt;
        bending.flexing.set_shape(next.sizes, next.rates);
        if self.landing.is_none() {
            let was_beyond = bending.flexing.beyond_limit();
            let folded = bending.flexing.folded(self.time);
            if let (false, Some(member)) = (was_beyond, bending.flexing.furthest_beyond()) {
                let load_factor = self.load_factor(&bending);
                bending.strains.push(Strain { time: self.time, member, load_factor });
            }
            if let Some(member) = folded {
                let load_factor = self.load_factor(&bending);
                bending.fold_up = Some(FoldUp { time: self.time, position: self.state.position, member, load_factor });
            }
        }
        self.flex = Some(bending);
    }

    /// The air force on the plane now divided by its weight: on the bent
    /// plane in a flexible flight, on the stiff one in a watched flight.
    /// Infinite without gravity.
    fn load_factor(&self, bending: &Bending) -> f64 {
        let flow = self.flow(&self.state);
        let force = match bending.air {
            Coupling::Flown => {
                let shape = bending.flexing.shape();
                bending.flexing.load(&flow, shape.sizes(), shape.rates()).0.force
            }
            Coupling::Watched => air_load_and_kept(self.model.lattices(), &flow).0.0,
        };
        let weight = self.model.mass() * self.environment.gravity;
        if weight > 0.0 { force.length() / weight } else { f64::INFINITY }
    }

    /// The first contact with the hall of the stiff plane in the step to
    /// `next`.
    fn stiff_contact(&self, next: &RigidState) -> Option<Contact> {
        let (hall, corners) = (&self.environment.hall, self.model.corners());
        near_hall(hall, next, self.model.reach())
            .then(|| first_contact(hall, (&self.state, corners), (next, corners)))
            .flatten()
    }

    /// The first contact with the hall of the plane bent by the mode sizes
    /// `sizes` at the start and the end of the step to `next`.
    fn bent_contact(&self, flex: &FlexModel, sizes: (&[f64], &[f64]), next: &RigidState) -> Option<Contact> {
        let hall = &self.environment.hall;
        if !near_hall(hall, next, BENT_REACH * self.model.reach()) {
            return None;
        }
        let (before, after) = (flex.corners(sizes.0), flex.corners(sizes.1));
        first_contact(hall, (&self.state, &before), (next, &after))
    }

    /// Counts a step in which the guard on the power of the air loads kept
    /// only `kept` of a group of loads.
    fn count_guard(&mut self, kept: f64) {
        if kept < 1.0 {
            self.guard = GuardActivity { steps: self.guard.steps + 1, least_kept: self.guard.least_kept.min(kept) };
        }
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// After the landing: the state at the end of the step in which the plane
    /// touched, so a corner may lie up to one step inside the obstacle.
    pub fn state(&self) -> &RigidState {
        &self.state
    }

    pub fn landing(&self) -> Option<Landing> {
        self.landing
    }

    /// How often and how strongly the guard on the power of the air loads
    /// acted so far.
    pub fn energy_guard(&self) -> GuardActivity {
        self.guard
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// The air load on each aerodynamic surface in the current state. For
    /// a flexible flight: on the bent plane, with the change of the lattice
    /// loads as last renewed.
    pub fn surface_loads(&self) -> Vec<SurfaceLoad> {
        // Per surface: force, torque, sum of the sizes of the normal forces,
        // and sum of the points where they act, weighted by size.
        let mut sums = vec![(DVec3::ZERO, DVec3::ZERO, 0.0, DVec3::ZERO); self.model.surfaces().len()];
        let add = |load: StripLoad| {
            let sum = &mut sums[load.surface];
            *sum = (
                sum.0 + load.force,
                sum.1 + load.torque,
                sum.2 + load.normal_force.abs(),
                sum.3 + load.lever * load.normal_force.signum(),
            );
        };
        let flow = self.flow(&self.state);
        match &self.flex {
            Some(bending) if bending.air == Coupling::Flown => bending.flexing.strip_loads(&flow, add),
            _ => air_loads(self.model.lattices(), &flow, add),
        }
        let loads = sums.into_iter().zip(self.model.surfaces());
        loads
            .map(|((force, torque, size, lever), surface)| SurfaceLoad {
                force,
                torque,
                centre_of_pressure: if size > 0.0 { lever / size } else { surface.centre() },
            })
            .collect()
    }

    /// The air as the plane meets it in `state`. There is no wind yet.
    fn flow(&self, state: &RigidState) -> Flow<'_> {
        // Inside a Runge–Kutta step the quaternion drifts from unit length;
        // the rotation must not scale.
        let orientation = state.orientation.normalize();
        Flow {
            air: orientation.inverse() * -state.velocity,
            omega: state.angular_velocity,
            density: self.environment.air_density,
            viscosity: self.environment.kinematic_viscosity,
            params: &self.params,
        }
    }

    /// The right-hand side of a watched flight (D68): the rigid body as in
    /// [`Simulation::rate`], the shape coordinates under the air load of the
    /// bent plane as in [`Simulation::flexible_rate`]. The share the guard
    /// kept is the rigid body's.
    fn watched_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, f64) {
        let (rigid, kept) = self.rate(&state.rigid);
        let (load, _) = flexing.load(&self.flow(&state.rigid), &state.sizes, &state.rates);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates.clone(), rates: accelerations }, kept)
    }

    /// The right-hand side of the equations of motion in the body frame. The
    /// added mass counts as inertia only: `inverse_inertia` holds it (see the
    /// doc, "Added mass"). Also the share of the air loads that the guard on
    /// their power kept.
    fn rate(&self, state: &RigidState) -> (Rate, f64) {
        let flow = self.flow(state);
        let ((force, torque), kept) = air_load_and_kept(self.model.lattices(), &flow);
        (self.motion_rate(state, &flow, force, torque), kept)
    }

    /// The right-hand side of the equations of a flexible flight: those of
    /// [`Simulation::rate`] with the air load of the bent plane, and those
    /// of the shape coordinates (D46). Also the share the guard kept.
    fn flexible_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, f64) {
        let flow = self.flow(&state.rigid);
        let (load, kept) = flexing.load(&flow, &state.sizes, &state.rates);
        let rigid = self.motion_rate(&state.rigid, &flow, load.force, load.torque);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates.clone(), rates: accelerations }, kept)
    }

    /// The rates of the rigid body under the air force `force` and its
    /// torque `torque` about the centre of mass, body frame.
    fn motion_rate(&self, state: &RigidState, flow: &Flow, force: DVec3, torque: DVec3) -> Rate {
        let orientation = state.orientation.normalize();
        let (v, omega) = (-flow.air, flow.omega);
        let gravity = orientation.inverse() * DVec3::new(0.0, -self.environment.gravity, 0.0) * self.model.mass();
        let force = force + gravity - omega.cross(v * self.model.mass());
        let torque = torque - omega.cross(self.model.inertia() * omega);
        let change = apply(&self.inverse_inertia, &[force.x, force.y, force.z, torque.x, torque.y, torque.z]);
        // `change` holds the rates of the body-frame components. The world
        // sees the velocity turn with the body as well.
        let acceleration = DVec3::new(change[0], change[1], change[2]) + omega.cross(v);
        Rate {
            velocity: state.velocity,
            acceleration: orientation * acceleration,
            orientation: state.orientation * DQuat::from_xyzw(omega.x, omega.y, omega.z, 0.0) * 0.5,
            angular_acceleration: DVec3::new(change[3], change[4], change[5]),
        }
    }
}

/// The mass matrix of the plane together with its added mass in air of the
/// given density. It acts on the velocity of the centre of mass and the
/// angular velocity, both in the body frame.
fn total_inertia(model: &FlightModel, air_density: f64) -> Mat6 {
    let mut total = model.added_mass().map(|row| row.map(|x| x * air_density));
    let inertia = model.inertia().to_cols_array_2d();
    for i in 0..3 {
        total[i][i] += model.mass();
        for j in 0..3 {
            // The inertia tensor is symmetric, so rows and columns agree.
            total[3 + i][3 + j] += inertia[i][j];
        }
    }
    total
}

/// A flight in progress that ends when the plane touches the hall or when
/// the air load folds it up (D21): the stiffness check of D17 looks at the
/// plane at release and then every 5 ms, and a member that folds up at
/// every check for [`FOLD_TIME`] ends the flight.
#[derive(Debug, Clone)]
pub struct CheckedFlight {
    simulation: Simulation,
    watch: Watch,
    /// Steps until the next check.
    steps_left: u32,
    fold_up: Option<FoldUp>,
}

impl CheckedFlight {
    /// The flight of the plane of `structure` at the moment of release.
    /// Build the structure once per plane and share it between its flights.
    /// Fails like [`Simulation::new`].
    pub fn new(
        structure: Arc<Structure>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        let simulation = Simulation::new(structure.model().clone(), throw, environment, params)?;
        let mut flight = CheckedFlight { simulation, watch: Watch::new(structure), steps_left: 0, fold_up: None };
        // The release counts: a load that is there from the first moment
        // has lasted `FOLD_TIME` that much earlier.
        flight.fold_up = flight.check();
        Ok(flight)
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns the ending once the
    /// flight is over; further calls change nothing.
    pub fn step(&mut self) -> Option<Ending> {
        if self.ending().is_none() && self.simulation.step().is_none() {
            self.fold_up = self.check();
        }
        self.ending()
    }

    /// Runs the stiffness check on the current state if one is due.
    fn check(&mut self) -> Option<FoldUp> {
        if self.steps_left > 0 {
            self.steps_left -= 1;
            return None;
        }
        self.steps_left = STIFFNESS_CHECK_STEPS - 1;
        let simulation = &self.simulation;
        let weight = simulation.model.mass() * simulation.environment.gravity;
        let (member, load_factor) = self.watch.check(simulation.time, &simulation.surface_loads(), weight)?;
        Some(FoldUp { time: simulation.time, position: simulation.state.position, member, load_factor })
    }

    /// `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending> {
        self.fold_up.map(Ending::FoldedUp).or(self.simulation.landing.map(Ending::Landed))
    }

    /// The flight of the plane as a rigid body: its state, its time, its
    /// model.
    pub fn simulation(&self) -> &Simulation {
        &self.simulation
    }

    /// The moments so far at which the stiffness check stopped being sure
    /// that the plane keeps its shape.
    pub fn strains(&self) -> &[Strain] {
        &self.watch.strains
    }
}

/// A recorded flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectory {
    /// Seconds between two samples. A caller that keeps only every nth
    /// state and the last one may end with one sample off this grid: with
    /// an [`Ending`] its time is the ending's; without one it is known only
    /// to within one interval.
    pub sample_interval: f64,
    /// The state at release and after every step.
    pub samples: Vec<RigidState>,
    /// `None` if the flight was cut off before it ended.
    pub ending: Option<Ending>,
    /// See [`Strain`]. Empty for a flight without a stiffness check.
    pub strains: Vec<Strain>,
}

impl Trajectory {
    /// The landing, if the flight ended with one.
    pub fn landing(&self) -> Option<Landing> {
        self.ending.and_then(|ending| ending.landing())
    }

    /// Seconds from release to the last sample.
    pub fn duration(&self) -> f64 {
        self.samples.len().saturating_sub(1) as f64 * self.sample_interval
    }
}

/// Flies the plane until it lands or `max_time` seconds have passed.
/// `max_time` is at most [`MAX_FLIGHT_TIME`]. The plane is taken as
/// perfectly stiff; see [`simulate_with_structure`].
pub fn simulate(
    model: FlightModel,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<Trajectory, SimulationError> {
    check_max_time(max_time)?;
    let mut simulation = Simulation::new(model, throw, environment, params)?;
    let samples = record(*simulation.state(), max_time, || (simulation.step().is_some(), *simulation.state()));
    let ending = simulation.landing().map(Ending::Landed);
    Ok(Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains: Vec::new() })
}

/// Flies the plane of `structure` until it lands, folds up
/// ([`CheckedFlight`]) or `max_time` seconds have passed.
pub fn simulate_with_structure(
    structure: Arc<Structure>,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<Trajectory, SimulationError> {
    check_max_time(max_time)?;
    let mut flight = CheckedFlight::new(structure, throw, environment, params)?;
    let samples =
        record(*flight.simulation().state(), max_time, || (flight.step().is_some(), *flight.simulation().state()));
    Ok(Trajectory { sample_interval: PHYSICS_DT, samples, ending: flight.ending(), strains: flight.strains().to_vec() })
}

fn check_max_time(max_time: f64) -> Result<(), SimulationError> {
    if (0.0..=MAX_FLIGHT_TIME).contains(&max_time) {
        Ok(())
    } else {
        Err(SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: max_time })
    }
}

/// The state at release and after every step of a flight. `step` advances
/// the flight and returns whether it has ended, and the new state.
fn record(release: RigidState, max_time: f64, mut step: impl FnMut() -> (bool, RigidState)) -> Vec<RigidState> {
    let mut samples = vec![release];
    // Counting steps instead of comparing times avoids one step too many or
    // too few from rounding.
    let steps = (max_time / PHYSICS_DT).round() as usize;
    for _ in 0..steps {
        let (ended, state) = step();
        samples.push(state);
        if ended {
            break;
        }
    }
    samples
}

impl ThrowParams {
    /// The state at release. The velocity points `elevation` above the
    /// horizon in the vertical plane that `heading` turns away from `+X`
    /// toward `+Z`.
    ///
    /// The attitude is built in the wind frame, whose `x` axis points along
    /// the velocity and whose `y` axis points up in the vertical plane of
    /// the throw: the nose is pitched up by `pitch_offset`, then turned to
    /// the right about the wind frame's `y` axis by `yaw_offset`, and last
    /// the whole plane is rolled to the right about the velocity by `bank`.
    /// A roll about the velocity does not change how the air meets the
    /// plane, so in the body frame the angle of attack is `pitch_offset` and
    /// the air comes from the left at the angle `yaw_offset`, whatever the
    /// bank.
    ///
    /// The numbers are not checked here; [`Simulation::new`] does that.
    pub fn release(&self) -> RigidState {
        // A positive turn about `Y` takes `X` toward `-Z`.
        let wind_frame =
            DQuat::from_rotation_y(-self.heading.radians()) * DQuat::from_rotation_z(self.elevation.radians());
        let velocity = wind_frame * DVec3::X * self.speed;
        let orientation = wind_frame
            * DQuat::from_rotation_x(self.bank.radians())
            * DQuat::from_rotation_y(-self.yaw_offset.radians())
            * DQuat::from_rotation_z(self.pitch_offset.radians());
        RigidState {
            position: DVec3::new(0.0, self.release_height, 0.0),
            velocity,
            orientation,
            angular_velocity: self.spin,
        }
    }
}

/// Time derivative of a [`RigidState`].
#[derive(Debug, Clone, Copy)]
struct Rate {
    velocity: DVec3,
    acceleration: DVec3,
    orientation: DQuat,
    angular_acceleration: DVec3,
}

impl Rate {
    fn weighted(rates: [(f64, Rate); 4]) -> Rate {
        rates.iter().fold(
            Rate {
                velocity: DVec3::ZERO,
                acceleration: DVec3::ZERO,
                orientation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                angular_acceleration: DVec3::ZERO,
            },
            |sum, &(w, r)| Rate {
                velocity: sum.velocity + r.velocity * w,
                acceleration: sum.acceleration + r.acceleration * w,
                orientation: sum.orientation + r.orientation * w,
                angular_acceleration: sum.angular_acceleration + r.angular_acceleration * w,
            },
        )
    }
}

/// A state that the integrator of D12 advances.
trait Integrated: Sized {
    /// Its time derivative.
    type Rate;
    /// The state moved on by `rate` for `h` seconds.
    fn advance(&self, rate: &Self::Rate, h: f64) -> Self;
    /// `Σ w r` of the weighted rates.
    fn weighted(rates: [(f64, Self::Rate); 4]) -> Self::Rate;
    /// The state at the end of a step, its quaternion back to unit length.
    fn finished(self) -> Self;
}

impl Integrated for RigidState {
    type Rate = Rate;

    fn advance(&self, rate: &Rate, h: f64) -> RigidState {
        RigidState {
            position: self.position + rate.velocity * h,
            velocity: self.velocity + rate.acceleration * h,
            orientation: self.orientation + rate.orientation * h,
            angular_velocity: self.angular_velocity + rate.angular_acceleration * h,
        }
    }

    fn weighted(rates: [(f64, Rate); 4]) -> Rate {
        Rate::weighted(rates)
    }

    fn finished(self) -> RigidState {
        RigidState { orientation: self.orientation.normalize(), ..self }
    }
}

/// The state of a flexible flight: the rigid body and the shape
/// coordinates, metres, with their rates, m/s (D46).
#[derive(Debug, Clone)]
struct Bent {
    rigid: RigidState,
    sizes: Vec<f64>,
    rates: Vec<f64>,
}

/// Time derivative of a [`Bent`] state.
#[derive(Debug, Clone)]
struct BentRate {
    rigid: Rate,
    /// The rates of the sizes: the rates of the state, m/s.
    sizes: Vec<f64>,
    /// The accelerations of the shape coordinates, m/s².
    rates: Vec<f64>,
}

impl Integrated for Bent {
    type Rate = BentRate;

    fn advance(&self, rate: &BentRate, h: f64) -> Bent {
        let moved = |values: &[f64], rates: &[f64]| values.iter().zip(rates).map(|(v, r)| v + r * h).collect();
        Bent {
            rigid: self.rigid.advance(&rate.rigid, h),
            sizes: moved(&self.sizes, &rate.sizes),
            rates: moved(&self.rates, &rate.rates),
        }
    }

    fn weighted(rates: [(f64, BentRate); 4]) -> BentRate {
        let sum = |part: fn(&BentRate) -> &Vec<f64>| -> Vec<f64> {
            let length = part(&rates[0].1).len();
            (0..length).map(|i| rates.iter().map(|(w, r)| w * part(r)[i]).sum()).collect()
        };
        let (sizes, accelerations) = (sum(|r| &r.sizes), sum(|r| &r.rates));
        let rigid = Rate::weighted(rates.map(|(w, r)| (w, r.rigid)));
        BentRate { rigid, sizes, rates: accelerations }
    }

    fn finished(self) -> Bent {
        Bent { rigid: self.rigid.finished(), ..self }
    }
}

/// Classic fourth-order Runge–Kutta, then the quaternion back to unit length
/// (D12).
fn rk4_step<S: Integrated>(state: &S, h: f64, rate: impl Fn(&S) -> S::Rate) -> S {
    let k1 = rate(state);
    let k2 = rate(&state.advance(&k1, h / 2.0));
    let k3 = rate(&state.advance(&k2, h / 2.0));
    let k4 = rate(&state.advance(&k3, h));
    let sum = S::weighted([(1.0, k1), (2.0, k2), (2.0, k3), (1.0, k4)]);
    state.advance(&sum, h / 6.0).finished()
}

/// Where in a step a corner first reached an obstacle.
#[derive(Debug, Clone, Copy)]
struct Contact {
    /// Fraction of the step, 0 to 1.
    fraction: f64,
    point: DVec3,
    obstacle: Obstacle,
}

impl Contact {
    fn at(self, step_start: f64, dt: f64) -> Landing {
        Landing {
            time: step_start + self.fraction * dt,
            point: self.point,
            distance: self.point.x,
            obstacle: self.obstacle,
        }
    }
}

/// Whether a point within `reach` of the centre of mass in `after` can lie
/// on or beyond a side of the hall. Far from every side, no corner can have
/// reached one: most steps of a flight end here.
fn near_hall(hall: &Hall, after: &RigidState, reach: f64) -> bool {
    !boundaries(hall).iter().all(|boundary| boundary.depth(after.position) < -reach)
}

/// The earliest contact of any corner during the step from `before` to
/// `after`, each a state with the corners of the plane in it, body frame,
/// in the same order. Each corner is taken to move on a straight line within
/// the step. Every corner lies inside the hall in `before`:
/// [`Simulation::new`] checks the release, and a flight ends with the first
/// step that leaves the hall.
fn first_contact(hall: &Hall, before: (&RigidState, &[DVec3]), after: (&RigidState, &[DVec3])) -> Option<Contact> {
    let boundaries = boundaries(hall);
    let ((before, from_corners), (after, to_corners)) = (before, after);
    from_corners
        .iter()
        .zip(to_corners)
        .flat_map(|(&from, &to)| {
            let (from, to) = (before.to_world(from), after.to_world(to));
            boundaries.iter().filter_map(move |boundary| {
                let (depth_from, depth_to) = (boundary.depth(from), boundary.depth(to));
                (depth_from < 0.0 && depth_to >= 0.0).then(|| {
                    let fraction = depth_from / (depth_from - depth_to);
                    Contact { fraction, point: from.lerp(to, fraction), obstacle: boundary.obstacle }
                })
            })
        })
        .min_by(|a, b| a.fraction.total_cmp(&b.fraction))
}

/// One flat side of the hall: the points `p` with `outward · p = offset`.
#[derive(Debug, Clone, Copy)]
struct Boundary {
    obstacle: Obstacle,
    /// Unit vector out of the hall.
    outward: DVec3,
    offset: f64,
}

impl Boundary {
    /// How far `p` lies beyond the boundary: negative inside the hall.
    fn depth(&self, p: DVec3) -> f64 {
        self.outward.dot(p) - self.offset
    }
}

fn boundaries(hall: &Hall) -> [Boundary; 6] {
    let side = |obstacle, outward, offset| Boundary { obstacle, outward, offset };
    [
        side(Obstacle::Floor, DVec3::NEG_Y, 0.0),
        side(Obstacle::Ceiling, DVec3::Y, hall.height),
        side(Obstacle::Wall, DVec3::X, hall.length - hall.throw_line),
        side(Obstacle::Wall, DVec3::NEG_X, hall.throw_line),
        side(Obstacle::Wall, DVec3::Z, hall.width / 2.0),
        side(Obstacle::Wall, DVec3::NEG_Z, hall.width / 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_fold::fixtures::{dart, weighted_plate};
    use paper_geom::Angle;

    fn simulation(plane: &paper_fold::PlaneGeometry, throw: ThrowParams) -> Simulation {
        let model = FlightModel::new(plane).unwrap();
        Simulation::new(model, throw, Environment::default(), AeroParams::default()).unwrap()
    }

    fn fly_for(mut simulation: Simulation, dt: f64, time: f64) -> RigidState {
        for _ in 0..(time / dt).round() as usize {
            simulation.step_by(dt);
        }
        *simulation.state()
    }

    /// D46, "Checks": halving the physics step changes the distance of the
    /// flexible dart thrown at 15 m/s by less than 0.5 %. The held change of
    /// the air load is renewed every `FLEX_AIR_EVERY` steps, so every 1 ms
    /// at the halved step.
    #[test]
    fn halving_the_time_step_changes_a_flexible_flight_by_less_than_half_a_percent() {
        use crate::flex::{FlexModel, Layers};
        use crate::structure::{StiffnessParams, Structure};
        let plane = crate::flex::checks::preset("classic_dart");
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
        let flex = Arc::new(FlexModel::new(&plane, structure, Layers::Loose).unwrap());
        let throw = ThrowParams { speed: 15.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let distance = |dt: f64| {
            let mut simulation =
                Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
            while simulation.ending().is_none() {
                simulation.step_flexible(dt);
            }
            match simulation.ending() {
                Some(Ending::Landed(landing)) => landing.distance,
                other => panic!("{other:?}"),
            }
        };
        let (full, half) = (distance(PHYSICS_DT), distance(PHYSICS_DT / 2.0));
        println!("distance {full:.4} m, at the halved step {half:.4} m");
        assert!((half / full - 1.0).abs() < 0.005);
    }

    /// D13: halving the time step changes the result by less than 1 mm after
    /// 1.5 s of flight. That is far below anything the player can see.
    #[test]
    fn halving_the_time_step_changes_the_flight_by_less_than_a_millimetre() {
        let throws = [
            (weighted_plate(6), ThrowParams { speed: 4.0, release_height: 10.0, ..ThrowParams::default() }),
            (
                dart(),
                ThrowParams {
                    speed: 15.0,
                    elevation: Angle::from_degrees(20.0),
                    bank: Angle::from_degrees(15.0),
                    release_height: 10.0,
                    ..ThrowParams::default()
                },
            ),
        ];
        for (plane, throw) in throws {
            let coarse = fly_for(simulation(&plane, throw), PHYSICS_DT, 1.5);
            let fine = fly_for(simulation(&plane, throw), PHYSICS_DT / 2.0, 1.5);
            let difference = coarse.position.distance(fine.position);
            eprintln!("time step halved: positions differ by {difference:.1e} m");
            assert!(difference < 1e-3);
        }
    }

    #[test]
    fn a_flight_ends_at_the_first_contact_and_stays_there() {
        let steep = ThrowParams { speed: 25.0, elevation: Angle::from_degrees(80.0), ..ThrowParams::default() };
        let mut simulation = simulation(&dart(), steep);
        let landing = (0..20_000).find_map(|_| simulation.step()).expect("the throw reaches the ceiling");
        assert_eq!(landing.obstacle, Obstacle::Ceiling);
        assert!((landing.point.y - Hall::default().height).abs() < 1e-9);
        assert!(landing.time <= simulation.time() && landing.time > simulation.time() - PHYSICS_DT);
        assert_eq!(landing.distance, landing.point.x);
        let (state, time) = (*simulation.state(), simulation.time());
        assert_eq!(simulation.step(), Some(landing));
        assert_eq!((*simulation.state(), simulation.time()), (state, time));
    }

    #[test]
    fn the_release_sets_angle_of_attack_and_sideslip_whatever_the_bank() {
        let offsets = |bank: f64| ThrowParams {
            speed: 10.0,
            elevation: Angle::from_degrees(20.0),
            pitch_offset: Angle::from_degrees(5.0),
            bank: Angle::from_degrees(bank),
            yaw_offset: Angle::from_degrees(10.0),
            ..ThrowParams::default()
        };
        for bank in [0.0, 30.0, -75.0, 180.0] {
            let state = offsets(bank).release();
            assert!((state.velocity.angle_between(DVec3::X) - 20f64.to_radians()).abs() < 1e-12);
            assert_eq!(state.position, DVec3::new(0.0, 1.8, 0.0));
            // The velocity of the plane through the air, body frame.
            let v = state.orientation.inverse() * state.velocity;
            // Angle of attack: the plane moves toward its own underside.
            let angle_of_attack = (-v.y).atan2(v.x);
            // Sideslip: positive if the plane moves toward its right wing.
            // With the nose to the right of the velocity it moves to its left.
            let sideslip = (v.z / v.length()).asin();
            assert!((angle_of_attack - 5f64.to_radians()).abs() < 1e-12, "bank {bank}: {angle_of_attack}");
            assert!((sideslip + 10f64.to_radians()).abs() < 1e-12, "bank {bank}: {sideslip}");
        }
    }

    #[test]
    fn the_heading_turns_the_whole_throw_about_the_vertical_axis() {
        let throw = ThrowParams {
            speed: 10.0,
            elevation: Angle::from_degrees(20.0),
            bank: Angle::from_degrees(15.0),
            yaw_offset: Angle::from_degrees(3.0),
            spin: DVec3::new(1.0, -2.0, 0.5),
            release_height: 500.0,
            ..ThrowParams::default()
        };
        let hall = Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 5_000.0 };
        let open_air = Environment { hall, ..Environment::default() };
        let fly = |heading: f64| {
            let throw = ThrowParams { heading: Angle::from_degrees(heading), ..throw };
            let simulation =
                Simulation::new(FlightModel::new(&dart()).unwrap(), throw, open_air, AeroParams::default()).unwrap();
            (throw.release(), fly_for(simulation, PHYSICS_DT, 1.5))
        };
        let (straight_release, straight) = fly(0.0);
        assert!(straight_release.velocity.z == 0.0);
        // A positive heading points to the right, toward `+Z`.
        assert!(
            (fly(90.0).0.velocity.normalize() - DVec3::new(0.0, 20f64.to_radians().sin(), 20f64.to_radians().cos()))
                .length()
                < 1e-12
        );
        for heading in [35.0, -120.0, 180.0] {
            let turn = DQuat::from_rotation_y(-f64::to_radians(heading));
            let turned = |state: &RigidState| RigidState {
                position: turn * state.position,
                velocity: turn * state.velocity,
                orientation: turn * state.orientation,
                angular_velocity: state.angular_velocity,
            };
            for (name, (expected, state)) in [
                ("release", (turned(&straight_release), fly(heading).0)),
                ("after 1.5 s", (turned(&straight), fly(heading).1)),
            ] {
                let difference = (state.position - expected.position).length()
                    + (state.velocity - expected.velocity).length()
                    + (state.orientation * expected.orientation.inverse()).xyz().length()
                    + (state.angular_velocity - expected.angular_velocity).length();
                eprintln!("heading {heading}°, {name}: differs from the turned straight throw by {difference:.1e}");
                assert!(difference < 1e-9, "heading {heading}°, {name}");
            }
        }
    }

    #[test]
    fn bank_rolls_the_plane_to_the_right_about_the_velocity() {
        let banked = |bank: f64| ThrowParams {
            elevation: Angle::from_degrees(20.0),
            pitch_offset: Angle::ZERO,
            bank: Angle::from_degrees(bank),
            ..ThrowParams::default()
        };
        let state = banked(30.0).release();
        let right_wing = state.orientation * DVec3::Z;
        let velocity = state.velocity.normalize();
        // The wing stays square to the velocity and turns away from the
        // horizontal by the bank angle, the right tip down.
        assert!(right_wing.dot(velocity).abs() < 1e-12);
        assert!((right_wing.angle_between(DVec3::Z) - 30f64.to_radians()).abs() < 1e-12);
        assert!(right_wing.y < 0.0);
        let level = banked(0.0).release();
        assert!((level.orientation * DVec3::Z).distance(DVec3::Z) < 1e-12);
    }

    #[test]
    fn numbers_that_are_not_finite_or_out_of_range_are_rejected() {
        let model = FlightModel::new(&dart()).unwrap();
        let start = |throw: ThrowParams, environment: Environment, params: AeroParams| {
            Simulation::new(model.clone(), throw, environment, params).map(|_| ())
        };
        let (throw, environment, params) = (ThrowParams::default(), Environment::default(), AeroParams::default());
        assert_eq!(start(throw, environment, params), Ok(()));
        let rejected = |result: Result<(), SimulationError>, expected: Quantity| match result {
            Err(SimulationError::OutOfRange { quantity, .. }) => assert_eq!(quantity, expected),
            other => panic!("expected {expected:?} out of range, got {other:?}"),
        };
        rejected(start(ThrowParams { speed: f64::NAN, ..throw }, environment, params), Quantity::Speed);
        rejected(start(ThrowParams { speed: -1.0, ..throw }, environment, params), Quantity::Speed);
        rejected(start(ThrowParams { speed: f64::INFINITY, ..throw }, environment, params), Quantity::Speed);
        let nan_bank = ThrowParams { bank: Angle::from_radians(f64::NAN), ..throw };
        rejected(start(nan_bank, environment, params), Quantity::Bank);
        let nan_heading = ThrowParams { heading: Angle::from_radians(f64::INFINITY), ..throw };
        rejected(start(nan_heading, environment, params), Quantity::Heading);
        let nan_spin = ThrowParams { spin: DVec3::new(0.0, f64::NAN, 0.0), ..throw };
        rejected(start(nan_spin, environment, params), Quantity::Spin);
        let nan_height = ThrowParams { release_height: f64::NAN, ..throw };
        rejected(start(nan_height, environment, params), Quantity::ReleaseHeight);
        rejected(start(throw, Environment { air_density: -1.0, ..environment }, params), Quantity::AirDensity);
        let no_viscosity = Environment { kinematic_viscosity: 0.0, ..environment };
        rejected(start(throw, no_viscosity, params), Quantity::KinematicViscosity);
        let no_room = Hall { throw_line: 0.0, ..Hall::default() };
        rejected(start(throw, Environment { hall: no_room, ..environment }, params), Quantity::ThrowLine);
        rejected(start(throw, environment, AeroParams { stall_width: Angle::ZERO, ..params }), Quantity::StallWidth);
        for max_time in [f64::NAN, f64::INFINITY, -1.0] {
            let result = simulate(model.clone(), throw, environment, params, max_time).map(|_| ());
            rejected(result, Quantity::MaxTime);
        }
    }

    #[test]
    fn a_plane_that_does_not_start_inside_the_hall_is_rejected() {
        let model = FlightModel::new(&dart()).unwrap();
        let start = |throw: ThrowParams, hall: Hall| {
            let environment = Environment { hall, ..Environment::default() };
            Simulation::new(model.clone(), throw, environment, AeroParams::default()).map(|_| ())
        };
        let outside = |result: Result<(), SimulationError>, expected: Obstacle| match result {
            Err(SimulationError::StartsOutsideHall { obstacle, depth }) => {
                assert_eq!(obstacle, expected);
                assert!(depth >= 0.0);
            }
            other => panic!("expected a start beyond {expected:?}, got {other:?}"),
        };
        let throw = ThrowParams::default();
        outside(start(ThrowParams { release_height: -1.0, ..throw }, Hall::default()), Obstacle::Floor);
        // The centre of mass is above the floor, but the keel is not.
        outside(start(ThrowParams { release_height: 0.01, ..throw }, Hall::default()), Obstacle::Floor);
        outside(start(ThrowParams { release_height: 20.0, ..throw }, Hall::default()), Obstacle::Ceiling);
        // The tail of the dart reaches 16 cm behind the centre of mass.
        outside(start(throw, Hall { throw_line: 0.1, ..Hall::default() }), Obstacle::Wall);
        assert_eq!(start(throw, Hall { throw_line: 0.5, ..Hall::default() }), Ok(()));
    }

    #[test]
    fn the_throw_line_sets_where_the_walls_stand() {
        let hall = Hall { length: 10.0, width: 4.0, height: 3.0, throw_line: 1.5 };
        let walls = boundaries(&hall);
        let inside = |p: DVec3| walls.iter().all(|wall| wall.depth(p) < 0.0);
        assert!(inside(DVec3::new(-1.49, 1.0, 0.0)) && !inside(DVec3::new(-1.51, 1.0, 0.0)));
        assert!(inside(DVec3::new(8.49, 1.0, 0.0)) && !inside(DVec3::new(8.51, 1.0, 0.0)));
        assert!(inside(DVec3::new(0.0, 1.0, 1.99)) && !inside(DVec3::new(0.0, 1.0, -2.01)));
    }
}
