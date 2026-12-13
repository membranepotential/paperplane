//! The 3D view of a session: the scene (the plane where the phase shows
//! it, the trail, the throw arrow, the lines of earlier throws, the marks of
//! contact) and the camera (staged, following, or the player's own). Reads
//! the session; changes only the camera's state.

use std::sync::Arc;

use egui::Rect;
use paper_flight::Ending;
use paper_geom::DVec3;
use paper_render::{Camera, Pose};

use super::camera::{Follow, Shot, Stage};
use super::flight::{Pace, Path};
use super::forces::{self, ForceArrow};
use super::phase::{Hand, Phase, Series, SeriesDone};
use super::session::{Look, Session, pending};
use super::settings::Charge;
use super::{
    DRAW_BACK, EARLIER_TRAIL, EARLIER_TRAILS, HAND_YAW, SERIES_PITCH, SERIES_ROOM, SLOW_MOTION, TRAIL_POINTS,
    ThrowState, along, aspect, beside, camera, flight, hand_camera, release_point,
};
use crate::plane::FlightReady;
use crate::screen::{CameraRequest, Mark, MarkKind, Placed, SceneContent};
use crate::ui::pen::Pen;

impl Session {
    /// The point the view is about: the plane where it shows, the hand, or
    /// the middle of a series. The player's own view turns around it and
    /// goes with it.
    pub(super) fn subject(&self) -> DVec3 {
        match &self.phase {
            Phase::Flying(flying) => flying.flight.state().position,
            Phase::Landed(landed) => landed.centre(landed.shown_for),
            Phase::Replay(replay) if replay.at_the_end() => replay.landed.centre(replay.ended_for),
            Phase::Replay(replay) => replay.landed.flown.state_at(replay.time).position,
            Phase::SeriesDone(done) => done.bounds(self.radius).centre,
            Phase::Aiming(_) | Phase::Series(_) => release_point(),
        }
    }

