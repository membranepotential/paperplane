//! The camera that follows a flight (D18 "Flying").
//!
//! It stands behind and above the plane, looks ahead along the path, keeps
//! the plane and its shadow on the floor in the picture, moves smoothly,
//! and stays inside the hall. The player can turn the view instead; then
//! the shell's orbit camera circles the plane until "Follow the plane"
//! brings this one back.

use paper_flight::{Hall, RigidState};
use paper_geom::DVec3;
use paper_render::Camera;

use crate::view;

/// Which camera shows a flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraMode {
    /// The camera of this module.
    #[default]
    Follow,
    /// The shell's orbit camera around the plane, as the player turned it.
    Free,
}

/// The direction to the light that casts the plane's shadow. A copy of the
/// renderer's `sun_direction`, which `paper-render` does not export yet: if
/// the two differ, the shadow may leave the picture on a high flight, and
/// nothing else changes.
const SUN: DVec3 = DVec3::new(-0.8, 1.0, -0.6);

/// The camera looks at a point this many seconds of flight ahead of the
/// plane, at most this many metres, and turns half of the way to it.
const LOOK_AHEAD: f64 = 0.35;
const LOOK_AHEAD_MOST: f64 = 2.0;
/// How far the camera stands from what it shows, at least and at most, in
/// metres. Farther away the plane would be a dot.
const NEAREST: f64 = 2.4;
const FARTHEST: f64 = 11.0;
/// The plane and its shadow stay inside this share of the picture, from
/// its middle to its edge.
const FRAME: f64 = 0.8;
/// Where the camera looks between the plane and its shadow: nearer the plane.
const SHADOW_SHARE: f64 = 0.3;
/// The camera stands this far above the line of flight, as a slope, and
/// this far to the left of it, opposite the shadow.
const RISE: f64 = 0.36;
const ASIDE: f64 = 0.22;
/// The camera keeps this far from the floor, the walls and the ceiling.
const CLEARANCE: f64 = 0.3;
/// Seconds in which the camera closes most of the gap to where it wants to
/// look, and to where it wants to stand. The first is short, so the plane
/// stays in the picture at any speed; the second is long, so the picture
/// does not swing with every wobble of the plane.
const LOOK_SETTLES: f64 = 0.09;
const STAND_SETTLES: f64 = 0.45;
/// Below this speed over the floor, in m/s, the plane has no course, and
/// the camera keeps the one it had.
const NO_COURSE_BELOW: f64 = 0.8;
/// Steps of the two searches in [`wanted`]: each halves what is left.
const SEARCH_STEPS: usize = 12;

/// The following camera at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    /// What the camera looks at.
    target: DVec3,
    /// From the target to the eye.
    arm: DVec3,
    /// The direction over the floor in which the plane last moved. A unit vector.
    course: DVec3,
}

impl Follow {
    /// A camera that starts as `camera`, the picture now on screen, so that
    /// it moves from there to the plane without a cut.
    pub fn from(camera: &Camera) -> Follow {
        Follow { target: camera.target, arm: camera.eye - camera.target, course: DVec3::X }
    }

    /// Moves toward the place for a plane at `state`, for `dt` seconds.
    /// `aspect` is the width of the view over its height.
    pub fn follow(&mut self, state: &RigidState, hall: &Hall, aspect: f64, dt: f64) {
        let level = state.velocity.with_y(0.0);
        if level.length() >= NO_COURSE_BELOW {
            self.course = level.normalize();
        }
        let (target, arm) = wanted(state, self.course, aspect);
        self.target += (target - self.target) * closing(dt, LOOK_SETTLES);
        self.arm += (arm - self.arm) * closing(dt, STAND_SETTLES);
        let eye = upright(inside(self.target + self.arm, hall), self.target, self.course);
        // On its way to that place, and where a wall holds it back, the
        // camera may stand too near to show the plane. Then it looks nearer
        // to the plane, as much as shows it: at the plane itself it always
        // does.
        let (plane, aimed) = (state.position, self.target);
        let toward_plane = |share: f64| aimed.lerp(plane, share);
        if !seen(eye, aimed, plane, aspect) {
            self.target = toward_plane(first(0.0, 1.0, |share| seen(eye, toward_plane(share), plane, aspect)));
        }
        self.arm = upright(eye, self.target, self.course) - self.target;
    }

