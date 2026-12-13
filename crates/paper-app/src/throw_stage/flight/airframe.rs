//! A plane as a flight needs it ([`Airframe`]): its flight model, how it
//! handles, how stiff it is, and how it bends; and [`Airframes`], the last
//! [`KEPT_PLANES`] of them, so that no plane is worked out twice.

use std::sync::Arc;

use paper_flight::structure::Structure;
use paper_flight::{AeroParams, Environment, FlightModel, Handling, ModelError};
use paper_fold::PlaneGeometry;

#[cfg(test)]
use super::bending::Arrival;
use super::bending::{Bendable, Job, READY_AFTER, RUNS_BESIDE, Readiness, Unbendable};
use super::fold_search::{FOLD_SEARCH_STEPS_PER_FRAME, FoldCase, FoldSpeeds};
use super::{BUILDS, Builds, builds};
use crate::plane::FlightReady;
use crate::throw_stage::settings::{Paper, PaperStiffness, ReleaseAngles};
#[cfg(test)]
use paper_flight::flex::{FlexError, FlexModel};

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
    /// The paper the stiffness and the bending are worked out for.
    pub(super) paper: PaperStiffness,
    pub(super) stiffness: Stiffness,
    pub(super) bendable: Bendable,
    pub(super) fold_speeds: FoldSpeeds,
    /// The frame that took the bending model, once one has.
    #[cfg(test)]
    pub(super) bending_taken: Option<BendingTaken>,
}

