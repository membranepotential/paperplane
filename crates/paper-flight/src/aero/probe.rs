//! Experiment E4 (`docs/flight/next-model.md`): the moment of the air on the
//! plane as Andersen, Pesavento and Wang (2005) write it, in place of the
//! model's own. Test code only: the program is built without this file, and
//! the three places that ask it (`strip_load`, `Simulation::motion_rate`,
//! `Steady::load_turning`) do so under `#[cfg(test)]`.
//!
//! The model's own moment comes from where each strip's force acts: the
//! lattice's lift near the quarter chord, moved back toward the stall, and
//! the separated force up to 0.2 chords ahead of mid-chord; in separated
//! flow the turning drag brakes a spin. The torque equation of the paper
//! "Analysis of transitions between fluttering, tumbling and steady descent
//! of falling cards" (their eq. 3.3) has none of these:
//!
//! `(I + I_a) θ̈ = (m11 − m22) v_x' v_y' − τ^ν`
//!
//! - no moment of the lift: every force acts at the centre;
//! - the moment of the ideal fluid, known as Munk's moment, `−v × p` with
//!   `p` the momentum of the air that moves with the plane, at full share;
//! - a torque that brakes the turning, their eq. 3.9:
//!   `τ^ν = π ρ a⁴ (μ1 U / a + μ2 |θ̇|) θ̇` per span, with `a` half the
//!   chord and `U = √((ρ_s/ρ_f − 1) g b)` the speed scale of a card of the
//!   half thickness `b`. `μ1 = μ2 = 0.2` are the paper's fit: it set them so
//!   that its equations flutter and tumble with the right time scale. They
//!   are not measured.
//!
//! One switch for the whole test process, read once from the environment
//! variable `E4_MOMENT`, so that the flights, the trim and the bending
//! flight all see the same moment and no test changes it under another:
//!
//! | `E4_MOMENT` | the moment |
//! |---|---|
//! | unset or empty | the program's |
//! | `paper` | the paper's: the three parts above |
//! | `centred`, `munk`, `paper-damping`, joined by commas | the parts singly |
//!
//! The flights that use it are in `sim/probe.rs`.
//!
//! A second switch of the same kind, [`Terms`], takes single terms out of
//! the model for the probe of the thrown sheet.

use std::f64::consts::PI;
use std::sync::OnceLock;

use paper_geom::DVec3;

use super::{Flow, StripLoad, lattice_weights};
use crate::FlightModel;
use crate::lattice::Strip;
use crate::linalg::apply;

/// The two constants of the paper's braking torque (their `μ1`, `μ2`, set
/// in their section 5.2): the paper's fit, not a measurement.
const MU: (f64, f64) = (0.2, 0.2);

/// Which moment the air puts on the plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    /// Every strip's force acts at the middle of its chord.
    pub centred: bool,
    /// Munk's moment `−v × p` acts at full share.
    pub munk: bool,
    /// The paper's braking torque takes the place of the model's turning
    /// drag.
    pub paper_damping: bool,
}

impl Moment {
    const PROGRAM: Moment = Moment { centred: false, munk: false, paper_damping: false };

    /// The moment that `names` asks for: a list joined by commas.
    fn named(names: &str) -> Moment {
        names.split(',').map(str::trim).filter(|name| !name.is_empty()).fold(Moment::PROGRAM, |moment, name| match name
        {
            "program" => moment,
            "paper" => Moment { centred: true, munk: true, paper_damping: true },
            "centred" => Moment { centred: true, ..moment },
            "munk" => Moment { munk: true, ..moment },
            "paper-damping" => Moment { paper_damping: true, ..moment },
            other => panic!("E4_MOMENT: no moment is called {other:?}"),
        })
    }

    /// In words, for the head of a table.
    pub(crate) fn label(self) -> String {
        if self == Moment::PROGRAM {
            return "the program's moment".to_owned();
        }
        let parts = [
            (self.centred, "every force at mid-chord"),
            (self.munk, "Munk's moment at full share"),
            (self.paper_damping, "the paper's braking torque (mu1 = mu2 = 0.2) for the turning drag"),
        ];
        let named: Vec<&str> = parts.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
        named.join(", ")
    }

    /// The loads of a strip with every force at the middle of its chord, if
    /// this moment asks for that: the attached load, the first moment of
    /// the other normal force, and the turning drag, as `strip_load` holds
    /// them before it sums them. The forces stay as they are.
    pub(super) fn at_mid_chord(
        self,
        strip: &Strip,
        attached: StripLoad,
        normal_force: f64,
        lever: DVec3,
        turning_drag: DVec3,
    ) -> (StripLoad, DVec3, DVec3) {
        let turning_drag = if self.paper_damping { DVec3::ZERO } else { turning_drag };
        if !self.centred {
            return (attached, lever, turning_drag);
        }
        let attached = StripLoad {
            torque: strip.centre.cross(attached.force),
            lever: strip.centre * attached.normal_force,
            ..attached
        };
        (attached, strip.centre * normal_force, turning_drag)
    }

