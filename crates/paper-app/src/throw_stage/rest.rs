//! How a plane comes to rest after its flight (D18 "Landed").
//!
//! The flight model ends a flight at the first contact and has no sliding
//! and no falling over: its last state is a plane that stands on its nose
//! with the tail in the air, hangs at a wall, or has folded up in mid air.
//! A real plane slides a hand's width, tips over and lies on a wing and its
//! keel. [`Rest`] shows that, and it only shows it: the distance and every
//! other number of the flight are the flight model's, and the mark of the
//! first contact stays where the model measured it.

use paper_flight::{Ending, FlightModel, Obstacle, RigidState};
use paper_fold::PlaneGeometry;
use paper_geom::{DQuat, DVec3};
use paper_render::Pose;

/// Seconds a plane on the floor takes to tip over and lie still.
const TIP_TIME: f64 = 0.45;
/// How fast a plane that ended above the floor comes down, in m/s²: a
/// fluttering sheet, not a stone.
const FALL: f64 = 4.0;
/// A plane that touches the floor slides as far as it flew in this many
/// seconds, at most [`LONGEST_SLIDE`] metres.
const SLIDE_TIME: f64 = 0.05;
const LONGEST_SLIDE: f64 = 0.3;
/// A plane that hits a wall drops this far in front of it, in metres.
const BOUNCE: f64 = 0.15;
/// The plane lies this far above the floor, in metres, so the paper does
/// not flicker in it.
const CLEARANCE: f64 = 0.001;
/// How far the search for the way the plane lies looks, in degrees: to
/// either side of wings level, and nose up or down.
const ROLL_REACH: i32 = 100;
const PITCH_REACH: i32 = 30;
const SEARCH_STEP: usize = 2;
/// Of two ways to lie that are as low, the plane takes the one nearer to
/// how it came down: this many metres count for a radian of turning.
const NEARNESS: f64 = 1e-3;

/// The way a plane comes to rest: from its pose at the end of the flight to
/// lying on the floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    /// The corners of the plane from its centre of mass, in its own frame.
    corners: Vec<DVec3>,
    /// The centre of mass in the frame of the geometry.
    centre: DVec3,
    from: DQuat,
    to: DQuat,
    /// The centre of mass at the end of the flight.
    start: DVec3,
    /// How far the centre of mass moves over the floor.
    slide: DVec3,
    /// How high the lowest corner was at the end of the flight.
    height: f64,
    /// Seconds until the plane lies still.
    duration: f64,
}

impl Rest {
    /// How the plane of `geometry` comes to rest after a flight that ended
    /// with `ending` in the state `last`.
    pub fn after(ending: &Ending, last: &RigidState, model: &FlightModel, geometry: &PlaneGeometry) -> Rest {
        let centre = model.center_of_mass();
        let corners: Vec<DVec3> =
            geometry.panels().iter().flat_map(|panel| panel.outline().iter().map(|corner| *corner - centre)).collect();
        let over_floor = last.velocity.with_y(0.0);
        let track = over_floor.normalize_or_zero();
        let slid = |over_floor: DVec3| over_floor.normalize_or_zero() * (over_floor.length() * SLIDE_TIME).min(LONGEST_SLIDE);
        let slide = match ending.landing().map(|landing| landing.obstacle) {
            // A beam stands in the way like a wall: the plane drops back
            // from it, not through it (review R16).
            Some(Obstacle::BackWall | Obstacle::FarWall | Obstacle::SideWall | Obstacle::RoofBeam) => -track * BOUNCE,
            // Up at the roof the slide happens while the plane still falls,
            // so a slide outward would carry it through the side wall or an
            // arch near the eaves. It keeps only the part along the hall and
            // inward.
            Some(Obstacle::Roof) => {
                let outward = over_floor.z * last.position.z > 0.0;
                slid(if outward { over_floor.with_z(0.0) } else { over_floor })
            }
            Some(Obstacle::Floor) | None => slid(over_floor),
        };
        let from = last.orientation;
        let height = last.position.y + lowest(&corners, from);
        let fall = (2.0 * height.max(0.0) / FALL).sqrt();
        Rest {
            to: lying(&corners, from, track),
            corners,
            centre,
            from,
            start: last.position,
            slide,
            height,
            duration: TIP_TIME.max(fall),
        }
    }

    /// Seconds from the end of the flight until the plane lies still.
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Where the renderer draws the plane `seconds` after the end of the
    /// flight. At 0 that is the pose of the flight's last state.
    pub fn pose(&self, seconds: f64) -> Pose {
        let (rotation, centre) = self.placed(seconds);
        Pose { rotation, translation: centre - rotation * self.centre }
    }

    /// Where the centre of mass of the plane is `seconds` after the end of
    /// the flight.
    pub fn centre(&self, seconds: f64) -> DVec3 {
        self.placed(seconds).1
    }

    /// Where the centre of mass of the plane is once it lies still.
    pub fn lies_at(&self) -> DVec3 {
        self.centre(self.duration)
    }

