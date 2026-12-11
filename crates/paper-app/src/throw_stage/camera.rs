//! The cameras of the throw screen (D18 "Flying").
//!
//! - [`Follow`] follows a flight the way a person's eyes follow a thrown
//!   plane: from the thrower's place at first, then alongside, near enough
//!   to read the plane's attitude, and at the end it comes to rest on the
//!   landed plane.
//! - [`OwnView`] is the player's own view: a drag turns it around what the
//!   screen shows, the wheel and two fingers zoom and move it. "Follow the
//!   plane" or "Reset the view" brings the screen's camera back.
//! - [`framed`] is a still view of something, such as the plane in the hand.
//!
//! The screen places every camera itself (`CameraRequest::Set`), the
//! player's view too: it reads the turns and zooms itself, because the main
//! button aims while the plane is in the hand and only the right button
//! turns the view then (request 86). A turn lasts as long as what it looks
//! at: a view turned during one flight would otherwise spoil every later
//! picture.

use paper_geom::{Angle, DVec3, Hall};
use paper_render::Camera;

use crate::view::{self, Bounds, Orbit, ViewOffset};

/// The camera stands this far around the plane from its tail, to the left
/// of the line of the throw, and this high above it. From there the side of
/// the plane shows, which tells its pitch, and enough of its top to tell
/// its roll.
///
/// Why to the left: the sun of the hall stands behind the thrower's left
/// shoulder (`sun_direction` of `paper-render`, which that crate does not
/// export). A camera on that side sees the lit faces of the plane, and the
/// shadow falls on the floor beyond the plane, where the camera looks. The
/// camera therefore need not step back to show the shadow, and the plane
/// stays large. Above [`RISES_ABOVE`] metres the camera rises by
/// [`RISE_PER_METRE`] for each metre the plane climbs, up to [`STEEPEST`],
/// and so keeps the shadow in the picture up to 5 m of height, for throws
/// along the hall and to its left. A throw far to the right has its shadow
/// leave the picture at the left edge once the plane is 2 m up.
const ASIDE: Angle = Angle::from_degrees(55.0);
const FLIGHT_RISE: Angle = Angle::from_degrees(14.0);
const RISES_ABOVE: f64 = 1.5;
const RISE_PER_METRE: Angle = Angle::from_degrees(3.0);
const STEEPEST: Angle = Angle::from_degrees(40.0);
/// A plane that dives turns its top away from a camera behind it. The
/// camera rises by this share of the angle the plane's path points down,
/// and so keeps the lit top of the plane in the picture.
const RISE_WITH_DIVE: f64 = 0.6;
/// At rest the camera looks down more steeply, onto the top of the plane.
const REST_RISE: Angle = Angle::from_degrees(24.0);
/// How far the camera stands from a plane in flight and from one at rest,
/// in radii of the plane. At 16 radii a plane 28 cm long spans an eighth of
/// the picture's height: its attitude can be read.
const FLIGHT_DISTANCE: f64 = 16.0;
const REST_DISTANCE: f64 = 11.0;
/// The same distances in metres, at least and at most: for a scrap of paper
/// and for a plane of a whole poster.
const NEAREST: f64 = 1.2;
const FARTHEST: f64 = 6.0;
/// A plane in flight shows this far above the middle of the picture, as a
/// share of the way to its top edge: the floor below it, with its shadow,
/// has the room.
const FLIGHT_PLACE: (f64, f64) = (0.0, 0.25);
/// How fast the eye and the point it looks at close in on where they
/// belong, per second (the natural frequency of a critically damped
/// spring). The eye is slow, so the picture does not swing with every
/// wobble; the look is fast, so the plane stays in the picture.
const EYE_RATE: f64 = 5.0;
const LOOK_RATE: f64 = 18.0;
/// Seconds after the release until the camera has caught up with the plane.
/// Before, it hangs back: the plane pulls away from the thrower's place,
/// as it does for a person who watches it go.
const CATCH_UP: f64 = 1.0;
/// The camera keeps this far from the floor, the walls and the roof.
const CLEARANCE: f64 = 0.3;
/// The subject stays inside this share of the picture, from its middle to
/// its edge.
const FRAME: f64 = 0.9;

