//! The bending part of a flexible flight (D46, D49): the shape coordinates,
//! their equations, the held change of the air load (D48), and folding up.
//! The step itself, with the rigid body, is in `sim.rs`.

use std::sync::Arc;

use super::air::{Bend, Held, Load, Work, bent_load, bent_strip_loads, renew};
use super::modes::symmetric_eigen;
use super::{FLEX_AIR_EVERY, FOLD_LIMIT, FlexModel, ReleaseShape, Shape};
use crate::aero::{Flow, StripLoad};
use crate::structure::Member;
use crate::{FOLD_TIME, PHYSICS_DT};

/// The damping ratio of the paper's own swing, `ζ` of D46 and D47: half the
/// loss factor of 0.05 to 0.06 that sheets of pine fibre show at 100 Hz
/// (Czibula et al. 2020, read second hand, unverified, and not measured on
/// copy paper). It matters little: the air damps the first mode of the
/// classic dart 15 times as much in its glide.
const PAPER_DAMPING: f64 = 0.03;

/// The shape at release balances the air load once no shape coordinate
/// changes by more than this in a round, metres (D61): a micrometre, against
/// sizes of millimetres.
const BALANCED: f64 = 1e-6;

/// The search for the shape at release gives up after this many rounds and
/// releases the plane in its stiff shape (D61). Each round moves the shape a
/// share [`BALANCE_STEP`] of the way to the answer of the modes to the air
/// load of the shape before; the dart settles in 20 to 40 rounds.
const BALANCE_ROUNDS: usize = 200;

/// See [`BALANCE_ROUNDS`]. A full step overshoots where the air load
/// changes fast with the shape; with 0.3 the release of 95 of 96 throws of
/// the presets settles (5 to 30 m/s; not `the_basic` at 30 m/s, 3° off).
const BALANCE_STEP: f64 = 0.3;

/// The bending of a flexible flight in progress.
#[derive(Debug, Clone)]
pub(crate) struct Flexing {
    model: Arc<FlexModel>,
    /// `(m_k δ_kl + ρ a_kl)⁻¹`: the inverse of the masses of the modes with
    /// the air that moves with them, in the air of the flight, 1/kg,
    /// row-major (D46).
    inverse_mass: Vec<f64>,
    shape: Shape,
    /// Whether the flight started in the balance of D61.
    release: ReleaseShape,
    /// The change of the air load by the bending (D48).
    held: Held,
    /// Steps until the held change is renewed.
    renewal_in: u32,
    /// Per part of the structure: since when it has turned further than
    /// [`FOLD_LIMIT`] without a break, seconds.
    beyond_since: Vec<Option<f64>>,
}

