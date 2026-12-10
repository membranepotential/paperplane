//! Sideways derivatives of plain wings: what the force model gives for a
//! rectangle with dihedral, a swept wing, a wing with a keel and a wing with
//! a fin, against the values of flight mechanics (the doc, D28).
//!
//! The coefficients follow the textbooks: forces over `q S`, moments over
//! `q S b`, rates as `p b / 2V` and `r b / 2V`, per radian. The sideslip `β`
//! is positive while the wing moves toward its right tip. A positive roll
//! moment lowers the right tip, a positive yaw moment turns the nose to the
//! right. The axes are those of the body, not of the air stream.
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use common::{Coefficients, Motion, Part, Wing, mirrored, part};

fn at(alpha_degrees: f64) -> Motion {
    Motion { alpha: alpha_degrees.to_radians(), ..Motion::default() }
}

/// Chord of the test wings, metres.
const CHORD: f64 = 0.1;

/// The plan of a straight-tapered wing: its aspect ratio, the sweep of its
/// quarter-chord line in degrees, the taper ratio (tip chord over root chord)
/// and the dihedral in degrees. The root chord is [`CHORD`].
#[derive(Debug, Clone, Copy)]
struct Plan {
    aspect: f64,
    sweep: f64,
    taper: f64,
    dihedral: f64,
}

impl Plan {
    fn rectangle(aspect: f64) -> Plan {
        Plan { aspect, sweep: 0.0, taper: 1.0, dihedral: 0.0 }
    }

    /// The length of one half along its own plane.
    fn half_span(&self) -> f64 {
        self.aspect * CHORD * (1.0 + self.taper) / 4.0
    }

    /// The right half: its root lies on the `x` axis with the leading edge
    /// at `x = CHORD`.
    fn half(&self) -> Part {
        let (reach, tilt) = (self.half_span(), self.dihedral.to_radians());
        let tip_chord = self.taper * CHORD;
        // The quarter-chord line runs back by the sweep.
        let tip_leading = CHORD - 0.25 * CHORD - reach * self.sweep.to_radians().tan() + 0.25 * tip_chord;
        let tip = |x: f64| [x, reach * tilt.sin(), reach * tilt.cos()];
        let mut corners = vec![[0.0, 0.0, 0.0], tip(tip_leading - tip_chord)];
        if tip_chord > 1e-9 {
            corners.push(tip(tip_leading));
        }
        corners.push([CHORD, 0.0, 0.0]);
        part(&corners, 1)
    }

    fn wing(&self) -> Wing {
        let right = self.half();
        let span = 2.0 * self.half_span() * self.dihedral.to_radians().cos();
        Wing::new(&[mirrored(&right), right], span * CHORD * (1.0 + self.taper) / 2.0, span)
    }
}

/// A wing of constant chord with the aspect ratio `aspect`.
fn wing(aspect: f64, dihedral: f64, sweep: f64) -> Wing {
    Plan { aspect, sweep, taper: 1.0, dihedral }.wing()
}

/// An upright plate in the plane of symmetry, `depth` high, from `x = rear`
/// to `x = front`, with its upper edge at the height `top`.
fn upright(rear: f64, front: f64, top: f64, depth: f64) -> Part {
    part(&[[rear, top, 0.0], [front, top, 0.0], [front, top - depth, 0.0], [rear, top - depth, 0.0]], 1)
}

/// Helmbold's lift slope of a wing of the aspect ratio `aspect`, per radian.
fn helmbold(aspect: f64) -> f64 {
    2.0 * std::f64::consts::PI * aspect / (2.0 + (aspect * aspect + 4.0).sqrt())
}