/// A point that follows a goal like a critically damped spring: it starts
/// and stops without a jerk, because its velocity never jumps.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spring {
    at: DVec3,
    velocity: DVec3,
}

impl Spring {
    fn resting(at: DVec3) -> Spring {
        Spring { at, velocity: DVec3::ZERO }
    }

    /// Moves toward `goal` for `dt` seconds. Exact for a goal that stands
    /// still, so many short frames move it as far as one long one.
    fn toward(&mut self, goal: DVec3, rate: f64, dt: f64) {
        let dt = dt.max(0.0);
        let gap = self.at - goal;
        let pull = (self.velocity + gap * rate) * dt;
        let fade = (-rate * dt).exp();
        self.at = goal + (gap + pull) * fade;
        self.velocity = (self.velocity - pull * rate) * fade;
    }
}

/// Whether the following camera shows a plane in the air or one at rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Flight,
    Rest,
}

/// What the following camera shows in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub scene: Scene,
    /// The point to show: the centre of mass of the plane, or the middle
    /// between the resting plane and the spot where it touched the floor.
    pub subject: DVec3,
    /// How fast the subject moves on screen, in metres per second of the
    /// player's time: zero at rest and in a paused replay, slower than the
    /// flight in slow motion.
    pub motion: DVec3,
    /// How steeply the subject's path points down: zero at rest and for a
    /// path that is level or climbs. It does not depend on how fast the
    /// flight is shown, so a paused replay looks from where the flight did.
    pub dive: Angle,
    /// The line of the throw: its direction over the floor, a unit vector.
    pub along: DVec3,
    /// Where in the view the subject shows, from −1 at the left and bottom
    /// edges to 1 at the right and top: its free part beside a card.
    pub place: (f64, f64),
}

impl Shot {
    /// A plane in flight at `subject` that flies at `velocity` and is shown
    /// at `pace` times real time.
    pub fn flight(subject: DVec3, velocity: DVec3, pace: f64, along: DVec3) -> Shot {
        let dive = Angle::from_radians((-velocity.y).atan2(velocity.with_y(0.0).length()).max(0.0));
        Shot { scene: Scene::Flight, subject, motion: velocity * pace, dive, along, place: FLIGHT_PLACE }
    }

    /// Something that lies still at `subject`.
    pub fn rest(subject: DVec3, along: DVec3, place: (f64, f64)) -> Shot {
        Shot { scene: Scene::Rest, subject, motion: DVec3::ZERO, dive: Angle::ZERO, along, place }
    }
}

/// What the camera needs to know of the hall, the view and the plane.
#[derive(Debug, Clone, Copy)]
pub struct Stage<'a> {
    pub hall: &'a Hall,
    /// The width of the view over its height.
    pub aspect: f64,
    /// The radius of a sphere around the plane.
    pub radius: f64,
}

/// The following camera at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    eye: Spring,
    /// What the camera looks at.
    look: Spring,
    /// Seconds since the camera took up this flight.
    age: f64,
    /// How fast the eye moved in the last frame, and how fast the subject
    /// moved on screen, in metres per second of the player's time.
    eye_speed: f64,
    shown: f64,
}

impl Follow {
    /// A camera that starts as `camera`, the picture now on screen, and at
    /// rest, so that it moves from there to the plane without a cut.
    pub fn from(camera: &Camera) -> Follow {
        Follow {
            eye: Spring::resting(camera.eye),
            look: Spring::resting(camera.target),
            age: 0.0,
            eye_speed: 0.0,
            shown: 0.0,
        }
    }

    /// Moves toward its place for `shot`, for `dt` seconds.
    pub fn follow(&mut self, shot: &Shot, stage: &Stage<'_>, dt: f64) {
        self.age += dt.max(0.0);
        let caught_up = (self.age / CATCH_UP).clamp(0.0, 1.0);
        let (eye, look) = wanted(shot, stage, caught_up * caught_up * (3.0 - 2.0 * caught_up));
        let before = self.eye.at;
        self.eye.toward(eye, EYE_RATE, dt);
        self.look.toward(look, LOOK_RATE, dt);
        // While the plane slows down on screen the eye does not speed up
        // (request 78). Catching up from the thrower's place it did: a dart
        // thrown at 20 m/s and 29° up slowed from 12 to 10 m/s on screen
        // while the eye still sped up to 14.5 m/s, so the hall streamed
        // past faster and the dart looked as if it sped up while it climbed.
        let shown = shot.motion.length();
        if shot.scene == Scene::Flight && shown < self.shown && dt > 0.0 {
            let step = self.eye.at - before;
            let most = self.eye_speed * dt;
            if step.length() > most {
                self.eye.at = before + step.normalize_or_zero() * most;
                self.eye.velocity = self.eye.velocity.clamp_length_max(self.eye_speed);
            }
        }
        if dt > 0.0 {
            self.eye_speed = self.eye.at.distance(before) / dt;
        }
        self.shown = shown;
    }