    /// The orientation of the plane and its centre of mass.
    fn placed(&self, seconds: f64) -> (DQuat, DVec3) {
        let seconds = seconds.clamp(0.0, self.duration);
        // Fast at first and without a jerk at the end, like something that
        // loses its speed to friction.
        let left = 1.0 - seconds / self.duration;
        let done = 1.0 - left * left * left;
        let rotation = self.from.slerp(self.to, done);
        // The lowest corner falls to the floor, or rises onto it if the
        // flight model let it sink in before it called the contact.
        let height = match self.height > CLEARANCE {
            true => (self.height - FALL * seconds * seconds / 2.0).max(CLEARANCE),
            false => self.height + (CLEARANCE - self.height) * done,
        };
        let over_floor = self.start + self.slide * done;
        (rotation, over_floor.with_y(height - lowest(&self.corners, rotation)))
    }
}

/// How far below the centre of mass the lowest corner is when the plane is
/// turned by `rotation`: a negative height.
fn lowest(corners: &[DVec3], rotation: DQuat) -> f64 {
    corners.iter().map(|corner| (rotation * *corner).y).reduce(f64::min).unwrap_or(0.0)
}

/// The way the plane lies on the floor: of the attitudes it can tip into
/// from `from`, the one with the lowest centre of mass. It keeps the
/// direction of its nose over the floor, and stays the way up it came down.
/// `track` is the direction it moved over the floor, for a plane that came
/// down with its nose straight up or down.
fn lying(corners: &[DVec3], from: DQuat, track: DVec3) -> DQuat {
    let nose = (from * DVec3::X).with_y(0.0);
    let heading = [nose, track, DVec3::X].into_iter().find(|way| way.length() > 0.3).unwrap_or(DVec3::X);
    let yaw = DQuat::from_rotation_y((-heading.z).atan2(heading.x));
    let on_its_back = (from * DVec3::Y).y < 0.0;
    let level = if on_its_back { std::f64::consts::PI } else { 0.0 };
    let attitudes = (-ROLL_REACH..=ROLL_REACH).step_by(SEARCH_STEP).flat_map(|roll| {
        (-PITCH_REACH..=PITCH_REACH).step_by(SEARCH_STEP).map(move |pitch| {
            yaw * DQuat::from_rotation_z(f64::from(pitch).to_radians())
                * DQuat::from_rotation_x(level + f64::from(roll).to_radians())
        })
    });
    let cost = |attitude: &DQuat| -lowest(corners, *attitude) + NEARNESS * attitude.angle_between(from);
    attitudes.min_by(|a, b| cost(a).total_cmp(&cost(b))).unwrap_or(from)
}

#[cfg(test)]
mod tests {
    use paper_flight::{FoldUp, Landing};
    use paper_fold::fixtures::dart;

    use super::*;
    use crate::throw_stage::flight;

    fn model() -> FlightModel {
        FlightModel::new(&dart()).expect("the dart flies")
    }

    fn landed(obstacle: Obstacle, point: DVec3) -> Ending {
        Ending::Landed(Landing { time: 1.0, point, distance: point.x, obstacle })
    }

    /// A dart that touches the floor nose first, 20° nose down, banked 10°.
    fn nose_down() -> RigidState {
        let orientation = DQuat::from_rotation_y(-0.2) * DQuat::from_rotation_z(-0.35) * DQuat::from_rotation_x(0.17);
        let velocity = DVec3::new(5.0, -2.0, 1.0);
        let mut state = RigidState { position: DVec3::ZERO, velocity, orientation, angular_velocity: DVec3::ZERO };
        let model = model();
        let corners = world_corners(&flight::pose(&state, &model));
        state.position.y -= corners.iter().map(|corner| corner.y).fold(f64::INFINITY, f64::min);
        state.position += DVec3::new(8.0, 0.0, 0.5);
        state
    }

    fn world_corners(pose: &Pose) -> Vec<DVec3> {
        let dart = dart();
        dart.panels()
            .iter()
            .flat_map(|panel| panel.outline().iter().map(|corner| pose.transform_point(*corner)))
            .collect()
    }