#[test]
#[ignore = "a tool: prints the derivatives of the plain wings"]
fn plain_wings() {
    println!("# flat rectangles: lift slope, roll damping, the yaw and roll of rates, roll of sideslip at lift");
    println!(
        "  AR   CNα  Helmbold |    Clp    Cnp(5°)  Clr(5°)/CN   Cnr(0°)  Cnr(5°) | Clβ/CN at 2°, 5°, 10°, 15° | Cnβ(5°) CYβ(5°)"
    );
    for aspect in [1.0, 1.5, 2.0, 3.0, 4.0, 6.0] {
        let flat = wing(aspect, 0.0, 0.0);
        let lift_slope = flat.per_alpha(at(0.0)).normal;
        let roll = flat.per_roll_rate(at(0.0));
        let (rolling, yawing) = (flat.per_roll_rate(at(5.0)), flat.per_yaw_rate(at(5.0)));
        let normal = flat.load(at(5.0)).normal;
        let dihedral_effect: Vec<String> = [2.0, 5.0, 10.0, 15.0]
            .iter()
            .map(|&alpha| format!("{:+.3}", flat.per_beta(at(alpha)).roll / flat.load(at(alpha)).normal))
            .collect();
        let sideslip = flat.per_beta(at(5.0));
        println!(
            "{aspect:>4.1} {lift_slope:>5.2} {:>8.2} | {:>+7.3} {:>+8.3} {:>+10.3} {:>+9.4} {:>+8.4} | {} | {:+.4} {:+.4}",
            helmbold(aspect),
            roll.roll,
            rolling.yaw,
            yawing.roll / normal,
            flat.per_yaw_rate(at(0.0)).yaw,
            yawing.yaw,
            dihedral_effect.join(" "),
            sideslip.yaw,
            sideslip.side,
        );
    }

    println!("# rectangles with dihedral Γ: the roll moment per sideslip and per dihedral, both in radians");
    println!("  AR    Γ° | Clβ/Γ at 0°  at 5° less the flat wing | −CNα/4 | CYβ(0°)");
    for aspect in [1.0, 1.5, 2.0, 3.0, 4.0, 6.0] {
        let flat = wing(aspect, 0.0, 0.0);
        for dihedral in [5.0f64, 10.0, 14.0, 20.0] {
            let raised = wing(aspect, dihedral, 0.0);
            let gamma = dihedral.to_radians();
            let level = raised.per_beta(at(0.0));
            let lifting = raised.per_beta(at(5.0)).roll - flat.per_beta(at(5.0)).roll;
            println!(
                "{aspect:>4.1} {dihedral:>5.0} | {:>+10.3} {:>+24.3} | {:>+6.3} | {:+.4}",
                level.roll / gamma,
                lifting / gamma,
                -flat.per_alpha(at(0.0)).normal / 4.0,
                level.side,
            );
        }
    }

    println!("# flat swept and tapered wings: the roll moment per sideslip over the normal force, at 5°");
    println!("  AR    Λ°    λ | Clβ/CN | Queijo  Linehan and Mohseni | Cnβ");
    let plans = [
        (2.0, 0.0, 1.0),
        (2.0, 20.0, 1.0),
        (2.0, 30.0, 1.0),
        (2.0, 45.0, 1.0),
        (4.0, 30.0, 1.0),
        (4.0, 45.0, 1.0),
        (2.0, 30.0, 0.5),
        (2.0, 45.0, 0.5),
        (1.0, 71.57, 0.0),
        (2.0, 56.31, 0.0),
        (4.0, 36.87, 0.0),
    ];
    for (aspect, sweep, taper) in plans {
        let swept = Plan { aspect, sweep, taper, dihedral: 0.0 }.wing();
        let sideslip = swept.per_beta(at(5.0));
        let ratio = sideslip.roll / swept.load(at(5.0)).normal;
        println!(
            "{aspect:>4.1} {sweep:>5.1} {taper:>4.1} | {ratio:>+6.3} | {:>+6.3} {:>+20.3} | {:+.4}",
            queijo(aspect, sweep, taper),
            linehan(aspect, sweep, taper),
            sideslip.yaw,
        );
    }
}

/// The centre of the load of the angle of attack on one half, as a share of
/// the half span: 0.40 to 0.45 for the wings of Linehan and Mohseni, who
/// take 0.425.
const LOAD_CENTRE: f64 = 0.425;

/// The roll moment per sideslip over the lift of a flat wing after Queijo,
/// as Linehan and Mohseni (2019) quote it in their equation 2, without the
/// constant 0.05 for the bent wake.
fn queijo(aspect: f64, sweep: f64, taper: f64) -> f64 {
    let tan = sweep.to_radians().tan();
    -0.5 * (3.0 / (aspect * (1.0 + taper)) + LOAD_CENTRE * (tan - 6.0 / aspect * (1.0 - taper) / (1.0 + taper)))
}

/// The same after Linehan and Mohseni (2019), equation 11: of the two
/// vortices along the side edges only the one on the lee side carries force.
fn linehan(aspect: f64, sweep: f64, taper: f64) -> f64 {
    -(0.5 * sweep.to_radians().tan() * LOAD_CENTRE + 0.75 * taper / (aspect * (1.0 + taper)))
}

/// Span and chord of the wing that carries a fin, metres.
const FIN_WING: (f64, f64) = (0.24, 0.08);
/// Height and length of the fin, metres.
const FIN: f64 = 0.04;