    /// The torque on the whole plane that this moment adds, about the centre
    /// of mass, body frame, N·m: Munk's moment and the paper's braking
    /// torque. `None` if it adds neither. `gravity` is the weight per mass
    /// that the plane feels, m/s².
    pub(crate) fn plane_torque(self, model: &FlightModel, flow: &Flow, gravity: f64) -> Option<DVec3> {
        if !self.munk && !self.paper_damping {
            return None;
        }
        let mut torque = DVec3::ZERO;
        if self.munk {
            let (v, omega) = (-flow.air, flow.omega);
            let of_air = apply(&model.added_mass(), &[v.x, v.y, v.z, omega.x, omega.y, omega.z]);
            torque -= v.cross(DVec3::new(of_air[0], of_air[1], of_air[2]) * flow.density);
        }
        if self.paper_damping && flow.density > 0.0 {
            // The paper's speed scale for a flat card is
            // `U² = (ρ_s/ρ_f − 1) g b`. With the card's weight in the fluid
            // per area, `(ρ_s − ρ_f) 2b g`, that is `U² = weight / (2 ρ_f
            // area)`, which also has a value for a folded plane: its area is
            // taken as the sum of its surfaces.
            let area: f64 = model.surfaces().iter().map(|surface| surface.area()).sum();
            let scale = (model.mass() * gravity / (2.0 * flow.density * area)).sqrt();
            let weights = lattice_weights(flow.air);
            for (lattice, weight) in model.lattices().iter().zip(weights).filter(|(_, weight)| *weight > 0.0) {
                for strip in &lattice.strips {
                    let span_axis = strip.normal.cross(strip.upstream);
                    let turning = flow.omega.dot(span_axis);
                    let half = 0.5 * strip.chord;
                    let braking =
                        PI * flow.density * strip.width * half.powi(3) * (MU.0 * scale + MU.1 * half * turning.abs());
                    torque -= span_axis * (weight * strip.share * braking * turning);
                }
            }
        }
        Some(torque)
    }
}

/// The moment of this test process: `E4_MOMENT`, read once.
pub(crate) fn moment() -> Moment {
    static MOMENT: OnceLock<Moment> = OnceLock::new();
    *MOMENT.get_or_init(|| Moment::named(&std::env::var("E4_MOMENT").unwrap_or_default()))
}

/// The terms of the model that the probe of the thrown sheet can leave out
/// (`flex/probe/thrown_sheet.rs`, `docs/flight/blank-sheet.md`): each is in
/// the model while its field is true. Test code only, like [`Moment`]: one
/// switch for the whole test process, the environment variable
/// `SHEET_TERMS`, read once.
///
/// | `SHEET_TERMS` | what the flight lacks |
/// |---|---|
/// | unset or empty | nothing: the program |
/// | `no-lattice-turning` | the lattice sees the air of a sheet that does not turn, so attached flow neither damps nor drives a turn |
/// | `no-turning-force` | the force of the turning air (D103) |
/// | `no-guard` | the guard on the power of the air loads: on the strips of a stiff flight and on the force of D103. The strips of a bending flight keep theirs (`flex/air.rs`) |
///
/// Several names are joined by commas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Terms {
    pub lattice_turning: bool,
    pub turning_force: bool,
    pub guard: bool,
}

impl Terms {
    const PROGRAM: Terms = Terms { lattice_turning: true, turning_force: true, guard: true };

    /// The terms that are left once those of `names` are taken out.
    fn without(names: &str) -> Terms {
        names.split(',').map(str::trim).filter(|name| !name.is_empty()).fold(Terms::PROGRAM, |terms, name| match name {
            "no-lattice-turning" => Terms { lattice_turning: false, ..terms },
            "no-turning-force" => Terms { turning_force: false, ..terms },
            "no-guard" => Terms { guard: false, ..terms },
            other => panic!("SHEET_TERMS: no term is called {other:?}"),
        })
    }

    /// In words, for the head of a table.
    pub(crate) fn label(self) -> String {
        let parts = [
            (self.lattice_turning, "the lattice's answer to turning"),
            (self.turning_force, "the force of the turning air"),
            (self.guard, "the guard on the power of the air loads"),
        ];
        let left_out: Vec<&str> = parts.iter().filter(|(kept, _)| !kept).map(|(_, name)| *name).collect();
        if left_out.is_empty() { "the program".to_owned() } else { format!("without {}", left_out.join(", ")) }
    }
}

/// The terms of this test process: `SHEET_TERMS`, read once.
pub(crate) fn terms() -> Terms {
    static TERMS: OnceLock<Terms> = OnceLock::new();
    *TERMS.get_or_init(|| Terms::without(&std::env::var("SHEET_TERMS").unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_choose_the_parts() {
        assert_eq!(Moment::named(""), Moment::PROGRAM);
        assert_eq!(Moment::named("program"), Moment::PROGRAM);
        let paper = Moment { centred: true, munk: true, paper_damping: true };
        assert_eq!(Moment::named("paper"), paper);
        assert_eq!(Moment::named("centred, munk,paper-damping"), paper);
        assert_eq!(Moment::named("centred"), Moment { centred: true, ..Moment::PROGRAM });
    }

    #[test]
    fn the_names_take_terms_out() {
        assert_eq!(Terms::without(""), Terms::PROGRAM);
        assert_eq!(Terms::PROGRAM.label(), "the program");
        let bare = Terms::without("no-lattice-turning, no-turning-force,no-guard");
        assert_eq!(bare, Terms { lattice_turning: false, turning_force: false, guard: false });
        assert_eq!(Terms::without("no-guard"), Terms { guard: false, ..Terms::PROGRAM });
        assert_eq!(Terms::without("no-guard").label(), "without the guard on the power of the air loads");
    }
}
