//! The two papers of a throw, and the one place that chooses how a throw
//! of either flies (D68, D73). The throw screen and `paper-cli` both start
//! their flights here, so a throw flies the same in both.

use std::sync::Arc;

use super::{Simulation, SimulationError};
use crate::flex::FlexModel;
use crate::{AeroParams, Environment, FlightModel, ThrowParams};

/// How the paper of a thrown plane behaves in the air: the switch "Paper
/// bends" of the throw screen (D73). Both papers fold up by one rule, that
/// of the bending model (D68).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperMode {
    /// The plane flies as one rigid body.
    Stiff,
    /// The paper bends under the air load, and the air sees the bent plane
    /// (D46 to D49).
    Bending,
}

/// A plane as a throw of either paper needs it.
// A `Plane` is built once per throw and moved into the flight, so the size
// of the unbendable case costs nothing; a box would only burden callers.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Plane {
    /// A plane with a bending model. The model holds the plane's flight
    /// model, so there is no second one that could belong to another plane.
    Bendable(Arc<FlexModel>),
    /// A plane whose bending cannot be worked out: `Structure::new` or
    /// `FlexModel::new` refused it. It flies rigid with either paper and
    /// never folds up, because without the model nothing says when it would.
    Unbendable(FlightModel),
}

/// A throw at the moment of release, in the way its paper flies.
#[derive(Debug, Clone)]
pub enum PaperFlight {
    /// The plane flies as one rigid body. Stiff paper of a bendable plane
    /// flies [`Simulation::stiff_watched`]: its bending model watches for
    /// folding up (D68). Either paper of an unbendable plane flies
    /// [`Simulation::new`] and never folds up.
    Stiff(Simulation),
    /// Bending paper of a bendable plane: [`Simulation::flexible`], with
    /// the bending model that turns the flight's shape into a bent plane.
    Bending { simulation: Simulation, flex: Arc<FlexModel> },
}

