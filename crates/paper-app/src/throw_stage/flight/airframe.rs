//! A plane as a flight needs it ([`Airframe`]): its flight model, how it
//! handles, how stiff it is, and how it bends; and [`Airframes`], the last
//! [`KEPT_PLANES`] of them, so that no plane is worked out twice.

use std::sync::Arc;

use paper_flight::flex::FlexModel;
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Environment, FlightModel, Handling, ModelError};
use paper_fold::PlaneGeometry;

use super::bending::{Bendable, Job, READY_AFTER, RUNS_BESIDE, Readiness, Unbendable};
use super::fold_search::{FOLD_SEARCH_STEPS_PER_FRAME, FoldCase, FoldSearch, FoldSpeeds, KEPT_FOLD_SPEEDS};
use super::{BUILDS, Builds, builds};
use crate::plane::FlightReady;
use crate::throw_stage::settings::{Paper, ReleaseAngles};
#[cfg(test)]
use paper_flight::flex::FlexError;

/// How stiff a plane is, once that is worked out.
#[derive(Debug, Clone)]
pub(super) enum Stiffness {
    /// Not worked out yet. It takes 15 to 93 ms for the planes of the
    /// gallery, against 3 to 10 ms for the flight model with the handling
    /// values (a release build, see the README, "Slow starts"), so no frame
    /// does both.
    Unknown,
    /// `None` for a plane whose stiffness cannot be worked out: it flies as
    /// a rigid one. Shared, because every flight of the plane reads it.
    Known(Option<Arc<Structure>>),
}

/// A plane as a flight needs it: how it flies, how it handles, how stiff it
/// is, and how it bends. Everything in it follows from the geometry and is
/// worked out once per plane.
#[derive(Debug, Clone)]
pub struct Airframe {
    pub(super) geometry: Arc<PlaneGeometry>,
    pub(super) model: FlightModel,
    pub(super) handling: Handling,
    pub(super) stiffness: Stiffness,
    pub(super) bendable: Bendable,
    pub(super) fold_speeds: FoldSpeeds,
}

/// Two airframes are equal if they are of the same plane: everything else
/// in them follows from its geometry.
impl PartialEq for Airframe {
    fn eq(&self, other: &Airframe) -> bool {
        Arc::ptr_eq(&self.geometry, &other.geometry) || self.geometry == other.geometry
    }
}

impl Airframe {
    /// The flight model and the handling values of `plane` in the air of
    /// `environment`. The stiffness follows with [`Airframe::stiffen`].
    pub fn new(plane: &Arc<PlaneGeometry>, environment: &Environment) -> Result<Airframe, ModelError> {
        BUILDS.set(Builds { models: builds().models + 1, ..builds() });
        let model = FlightModel::new(plane)?;
        let handling = model.handling(environment, &AeroParams::default());
        Ok(Airframe {
            geometry: Arc::clone(plane),
            model,
            handling,
            stiffness: Stiffness::Unknown,
            bendable: Bendable::Unasked,
            fold_speeds: FoldSpeeds::default(),
        })
    }

