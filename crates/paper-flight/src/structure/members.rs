//! The members of a plane that bend, and how they fare under a load: as a
//! state, a bend, a limit and a verdict.

use paper_geom::{Angle, DVec3};
use serde::Serialize;

use super::condition::FlightCondition;

#[cfg(doc)]
use super::{Part, Structure};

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

    pub(super) fn scaled(&self, factor: f64) -> Bend {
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