    fn lowest_corner(pose: &Pose) -> f64 {
        world_corners(pose).iter().map(|corner| corner.y).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_plane_on_the_floor_starts_as_the_flight_left_it_and_tips_over_onto_the_floor() {
        let (model, last) = (model(), nose_down());
        let rest = Rest::after(&landed(Obstacle::Floor, last.position), &last, &model, &dart());
        let (start, flown) = (rest.pose(0.0), flight::pose(&last, &model));
        assert!(start.translation.distance(flown.translation) < 1e-9, "no jump at the landing");
        assert!(start.rotation.angle_between(flown.rotation) < 1e-6);
        assert_eq!(rest.duration(), TIP_TIME);

        let mut before = start;
        for frame in 1..=40 {
            let pose = rest.pose(f64::from(frame) / 60.0);
            let low = lowest_corner(&pose);
            assert!((-1e-9..0.002).contains(&low), "frame {frame}: the lowest corner is at {low} m");
            let turned = pose.rotation.angle_between(before.rotation);
            assert!(turned < 0.2, "frame {frame}: it turns {turned} rad, no jerk");
            before = pose;
        }
        let lying = rest.pose(rest.duration());
        assert_eq!(rest.pose(60.0), lying, "then it lies still");
        assert!(lying.rotation.angle_between(start.rotation) > 0.3, "it tipped over");
        let height = |pose: &Pose| pose.transform_point(model.center_of_mass()).y;
        assert!(height(&lying) < height(&start) - 0.01, "onto its side: {} then {}", height(&start), height(&lying));
        // On a wing and the keel: several corners touch the floor.
        let touching = world_corners(&lying).iter().filter(|corner| corner.y < 0.004).count();
        assert!(touching >= 3, "{touching} corners on the floor");
        assert!((lying.rotation * DVec3::Y).y > 0.0, "it stays the way up it came down");
        let nose = |pose: &Pose| (pose.rotation * DVec3::X).with_y(0.0).normalize();
        assert!(nose(&lying).dot(nose(&start)) > 0.99, "and keeps the direction of its nose");
    }

    #[test]
    fn it_slides_a_little_the_way_it_flew_and_no_further_than_a_hand_s_width() {
        let (model, last) = (model(), nose_down());
        let rest = Rest::after(&landed(Obstacle::Floor, last.position), &last, &model, &dart());
        let slid = (rest.lies_at() - last.position).with_y(0.0);
        assert!((slid.length() - last.velocity.with_y(0.0).length() * SLIDE_TIME).abs() < 1e-9, "{slid}");
        assert!(slid.normalize().dot(last.velocity.with_y(0.0).normalize()) > 0.999);
        let fast = RigidState { velocity: DVec3::new(25.0, -1.0, 0.0), ..last };
        let rest = Rest::after(&landed(Obstacle::Floor, fast.position), &fast, &model, &dart());
        assert!(((rest.lies_at() - fast.position).with_y(0.0).length() - LONGEST_SLIDE).abs() < 1e-9);
    }

    #[test]
    fn a_plane_that_ended_above_the_floor_comes_down_to_it() {
        let model = model();
        let high = RigidState { position: DVec3::new(30.0, 3.0, 0.0), velocity: DVec3::X * 6.0, ..nose_down() };
        let at_wall = Rest::after(&landed(Obstacle::FarWall, high.position), &high, &model, &dart());
        assert!(at_wall.duration() > 1.0 && at_wall.duration() < 2.0, "{} s for 3 m", at_wall.duration());
        let heights: Vec<f64> = (0..=20).map(|step| lowest_corner(&at_wall.pose(f64::from(step) * 0.1))).collect();
        assert!(heights.windows(2).all(|pair| pair[1] <= pair[0] + 1e-9), "it only falls: {heights:?}");
        assert!(heights[20] < 0.002 && heights[0] > 2.5);
        assert!(at_wall.lies_at().x < high.position.x - 0.1, "it drops in front of the wall");

        let folded = Ending::FoldedUp(FoldUp {
            time: 0.4,
            position: high.position,
            member: paper_flight::structure::Member::Part(0),
            load_factor: 14.0,
        });
        let rest = Rest::after(&folded, &high, &model, &dart());
        assert!(lowest_corner(&rest.pose(rest.duration())) < 0.002, "a folded plane comes down too");
    }

    /// After a hit on the roof near the eaves, moving outward, the plane
    /// does not slide toward the side wall; after a hit on a beam it drops
    /// back from the beam, as from a wall (review R16).
    #[test]
    fn a_plane_that_hit_the_roof_or_a_beam_comes_down_inside_the_hall() {
        let model = model();
        let up = RigidState {
            position: DVec3::new(20.0, 7.9, 13.8),
            velocity: DVec3::new(4.0, 2.0, 6.0),
            ..nose_down()
        };
        let roof = Rest::after(&landed(Obstacle::Roof, up.position), &up, &model, &dart());
        let lies = roof.lies_at();
        assert!(lies.z <= up.position.z + 1e-9, "no slide toward the side wall: {lies}");
        assert!(lies.x > up.position.x, "it still slides on along the hall: {lies}");
        let inward = RigidState { velocity: DVec3::new(4.0, 2.0, -6.0), ..up };
        let roof = Rest::after(&landed(Obstacle::Roof, inward.position), &inward, &model, &dart());
        assert!(roof.lies_at().z < inward.position.z, "a slide inward stays: {}", roof.lies_at());

        let beam = Rest::after(&landed(Obstacle::RoofBeam, up.position), &up, &model, &dart());
        let back = (beam.lies_at() - up.position).with_y(0.0);
        assert!((back.length() - BOUNCE).abs() < 1e-9, "it drops {} m in front of the beam", back.length());
        assert!(back.dot(up.velocity.with_y(0.0)) < 0.0, "back from the beam, not through it: {back}");
    }

    #[test]
    fn a_plane_on_its_back_stays_on_its_back() {
        let model = model();
        let mut last = nose_down();
        last.orientation = DQuat::from_rotation_x(3.0);
        last.position.y = 0.2;
        let rest = Rest::after(&landed(Obstacle::Floor, last.position), &last, &model, &dart());
        assert!((rest.pose(rest.duration()).rotation * DVec3::Y).y < 0.0);
    }
}