/// A wing with weight in front and a boom of the length `boom` behind it,
/// without and with an upright fin at the end of the boom, and the distance
/// of the fin's quarter chord behind the centre of mass.
fn wing_with_fin(boom: f64) -> (Wing, Wing, f64) {
    let rect = |x0: f64, x1: f64, half_span: f64, layers: u32| {
        part(&[[x0, 0.0, -half_span], [x0, 0.0, half_span], [x1, 0.0, half_span], [x1, 0.0, -half_span]], layers)
    };
    let (span, chord) = FIN_WING;
    let body = [rect(0.0, chord, span / 2.0, 1), rect(chord * 0.75, chord, span / 2.0, 3), rect(-boom, 0.0, 0.005, 2)];
    let fin = part(&[[-boom - FIN, 0.0, 0.0], [-boom, 0.0, 0.0], [-boom, FIN, 0.0], [-boom - FIN, FIN, 0.0]], 1);
    let bare = Wing::new(&body, span * chord, span);
    let mut parts = body.to_vec();
    parts.push(fin);
    let finned = Wing::new(&parts, span * chord, span);
    let arm = finned.centre().x - (-boom - 0.25 * FIN);
    (bare, finned, arm)
}

#[test]
#[ignore = "a tool: prints the side force of keels and fins"]
fn keels_and_fins() {
    // A wing of aspect ratio 2 with a keel below its centre line, as long
    // as the chord.
    println!("# an upright plate alone and as a keel below a flat wing of aspect ratio 2 (chord 0.1 m)");
    println!(
        "depth mm | alone: CYβ·S/S_k  Helmbold(d/c)  x/c | below the wing: CYβ·S/S_k  Helmbold(2d/c)  x/c  the roll arm above the wing in depths | Clβ of wing and keel, about the wing"
    );
    let right = Plan::rectangle(2.0).half();
    for depth in [0.01, 0.02, 0.04, 0.06] {
        let keel_area = depth * CHORD;
        let alone = Wing::new(&[upright(0.0, CHORD, 0.0, depth)], keel_area, CHORD);
        let with_wing = Wing::new(
            &[mirrored(&right), right.clone(), upright(0.0, CHORD, 0.0, depth)],
            2.0 * CHORD * CHORD,
            2.0 * CHORD,
        );
        let wing_alone = wing(2.0, 0.0, 0.0);
        // Where a side force acts: from the moments about the centre of
        // mass and the place of that centre.
        let place = |wing: &Wing, slope: Coefficients| {
            let centre = wing.centre();
            // Yaw moment `N = x · Y` for a force at `x` ahead of the centre;
            // roll moment `L = y · Y` for a force at `y` above it.
            let ahead = slope.yaw * wing.span / slope.side;
            let above = slope.roll * wing.span / slope.side;
            (centre.x + ahead, centre.y + above)
        };
        let lone = alone.per_beta(at(0.0));
        let (lone_x, _) = place(&alone, lone);
        let joined = with_wing.per_beta(at(0.0));
        let bare = wing_alone.per_beta(at(0.0));
        let keel = joined.minus(bare);
        let (x, y) = place(&with_wing, keel);
        // The roll moment of the pair about the centre line of the wing.
        let about_wing = joined.roll + with_wing.centre().y * joined.side / with_wing.span;
        println!(
            "{:>8.0} | {:>16.3} {:>14.3} {:>4.2} | {:>26.3} {:>15.3} {:>4.2} {:>9.2} | {:+.4}",
            depth * 1e3,
            lone.side,
            -helmbold(depth / CHORD),
            1.0 - lone_x / CHORD,
            keel.side * with_wing.area / keel_area,
            -helmbold(2.0 * depth / CHORD),
            1.0 - x / CHORD,
            y / depth,
            about_wing,
        );
    }

    // The same plates turning about their middle, against the theory of
    // slender wings: the side force per yaw rate is that per sideslip, and
    // the yaw moment per yaw rate is half of it (span and chord both the
    // length of the plate).
    println!(
        "# an upright plate alone, turning in yaw about its middle: slender wings give CYr = −CYβ = π/2 · AR and Cnr = −π/4 · AR"
    );
    println!("depth mm |  CYβ     CYr     Cnr   | π/2 · AR  −π/4 · AR | Cnβ    −π/4 · AR (about the middle)");
    for depth in [0.01, 0.02, 0.04, 0.06] {
        let alone = Wing::new(&[upright(0.0, CHORD, 0.0, depth)], depth * CHORD, CHORD);
        let (sideslip, yawing) = (alone.per_beta(at(0.0)), alone.per_yaw_rate(at(0.0)));
        let slender = std::f64::consts::FRAC_PI_2 * depth / CHORD;
        println!(
            "{:>8.0} | {:>+6.3} {:>+7.3} {:>+7.3} | {:>8.3} {:>10.3} | {:>+6.3} {:>+10.3}",
            depth * 1e3,
            sideslip.side,
            yawing.side,
            yawing.yaw,
            slender,
            -slender / 2.0,
            sideslip.yaw,
            -slender / 2.0,
        );
    }

    // A wing with a fin on a boom behind it.
    println!("# a fin 4 cm × 4 cm on a boom behind a wing of 24 cm × 8 cm");
    println!("  arm/b | CYβ      Cnβ      Cnr    | from the fin's slope: Cnβ     Cnr");
    for boom in [0.10, 0.15, 0.20] {
        let (bare, finned, arm) = wing_with_fin(boom);
        let (span, chord, fin) = (FIN_WING.0, FIN_WING.1, FIN);
        let (sideslip, yawing) = (finned.per_beta(at(0.0)), finned.per_yaw_rate(at(0.0)));
        let (bare_sideslip, bare_yawing) = (bare.per_beta(at(0.0)), bare.per_yaw_rate(at(0.0)));
        let volume = helmbold(1.0) * fin * fin / (span * chord) * arm / span;
        println!(
            "{:>7.2} | {:>+7.4} {:>+8.4} {:>+8.4} | {:>24.4} {:>+8.4}   (wing and boom alone: Cnβ {:+.4}, Cnr {:+.4})",
            arm / span,
            sideslip.side,
            sideslip.yaw,
            yawing.yaw,
            volume,
            -2.0 * volume * arm / span,
            bare_sideslip.yaw,
            bare_yawing.yaw,
        );
    }
}

