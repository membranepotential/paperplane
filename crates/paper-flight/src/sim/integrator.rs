//! The fixed-step integrator of D12: classic fourth-order Runge–Kutta on
//! the rigid body, and on the rigid body together with the shape
//! coordinates of a plane that bends (D46).

use paper_geom::{DQuat, DVec3};

use crate::RigidState;
use crate::aero::Kept;
use crate::flex::Coordinates;

/// Time derivative of a [`RigidState`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Rate {
    pub(super) velocity: DVec3,
    pub(super) acceleration: DVec3,
    pub(super) orientation: DQuat,
    pub(super) angular_acceleration: DVec3,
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
pub(super) trait Integrated: Sized {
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
#[derive(Debug, Clone, Copy)]
pub(super) struct Bent {
    pub(super) rigid: RigidState,
    pub(super) sizes: Coordinates,
    pub(super) rates: Coordinates,
}

/// Time derivative of a [`Bent`] state.
#[derive(Debug, Clone, Copy)]
pub(super) struct BentRate {
    pub(super) rigid: Rate,
    /// The rates of the sizes: the rates of the state, m/s.
    pub(super) sizes: Coordinates,
    /// The accelerations of the shape coordinates, m/s².
    pub(super) rates: Coordinates,
}

impl Integrated for Bent {
    type Rate = BentRate;

    fn advance(&self, rate: &BentRate, h: f64) -> Bent {
        let moved = |values: &Coordinates, rates: &Coordinates| {
            Coordinates::from_fn(values.len(), |k| values[k] + rates[k] * h)
        };
        Bent {
            rigid: self.rigid.advance(&rate.rigid, h),
            sizes: moved(&self.sizes, &rate.sizes),
            rates: moved(&self.rates, &rate.rates),
        }
    }

    fn weighted(rates: [(f64, BentRate); 4]) -> BentRate {
        let sum = |part: fn(&BentRate) -> &Coordinates| {
            let length = part(&rates[0].1).len();
            Coordinates::from_fn(length, |i| rates.iter().map(|(w, r)| w * part(r)[i]).sum())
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
/// (D12). `rate` gives the time derivative of a state and the shares of the
/// air loads that the guard on their power kept in it; the step returns the
/// smallest shares of its four evaluations beside the state.
pub(super) fn rk4_step<S: Integrated>(state: &S, h: f64, rate: impl Fn(&S) -> (S::Rate, Kept)) -> (S, Kept) {
    let (k1, kept1) = rate(state);
    let (k2, kept2) = rate(&state.advance(&k1, h / 2.0));
    let (k3, kept3) = rate(&state.advance(&k2, h / 2.0));
    let (k4, kept4) = rate(&state.advance(&k3, h));
    let sum = S::weighted([(1.0, k1), (2.0, k2), (2.0, k3), (1.0, k4)]);
    let kept = [kept1, kept2, kept3, kept4].into_iter().fold(Kept::ALL, Kept::min);
    (state.advance(&sum, h / 6.0).finished(), kept)
}
