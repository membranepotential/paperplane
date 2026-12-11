//! Lanchester's phugoid with drag: the path of a point that stands for a
//! plane thrown at some speed, for [`Handling::throw_speeds`] and
//! [`Handling::reach`] (D24, D36).

#[cfg(doc)]
use super::Handling;
use super::STEEP;

/// A path that has turned this far above the horizon has gone over the top,
/// radians (120°): the plane loops.
const OVER_THE_TOP: f64 = 2.0 * std::f64::consts::FRAC_PI_3;

/// The speed range is looked for between these multiples of the level
/// speed. Below a fifth of it the plane has a twenty-fifth of the lift it
/// needs; eight times it is beyond any throw of a plane that glides at
/// walking pace or faster.
const SPEED_MULTIPLES: (f64, f64) = (0.2, 8.0);

/// Steps of the bisections for the ends of the speed range: the range is
/// then exact to a millionth of the level speed.
const BISECTIONS: usize = 24;

/// Time step of [`swing`], in units of level speed over gravity. One swing
/// of the phugoid lasts `π√2 ≈ 4.4` of them; halving the step moves the
/// ends of the speed range by less than a thousandth.
const SWING_STEP: f64 = 0.01;

/// A swing is followed for this long, in the same units: one and a half
/// periods of the phugoid, in which the path has both climbed and dived.
const SWING_TIME: f64 = 6.7;

/// Slower than this share of its level speed the point of [`swing`] has
/// stopped: it has a four-hundredth of the lift it needs.
const STOPPED: f64 = 0.05;

/// The steepest climb and the steepest descent, radians, of the path of a
/// plane thrown level at `multiple` times its level speed.
///
/// This is Lanchester's phugoid with what a real plane adds to it: a point
/// with the plane's weight and the glide ratio `ratio` whose lift is `λ`
/// times the lift of the trim at the same speed. A plane that keeps its
/// angle of attack has `λ = 1` (Lanchester 1908). A real one gives way
/// while its path curves and reaches the share `pull_up` of the turn
/// ([`Handling::pull_up`]); the share `drag_from_lift` of its drag grows
/// with the square of its lift ([`Handling::drag_from_lift`]). With the speed `v` in
/// units of the level speed, the path angle `θ` and the time in units of
/// level speed over gravity:
///
/// ```text
/// λ     = pull_up + (1 − pull_up) · cos θ / v²
/// dv/dt = −sin θ − v² / ratio · (1 − drag_from_lift + drag_from_lift · λ²)
/// dθ/dt = (λ · v² − cos θ) / v
/// ```
///
/// Without drag and with `pull_up = 1` the path swings by 30° for a throw
/// at 0.62 or 1.34 times the level speed and loops from √3 times on. Drag
/// makes a slow throw dip further, because the plane settles on its glide
/// path below the horizon, and takes the speed off a fast throw before it
/// is over the top.
fn swing(multiple: f64, trim: &Response) -> (f64, f64) {
    let mut point = Point { v: multiple, theta: 0.0, x: 0.0, y: 0.0 };
    let (mut up, mut down) = (0.0_f64, 0.0_f64);
    let mut time = 0.0;
    while time < SWING_TIME && point.theta < OVER_THE_TOP {
        // A point that has lost its speed is carried by nothing: it falls.
        if point.v < STOPPED {
            return (up, std::f64::consts::FRAC_PI_2);
        }
        point = point.step(trim);
        time += SWING_STEP;
        up = up.max(point.theta);
        down = down.min(point.theta);
    }
    (up, -down)
}

/// The point of [`swing`] is followed at most this long when it is thrown
/// toward the floor ([`reach`]), in units of level speed over gravity: two
/// hundred swings of the phugoid. A paper plane released at head height is
/// down after a few.
const REACH_TIME: f64 = 1000.0;