fn assert_near(what: &str, model: f64, source: f64, tolerance: f64) {
    println!("{what}: model {model:+.3}, source {source:+.3}");
    assert!(model * source > 0.0, "{what}: the sign is {model:+.3}, the source has {source:+.3}");
    assert!((model - source).abs() <= tolerance, "{what}: {model:+.3}, the source has {source:+.3} ± {tolerance}");
}

// Bird (1950), NACA Report 969, "Some Theoretical Low-Speed Span Loading
// Characteristics of Swept Wings in Roll and Sideslip", figure 9: the roll
// moment per sideslip and per dihedral of unswept wings of constant chord by
// Weissinger's method with 15 points, read off the figure to ±0.03 to 0.05.
// Strip theory, which gives every section the lift slope of the whole wing,
// has `−C_Lα / 4` and overshoots by a factor of 1.6 to 2.4 at these aspect
// ratios.

#[test]
fn dihedral_rolls_a_rectangle_out_of_a_sideslip() {
    for (aspect, source) in [(1.0, -0.16), (2.0, -0.31), (3.0, -0.45), (4.0, -0.58)] {
        let raised = wing(aspect, 10.0, 0.0);
        let per_dihedral = raised.per_beta(at(0.0)).roll / 10f64.to_radians();
        assert_near(&format!("Clβ/Γ at aspect ratio {aspect}"), per_dihedral, source, 0.05);
        let strips = -wing(aspect, 0.0, 0.0).per_alpha(at(0.0)).normal / 4.0;
        assert!(
            per_dihedral.abs() < strips.abs(),
            "aspect ratio {aspect}: {per_dihedral:+.3} against strips {strips:+.3}"
        );
    }
}

#[test]
fn dihedral_counts_in_proportion_to_its_angle() {
    let per_dihedral = |dihedral: f64| wing(2.0, dihedral, 0.0).per_beta(at(0.0)).roll / dihedral.to_radians();
    let (small, large) = (per_dihedral(5.0), per_dihedral(20.0));
    println!("Clβ/Γ at aspect ratio 2: {small:+.3} with 5°, {large:+.3} with 20°");
    assert!((large / small - 1.0).abs() < 0.1, "{small:+.3} with 5°, {large:+.3} with 20°");
}

// Polhamus (1949), NACA TN 1862, "A Simple Method of Estimating the Subsonic
// Lift and Damping in Roll of Sweptback Wings", equation 15 for an unswept
// wing in incompressible flow with a section lift slope of 2π:
// `C_lp = −(π/4) · A / (√(A² + 16) + 4)`. Bird's figure 5c has the same
// values (−0.10, −0.19, −0.26, −0.32).

#[test]
fn a_rectangle_damps_its_roll_as_polhamus_says() {
    for aspect in [1.0f64, 2.0, 3.0, 4.0] {
        let source = -std::f64::consts::FRAC_PI_4 * aspect / ((aspect * aspect + 16.0).sqrt() + 4.0);
        let model = wing(aspect, 0.0, 0.0).per_roll_rate(at(0.0)).roll;
        assert_near(&format!("Clp at aspect ratio {aspect}"), model, source, 0.1 * source.abs() + 0.005);
    }
}