    pub fn geometry(&self) -> &Arc<PlaneGeometry> {
        &self.geometry
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// What the force model says about the plane before it is thrown (D20).
    pub fn handling(&self) -> &Handling {
        &self.handling
    }

    /// Lets the plane handle as `handling` says, for tests of what shows
    /// the handling of planes the gallery does not have.
    #[cfg(test)]
    pub fn handles_as(&mut self, handling: Handling) {
        self.handling = handling;
    }

    /// Whether [`Airframe::stiffen`] has run.
    pub fn is_stiffened(&self) -> bool {
        matches!(self.stiffness, Stiffness::Known(_))
    }

    /// Works out how stiff the plane is, unless that is known.
    pub fn stiffen(&mut self) {
        if !self.is_stiffened() {
            BUILDS.set(Builds { stiffnesses: builds().stiffnesses + 1, ..builds() });
            let structure = Structure::new(&self.geometry, &self.model, StiffnessParams::default());
            self.stiffness = Stiffness::Known(structure.ok().map(Arc::new));
        }
    }

    /// The release speed above which a throw at the release angles `angles`
    /// can fold the plane up, in m/s, for a flight with the switch "Paper
    /// bends" at `paper`: found by test throws of the way the plane then
    /// flies ([`Airframe::flies`], [`FoldSearch`]), so that the mark "can
    /// fold up" and the card's sentence are true of the throws the player
    /// makes, and the marks of the two papers differ only by the paper.
    /// `None` until [`Airframe::search_folds`] has found it for this paper
    /// and these angles, if no speed of the slider reaches the limit, and
    /// for a plane without a bending model, which never folds up.
    pub fn folds_above(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        let case = FoldCase { paper: self.flies(paper), angles };
        let known = self.fold_speeds.known.iter().find(|(known, _)| *known == case);
        known.and_then(|(_, speed)| *speed)
    }

    /// One frame of the search for the speed above which a throw at
    /// `angles` with the switch at `paper` can fold the plane up in the air
    /// of `environment`: at most [`FOLD_SEARCH_STEPS_PER_FRAME`] physics
    /// steps. A search for another case is given up. Returns whether the
    /// speed is still being searched, so the screen asks for the next frame.
    /// Nothing to do before the bending model is known.
    pub fn search_folds(&mut self, angles: ReleaseAngles, paper: Paper, environment: &Environment) -> bool {
        let case = FoldCase { paper: self.flies(paper), angles };
        let Bendable::Known(Ok(flex)) = &self.bendable else { return false };
        let speeds = &mut self.fold_speeds;
        if speeds.known.iter().any(|(known, _)| *known == case) {
            return false;
        }
        let search = match &mut speeds.search {
            Some(search) if search.case == case => search,
            other => other.insert(FoldSearch::new(flex, case, environment)),
        };
        let Some(found) = search.run(FOLD_SEARCH_STEPS_PER_FRAME, flex, environment) else { return true };
        speeds.search = None;
        speeds.known.push((case, found));
        let extra = speeds.known.len().saturating_sub(KEPT_FOLD_SPEEDS);
        speeds.known.drain(..extra);
        false
    }

    pub(super) fn structure(&mut self) -> Option<Arc<Structure>> {
        self.stiffen();
        match &self.stiffness {
            Stiffness::Known(structure) => structure.clone(),
            Stiffness::Unknown => None,
        }
    }

    /// How far the bending of the plane is worked out (D73).
    pub fn readiness(&self) -> Readiness {
        match (&self.stiffness, &self.bendable) {
            (_, Bendable::Known(Ok(_))) => Readiness::Ready,
            (_, Bendable::Known(Err(why))) => Readiness::Cannot(*why),
            (Stiffness::Known(None), _) => Readiness::Cannot(Unbendable::NoStiffness),
            (_, Bendable::Unasked | Bendable::Preparing { .. }) => Readiness::Waiting,
        }
    }

    /// How a throw with the switch "Paper bends" at `paper` flies this
    /// plane: bending only if the plane can bend.
    pub fn flies(&self, paper: Paper) -> Paper {
        match (paper, self.readiness()) {
            (Paper::Bending, Readiness::Waiting | Readiness::Ready) => Paper::Bending,
            (Paper::Bending, Readiness::Cannot(_)) | (Paper::Stiff, _) => Paper::Stiff,
        }
    }

    /// Starts to work out how the plane bends, unless that has started:
    /// natively on a thread of its own, in the browser when it is taken. The
    /// stiffness comes first and is worked out here if it is missing, which
    /// blocks the frame for 15 to 254 ms.
    pub fn start_bending(&mut self) {
        if !matches!(self.bendable, Bendable::Unasked) {
            return;
        }
        self.bendable = match self.structure() {
            None => Bendable::Known(Err(Unbendable::NoStiffness)),
            Some(structure) => {
                BUILDS.set(Builds { bendings: builds().bendings + 1, ..builds() });
                Bendable::Preparing { job: Job::start(&self.geometry, structure), waited: 0.0 }
            }
        };
    }

    /// One frame of `dt` seconds of the throw screen: starts the work on the
    /// bending, or takes its result once it has had [`READY_AFTER`] seconds
    /// of frames. The frame that starts it does not take it, so the player
    /// sees "One moment" before the browser works.
    pub fn prepare_bending(&mut self, dt: f64) {
        match &mut self.bendable {
            Bendable::Unasked => self.start_bending(),
            Bendable::Preparing { waited, .. } => {
                *waited += dt;
                if *waited >= READY_AFTER {
                    self.take_bending();
                }
            }
            Bendable::Known(_) => {}
        }
    }

    /// The bending model, now: waits for the work that runs, or does it.
    /// `None` for a plane that cannot bend, and if the work has not started.
    pub(super) fn take_bending(&mut self) -> Option<Arc<FlexModel>> {
        if let Bendable::Preparing { job, .. } = &self.bendable {
            self.bendable = Bendable::Known(job.take().map_err(Unbendable::Model));
        }
        match &self.bendable {
            Bendable::Known(Ok(flex)) => Some(Arc::clone(flex)),
            Bendable::Unasked | Bendable::Preparing { .. } | Bendable::Known(Err(_)) => None,
        }
    }

    /// The bending model for a flight that starts now: worked out first
    /// if it is not, which then blocks the frame. `None` for a plane that
    /// cannot bend.
    pub(super) fn bending_model(&mut self) -> Option<Arc<FlexModel>> {
        self.start_bending();
        self.take_bending()
    }

    /// How a flight that starts now with the switch "Paper bends" at
    /// `paper` flies ([`Airframe::flies`]), once the bending model every
    /// flight needs is worked out: here, if it is not, which then blocks
    /// the frame.
    pub fn ready_for(&mut self, paper: Paper) -> Paper {
        self.bending_model();
        self.flies(paper)
    }

    /// Makes the plane one whose paper `FlexModel::new` refuses, for tests
    /// of what the screen says of such a plane.
    #[cfg(test)]
    pub fn cannot_bend(&mut self) {
        self.bendable = Bendable::Known(Err(Unbendable::Model(FlexError::MassMismatch)));
    }

    /// What is still to work out before a throw flies without a wait, if
    /// anything. A bending model being worked out is not missing: its work
    /// runs. In the browser the bending model is never missing here: there
    /// it would block a frame for up to a few seconds while the player rests
    /// on another screen, and the next click would wait for it without a
    /// word. The throw screen works it out instead, after a frame that says
    /// "One moment".
    pub(super) fn missing(&self) -> Option<Missing> {
        let bends = RUNS_BESIDE && matches!(self.bendable, Bendable::Unasked);
        match &self.stiffness {
            Stiffness::Unknown => Some(Missing::Stiffness),
            Stiffness::Known(Some(_)) if bends => Some(Missing::Bending),
            Stiffness::Known(_) => None,
        }
    }

    /// How much of the plane is worked out, to compare two copies of its
    /// airframe: the stiffness, then the bending.
    pub(super) fn progress(&self) -> (bool, u8) {
        let bending = match self.bendable {
            Bendable::Unasked => 0,
            Bendable::Preparing { .. } => 1,
            Bendable::Known(_) => 2,
        };
        (self.is_stiffened(), bending)
    }
}

/// The most planes whose airframe is kept: every plane of the gallery, and
/// some that the player made of them.
pub const KEPT_PLANES: usize = 16;

/// What is still to work out before a plane flies without a wait. The
/// pieces are separate calls into `paper-flight`. The first two block the
/// frame that makes them; the third, the bending model, which every throw
/// needs for its rule of folding up (D68), runs beside the frames natively
/// and blocks its frame in the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The flight model and the handling values, and then the stiffness.
    Model,
    /// The stiffness, and then the bending model.
    Stiffness,
    /// The bending model alone (D73, D68).
    Bending,
}

