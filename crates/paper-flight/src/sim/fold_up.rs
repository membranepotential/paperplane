//! Folding up in the air: a member of the plane that is bent beyond what
//! it holds for long enough gives way, and the flight ends (D21, D49).

use paper_geom::DVec3;
use serde::Serialize;

use crate::PHYSICS_DT;
use crate::structure::Member;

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
    /// [`Structure::parts`](crate::structure::Structure::parts).
    pub member: Member,
    /// The air force on the whole plane at that moment divided by its
    /// weight. Infinite without gravity.
    pub load_factor: f64,
}

/// A moment from which the stiffness check found that a member folds up
/// under the load of the moment ([`MemberState::FoldsUp`](crate::structure::MemberState::FoldsUp)), but not yet for
/// [`FOLD_TIME`]: the plane was loaded beyond what it holds, and the load
/// passed before the paper gave way. One record per stretch of such checks;
/// the flight goes on. A member that the check cannot decide
/// ([`MemberState::Undecided`](crate::structure::MemberState::Undecided)) is no strain: that the check does not know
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

/// Since when each member of a plane has been beyond what it holds without
/// a break, and the strains so far: the clock of folding up that the
/// stiffness check (D21) and the bending flight (D49) share. A member is
/// named by its index in the plane's order of members.
#[derive(Debug, Clone)]
pub(super) struct FoldWatch {
    since: Vec<Option<f64>>,
    strains: Vec<Strain>,
}

impl FoldWatch {
    pub(super) fn new(members: usize) -> FoldWatch {
        FoldWatch { since: vec![None; members], strains: Vec::new() }
    }

    /// Notes at `time` which members are beyond what they hold, one entry
    /// per member. When a member goes beyond after a look at which none
    /// was, a strain begins: `strain`, given the members that are beyond,
    /// names the member and the load factor of that moment. Returns the members that have now been beyond for
    /// [`FOLD_TIME`] without a break, in their order.
    pub(super) fn look(
        &mut self,
        time: f64,
        beyond: impl IntoIterator<Item = bool>,
        strain: impl FnOnce(&mut dyn Iterator<Item = usize>) -> Option<(Member, f64)>,
    ) -> impl Iterator<Item = usize> + '_ {
        let was_beyond = self.since.iter().any(Option::is_some);
        for (since, beyond) in self.since.iter_mut().zip(beyond) {
            *since = if beyond { Some(since.unwrap_or(time)) } else { None };
        }
        if !was_beyond
            && self.since.iter().any(Option::is_some)
            && let Some((member, load_factor)) = strain(&mut beyond_now(&self.since))
        {
            self.strains.push(Strain { time, member, load_factor });
        }
        // Half a step of tolerance: the time is a sum of steps.
        let folded = move |since: &Option<f64>| since.is_some_and(|since| time - since >= FOLD_TIME - PHYSICS_DT / 2.0);
        self.since.iter().enumerate().filter(move |(_, since)| folded(since)).map(|(member, _)| member)
    }

    pub(super) fn strains(&self) -> &[Strain] {
        &self.strains
    }
}

/// The members that are beyond what they hold.
fn beyond_now(since: &[Option<f64>]) -> impl Iterator<Item = usize> + '_ {
    since.iter().enumerate().filter(|(_, since)| since.is_some()).map(|(member, _)| member)
}

/// The air force on the whole plane divided by its weight. Infinite
/// without gravity.
pub(super) fn load_factor(force: DVec3, weight: f64) -> f64 {
    if weight > 0.0 { force.length() / weight } else { f64::INFINITY }
}