impl Flexing {
    /// The bending at release (D61): the hand lets go of paper that the air
    /// has already bent, so the flight starts at rest in the shape in which
    /// the modes balance the air load of the release `flow`
    /// ([`balance`]); in the stiff shape if there is none. `model` has at
    /// least one shape coordinate.
    pub fn new(model: Arc<FlexModel>, flow: &Flow) -> Flexing {
        let n = model.coordinates();
        debug_assert!(n > 0, "a plane without shape coordinates flies stiff");
        let mut mass: Vec<f64> = model.air_mass().iter().map(|a| a * flow.density).collect();
        for (k, mode) in model.modes().iter().enumerate() {
            mass[k * n + k] += mode.mass;
        }
        // Symmetric and positive: the modal masses are, and the air adds a
        // sum of squares.
        let (values, vectors) = symmetric_eigen(&mass, n);
        let inverse_mass = (0..n * n)
            .map(|entry| {
                let (i, j) = (entry / n, entry % n);
                (0..n).map(|k| vectors[i * n + k] * vectors[j * n + k] / values[k]).sum()
            })
            .collect();
        let (sizes, release) = match balance(&model, flow) {
            Some(sizes) => (sizes, ReleaseShape::Balanced),
            None => (vec![0.0; n], ReleaseShape::Unsettled),
        };
        Flexing {
            shape: Shape::new(sizes, vec![0.0; n]),
            release,
            beyond_since: vec![None; model.structure().parts().len()],
            model,
            inverse_mass,
            held: Held::NONE,
            renewal_in: 0,
        }
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    pub fn model(&self) -> &FlexModel {
        &self.model
    }

    pub fn release(&self) -> ReleaseShape {
        self.release
    }

    /// Whether a part has turned further than [`FOLD_LIMIT`] at the last
    /// call of [`Flexing::folded`].
    pub fn beyond_limit(&self) -> bool {
        self.beyond_since.iter().any(Option::is_some)
    }

    /// The part that has turned furthest beyond [`FOLD_LIMIT`] at the last
    /// call of [`Flexing::folded`], if any.
    pub fn furthest_beyond(&self) -> Option<Member> {
        let turns = self.model.part_turns(&self.shape);
        let beyond = (0..turns.len()).filter(|&part| self.beyond_since[part].is_some());
        beyond.max_by(|&a, &b| turns[a].length().total_cmp(&turns[b].length())).map(Member::Part)
    }

    pub fn set_shape(&mut self, sizes: Vec<f64>, rates: Vec<f64>) {
        self.shape = Shape::new(sizes, rates);
    }

    /// Renews the held change of the air load from the bending now and the
    /// flow at the start of the step, if it is due: at the first step and
    /// then every [`FLEX_AIR_EVERY`] steps (D48).
    pub fn renew_if_due(&mut self, flow: &Flow) {
        if self.renewal_in == 0 {
            let bend = Bend { sizes: self.shape.sizes(), rates: self.shape.rates() };
            self.held = renew(self.model.air(), flow, bend);
            self.renewal_in = FLEX_AIR_EVERY;
        }
        self.renewal_in -= 1;
    }

    /// The air load on the plane bent by `sizes` with the `rates`, with the
    /// work on each shape coordinate, and the share the guard kept.
    pub fn load(&self, flow: &Flow, sizes: &[f64], rates: &[f64]) -> (Load, f64) {
        bent_load(self.model.air(), flow, Bend { sizes, rates }, &self.held)
    }

    /// Calls `each` with the air load on every strip of the plane bent as it
    /// is now.
    pub fn strip_loads(&self, flow: &Flow, each: impl FnMut(StripLoad)) {
        let bend = Bend { sizes: self.shape.sizes(), rates: self.shape.rates() };
        bent_strip_loads(self.model.air(), flow, bend, &self.held, each);
    }

    /// The accelerations of the shape coordinates, m/s², under the work of
    /// the air `work` (D46):
    /// `Σ_l (m_k δ_kl + a_kl) q̈_l = Q_k − 2 ζ m_k ω_k q̇_k − m_k ω_k² q_k`.
    pub fn accelerations(&self, sizes: &[f64], rates: &[f64], work: &Work) -> Vec<f64> {
        self.accelerations_with(PAPER_DAMPING, sizes, rates, work)
    }

    fn accelerations_with(&self, damping: f64, sizes: &[f64], rates: &[f64], work: &Work) -> Vec<f64> {
        let n = sizes.len();
        let modes = self.model.modes();
        let forces: Vec<f64> = (0..n)
            .map(|k| {
                let (mass, squared) = (modes[k].mass, modes[k].stiffness);
                work[k] - 2.0 * damping * mass * squared.sqrt() * rates[k] - mass * squared * sizes[k]
            })
            .collect();
        (0..n).map(|k| (0..n).map(|l| self.inverse_mass[k * n + l] * forces[l]).sum()).collect()
    }

    /// Whether a part has now turned further than [`FOLD_LIMIT`] against the
    /// paper across its fold line for [`FOLD_TIME`] without a break (D49),
    /// at `time` seconds after release. Of several, the part that turned
    /// furthest.
    pub fn folded(&mut self, time: f64) -> Option<Member> {
        let turns: Vec<f64> = self.model.part_turns(&self.shape).iter().map(|turn| turn.length()).collect();
        for (since, turn) in self.beyond_since.iter_mut().zip(&turns) {
            *since = if *turn > FOLD_LIMIT.radians() { Some(since.unwrap_or(time)) } else { None };
        }
        // Half a step of tolerance: the time is a sum of steps.
        let folded = |since: &Option<f64>| since.is_some_and(|since| time - since >= FOLD_TIME - PHYSICS_DT / 2.0);
        (0..turns.len())
            .filter(|&part| folded(&self.beyond_since[part]))
            .max_by(|&a, &b| turns[a].total_cmp(&turns[b]))
            .map(Member::Part)
    }
}

/// The sizes of the shape coordinates at which the modes of `model` balance
/// the air of `flow` on the plane held in it, at rest: `m_k ω_k² q_k =
/// Q_k(q)` (D61). `Q_k(q)` is the air load of the bent plane, with the
/// change by the bending solved anew for each shape, so a wing that turns up
/// carries less. `None` if the rounds do not settle.
pub(super) fn balance(model: &FlexModel, flow: &Flow) -> Option<Vec<f64>> {
    let n = model.coordinates();
    let rates = vec![0.0; n];
    let mut sizes = vec![0.0; n];
    for _ in 0..BALANCE_ROUNDS {
        let bend = Bend { sizes: &sizes, rates: &rates };
        let (load, _) = bent_load(model.air(), flow, bend, &renew(model.air(), flow, bend));
        let answer = model.modes().iter().zip(load.work).map(|(mode, work)| work / (mode.mass * mode.stiffness));
        let steps: Vec<f64> = answer.zip(&sizes).map(|(target, size)| target - size).collect();
        if !steps.iter().all(|step| step.is_finite()) {
            return None;
        }
        sizes.iter_mut().zip(&steps).for_each(|(size, step)| *size += BALANCE_STEP * step);
        if steps.iter().all(|step| step.abs() <= BALANCED) {
            return Some(sizes);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlightModel;
    use crate::flex::Layers;
    use crate::flex::checks::preset;
    use crate::structure::{StiffnessParams, Structure};

    pub(crate) fn dart(layers: Layers) -> FlexModel {
        let plane = preset("classic_dart");
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
        FlexModel::new(&plane, structure, layers).unwrap()
    }

    /// A throw of the table "Hard throws, flown" of the design page: from
    /// 1.8 m, 10° upward, the nose 5° above the path.
    struct HardThrow {
        distance: f64,
        top: f64,
        /// The largest turn of a wing (the parts of the dart that reach
        /// furthest from their fold lines), degrees.
        wing: f64,
    }

    fn hard_throw(flex: Arc<FlexModel>, speed: f64) -> HardThrow {
        use crate::{AeroParams, Ending, Environment, Simulation, ThrowParams};
        use paper_geom::Angle;
        let throw = ThrowParams {
            speed,
            elevation: Angle::from_degrees(10.0),
            pitch_offset: Angle::from_degrees(5.0),
            release_height: 1.8,
            ..ThrowParams::default()
        };
        let parts = flex.structure().parts();
        let longest = parts.iter().map(|p| p.length()).fold(0.0, f64::max);
        let wings: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].length() == longest).collect();
        let mut simulation =
            Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
        let (mut top, mut wing) = (0.0_f64, 0.0_f64);
        let ending = loop {
            top = top.max(simulation.state().position.y);
            let turns = flex.part_turns(simulation.shape().expect("a flexible flight"));
            wing = wings.iter().map(|&i| turns[i].length()).fold(wing, f64::max);
            if let Some(ending) = simulation.advance() {
                break ending;
            }
        };
        let distance = match ending {
            Ending::Landed(landing) => landing.distance,
            Ending::FoldedUp(fold_up) => fold_up.position.x,
        };
        HardThrow { distance, top, wing: wing.to_degrees() }
    }

    /// "One mode against eight" (FX3, D60): the first mode alone turns the
    /// wings in the hard throws of the design page about as far as all
    /// modes, within 15 %, and the two fly as far as each other within
    /// 10 % up to 25 m/s. Before D60 the modes of the trailing edges raised
    /// the lift as they bent, and all modes turned the wings twice as far
    /// as one (55° against 24° at 20 m/s). The prototype's one-coordinate
    /// flights are printed beside them; since D60 and D61 the build's wing
    /// turn lies within a third of theirs at every speed.
    #[test]
    fn one_mode_turns_the_wings_as_all_modes_do() {
        // Speed, m/s, and the prototype's largest wing turn, degrees
        // (`flexible-plane.md`, "Hard throws, flown", loose).
        const PROTOTYPE: [(f64, f64); 6] =
            [(7.0, 6.2), (10.0, 8.7), (15.0, 13.3), (20.0, 19.5), (25.0, 27.1), (30.0, 35.1)];
        let all = Arc::new(dart(Layers::Loose));
        let one = Arc::new(all.first_modes(1));
        for (speed, prototype) in PROTOTYPE {
            let flown = hard_throw(one.clone(), speed);
            let with_all = hard_throw(all.clone(), speed);
            println!(
                "{speed} m/s: one mode {:.1} m, top {:.1} m, wing {:.1}° (prototype {prototype}°); {} modes {:.1} m, top {:.1} m, wing {:.1}°",
                flown.distance,
                flown.top,
                flown.wing,
                all.coordinates(),
                with_all.distance,
                with_all.top,
                with_all.wing
            );
            assert!((flown.wing / with_all.wing - 1.0).abs() < 0.15, "{speed} m/s");
            if speed <= 25.0 {
                assert!((flown.distance / with_all.distance - 1.0).abs() < 0.10, "{speed} m/s");
            }
        }
    }

    /// The air damps every mode of the dart in a throw at 15 m/s with the
    /// nose 5° above the path: the push of the air on a mode falls as its
    /// rate grows (`∂Q_k/∂q̇_k < 0`). The finer coupling tried before, each
    /// vortex moving with its panel, failed here for the mode at 42 Hz (see
    /// `air.rs`).
    #[test]
    fn the_air_damps_every_mode_of_the_dart() {
        let flex = Arc::new(dart(Layers::Loose));
        let n = flex.coordinates();
        let params = crate::AeroParams::default();
        let alpha = 5_f64.to_radians();
        let flow = Flow {
            air: paper_geom::DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * 15.0,
            omega: paper_geom::DVec3::ZERO,
            density: 1.225,
            viscosity: 1.4607e-5,
            params: &params,
        };
        let mut flexing = Flexing::new(flex.clone(), &flow);
        let mut push = |rates: Vec<f64>| -> Work {
            flexing.set_shape(vec![0.0; n], rates);
            flexing.renewal_in = 0;
            flexing.renew_if_due(&flow);
            let shape = flexing.shape().clone();
            flexing.load(&flow, shape.sizes(), shape.rates()).0.work
        };
        let still = push(vec![0.0; n]);
        // A rate of 1 cm/s, small against the air.
        let rate = 0.01;
        for k in 0..n {
            let mut rates = vec![0.0; n];
            rates[k] = rate;
            let damping = (push(rates)[k] - still[k]) / rate;
            println!("mode {k}: ∂Q/∂q̇ {damping:+.2e} N·s/m");
            assert!(damping < 0.0, "mode {k}");
        }
    }

    /// Bending relieves the load (D60): the dart held at
    /// 5° in air of 20 m/s and bent until its modes balance the air
    /// carries less air force than in its stiff shape, and its wings turn
    /// with all modes about as far as with the first mode alone. When the
    /// strips also pitched with the paper that bends along their chord, a
    /// trailing edge turned down raised the lift: the load grew from 8.09 to
    /// 8.18 times the weight, and the wings turned 32° against 17°.
    #[test]
    fn bending_relieves_the_load_of_the_held_dart() {
        let all = dart(Layers::Loose);
        let one = all.first_modes(1);
        let params = crate::AeroParams::default();
        let alpha = 5_f64.to_radians();
        let flow = Flow {
            air: paper_geom::DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * 20.0,
            omega: paper_geom::DVec3::ZERO,
            density: 1.225,
            viscosity: 1.4607e-5,
            params: &params,
        };
        let at_rest = bent_load(all.air(), &flow, Bend { sizes: &[0.0; 8], rates: &[0.0; 8] }, &Held::NONE).0.force;
        let wing = |flex: &FlexModel, sizes: Vec<f64>| {
            let shape = Shape::new(sizes, vec![0.0; flex.coordinates()]);
            flex.part_turns(&shape).iter().map(|t| t.length().to_degrees()).fold(0.0, f64::max)
        };
        let sizes = balance(&all, &flow).expect("a balance with all modes");
        let first = balance(&one, &flow).expect("a balance with the first mode");
        let force = {
            let (sizes, rates) = (sizes.as_slice(), &[0.0; 8][..]);
            let bend = Bend { sizes, rates };
            bent_load(all.air(), &flow, bend, &renew(all.air(), &flow, bend)).0.force
        };
        let (with_all, with_first) = (wing(&all, sizes), wing(&one, first));
        println!(
            "load {:.3} of the stiff shape's; largest part turn {with_all:.1}° with all modes, {with_first:.1}° with the first",
            force.length() / at_rest.length()
        );
        assert!(force.length() < at_rest.length());
        assert!((with_all / with_first - 1.0).abs() < 0.15);
    }

    /// D46, "Checks": without air and without damping, a plucked mode keeps
    /// its energy over 1 s: never more than at the start, and at least
    /// 0.985 of it for a mode at 88 Hz. RK4 at 0.5 ms shrinks a free swing
    /// at 88 Hz by 0.6 % per second.
    #[test]
    fn a_plucked_mode_in_no_air_keeps_its_energy() {
        let model = Arc::new(dart(Layers::Loose));
        let params = crate::AeroParams::default();
        let no_air = Flow {
            air: paper_geom::DVec3::ZERO,
            omega: paper_geom::DVec3::ZERO,
            density: 0.0,
            viscosity: 1.4607e-5,
            params: &params,
        };
        let flexing = Flexing::new(model.clone(), &no_air);
        let n = model.coordinates();
        for k in 0..n {
            let mode = &model.modes()[k];
            let energy = |sizes: &[f64], rates: &[f64]| {
                // Kinetic energy with the mass matrix (no air: diagonal).
                0.5 * mode.mass * rates[k].powi(2) + 0.5 * mode.mass * mode.stiffness * sizes[k].powi(2)
            };
            let mut sizes = vec![0.0; n];
            let mut rates = vec![0.0; n];
            sizes[k] = 1e-3;
            let start = energy(&sizes, &rates);
            let mut highest: f64 = 0.0;
            for _ in 0..(1.0 / PHYSICS_DT).round() as usize {
                let rate = |s: &[f64], r: &[f64]| flexing.accelerations_with(0.0, s, r, &[0.0; 8]);
                // Classic RK4 on the shape coordinates alone.
                let h = PHYSICS_DT;
                let step = |s: &[f64], r: &[f64], ds: &[f64], dr: &[f64], f: f64| -> (Vec<f64>, Vec<f64>) {
                    (
                        s.iter().zip(ds).map(|(a, b)| a + b * f).collect(),
                        r.iter().zip(dr).map(|(a, b)| a + b * f).collect(),
                    )
                };
                let (k1s, k1r) = (rates.clone(), rate(&sizes, &rates));
                let (s2, r2) = step(&sizes, &rates, &k1s, &k1r, h / 2.0);
                let (k2s, k2r) = (r2.clone(), rate(&s2, &r2));
                let (s3, r3) = step(&sizes, &rates, &k2s, &k2r, h / 2.0);
                let (k3s, k3r) = (r3.clone(), rate(&s3, &r3));
                let (s4, r4) = step(&sizes, &rates, &k3s, &k3r, h);
                let (k4s, k4r) = (r4.clone(), rate(&s4, &r4));
                let sum = |a: &[f64], b: &[f64], c: &[f64], d: &[f64]| -> Vec<f64> {
                    (0..n).map(|i| a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]).collect()
                };
                (sizes, rates) =
                    step(&sizes, &rates, &sum(&k1s, &k2s, &k3s, &k4s), &sum(&k1r, &k2r, &k3r, &k4r), h / 6.0);
                highest = highest.max(energy(&sizes, &rates) / start);
            }
            let kept = energy(&sizes, &rates) / start;
            println!(
                "mode {k} at {:.1} Hz: keeps {kept:.5} of its energy over 1 s, highest {highest:.5}",
                mode.frequency()
            );
            assert!(highest <= 1.0 + 1e-12);
            // The bound of the doc at 88 Hz, scaled to this mode's frequency:
            // the loss of RK4 grows with the sixth power of `ω·dt`.
            let allowed = 1.0 - 0.015 * (mode.frequency() / 88.0).powi(6);
            assert!(kept >= allowed.min(0.9999), "mode {k}: {kept} < {allowed}");
        }
    }
}