    /// Jumps to its place for `shot`, as after a cut, and moves on with the
    /// subject from there.
    pub fn cut_to(&mut self, shot: &Shot, stage: &Stage<'_>) {
        let (eye, look) = wanted(shot, stage, 1.0);
        // The places hold the lead that makes up for the springs' lag; a
        // spring that already moves with the subject is that far behind.
        let behind = |rate: f64| shot.motion * (2.0 / rate);
        self.eye = Spring { at: eye - behind(EYE_RATE), velocity: shot.motion };
        self.look = Spring { at: look - behind(LOOK_RATE), velocity: shot.motion };
        self.age = CATCH_UP;
        (self.eye_speed, self.shown) = (shot.motion.length(), shot.motion.length());
    }

    /// The camera for the picture: inside the hall, and with `subject` in it.
    pub fn camera(&self, subject: DVec3, stage: &Stage<'_>) -> Camera {
        let eye = upright(inside(self.eye.at, stage.hall), self.look.at);
        // Where a wall holds the eye back, or while the eye is still on its
        // way, the look may miss the subject. Then it turns toward it, as
        // far as shows it; at the subject itself it always does.
        let aimed = self.look.at;
        let toward = |share: f64| aimed.lerp(subject, share);
        let target = match seen(eye, aimed, subject, stage.aspect) {
            true => aimed,
            false => toward(first(0.0, 1.0, |share| seen(eye, toward(share), subject, stage.aspect))),
        };
        Camera { eye: upright(eye, target), target, fov_y: view::FIELD_OF_VIEW }
    }
}

/// Where the eye and the look of a camera for `shot` belong. `caught_up`
/// runs from 0 to 1 after a release: how much of the eye's lag behind a
/// moving subject is made up for.
fn wanted(shot: &Shot, stage: &Stage<'_>, caught_up: f64) -> (DVec3, DVec3) {
    let (rise, radii) = match shot.scene {
        Scene::Flight => {
            let climbed = (shot.subject.y - RISES_ABOVE).max(0.0);
            let rise =
                FLIGHT_RISE.radians() + RISE_PER_METRE.radians() * climbed + RISE_WITH_DIVE * shot.dive.radians();
            (Angle::from_radians(rise.min(STEEPEST.radians())), FLIGHT_DISTANCE)
        }
        Scene::Rest => (REST_RISE, REST_DISTANCE),
    };
    let distance = (radii * stage.radius).clamp(NEAREST, FARTHEST);
    let left = DVec3::Y.cross(shot.along);
    // From the subject to the eye, a unit vector.
    let stand = (left * ASIDE.sin() - shot.along * ASIDE.cos()) * rise.cos() + DVec3::Y * rise.sin();
    let right = DVec3::Y.cross(stand).normalize();
    let up = stand.cross(right);
    // Looking beside the subject moves it in the picture: by the half
    // width and the half height of the picture at its distance.
    let half = (view::FIELD_OF_VIEW.radians() / 2.0).tan() * distance;
    let look = shot.subject - right * (shot.place.0 * half * stage.aspect) - up * (shot.place.1 * half);
    let eye = look + stand * distance;
    // A spring that follows a goal moving at a steady speed stays behind it
    // by twice that speed over its rate. The goal leads by as much.
    (eye + shot.motion * (2.0 / EYE_RATE * caught_up), look + shot.motion * (2.0 / LOOK_RATE))
}