/// The airframes worked out so far, one for each plane, the plane used
/// last at the end. A plane is the shaped geometry: two planes folded and
/// shaped alike are one plane here, wherever they came from. So a plane the
/// player throws, changes, and changes back is worked out once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Airframes {
    pub(super) kept: Vec<Kept>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Kept {
    pub(super) plane: Arc<PlaneGeometry>,
    /// The error of a plane that cannot fly at all is kept too: asking
    /// again would give it again.
    pub(super) airframe: Result<Airframe, ModelError>,
}

impl Airframes {
    /// Where the airframe of `plane` is kept. The search starts at the
    /// plane used last, which is the one asked for in nearly every call.
    pub(super) fn place(&self, plane: &Arc<PlaneGeometry>) -> Option<usize> {
        self.kept.iter().rposition(|kept| Arc::ptr_eq(&kept.plane, plane) || kept.plane == *plane)
    }

    /// What is still to work out for `plane` before a throw, if anything.
    pub fn missing(&self, plane: &FlightReady) -> Option<Missing> {
        match self.place(plane.geometry()).map(|place| &self.kept[place].airframe) {
            None => Some(Missing::Model),
            Some(Ok(airframe)) => airframe.missing(),
            Some(Err(_)) => None,
        }
    }

    /// Works out the next piece that [`Airframes::missing`] names for
    /// `plane`, in the air of `environment`. Nothing if nothing is missing.
    /// The bending model starts on its thread and is not waited for.
    pub fn prepare(&mut self, plane: &FlightReady, environment: &Environment) {
        let missing = self.missing(plane);
        if missing == Some(Missing::Model) {
            self.put(plane.geometry(), Airframe::new(plane.geometry(), environment));
            return;
        }
        let Some(place) = self.place(plane.geometry()) else { return };
        let Ok(airframe) = &mut self.kept[place].airframe else { return };
        match missing {
            None | Some(Missing::Model) => {}
            Some(Missing::Stiffness) => airframe.stiffen(),
            Some(Missing::Bending) => airframe.start_bending(),
        }
    }