/// The frame that took the bending model (D77): after how many seconds of
/// frames, and whether it found the work finished or waited for it. Only
/// [`Airframe::prepare_bending`] takes the model, so at most one frame
/// waits for it.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BendingTaken {
    pub after: f64,
    pub arrival: Arrival,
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
            paper: PaperStiffness::COPY_PAPER,
            stiffness: Stiffness::Unknown,
            bendable: Bendable::Unasked,
            fold_speeds: FoldSpeeds::default(),
            #[cfg(test)]
            bending_taken: None,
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

    /// Makes the plane of `paper`: if that is another paper, what follows
    /// from the stiffness, the bending model and the marks "can fold up",
    /// is worked out anew, as for a plane not seen before.
    pub fn set_paper(&mut self, paper: PaperStiffness) {
        if paper != self.paper {
            self.paper = paper;
            self.stiffness = Stiffness::Unknown;
            self.bendable = Bendable::Unasked;
            self.fold_speeds = FoldSpeeds::default();
        }
    }

    /// The paper the plane is worked out for.
    pub fn paper(&self) -> PaperStiffness {
        self.paper
    }

    /// Whether [`Airframe::stiffen`] has run.
    pub fn is_stiffened(&self) -> bool {
        matches!(self.stiffness, Stiffness::Known(_))
    }

    /// Works out how stiff the plane is, unless that is known.
    pub fn stiffen(&mut self) {
        if !self.is_stiffened() {
            BUILDS.set(Builds { stiffnesses: builds().stiffnesses + 1, ..builds() });
            let structure = Structure::new(&self.geometry, &self.model, self.paper.params());
            self.stiffness = Stiffness::Known(structure.ok().map(Arc::new));
        }
    }

    /// The mark "can fold up" for throws at the release angles `angles`
    /// with the switch "Paper bends" at `paper` (D77): the slowest speed of
    /// the slider, in m/s, at which a throw of the way the plane then flies
    /// ([`Airframe::flies`]) folded it up, test or real. So the marks of the
    /// two papers differ only by the paper. `None` until
    /// [`Airframe::search_folds`] has scanned the slider for this case, if
    /// no throw folds the plane up, and for a plane without a bending
    /// model, which never folds up.
    pub fn can_fold_from(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        self.fold_speeds.mark(FoldCase { paper: self.flies(paper), angles })
    }

    /// One frame of the scan for the mark of `angles` and `paper` in the
    /// air of `environment`: at most [`FOLD_SEARCH_STEPS_PER_FRAME`]
    /// physics steps. Returns whether the scan goes on, so the screen asks
    /// for the next frame. Nothing to do before the bending model is known.
    pub fn search_folds(&mut self, angles: ReleaseAngles, paper: Paper, environment: &Environment) -> bool {
        let case = FoldCase { paper: self.flies(paper), angles };
        let Bendable::Known(Ok(flex)) = &self.bendable else { return false };
        self.fold_speeds.search(case, flex, environment, &self.handling, FOLD_SEARCH_STEPS_PER_FRAME)
    }

    /// Whether the scan for the mark of `angles` and `paper` is done.
    pub fn scanned(&self, angles: ReleaseAngles, paper: Paper) -> bool {
        self.fold_speeds.scanned(FoldCase { paper: self.flies(paper), angles })
    }

    /// Whether the mark of `angles` and `paper` is still to be found: its
    /// scan runs, or waits for the bending model. A plane that cannot bend
    /// never folds up, so for it nothing is sought (D77).
    pub fn seeks_mark(&self, angles: ReleaseAngles, paper: Paper) -> bool {
        !matches!(self.readiness(), Readiness::Cannot(_)) && !self.scanned(angles, paper)
    }

    /// Whether a scan for a mark is under way, with a test throw to make
    /// or in the air (D77).
    pub fn scans(&self) -> bool {
        self.fold_speeds.scans()
    }

    /// A throw of the player's at `speed` with the release angles of the
    /// mark `angles` and paper `paper` folded the plane up: the mark of
    /// that case goes down to it if it stood higher, so the screen never
    /// states a limit that a throw of the plane contradicts (D77).
    pub fn folded(&mut self, angles: ReleaseAngles, paper: Paper, speed: f64) {
        self.fold_speeds.folded(FoldCase { paper: self.flies(paper), angles }, speed);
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
    /// bending, or, in the first frame after [`READY_AFTER`] seconds of
    /// frames, takes its result, waiting for the thread if it still runs
    /// (D77). Only here is the model taken, so the frame it comes in follows
    /// from the frames alone (D64). The frame that starts the work does not
    /// take it, so the player sees "One moment" before the browser works.
    pub fn prepare_bending(&mut self, dt: f64) {
        match &mut self.bendable {
            Bendable::Unasked => self.start_bending(),
            Bendable::Preparing { job, waited } => {
                *waited += dt;
                if *waited >= READY_AFTER {
                    #[cfg(test)]
                    let taken = BendingTaken { after: *waited, arrival: job.arrival() };
                    self.bendable = Bendable::Known(job.take().map_err(Unbendable::Model));
                    #[cfg(test)]
                    {
                        self.bending_taken = Some(taken);
                    }
                }
            }
            Bendable::Known(_) => {}
        }
    }

    /// The plane as a throw of it flies (D68, `paper_flight::PaperFlight`):
    /// with its bending model, or rigid if it has none. `None` until the
    /// model is taken: a throw then waits in the hand (D77).
    pub fn plane(&self) -> Option<paper_flight::Plane> {
        match (&self.bendable, self.readiness()) {
            (Bendable::Known(Ok(flex)), _) => Some(paper_flight::Plane::Bendable(Arc::clone(flex))),
            (_, Readiness::Cannot(_)) => Some(paper_flight::Plane::Unbendable(self.model.clone())),
            (_, Readiness::Waiting | Readiness::Ready) => None,
        }
    }

    /// Works the bending model out now, with the stiffness it needs,
    /// waiting for its thread, and takes it: for tests that need the model
    /// at once, before [`READY_AFTER`].
    #[cfg(test)]
    pub fn bend_now(&mut self) -> Option<Arc<FlexModel>> {
        self.stiffen();
        self.start_bending();
        if let Bendable::Preparing { job, .. } = &self.bendable {
            self.bendable = Bendable::Known(job.take().map_err(Unbendable::Model));
        }
        match &self.bendable {
            Bendable::Known(Ok(flex)) => Some(Arc::clone(flex)),
            Bendable::Unasked | Bendable::Preparing { .. } | Bendable::Known(Err(_)) => None,
        }
    }

    /// Makes the plane one whose paper `FlexModel::new` refuses, for tests
    /// of what the screen says of such a plane.
    #[cfg(test)]
    pub fn cannot_bend(&mut self) {
        self.bendable = Bendable::Known(Err(Unbendable::Model(FlexError::MassMismatch)));
    }

    /// Seconds of frames the bending model has been worked out for, while
    /// it is (see [`READY_AFTER`]).
    #[cfg(test)]
    pub fn bending_waited(&self) -> Option<f64> {
        match self.bendable {
            Bendable::Preparing { waited, .. } => Some(waited),
            Bendable::Unasked | Bendable::Known(_) => None,
        }
    }

    /// The frame that took the bending model, once one has.
    #[cfg(test)]
    pub fn bending_taken(&self) -> Option<BendingTaken> {
        self.bending_taken
    }

    /// Lets the work on the bending model finish, waiting for its thread,
    /// without taking the model: the screen takes it at [`READY_AFTER`]
    /// as ever, from a work that is done in time.
    #[cfg(test)]
    pub fn finish_bending_work(&mut self) {
        self.stiffen();
        self.start_bending();
        if let Bendable::Preparing { job, .. } = &self.bendable {
            // Taking it from the job leaves it done there for the screen.
            let _ = job.take();
        }
    }

    /// Makes the plane one whose bending model arrives late: its work
    /// begins only when the frame that takes the model waits for it.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn bend_late(&mut self) {
        let structure = self.structure().expect("a plane whose stiffness can be worked out");
        let job = Job::held(&self.geometry, structure);
        self.bendable = Bendable::Preparing { job, waited: 0.0 };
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

    /// What is still to work out for `plane` of `paper` before a throw, if
    /// anything. An airframe worked out for another paper misses its
    /// stiffness.
    pub fn missing(&self, plane: &FlightReady, paper: PaperStiffness) -> Option<Missing> {
        match self.place(plane.geometry()).map(|place| &self.kept[place].airframe) {
            None => Some(Missing::Model),
            Some(Ok(airframe)) if airframe.paper != paper => Some(Missing::Stiffness),
            Some(Ok(airframe)) => airframe.missing(),
            Some(Err(_)) => None,
        }
    }

    /// Works out the next piece that [`Airframes::missing`] names for
    /// `plane` of `paper`, in the air of `environment`, for the paper the
    /// slider "Stiffness" sets (review finding L5). Nothing if nothing is
    /// missing. The bending model starts on its thread and is not waited
    /// for.
    pub fn prepare(&mut self, plane: &FlightReady, environment: &Environment, paper: PaperStiffness) {
        let missing = self.missing(plane, paper);
        if missing == Some(Missing::Model) {
            let airframe = Airframe::new(plane.geometry(), environment).map(|mut airframe| {
                airframe.set_paper(paper);
                airframe
            });
            self.put(plane.geometry(), airframe);
            return;
        }
        let Some(place) = self.place(plane.geometry()) else { return };
        let Ok(airframe) = &mut self.kept[place].airframe else { return };
        airframe.set_paper(paper);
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
        if self.place(plane.geometry()).is_none() {
            self.prepare(plane, environment, PaperStiffness::COPY_PAPER);
        }
        let place = self.place(plane.geometry()).expect("the plane was just prepared");
        // The plane in use is the last to go when there are too many.
        let kept = self.kept.remove(place);
        let airframe = kept.airframe.clone();
        self.kept.push(kept);
        airframe
    }

    /// Keeps `airframe` in place of what was kept for its plane if more of
    /// it is worked out, or if it is of another paper: a visit hands back
    /// the airframe it worked the stiffness or the bending out for.
    pub fn keep(&mut self, airframe: &Airframe) {
        let behind = match self.place(airframe.geometry()).map(|place| &self.kept[place].airframe) {
            Some(Ok(kept)) => kept.paper != airframe.paper || kept.progress() < airframe.progress(),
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