/// Whether a camera at `eye` that looks at `target` has `point` inside the
/// part of its picture that [`FRAME`] names.
fn seen(eye: DVec3, target: DVec3, point: DVec3, aspect: f64) -> bool {
    let camera = Camera { eye, target, fov_y: view::FIELD_OF_VIEW };
    camera.to_ndc(point, aspect).is_some_and(|ndc| ndc.x.abs() <= FRAME && ndc.y.abs() <= FRAME)
}

/// The smallest value from `low` to `high` for which `holds`, if `holds`
/// stays true once it is; `high` if it never does.
fn first(low: f64, high: f64, holds: impl Fn(f64) -> bool) -> f64 {
    let (mut low, mut high) = (low, high);
    for _ in 0..12 {
        let middle = (low + high) / 2.0;
        if holds(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// `eye`, moved back if it stands straight above or below `target`: seen
/// from there a camera has no "up".
fn upright(eye: DVec3, target: DVec3) -> DVec3 {
    if (eye - target).with_y(0.0).length() < 0.05 { eye - DVec3::X * 0.1 } else { eye }
}

/// `eye` moved inside the hall, clear of its floor, its walls, its roof and
/// the beams under the roof (review R16: a box up to the ridge let the eye
/// sit above the roof near the eaves).
///
/// Along the side walls and under the roof it keeps [`CLEARANCE`] plus the
/// depth of an arch, the deepest beam. Under the roof that holds for an
/// ellipse that is the roof's, scaled about the top of the side walls: it
/// lies at least `(1 - scale) · min(half width, rise)` inside the roof. An
/// eye above it comes straight down onto it.
fn inside(eye: DVec3, hall: &Hall) -> DVec3 {
    let margin = CLEARANCE + hall.arch.depth;
    let side = (hall.half_width - margin).max(0.0);
    let x = eye.x.clamp(hall.start + CLEARANCE, (hall.end - CLEARANCE).max(hall.start + CLEARANCE));
    let z = eye.z.clamp(-side, side);
    let scale = (1.0 - margin / hall.half_width.min(hall.rise)).max(0.0);
    let across = z / (scale * hall.half_width).max(f64::EPSILON);
    let under_roof = hall.wall_height + scale * hall.rise * (1.0 - across * across).max(0.0).sqrt();
    let y = eye.y.clamp(CLEARANCE, under_roof.max(CLEARANCE));
    DVec3::new(x, y, z)
}

/// A still view of `subject` from the direction `yaw` and `pitch`, with
/// `room` around it: what the shell's orbit camera shows of the same orbit
/// before the player turns it.
pub fn framed(subject: Bounds, yaw: Angle, pitch: Angle, room: f64, aspect: f64) -> Camera {
    ViewOffset::default().camera(&Orbit { subject, yaw, pitch, room }.framing(aspect))
}

/// The player's own view of a subject that may move: the picture they took
/// over from the screen's camera, as an orbit around the subject, and what
/// they changed of it since ([`ViewOffset`], the shell's own measure, so a
/// drag turns this view by the same angle as the other screens' views).
///
/// The view turns about the point the screen's camera looked at, which goes
/// with the subject. The following camera looks below the plane, so that
/// the plane shows above the middle of the picture: that point is the one
/// of the line of sight nearest the plane, so a turn keeps the plane in the
/// picture. It may lie below the floor: at rest always, and after a landing
/// when the view was taken over in flight (by 0.62 m in a case the random
/// player found). The orbit camera keeps its eye above the floor for any
/// target (`paper_render::OrbitCamera`). A point on the floor instead, where
/// the same line of sight meets it, would show the same picture, but it
/// lies in front of the plane, and a turn about it swings the plane out of
/// the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnView {
    /// The orbit of the picture the player took over, around the place the
    /// subject had then.
    taken: Orbit,
    /// From the subject to the point the view looked at.
    aside: DVec3,
    /// The player's turns, zooms and moves since they took the view over.
    offset: ViewOffset,
}

impl OwnView {
    /// The view of `camera`, the picture now on screen in a view `aspect`
    /// times as wide as high, around `subject`.
    pub fn from(camera: &Camera, subject: DVec3, aspect: f64) -> OwnView {
        OwnView { taken: Orbit::showing(camera, aspect), aside: camera.target - subject, offset: ViewOffset::default() }
    }

    /// The orbit of the view while the subject is at `subject`.
    fn orbit(&self, subject: DVec3) -> Orbit {
        Orbit { subject: Bounds { centre: subject + self.aside, ..self.taken.subject }, ..self.taken }
    }

    /// The camera of the view while the subject is at `subject`, in a view
    /// `aspect` times as wide as high.
    pub fn camera(&self, subject: DVec3, aspect: f64) -> Camera {
        self.offset.camera(&self.orbit(subject).framing(aspect))
    }

    /// Turns the view by a drag of `turn` points, zooms it by `zoom` (below
    /// 1 closer) and by a wheel scroll of `scroll` points, and moves it with
    /// a drag of two fingers of `pan` points in a view `height` points high.
    pub fn steer(&mut self, subject: DVec3, aspect: f64, height: f64, steer: Steered) {
        let framing = self.orbit(subject).framing(aspect);
        self.offset.turn(&framing, steer.turn);
        self.offset.scroll(steer.scroll);
        self.offset.zoom(1.0 / steer.zoom);
        self.offset.pan(&framing, steer.pan, height);
    }
}

/// What the player does to their own view in one frame ([`OwnView::steer`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steered {
    pub turn: [f64; 2],
    pub scroll: f64,
    pub zoom: f64,
    pub pan: [f64; 2],
}

#[cfg(test)]
mod tests {
    use paper_render::ViewRect;

    use super::*;

    /// The radius of a dart.
    const RADIUS: f64 = 0.16;

    fn stage(hall: &Hall, aspect: f64) -> Stage<'_> {
        Stage { hall, aspect, radius: RADIUS }
    }

    fn hand() -> Camera {
        Camera { eye: DVec3::new(-1.1, 2.0, -0.3), target: DVec3::new(0.0, 1.8, 0.0), fov_y: view::FIELD_OF_VIEW }
    }

    fn settled(shot: &Shot, hall: &Hall, aspect: f64) -> Camera {
        let mut follow = Follow::from(&hand());
        follow.cut_to(shot, &stage(hall, aspect));
        follow.camera(shot.subject, &stage(hall, aspect))
    }

    fn ndc(camera: &Camera, point: DVec3, aspect: f64) -> DVec3 {
        camera.to_ndc_in(point, ViewRect::FULL, aspect).expect("in front of the camera")
    }

    fn in_picture(camera: &Camera, point: DVec3, aspect: f64) -> bool {
        camera.to_ndc_in(point, ViewRect::FULL, aspect).is_some_and(|ndc| ndc.x.abs() < 0.95 && ndc.y.abs() < 0.95)
    }

    /// How large a plane of [`RADIUS`] at `plane` shows: its length as a
    /// share of the picture's height.
    fn size_in_picture(camera: &Camera, plane: DVec3) -> f64 {
        let half_height = camera.eye.distance(plane) * (view::FIELD_OF_VIEW.radians() / 2.0).tan();
        RADIUS / half_height
    }

    /// The shadow of a point, as the sun of the hall casts it.
    fn shadow(position: DVec3) -> DVec3 {
        position - DVec3::new(-0.8, 1.0, -0.6) * position.y
    }

    /// On a desktop, on a phone held upright and on one held sideways, for
    /// throws along the hall and aside: the plane shows large and above the
    /// middle, the camera looks from its lit side, and the shadow is in the
    /// picture up to 5 m of height, unless the throw goes far to the right.
    #[test]
    fn a_plane_in_flight_shows_large_with_its_shadow_from_its_lit_side() {
        let hall = paper_geom::HALL;
        for aspect in [736.0 / 650.0, 390.0 / 600.0, 500.0 / 250.0] {
            for degrees in [0.0_f64, 30.0, -30.0] {
                let along = DVec3::new(degrees.to_radians().cos(), 0.0, degrees.to_radians().sin());
                for height in [0.3, 1.8, 3.0, 5.0] {
                    let plane = DVec3::new(20.0, height, 1.0);
                    let camera = settled(&Shot::flight(plane, along * 7.0, 1.0, along), &hall, aspect);
                    let at = ndc(&camera, plane, aspect);
                    assert!(at.x.abs() < 0.05 && (at.y - FLIGHT_PLACE.1).abs() < 0.05, "{at} at {height} m, {aspect}");
                    assert!(size_in_picture(&camera, plane) > 0.15, "the plane is large: {aspect}, {height} m");
                    let shadow_shows = in_picture(&camera, shadow(plane), aspect);
                    assert!(
                        shadow_shows || (degrees > 0.0 && height > 1.0),
                        "shadow at {height} m, {aspect}, {degrees}°"
                    );
                    let from = (camera.eye - plane).normalize();
                    assert!(from.dot(DVec3::new(-0.8, 1.0, -0.6).normalize()) > 0.5, "from the sun's side: {from}");
                    assert!(from.dot(-along) > 0.3 && from.dot(DVec3::Y.cross(along)) > 0.5, "behind, to the left");
                }
            }
        }
    }

    /// A plane that dives turns its top away from a camera behind it. The
    /// camera rises with the dive and still sees the top, which the sun
    /// lights, in flight and in a replay that stands still.
    #[test]
    fn the_camera_sees_the_top_of_a_plane_that_dives() {
        let hall = paper_geom::HALL;
        let plane = DVec3::new(20.0, 1.2, 1.0);
        for degrees in [0.0_f64, 15.0, 30.0, 45.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let velocity = (DVec3::X * cos - DVec3::Y * sin) * 7.0;
            let top = DVec3::X * sin + DVec3::Y * cos;
            let camera = settled(&Shot::flight(plane, velocity, 1.0, DVec3::X), &hall, 1.4);
            let from = (camera.eye - plane).normalize();
            assert!(from.dot(top) > 0.05, "at {degrees}° down the camera sees the top: {}", from.dot(top));
            let paused = settled(&Shot::flight(plane, velocity, 0.0, DVec3::X), &hall, 1.4);
            let from_paused = (paused.eye - plane).normalize();
            assert!(from.dot(from_paused) > 0.999, "a paused replay looks from the same side");
            assert!(in_picture(&camera, plane, 1.4) && size_in_picture(&camera, plane) > 0.15);
        }
    }

    /// Near every side of the hall, the camera is inside it, clear of the
    /// beams under the roof, also near the eaves, and the plane stays in
    /// the picture.
    #[test]
    fn the_camera_never_leaves_the_hall() {
        let hall = paper_geom::HALL;
        let places = [
            DVec3::new(-8.6, 0.2, 0.0),
            DVec3::new(0.0, 1.8, 0.0),
            DVec3::new(50.0, 14.6, 0.0),
            DVec3::new(40.0, 3.0, -14.7),
            DVec3::new(40.0, 0.1, 14.7),
            DVec3::new(110.5, 2.0, 0.0),
            // Up under the roof near the eaves, where the roof is lower
            // than the ridge.
            DVec3::new(40.0, 7.4, 13.6),
            DVec3::new(41.0, 7.0, -13.9),
        ];
        // How high the roof is above the floor at `z` across the hall.
        let roof = |z: f64| hall.wall_height + hall.rise * (1.0 - (z / hall.half_width).powi(2)).max(0.0).sqrt();
        let beam = hall.arch.depth;
        for place in places {
            for velocity in [DVec3::X * 9.0, DVec3::NEG_X * 5.0, DVec3::Z * 6.0, DVec3::NEG_Z * 6.0, DVec3::Y * 8.0] {
                for shot in [Shot::flight(place, velocity, 1.0, DVec3::X), Shot::rest(place, DVec3::X, (-0.4, 0.3))] {
                    let camera = settled(&shot, &hall, 1.5);
                    let eye = camera.eye;
                    assert!(eye.y >= CLEARANCE - 1e-9, "{place}: {eye}");
                    assert!(eye.y <= roof(eye.z) - beam - CLEARANCE + 1e-9, "under the roof and its beams: {eye}");
                    assert!(eye.z.abs() <= hall.half_width - beam - CLEARANCE + 1e-9, "{place}: {eye}");
                    assert!(eye.x >= hall.start + CLEARANCE - 1e-9, "{place}: {eye}");
                    assert!(eye.x <= hall.end - CLEARANCE + 1e-9, "{place}: {eye}");
                    assert!(in_picture(&camera, place, 1.5), "the plane at {place} is seen from {eye}");
                }
            }
        }
    }

    /// A release at any strength: the camera starts from the picture of the
    /// hand without a jump, the plane pulls away and stays in the picture,
    /// and after the catch-up it shows large from alongside.
    #[test]
    fn the_camera_leaves_the_hand_without_a_jerk_and_catches_up() {
        let hall = paper_geom::HALL;
        let release = DVec3::new(0.0, 1.8, 0.0);
        let dt = 1.0 / 60.0;
        for speed in [5.0, 9.0, 27.0] {
            for aspect in [1.5, 0.6] {
                let velocity = DVec3::new(speed * 0.98, speed * 0.17, 0.0);
                let at = |time: f64| release + velocity * time;
                let stage = stage(&hall, aspect);
                let mut follow = Follow::from(&hand());
                let (mut last, mut step) = (hand().eye, 0.0_f64);
                for frame in 1..=150 {
                    let plane = at(f64::from(frame) * dt);
                    follow.follow(&Shot::flight(plane, velocity, 1.0, DVec3::X), &stage, dt);
                    let camera = follow.camera(plane, &stage);
                    let moved = camera.eye.distance(last);
                    // No frame moves the eye much faster than the one before.
                    assert!(moved < step + speed * dt * 0.2 + 1e-3, "{speed} m/s, frame {frame}: {step} then {moved}");
                    (last, step) = (camera.eye, moved);
                    assert!(in_picture(&camera, plane, aspect), "{speed} m/s, {aspect}: frame {frame}");
                    if frame == 12 {
                        assert!(camera.eye.x < 0.5 * plane.x, "at first the plane pulls away: {}", camera.eye);
                    }
                }
                let plane = at(2.5);
                let camera = follow.camera(plane, &stage);
                assert!(size_in_picture(&camera, plane) > 0.14, "{speed} m/s: caught up, the plane shows large");
                assert!((camera.eye - plane).normalize().dot(DVec3::NEG_Z) > 0.5, "from alongside: {}", camera.eye);
            }
        }
    }

    /// The plane stops dead where it lands. The camera does not: it runs
    /// on, slows down and comes to rest on the plane, at its place beside
    /// the result card.
    #[test]
    fn the_camera_comes_to_rest_on_the_landed_plane_without_a_jerk() {
        let hall = paper_geom::HALL;
        let stage = stage(&hall, 1.2);
        let velocity = DVec3::new(6.0, -2.0, 0.0);
        let touch = DVec3::new(9.0, 0.03, 0.4);
        let mut follow = Follow::from(&hand());
        follow.cut_to(&Shot::flight(touch, velocity, 1.0, DVec3::X), &stage);
        let dt = 1.0 / 60.0;
        let place = (-0.4, 0.35);
        let rest = Shot::rest(touch, DVec3::X, place);
        let (mut last, mut step) = (follow.camera(touch, &stage).eye, velocity.length() * dt);
        for frame in 1..=180 {
            follow.follow(&rest, &stage, dt);
            let camera = follow.camera(touch, &stage);
            let moved = camera.eye.distance(last);
            assert!(moved < step + 0.02, "frame {frame}: the eye moved {step} m, then {moved} m");
            assert!(in_picture(&camera, touch, 1.2), "frame {frame}");
            (last, step) = (camera.eye, moved);
        }
        assert!(step < 1e-4, "after three seconds the camera stands still: {step}");
        let camera = follow.camera(touch, &stage);
        let at = ndc(&camera, touch, 1.2);
        assert!((at.x - place.0).abs() < 0.03 && (at.y - place.1).abs() < 0.03, "beside the card: {at}");
        assert!(size_in_picture(&camera, touch) > 0.2, "and large");
        assert!(camera.eye.y > touch.y + 0.4, "seen from above: {}", camera.eye);
    }

    /// The eye of a camera that follows a climbing dart, thrown at 20 m/s
    /// and shown in slow motion at first, never speeds up while the dart
    /// slows down on screen: the hall does not stream past faster while the
    /// dart climbs (request 78).
    #[test]
    fn the_eye_does_not_speed_up_while_the_plane_slows_down() {
        let hall = paper_geom::HALL;
        let stage = stage(&hall, 1.6);
        let mut follow = Follow::from(&hand());
        let (mut at, mut velocity) = (DVec3::new(0.0, 1.8, 0.0), DVec3::new(17.8, 9.7, 0.0));
        let dt = 1.0 / 60.0;
        let (mut eye, mut eye_speed, mut shown_before) = (follow.camera(at, &stage).eye, 0.0, 0.0);
        let mut slowed = 0;
        for frame in 0..120 {
            let pace = flight_pace(f64::from(frame) * dt);
            // Gravity and a drag that slows the dart down as a climb does.
            velocity += (DVec3::new(0.0, -9.81, 0.0) - velocity * (0.06 * velocity.length())) * dt * pace;
            at += velocity * dt * pace;
            follow.follow(&Shot::flight(at, velocity, pace, DVec3::X), &stage, dt);
            let now = follow.camera(at, &stage).eye;
            let (moved, shown) = ((now - eye).length() / dt, velocity.length() * pace);
            if shown < shown_before {
                slowed += 1;
                assert!(moved <= eye_speed + 1e-6, "frame {frame}: the eye sped up to {moved} m/s from {eye_speed}");
            }
            (eye, eye_speed, shown_before) = (now, moved, shown);
        }
        assert!(slowed >= 50, "the dart slowed down on screen in many frames: {slowed}");
    }

    /// The pace of the release's slow motion, by the time of the player.
    fn flight_pace(seconds: f64) -> f64 {
        crate::throw_stage::flight::release_pace(seconds * crate::throw_stage::flight::RELEASE_PACE)
    }

    #[test]
    fn many_short_frames_move_the_camera_as_far_as_one_long_one() {
        let hall = paper_geom::HALL;
        let stage = stage(&hall, 1.5);
        let rest = Shot::rest(DVec3::new(20.0, 0.0, 1.0), DVec3::X, (0.0, 0.0));
        let mut start = Follow::from(&hand());
        start.cut_to(&Shot::flight(DVec3::new(19.0, 0.5, 1.0), DVec3::new(6.0, -1.0, 0.5), 1.0, DVec3::X), &stage);
        let (mut once, mut often) = (start, start);
        once.follow(&rest, &stage, 0.1);
        for _ in 0..10 {
            often.follow(&rest, &stage, 0.01);
        }
        assert!(once.eye.at.distance(often.eye.at) < 1e-9 && once.look.at.distance(often.look.at) < 1e-9);
        let before = once;
        once.follow(&rest, &stage, 0.0);
        assert_eq!(once, before, "no time, no move");
    }

    /// The view the player takes over is the picture on screen, to the
    /// last digit, and it goes with a subject that moves. Turning and
    /// zooming it is the shell's orbit camera's work (`view::ViewOffset`).
    #[test]
    fn the_player_s_own_view_starts_from_the_picture_on_screen_and_goes_with_the_subject() {
        let hall = paper_geom::HALL;
        let plane = DVec3::new(12.0, 2.0, -1.0);
        let aspect = 1.4;
        let on_screen = settled(&Shot::flight(plane, DVec3::X * 6.0, 1.0, DVec3::X), &hall, aspect);
        let own = OwnView::from(&on_screen, plane, aspect);
        let shown = |subject: DVec3| own.camera(subject, aspect);
        let taken = shown(plane);
        assert!(taken.eye.distance(on_screen.eye) < 1e-9 && taken.target.distance(on_screen.target) < 1e-9);

        let later = plane + DVec3::new(3.0, -1.0, 0.5);
        let moved = shown(later);
        assert!((moved.eye - taken.eye).distance(later - plane) < 1e-9, "the view goes with the plane");
        assert!((moved.target - taken.target).distance(later - plane) < 1e-9);
    }

    #[test]
    fn a_still_view_is_the_orbit_camera_s_before_any_turn() {
        let subject = Bounds { centre: DVec3::new(0.0, 1.8, 0.0), radius: RADIUS };
        let camera = framed(subject, Angle::from_degrees(-14.0), Angle::from_degrees(9.0), 2.6, 1.3);
        assert_eq!(camera.target, subject.centre);
        assert!(
            camera.eye.x < -0.5 && camera.eye.z < 0.0 && camera.eye.y > 1.8,
            "over the left shoulder: {}",
            camera.eye
        );
        assert!(in_picture(&camera, subject.centre, 1.3));
    }
}