impl PaperFlight {
    /// The throw `throw` of `plane` with `paper`. This is the one place
    /// that chooses how a throw flies (D68, D73): a bendable plane flies
    /// [`Simulation::stiff_watched`] with stiff paper and
    /// [`Simulation::flexible`] with bending paper; an unbendable one flies
    /// [`Simulation::new`] with either. Fails like `Simulation::new`.
    pub fn new(
        plane: Plane,
        paper: PaperMode,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<PaperFlight, SimulationError> {
        Ok(match (plane, paper) {
            (Plane::Bendable(flex), PaperMode::Stiff) => {
                PaperFlight::Stiff(Simulation::stiff_watched(flex, throw, environment, params)?)
            }
            (Plane::Bendable(flex), PaperMode::Bending) => {
                let simulation = Simulation::flexible(Arc::clone(&flex), throw, environment, params)?;
                PaperFlight::Bending { simulation, flex }
            }
            (Plane::Unbendable(model), PaperMode::Stiff | PaperMode::Bending) => {
                PaperFlight::Stiff(Simulation::new(model, throw, environment, params)?)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flex::Layers;
    use crate::flex::targets::{flex_of, preset};
    use crate::structure::StiffnessParams;
    use crate::{Ending, PHYSICS_DT, RigidState};
    use paper_geom::Angle;

    /// How a flight ended and where the plane was then, after at most 3 s.
    fn flown(mut simulation: Simulation) -> (Option<Ending>, RigidState) {
        for _ in 0..6000 {
            if simulation.advance().is_some() {
                break;
            }
        }
        (simulation.ending(), *simulation.state())
    }

    fn simulation(flight: PaperFlight) -> Simulation {
        match flight {
            PaperFlight::Stiff(simulation) | PaperFlight::Bending { simulation, .. } => simulation,
        }
    }

    /// Each pair of plane and paper flies the constructor of D68 and D73,
    /// bit for bit. The Basic, thrown at 15 m/s 3° off, folds up with
    /// either paper of its bending model and never without one.
    #[test]
    fn each_paper_flies_the_way_of_d68() {
        let plane = preset("the_basic");
        let flex = Arc::new(flex_of(&plane, StiffnessParams::default(), Layers::Loose));
        let model = flex.structure().model().clone();
        let throw = ThrowParams {
            speed: 15.0,
            elevation: Angle::from_degrees(10.0),
            yaw_offset: Angle::from_degrees(3.0),
            bank: Angle::from_degrees(3.0),
            ..ThrowParams::default()
        };
        let (environment, params) = (Environment::default(), AeroParams::default());
        let thrown = |plane: Plane, paper| PaperFlight::new(plane, paper, throw, environment, params).unwrap();

        let watched = thrown(Plane::Bendable(Arc::clone(&flex)), PaperMode::Stiff);
        assert!(matches!(watched, PaperFlight::Stiff(_)));
        let expected = flown(Simulation::stiff_watched(Arc::clone(&flex), throw, environment, params).unwrap());
        assert!(matches!(expected.0, Some(Ending::FoldedUp(_))), "{:?}", expected.0);
        assert_eq!(flown(simulation(watched)), expected);

        let bending = thrown(Plane::Bendable(Arc::clone(&flex)), PaperMode::Bending);
        let PaperFlight::Bending { simulation: bent, flex: held } = bending else { panic!("{bending:?}") };
        assert!(Arc::ptr_eq(&held, &flex));
        assert!(bent.shape().is_some());
        let expected = flown(Simulation::flexible(Arc::clone(&flex), throw, environment, params).unwrap());
        assert_eq!(flown(bent), expected);

        let expected = flown(Simulation::new(model.clone(), throw, environment, params).unwrap());
        assert!(matches!(expected.0, Some(Ending::Landed(_))), "{:?}", expected.0);
        for paper in [PaperMode::Stiff, PaperMode::Bending] {
            let rigid = thrown(Plane::Unbendable(model.clone()), paper);
            assert!(matches!(rigid, PaperFlight::Stiff(_)));
            assert_eq!(flown(simulation(rigid)), expected, "{paper:?}");
        }
    }

    /// A watched flight that folded up hands out its plane bent by the
    /// watched shape, which the throw screen draws; the flexible and the
    /// rigid flight have none.
    #[test]
    fn only_a_watched_flight_has_a_watched_plane() {
        let flex = Arc::new(flex_of(&preset("the_basic"), StiffnessParams::default(), Layers::Loose));
        let throw = ThrowParams { speed: 25.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let (environment, params) = (Environment::default(), AeroParams::default());
        let mut watched = Simulation::stiff_watched(Arc::clone(&flex), throw, environment, params).unwrap();
        while watched.advance().is_none() {}
        assert!(matches!(watched.ending(), Some(Ending::FoldedUp(_))), "{:?}", watched.ending());
        let folded = watched.watched_plane().expect("a watched flight");
        assert_eq!(folded, flex.bent(watched.watched_shape().expect("a watched flight")));
        assert_ne!(folded, flex.bent(&flex.at_rest()), "bent");
        let bending = Simulation::flexible(Arc::clone(&flex), throw, environment, params).unwrap();
        let rigid = Simulation::new(flex.structure().model().clone(), throw, environment, params).unwrap();
        assert!(bending.watched_plane().is_none() && rigid.watched_plane().is_none());
    }

    /// `simulate_paper` records the flight of `PaperFlight::new` to its end,
    /// with the strains, and the largest turn for bending paper only. A
    /// flight time out of range is refused first, as `simulate` refuses it.
    #[test]
    fn simulate_paper_records_the_flight_of_its_paper() {
        use crate::{Quantity, simulate_paper};
        let flex = Arc::new(flex_of(&preset("the_basic"), StiffnessParams::default(), Layers::Loose));
        let throw = ThrowParams { speed: 25.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let (environment, params) = (Environment::default(), AeroParams::default());
        for paper in [PaperMode::Stiff, PaperMode::Bending] {
            let plane = Plane::Bendable(Arc::clone(&flex));
            let (trajectory, most) = simulate_paper(plane.clone(), paper, throw, environment, params, 60.0).unwrap();
            let expected = simulation(PaperFlight::new(plane, paper, throw, environment, params).unwrap());
            let (ending, state) = flown(expected.clone());
            assert!(matches!(ending, Some(Ending::FoldedUp(_))), "{paper:?}: {ending:?}");
            assert_eq!((trajectory.ending, trajectory.samples.last()), (ending, Some(&state)), "{paper:?}");
            assert!(!trajectory.strains.is_empty(), "{paper:?}");
            assert_eq!(trajectory.samples.len() as f64 - 1.0, (ending.unwrap().time() / PHYSICS_DT).round());
            match paper {
                PaperMode::Stiff => assert_eq!(most, None),
                PaperMode::Bending => {
                    let at_fold = most.and_then(|most| most.at_fold());
                    assert!(at_fold.is_some_and(|turn| turn.degrees() > 45.0), "{most:?}");
                }
            }
        }
        let endless =
            simulate_paper(Plane::Bendable(flex), PaperMode::Stiff, throw, environment, params, f64::INFINITY);
        let refused = SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: f64::INFINITY };
        assert_eq!(endless.unwrap_err(), refused);
    }

    /// A throw that cannot start is refused as `Simulation::new` refuses
    /// it, whatever the paper.
    #[test]
    fn a_throw_out_of_range_is_refused_with_either_paper() {
        let flex = Arc::new(flex_of(&paper_fold::fixtures::dart(), StiffnessParams::default(), Layers::Loose));
        let throw = ThrowParams { speed: 80.0, ..ThrowParams::default() };
        let (environment, params) = (Environment::default(), AeroParams::default());
        let expected = Simulation::new(flex.structure().model().clone(), throw, environment, params).unwrap_err();
        for plane in [Plane::Bendable(Arc::clone(&flex)), Plane::Unbendable(flex.structure().model().clone())] {
            for paper in [PaperMode::Stiff, PaperMode::Bending] {
                let refused = PaperFlight::new(plane.clone(), paper, throw, environment, params).unwrap_err();
                assert_eq!(refused, expected);
            }
        }
    }
}