/// How far the point of [`swing`] carries a throw at `multiple` times the
/// level speed whose path starts `elevation` radians above the horizon,
/// `height` above the floor; lengths in units of the square of the level
/// speed over gravity. `None` if the path goes over the top before the
/// point reaches the floor, or if it is still in the air after
/// [`REACH_TIME`]. A point that has lost its speed falls where it is.
pub(super) fn reach(multiple: f64, elevation: f64, height: f64, trim: &Response) -> Option<f64> {
    let mut point = Point { v: multiple, theta: elevation, x: 0.0, y: height };
    let mut time = 0.0;
    loop {
        if point.theta >= OVER_THE_TOP || time > REACH_TIME {
            return None;
        }
        if point.v < STOPPED {
            return Some(point.x);
        }
        let next = point.step(trim);
        if next.y <= 0.0 {
            // The floor lies between the two points.
            let share = point.y / (point.y - next.y);
            return Some(point.x + share * (next.x - point.x));
        }
        point = next;
        time += SWING_STEP;
    }
}

/// The state of the point of [`swing`]: its speed `v` and path angle
/// `theta`, and where it is, `x` along the ground and `y` up.
#[derive(Debug, Clone, Copy)]
struct Point {
    v: f64,
    theta: f64,
    x: f64,
    y: f64,
}

impl Point {
    /// The rates of the speed, the path angle and the position.
    fn rate(&self, trim: &Response) -> [f64; 4] {
        let Response { ratio, pull_up, drag_from_lift } = *trim;
        let (v, theta) = (self.v, self.theta);
        let lift = pull_up + (1.0 - pull_up) * theta.cos() / (v * v);
        let drag = v * v / ratio * (1.0 - drag_from_lift + drag_from_lift * lift * lift);
        [-theta.sin() - drag, (lift * v * v - theta.cos()) / v, v * theta.cos(), v * theta.sin()]
    }

    fn moved(&self, rate: [f64; 4], time: f64) -> Point {
        let [v, theta, x, y] = rate;
        Point { v: self.v + v * time, theta: self.theta + theta * time, x: self.x + x * time, y: self.y + y * time }
    }

    /// One step of [`SWING_STEP`] by the midpoint rule.
    fn step(&self, trim: &Response) -> Point {
        let middle = self.moved(self.rate(trim), SWING_STEP / 2.0);
        self.moved(middle.rate(trim), SWING_STEP)
    }
}

/// What [`swing`] needs to know of a plane.
#[derive(Debug, Clone, Copy)]
pub(super) struct Response {
    /// The glide ratio at the trim.
    pub(super) ratio: f64,
    pub(super) pull_up: f64,
    pub(super) drag_from_lift: f64,
}

/// Whether a level throw at `multiple` times the level speed stays gentle.
fn gentle(multiple: f64, trim: &Response) -> bool {
    let (up, down) = swing(multiple, trim);
    up <= STEEP && down <= STEEP
}

/// The number between `inside` and `outside` at which `holds` stops to hold,
/// where it holds at `inside`.
fn boundary(mut inside: f64, mut outside: f64, holds: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..BISECTIONS {
        let middle = (inside + outside) / 2.0;
        if holds(middle) { inside = middle } else { outside = middle }
    }
    inside
}

impl Response {
    /// The slowest and the fastest gentle throw and the slowest throw that
    /// loops, as multiples of the level speed of the glide. `None` if the
    /// throw at the level speed is not gentle:
    /// the dip that leads into its glide is steeper than 30°. The level
    /// speed is tried because the dip is smallest near it: a slower throw
    /// has further to fall, a faster one dives out of its climb.
    pub(super) fn speed_multiples(&self) -> Option<(f64, f64, f64)> {
        let gentle = |multiple: f64| gentle(multiple, self);
        if !gentle(1.0) {
            return None;
        }
        let slowest = boundary(1.0, SPEED_MULTIPLES.0, gentle);
        let fastest = boundary(1.0, SPEED_MULTIPLES.1, gentle);
        let stays_below = |multiple: f64| swing(multiple, self).0 < OVER_THE_TOP;
        // A plane that does not go over the top below the end of the search
        // gets that end: `boundary` returns it.
        let loops_above = boundary(fastest, SPEED_MULTIPLES.1, stays_below);
        Some((slowest, fastest, loops_above))
    }
}