    /// The airframe of `plane` for a visit of the Throw step, or why the
    /// plane cannot fly. The flight model is worked out here if it is
    /// missing; the stiffness and the bending are left to whoever has the
    /// time.
    pub fn open(&mut self, plane: &FlightReady, environment: &Environment) -> Result<Airframe, ModelError> {
        if self.missing(plane) == Some(Missing::Model) {
            self.prepare(plane, environment);
        }
        let place = self.place(plane.geometry()).expect("the plane was just prepared");
        // The plane in use is the last to go when there are too many.
        let kept = self.kept.remove(place);
        let airframe = kept.airframe.clone();
        self.kept.push(kept);
        airframe
    }

    /// Keeps `airframe` in place of what was kept for its plane if more of
    /// it is worked out: a visit hands back the airframe it worked the
    /// stiffness or the bending out for.
    pub fn keep(&mut self, airframe: &Airframe) {
        let behind = match self.place(airframe.geometry()).map(|place| &self.kept[place].airframe) {
            Some(Ok(kept)) => kept.progress() < airframe.progress(),
            Some(Err(_)) | None => true,
        };
        if behind {
            let plane = Arc::clone(airframe.geometry());
            self.put(&plane, Ok(airframe.clone()));
        }
    }

    pub(super) fn put(&mut self, plane: &Arc<PlaneGeometry>, airframe: Result<Airframe, ModelError>) {
        if let Some(place) = self.place(plane) {
            self.kept.remove(place);
        }
        self.kept.push(Kept { plane: Arc::clone(plane), airframe });
        let extra = self.kept.len().saturating_sub(KEPT_PLANES);
        self.kept.drain(..extra);
    }
}

/// Whether `plane` is a sheet that nobody folded: one layer everywhere,
/// all of it in one plane. Creases alone leave it so. Such a sheet can be
/// thrown, and it flutters down as a real one does (which is what makes
/// folding worth it); the card's advice for it is to fold it
/// (`text::advice`).
pub fn is_flat_sheet(plane: &PlaneGeometry) -> bool {
    let Some(first) = plane.panels().first() else { return false };
    plane
        .panels()
        .iter()
        .all(|panel| panel.stack_rank() == first.stack_rank() && panel.normal().dot(first.normal()) > 1.0 - 1e-9)
}