// Linehan and Mohseni (2019), "Theoretical Prediction of Roll Moment due to
// Sideslip for Thin Low-Aspect-Ratio Wings", AIAA Journal 57(4), equation
// 11, which they check against thin flat plates at a Reynolds number of
// 75 000: a flat wing at lift rolls away from the wind, and sweep adds to
// it.

#[test]
fn a_flat_wing_at_lift_rolls_out_of_a_sideslip_and_sweep_adds_to_it() {
    let ratio = |aspect: f64, sweep: f64, taper: f64| {
        let wing = Plan { aspect, sweep, taper, dihedral: 0.0 }.wing();
        wing.per_beta(at(5.0)).roll / wing.load(at(5.0)).normal
    };
    for (aspect, sweep, taper) in
        [(1.0, 0.0, 1.0), (2.0, 0.0, 1.0), (2.0, 30.0, 1.0), (2.0, 45.0, 1.0), (4.0, 45.0, 1.0), (2.0, 45.0, 0.5)]
    {
        let source = linehan(aspect, sweep, taper);
        let what = format!("Clβ/CN at aspect ratio {aspect}, sweep {sweep}°, taper {taper}");
        assert_near(&what, ratio(aspect, sweep, taper), source, 0.15 * source.abs());
    }
    assert!(ratio(2.0, 45.0, 1.0) < ratio(2.0, 0.0, 1.0) - 0.1, "sweep of 45° adds less than 0.1 at aspect ratio 2");
}

// A keel below a wing: the wing closes the upper edge of the keel, so the
// keel carries the side force of a plate of twice its aspect ratio
// (reflection at the wing; here with Helmbold's lift slope). The force acts
// near the quarter of the keel's length.

#[test]
fn a_keel_below_a_wing_carries_the_side_force_of_a_plate_twice_as_deep() {
    let right = Plan::rectangle(2.0).half();
    let bare = wing(2.0, 0.0, 0.0).per_beta(at(0.0));
    for depth in [0.02, 0.04, 0.06] {
        let parts = [mirrored(&right), right.clone(), upright(0.0, CHORD, 0.0, depth)];
        let with_keel = Wing::new(&parts, 2.0 * CHORD * CHORD, 2.0 * CHORD);
        let keel = with_keel.per_beta(at(0.0)).minus(bare);
        let side = keel.side * with_keel.area / (depth * CHORD);
        let source = -helmbold(2.0 * depth / CHORD);
        assert_near(
            &format!("CYβ of a keel {:.0} mm deep, over its own area", depth * 1e3),
            side,
            source,
            0.12 * source.abs(),
        );
        // Behind the leading edge of the keel, as a share of its length.
        let centre = 1.0 - (with_keel.centre().x + keel.yaw * with_keel.span / keel.side) / CHORD;
        println!("  it acts {centre:.2} of the length behind the front end");
        assert!((0.1..=0.3).contains(&centre), "the side force acts at {centre:.2} of the length");
    }
}

// A fin behind the centre of mass turns the nose into the wind with its
// side force times its arm, and damps a yaw rate with `2 · (l/b)² · C_Yβ`
// of the fin (Campbell and McKinney 1951, NACA TN 2409, equation 29). That
// formula takes the fin as a point. A thin plate that turns meets the air
// with the angle at its three-quarter point, half a fin length behind the
// quarter point where its force acts, so one of the two arms is longer by
// that: 13 % more damping on the shorter boom here.

#[test]
fn a_fin_behind_the_centre_of_mass_turns_the_nose_into_the_wind_and_damps_the_yaw() {
    for boom in [0.10, 0.20] {
        let (bare, finned, arm) = wing_with_fin(boom);
        let reach = arm / FIN_WING.0;
        let fin = finned.per_beta(at(0.0)).minus(bare.per_beta(at(0.0)));
        let damping = finned.per_yaw_rate(at(0.0)).yaw - bare.per_yaw_rate(at(0.0)).yaw;
        assert!(fin.side < 0.0, "the side force of the fin per sideslip is {:+.3}", fin.side);
        assert_near(
            &format!("Cnβ of the fin at l/b {reach:.2}"),
            fin.yaw,
            -fin.side * reach,
            0.1 * fin.side.abs() * reach,
        );
        let source = 2.0 * reach * (reach + 0.5 * FIN / FIN_WING.0) * fin.side;
        assert_near(&format!("Cnr of the fin at l/b {reach:.2}"), damping, source, 0.1 * source.abs());
    }
}