    /// What the following camera shows in a view `view`, if the stage shows
    /// a flight.
    pub(super) fn shot(&self, view: Rect) -> Option<Shot> {
        let place = beside(view, self.card);
        match &self.phase {
            Phase::Flying(flying) => {
                let state = flying.flight.state();
                // How fast the plane moves on screen.
                let pace = match flying.pace {
                    Pace::RealTime => flight::release_pace(flying.flight.time()),
                    Pace::Fast => 1.0,
                };
                Some(Shot::flight(state.position, state.velocity, pace, along(&flying.flight.thrown())))
            }
            Phase::Landed(landed) => Some(landed.shot(place)),
            Phase::Replay(replay) if replay.at_the_end() => Some(replay.landed.shot(place)),
            Phase::Replay(replay) => {
                let flown = &replay.landed.flown;
                let state = flown.state_at(replay.time);
                let pace = match (replay.playing, replay.slow) {
                    (false, _) => 0.0,
                    (true, true) => SLOW_MOTION,
                    (true, false) => 1.0,
                };
                Some(Shot::flight(state.position, state.velocity, pace, along(&flown.thrown)))
            }
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }

    /// The force arrows of the frame (D115): with the switch "Forces" on,
    /// on the plane in flight and in the replay before its end. None in the
    /// hand, after the landing, while the plane comes to rest and in a
    /// series: no flight of the model is shown there. The replay shows the
    /// forces of the kept state at or before the moment shown, from the
    /// centre of mass of the plane as drawn.
    pub(super) fn force_arrows(&self, state: &ThrowState) -> Vec<ForceArrow> {
        if !state.forces {
            return Vec::new();
        }
        let (forces, centre) = match &self.phase {
            Phase::Flying(flying) => (flying.flight.forces(), flying.flight.state().position),
            Phase::Replay(replay) if !replay.at_the_end() => {
                let flown = &replay.landed.flown;
                let forces = flown.forces_at(replay.time, self.airframe.model(), &self.environment);
                (forces, flown.state_at(replay.time).position)
            }
            Phase::Aiming(_) | Phase::Landed(_) | Phase::Replay(_) | Phase::Series(_) | Phase::SeriesDone(_) => {
                return Vec::new();
            }
        };
        // The weight's arrow is as long as the plane from nose to tail.
        let length = self.airframe.handling().balance.length();
        forces::arrows(&forces, centre, length, self.radius).to_vec()
    }

    /// The scene of the frame, with the force `arrows` (D115), their heads
    /// flat to an eye at `eye`. The throw arrow (D118) is drawn over the
    /// view (`hud::handles`), not in the scene: the scene's lines are thin.
    pub(super) fn scene(
        &self,
        plane: &FlightReady,
        state: &ThrowState,
        arrows: &[ForceArrow],
        eye: DVec3,
    ) -> SceneContent {
        let mut scene = SceneContent::default();
        let model = self.airframe.model();
        // The newest line of the log is the flight a result or a replay
        // shows, which has its own trail.
        let earlier = match &self.phase {
            Phase::Landed(_) | Phase::Replay(_) => state.log.throws().split_last().map_or(&[][..], |(_, rest)| rest),
            Phase::Aiming(_) | Phase::Flying(_) => state.log.throws(),
            Phase::Series(_) | Phase::SeriesDone(_) => &[],
        };
        for throw in earlier.iter().rev().take(EARLIER_TRAILS) {
            scene.polyline(throw.points(), EARLIER_TRAIL);
        }
        // Bending paper shows as it is bent at the moment shown (D73), stiff
        // paper that folded up in the shape it folded up in (D68).
        let bent = match &self.phase {
            Phase::Flying(flying) => flying.flight.bent_now(),
            Phase::Landed(landed) => landed.bent(),
            Phase::Replay(replay) if replay.at_the_end() => replay.landed.bent(),
            Phase::Replay(replay) => replay.landed.flown.bent_at(replay.time),
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        };
        let pose = match &self.phase {
            Phase::Aiming(aiming) => {
                let thrown = pending(state, &aiming.hand, self.gauge());
                let release = thrown.params().release();
                // The plane draws back as the charge grows past a short press.
                let charge = match aiming.hand {
                    Hand::Charging(charging) => charging.charge(Charge::EMPTY),
                    Hand::Open | Hand::Waiting(_) => Charge::EMPTY,
                };
                let mut pose = flight::pose(&release, model);
                pose.translation -= release.velocity.normalize_or_zero() * DRAW_BACK * charge.fraction();
                pose
            }
            Phase::Flying(flying) => {
                let kept = flying.flight.kept();
                let now = flying.flight.state();
                let trail = Path::through(
                    kept.iter().map(|state| state.position).chain([now.position]),
                    kept.len() + 1,
                    TRAIL_POINTS,
                );
                scene.polyline(trail.points(), Pen::PENCIL);
                flight::pose(&now, model)
            }
            Phase::Landed(landed) => {
                scene.polyline(landed.flown.path(TRAIL_POINTS).points(), Pen::PENCIL);
                scene.marks.extend(touch_mark(landed.flown.ending()));
                landed.pose(landed.shown_for, &self.airframe)
            }
            Phase::Replay(replay) => {
                let flown = &replay.landed.flown;
                scene.polyline(flown.path_until(replay.time, TRAIL_POINTS).points(), Pen::PENCIL);
                match replay.at_the_end() {
                    true => {
                        scene.marks.extend(touch_mark(flown.ending()));
                        replay.landed.pose(replay.ended_for, &self.airframe)
                    }
                    false => flight::pose(&flown.state_at(replay.time), model),
                }
            }
            Phase::Series(Series { done: throws, .. }) | Phase::SeriesDone(SeriesDone { throws, .. }) => {
                for throw in throws {
                    scene.polyline(throw.path.points(), Pen::PENCIL);
                    scene.marks.extend(touch_mark(throw.ending));
                }
                Pose::at(release_point() - model.center_of_mass())
            }
        };
        let geometry = bent.map_or_else(|| Arc::clone(plane.geometry()), Arc::new);
        scene.paper = Some(Placed { geometry, pose });
        forces::draw(&mut scene, arrows, eye);
        scene
    }

    /// The camera of this frame. `on_screen` is the picture the player
    /// sees, from which the following camera starts.
    ///
    /// The screen places every camera itself, the player's own view too
    /// ([`super::camera::OwnView`]).
    pub(super) fn film(&mut self, dt: f64, view: Rect, on_screen: &Camera) -> CameraRequest {
        let aspect = aspect(view);
        let subject = self.subject();
        if let Look::Own { view } = &self.look {
            return CameraRequest::Set(view.camera(subject, aspect));
        }
        let hall = self.environment.hall;
        let stage = Stage { hall: &hall, aspect, radius: self.radius };
        CameraRequest::Set(match (self.shot(view), &self.phase) {
            (Some(shot), _) => {
                let chase = self.chase.get_or_insert_with(|| Follow::from(on_screen));
                if std::mem::take(&mut self.cut) {
                    chase.cut_to(&shot, &stage);
                } else {
                    chase.follow(&shot, &stage, dt);
                }
                chase.camera(subject, &stage)
            }
            (None, Phase::SeriesDone(done)) => {
                camera::framed(done.bounds(self.radius), HAND_YAW, SERIES_PITCH, SERIES_ROOM, aspect)
            }
            (None, _) => hand_camera(self.radius, aspect),
        })
    }
}

/// Where a flight first touched the hall, as the flight model measured it.
pub(super) fn touch_point(ending: Option<Ending>) -> Option<DVec3> {
    ending.and_then(|ending| ending.landing()).map(|landing| landing.point)
}

/// A dot where a flight touched the hall.
pub(super) fn touch_mark(ending: Option<Ending>) -> Option<Mark> {
    touch_point(ending).map(|at| Mark { at, kind: MarkKind::Landmark })
}