    /// Jumps to the place for a plane at `state`, as after a cut.
    pub fn cut_to(&mut self, state: &RigidState, hall: &Hall, aspect: f64) {
        self.follow(state, hall, aspect, f64::INFINITY);
    }

    pub fn camera(&self) -> Camera {
        Camera { eye: self.target + self.arm, target: self.target, fov_y: view::FIELD_OF_VIEW }
    }
}

/// The share of a gap that closes in `dt` seconds when most of it closes in
/// `settles` seconds. The same whether the time passes in one frame or many.
fn closing(dt: f64, settles: f64) -> f64 {
    1.0 - (-dt.max(0.0) / settles).exp()
}

/// Where the plane's shadow falls on the floor.
fn shadow(position: DVec3) -> DVec3 {
    position - SUN * (position.y.max(0.0) / SUN.y)
}

/// Where a camera for a plane at `state` on `course` looks, and where it
/// stands relative to that point: behind the plane, as near as shows the
/// plane and its shadow.
fn wanted(state: &RigidState, course: DVec3, aspect: f64) -> (DVec3, DVec3) {
    let plane = state.position;
    let ahead = (state.velocity * LOOK_AHEAD).clamp_length_max(LOOK_AHEAD_MOST) / 2.0;
    let to_shadow = shadow(plane) - plane;
    let left = DVec3::Y.cross(course);
    let back = (-course + DVec3::Y * RISE + left * ASIDE).normalize();
    // The picture from `distance` that holds the plane and `share` of the
    // way to its shadow: where it looks, where it stands, and whether it
    // holds both.
    let framing = |share: f64, distance: f64| {
        let far = plane + to_shadow * share;
        let centre = plane.lerp(far, SHADOW_SHARE) + ahead;
        let eye = centre + back * distance;
        (centre, eye, seen(eye, centre, plane, aspect) && seen(eye, centre, far, aspect))
    };
    // High up the shadow lies far from the plane. Then the picture holds
    // the plane and as much of the way to the shadow as it can from its
    // greatest distance.
    let share = match framing(1.0, FARTHEST).2 {
        true => 1.0,
        false => 1.0 - first(0.0, 1.0, |less| framing(1.0 - less, FARTHEST).2),
    };
    // The nearest distance that holds both. Stepping back only ever shows more.
    let distance = match framing(share, NEAREST).2 {
        true => NEAREST,
        false => first(NEAREST, FARTHEST, |distance| framing(share, distance).2),
    };
    let (centre, eye, _) = framing(share, distance);
    (centre, eye - centre)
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
    for _ in 0..SEARCH_STEPS {
        let middle = (low + high) / 2.0;
        if holds(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// `eye`, moved back along `course` if it stands straight above or below
/// `target`: seen from there a camera has no "up".
fn upright(eye: DVec3, target: DVec3, course: DVec3) -> DVec3 {
    if (eye - target).with_y(0.0).length() < 0.05 { eye - course * 0.1 } else { eye }
}

/// `eye` moved inside the hall, clear of its sides.
fn inside(eye: DVec3, hall: &Hall) -> DVec3 {
    let low = DVec3::new(-hall.throw_line, 0.0, -hall.width / 2.0) + DVec3::splat(CLEARANCE);
    let high = DVec3::new(hall.length - hall.throw_line, hall.height, hall.width / 2.0) - DVec3::splat(CLEARANCE);
    eye.clamp(low, high.max(low))
}

#[cfg(test)]
mod tests {
    use paper_geom::DQuat;
    use paper_render::ViewRect;

    use super::*;

    fn state(position: DVec3, velocity: DVec3) -> RigidState {
        RigidState { position, velocity, orientation: DQuat::IDENTITY, angular_velocity: DVec3::ZERO }
    }

    fn settled(state: &RigidState, aspect: f64) -> Follow {
        let mut follow = Follow::from(&Camera {
            eye: DVec3::new(-1.0, 2.0, 0.5),
            target: DVec3::new(0.0, 1.8, 0.0),
            fov_y: view::FIELD_OF_VIEW,
        });
        follow.cut_to(state, &Hall::default(), aspect);
        follow
    }

    fn in_picture(camera: &Camera, point: DVec3, aspect: f64) -> bool {
        camera.to_ndc_in(point, ViewRect::FULL, aspect).is_some_and(|ndc| ndc.x.abs() < 0.95 && ndc.y.abs() < 0.95)
    }

    /// On a desktop and on a phone held upright, along the hall and across
    /// it: the plane and its shadow are in the picture, up to the height at
    /// which the two lie too far apart for it.
    #[test]
    fn the_plane_and_its_shadow_are_in_the_picture() {
        let velocities = [DVec3::new(9.0, 0.0, 0.0), DVec3::new(4.0, -1.0, 3.0), DVec3::new(-3.0, 2.0, -4.0)];
        for (aspect, heights) in [(16.0 / 9.0, &[0.05, 1.8, 2.5][..]), (390.0 / 600.0, &[0.05, 1.8])] {
            for &height in heights {
                for velocity in velocities {
                    let plane = state(DVec3::new(30.0, height, 2.0), velocity);
                    let camera = settled(&plane, aspect).camera();
                    assert!(in_picture(&camera, plane.position, aspect), "plane at {height} m, aspect {aspect}");
                    assert!(in_picture(&camera, shadow(plane.position), aspect), "shadow at {height} m, {aspect}");
                    assert!(camera.eye.y > height.min(1.0), "the camera looks from above: {}", camera.eye);
                }
            }
            // Under the roof the shadow is out of reach; the plane is not.
            for velocity in velocities {
                let plane = state(DVec3::new(30.0, 14.0, 2.0), velocity);
                let camera = settled(&plane, aspect).camera();
                assert!(in_picture(&camera, plane.position, aspect), "a high plane moving {velocity}, {aspect}");
            }
        }
    }

    /// Near every side of the hall, the camera is inside it, and the plane
    /// stays in the picture.
    #[test]
    fn the_camera_never_leaves_the_hall() {
        let hall = Hall::default();
        let places = [
            DVec3::new(-1.6, 0.2, 0.0),
            DVec3::new(0.0, 1.8, 0.0),
            DVec3::new(50.0, 14.6, 0.0),
            DVec3::new(40.0, 3.0, -14.7),
            DVec3::new(40.0, 0.1, 14.7),
            DVec3::new(117.5, 2.0, 0.0),
        ];
        for place in places {
            for velocity in [DVec3::X * 9.0, DVec3::NEG_X * 5.0, DVec3::Z * 6.0, DVec3::NEG_Z * 6.0, DVec3::Y * 8.0] {
                let plane = state(place, velocity);
                let camera = settled(&plane, 1.5).camera();
                let eye = camera.eye;
                assert!(eye.y >= CLEARANCE - 1e-9 && eye.y <= hall.height - CLEARANCE + 1e-9, "{place}: {eye}");
                assert!(eye.z.abs() <= hall.width / 2.0 - CLEARANCE + 1e-9, "{place}: {eye}");
                assert!(eye.x >= -hall.throw_line + CLEARANCE - 1e-9, "{place}: {eye}");
                assert!(eye.x <= hall.length - hall.throw_line - CLEARANCE + 1e-9, "{place}: {eye}");
                assert!(in_picture(&camera, place, 1.5), "the plane at {place} moving {velocity} is seen from {eye}");
            }
        }
    }

    #[test]
    fn the_camera_follows_smoothly_and_keeps_up_with_a_fast_plane() {
        let hall = Hall::default();
        let speed = 27.0;
        let at = |time: f64| state(DVec3::new(speed * time, 3.0, 0.0), DVec3::X * speed);
        let mut follow = settled(&at(0.0), 1.5);
        let mut last = follow.camera();
        let dt = 1.0 / 60.0;
        for frame in 1..=120 {
            follow.follow(&at(f64::from(frame) * dt), &hall, 1.5, dt);
            let camera = follow.camera();
            let moved = camera.eye.distance(last.eye);
            assert!(moved < 2.0 * speed * dt, "frame {frame}: the camera jumped {moved} m");
            assert!(in_picture(&camera, at(f64::from(frame) * dt).position, 1.5), "frame {frame}");
            last = camera;
        }
        let behind = at(2.0).position.x - last.eye.x;
        assert!(behind > 1.0 && behind < FARTHEST + 4.0, "the camera stays behind the plane: {behind} m");
        assert!(last.target.x > at(2.0).position.x - 4.0, "and looks at where the plane is: {}", last.target);
    }

    /// From the camera over the thrower's shoulder to its place behind the
    /// plane: the plane is in the picture in every frame of the way.
    #[test]
    fn the_plane_stays_in_the_picture_while_the_camera_leaves_the_hand() {
        let hall = Hall::default();
        let release = DVec3::new(0.0, 1.8, 0.0);
        let velocity = DVec3::new(8.0, 4.0, 1.0);
        let at = |time: f64| state(release + velocity * time - DVec3::Y * (4.9 * time * time), velocity);
        for aspect in [1.5, 0.6] {
            let mut follow = Follow::from(&Camera {
                eye: release + DVec3::new(-0.9, 0.2, 0.25),
                target: release,
                fov_y: view::FIELD_OF_VIEW,
            });
            let dt = 1.0 / 60.0;
            for frame in 1..=70 {
                let plane = at(f64::from(frame) * dt);
                follow.follow(&plane, &hall, aspect, dt);
                assert!(in_picture(&follow.camera(), plane.position, aspect), "frame {frame}, aspect {aspect}");
            }
        }
    }

    #[test]
    fn many_short_frames_move_the_camera_as_far_as_one_long_one() {
        let hall = Hall::default();
        // A step the camera can follow with the plane in its picture all
        // the way: only then is its way the same.
        let plane = state(DVec3::new(20.0, 2.0, 1.0), DVec3::new(6.0, -1.0, 0.5));
        let start = settled(&state(DVec3::new(19.4, 2.1, 0.95), DVec3::new(6.0, -0.5, 0.5)), 1.5);
        let (mut once, mut often) = (start, start);
        once.follow(&plane, &hall, 1.5, 0.1);
        for _ in 0..10 {
            often.follow(&plane, &hall, 1.5, 0.01);
        }
        assert!(once.camera().eye.distance(often.camera().eye) < 1e-9);
        assert!(once.camera().target.distance(often.camera().target) < 1e-9);
    }

    #[test]
    fn a_plane_that_stops_or_climbs_straight_up_keeps_the_camera_where_it_was() {
        let hall = Hall::default();
        let mut follow = settled(&state(DVec3::new(10.0, 2.0, 0.0), DVec3::X * 6.0), 1.5);
        let before = follow.camera();
        follow.follow(&state(DVec3::new(10.0, 2.0, 0.0), DVec3::Y * 0.2), &hall, 1.5, 1.0);
        let after = follow.camera();
        assert!((after.eye - after.target).normalize().dot((before.eye - before.target).normalize()) > 0.99);
        assert!(after.eye.is_finite() && after.target.is_finite());
    }
}
