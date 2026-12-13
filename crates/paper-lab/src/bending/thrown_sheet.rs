//! The owner's throws of a blank A4 sheet on 2026-12-12
//! (`docs/flight/blank-sheet.md`): the stiff sheet that ends in a dive along
//! its own plane, the bending sheet that does the same tail first, and the
//! bend that neither the card nor the picture shows.
//!
//! The investigations here print the page's tables and assert nothing; they
//! are ignored. The seven tests that assert what the page states, and the
//! sheet, the throws and the flights they share, are in `paper-flight`
//! (`flex/targets/thrown_sheet.rs`). Run the investigations with
//!
//! ```text
//! cargo test --release -p paper-lab bending::thrown_sheet -- --ignored --nocapture --test-threads 1
//! ```
//!
//! The sheet is `paper_fold::fixtures::flat_sheet`: the kept files of the
//! session fold to the same plane, and the three throws land where his
//! result cards said (the first test).

use paper_fold::Paper;
use paper_fold::fixtures::flat_sheet;
use paper_geom::{Grammage, Thickness};

use super::*;
use paper_flight::flex::targets::thrown_sheet::*;

/// The air as the sheet meets it in `state`, as `Equations::flow` (`flight/equations.rs`) has it.
fn flow_in<'a>(state: &RigidState, environment: &Environment, params: &'a AeroParams) -> Flow<'a> {
    Flow {
        air: state.orientation.inverse() * -state.velocity,
        omega: state.angular_velocity,
        density: environment.air_density,
        viscosity: environment.kinematic_viscosity,
        params,
    }
}

/// One line per moment: where the sheet is, how it lies, the torque of the
/// air about its span by cause (for the bending sheet: on the stiff sheet
/// in the same motion), and the bend.
fn print_series(sheet: &Sheet, flown: &Flown, every: f64) {
    let (environment, params) = (Environment::default(), AeroParams::default());
    println!(
        "    t      x      y     V   path   nose    air  rate  load | torque about the span, mN·m: attached still, attached turning, separated, rotational lift, turning drag, friction, sum | kept | bend: largest mm, corners mm, slope °"
    );
    let stride = (every / PHYSICS_DT).round() as usize;
    let last = flown.moments.len() - 1;
    for (_, moment) in flown.moments.iter().enumerate().filter(|(i, _)| i % stride == 0 || *i == last) {
        let attitude = Attitude::of(&moment.state);
        let flow = flow_in(&moment.state, &environment, &params);
        let (torque, normal, guard) = pitch_torque(&sheet.model, &flow);
        let weight = sheet.model.mass() * environment.gravity;
        let bend = match moment.sizes.is_empty() {
            true => String::new(),
            false => {
                let bend = sheet.bend(&moment.sizes);
                let corners = bend.corners.map(|c| format!("{:+.1}", c * 1e3)).join(" ");
                format!(
                    " | {:5.1}, {corners}, {:4.1} | on the bent sheet: load {:+5.1}, torque {:+7.2}",
                    bend.largest * 1e3,
                    bend.slope,
                    moment.air.0 / weight,
                    moment.air.1 * 1e3
                )
            }
        };
        println!(
            "{:5.2} {:6.2} {:6.2} {:5.2} {:+6.1} {:+6.1} {:+6.1} {:+5.2} {:+5.1} | {:+7.2} {:+7.2} {:+7.2} {:+6.2} {:+7.2} {:+6.2} {:+7.2} | {:.2} {:.2}{bend}",
            moment.time,
            moment.state.position.x,
            attitude.height,
            attitude.speed,
            attitude.path,
            attitude.nose,
            attitude.attack,
            attitude.pitch_rate,
            normal / weight,
            torque.attached_still * 1e3,
            torque.attached_turning * 1e3,
            torque.separated * 1e3,
            torque.rotational_lift * 1e3,
            torque.turning_drag * 1e3,
            torque.friction * 1e3,
            torque.sum() * 1e3,
            guard.attached,
            guard.rest,
        );
    }
}

/// Questions 1 to 3: the owner's three throws in numbers over time.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_owners_throws_in_numbers() {
    let sheet = Sheet::new();
    println!(
        "the sheet: {:.2} g, {} bending shapes at {:.1?} Hz",
        sheet.model.mass() * 1e3,
        sheet.flex.coordinates(),
        sheet.flex.frequencies()
    );
    for (throw, every) in [(STIFF, 0.1), (DIVE, 0.05), (GOOD, 0.1)] {
        let paper = if throw.bends { "bending" } else { "stiff" };
        println!("\nthrow {}: {} m/s, {}° up, {paper} paper", throw.number, throw.speed, throw.elevation);
        let flight = sheet.flight(throw.params(), throw.bends, Environment::default(), AeroParams::default());
        println!("released {:?}", flight.release_shape());
        let flown = fly(flight, 10.0);
        println!("{}", flown.line());
        print_series(&sheet, &flown, every);
    }
}

/// Question 1: the stiff throw with one number of `AeroParams` changed at a
/// time, each to half and to twice its value (the stall angle by 7° down
/// and up).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_stiff_throw_with_one_number_changed() {
    let sheet = Sheet::new();
    let program = AeroParams::default();
    let degrees = Angle::from_degrees;
    let cases = [
        ("the program", program),
        ("stall angle 7°", AeroParams { stall_angle: degrees(7.0), ..program }),
        ("stall angle 21°", AeroParams { stall_angle: degrees(21.0), ..program }),
        ("stall width 3°", AeroParams { stall_width: degrees(3.0), ..program }),
        ("stall width 12°", AeroParams { stall_width: degrees(12.0), ..program }),
        ("centre of pressure shift 0", AeroParams { pressure_centre_shift: 0.0, ..program }),
        ("centre of pressure shift 7", AeroParams { pressure_centre_shift: 7.0, ..program }),
        ("rotational lift 0", AeroParams { rotational_lift: 0.0, ..program }),
        ("rotational lift 2.2", AeroParams { rotational_lift: 2.2, ..program }),
        ("extra friction 0", AeroParams { extra_friction: 0.0, ..program }),
        ("extra friction 0.016", AeroParams { extra_friction: 0.016, ..program }),
    ];
    for (name, params) in cases {
        let flown = fly(sheet.flight(STIFF.params(), false, Environment::default(), params), 20.0);
        println!("{name:<28} {}", flown.line());
    }
}

/// Question 1: is the dive a chance of this one throw? The stiff sheet
/// thrown a little slower, faster, flatter and steeper, and from higher up.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_stiff_throw_and_its_neighbours() {
    let sheet = Sheet::new();
    for (speed, elevation, height) in [
        (7.5, 17.5, 1.8),
        (7.0, 17.5, 1.8),
        (7.25, 17.5, 1.8),
        (7.75, 17.5, 1.8),
        (8.0, 17.5, 1.8),
        (7.5, 12.5, 1.8),
        (7.5, 15.0, 1.8),
        (7.5, 20.0, 1.8),
        (7.5, 22.5, 1.8),
        (5.8, 17.5, 1.8),
        (7.5, 17.5, 3.8),
        (7.5, 17.5, 9.8),
    ] {
        let flight =
            sheet.flight(thrown(speed, elevation, height), false, Environment::default(), AeroParams::default());
        println!("{speed:5.2} m/s {elevation:4.1}° from {height:3.1} m: {}", fly(flight, 20.0).line());
    }
}

/// Question 1: what holds the sheet in the dive. The stiff sheet let go in
/// open air nose down at 3 m/s on a path 88° below the horizon, with the
/// air a small angle off its plane: the angle, the turning rate, the load
/// and the torques over the first two seconds, then how the flight goes on.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_dive_from_a_small_angle() {
    let sheet = Sheet::new();
    let (environment, params) = (open_air(), AeroParams::default());
    for attack in [0.1, 1.0, 3.0, 10.0] {
        let throw = ThrowParams {
            speed: 3.0,
            elevation: Angle::from_degrees(-88.0),
            pitch_offset: Angle::from_degrees(attack),
            release_height: 1_000.0,
            ..ThrowParams::default()
        };
        let flown = fly(sheet.flight(throw, false, environment, params), 8.0);
        let level = flown.moments.iter().find(|moment| Attitude::of(&moment.state).path > 0.0);
        let stalled = flown.moments.iter().find(|moment| Attitude::of(&moment.state).off_its_plane() > 15.0);
        let fallen = |moment: &Moment| 1_000.0 - moment.state.position.y;
        println!(
            "\nlet go with the air {attack}° off the sheet: path level after {}; air more than 15° off the sheet after {}",
            level.map_or("never in 8 s".to_owned(), |m| format!("{:.2} s and {:.1} m of fall", m.time, fallen(m))),
            stalled.map_or("never in 8 s".to_owned(), |m| format!("{:.2} s and {:.1} m of fall", m.time, fallen(m))),
        );
        println!(
            "    t  fallen     V   path    air  rate  load | attached still, attached turning, separated, turning drag, sum, mN·m"
        );
        for moment in flown.moments.iter().step_by(400).take_while(|moment| moment.time <= 2.0) {
            let attitude = Attitude::of(&moment.state);
            let (torque, normal, _) = pitch_torque(&sheet.model, &flow_in(&moment.state, &environment, &params));
            println!(
                "{:5.2} {:7.2} {:5.2} {:+6.1} {:+6.2} {:+5.2} {:+5.2} | {:+7.3} {:+7.3} {:+7.3} {:+7.3} {:+7.3}",
                moment.time,
                fallen(moment),
                attitude.speed,
                attitude.path,
                attitude.attack,
                attitude.pitch_rate,
                normal / (sheet.model.mass() * environment.gravity),
                torque.attached_still * 1e3,
                torque.attached_turning * 1e3,
                torque.separated * 1e3,
                torque.turning_drag * 1e3,
                torque.sum() * 1e3,
            );
        }
    }
}

/// Question 1: the torque of the air about the span of the sheet held in a
/// stream of 5 m/s, per degree of the angle and per rad/s of turning, and
/// the angle at which the two cancel in a turn.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_torque_of_the_held_sheet_by_angle_and_turning() {
    let sheet = Sheet::new();
    let params = AeroParams::default();
    let speed = 5.0;
    let at = |attack: f64, rate: f64| {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), ..flow_at(&params, speed, attack) };
        pitch_torque(&sheet.model, &flow)
    };
    println!("air at 5 m/s; torque in mN·m, the force along the normal in weights");
    println!("angle °  rate rad/s | attached still, attached turning, separated, turning drag, sum | load");
    for (attack, rate) in
        [(1.0, 0.0), (3.0, 0.0), (5.0, 0.0), (10.0, 0.0), (20.0, 0.0), (0.0, 1.0), (0.0, 3.0), (3.0, 3.0), (5.0, 3.0)]
    {
        let (torque, normal, _) = at(attack, rate);
        println!(
            "{attack:7.1} {rate:10.1} | {:+7.3} {:+7.3} {:+7.3} {:+7.3} {:+7.3} | {:+5.2}",
            torque.attached_still * 1e3,
            torque.attached_turning * 1e3,
            torque.separated * 1e3,
            torque.turning_drag * 1e3,
            torque.sum() * 1e3,
            normal / (sheet.model.mass() * GRAVITY),
        );
    }
    let inertia = sheet.model.inertia().z_axis.z;
    let added = sheet.model.added_mass();
    println!(
        "mass {:.2} g, air that moves with it along the normal {:.2} g; inertia about the span {:.2e} kg·m², of the air {:.2e}",
        sheet.model.mass() * 1e3,
        added[1][1] * 1.225 * 1e3,
        inertia,
        added[5][5] * 1.225
    );
}

/// Question 2: the two bending throws beside the same throws of stiff
/// paper, and their neighbours in speed and angle.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bending_throws_and_their_neighbours() {
    let sheet = Sheet::new();
    for (speed, elevation) in [
        (14.0, 3.0),
        (12.0, 3.0),
        (13.0, 3.0),
        (15.0, 3.0),
        (16.0, 3.0),
        (14.0, 0.0),
        (14.0, 6.0),
        (14.0, 10.0),
        (14.0, 19.5),
        (15.4, 19.5),
        (15.4, 3.0),
        (15.4, 10.0),
        (9.5, 17.5),
        (9.0, 19.5),
        (7.5, 17.5),
    ] {
        for bends in [true, false] {
            let flight =
                sheet.flight(thrown(speed, elevation, 1.8), bends, Environment::default(), AeroParams::default());
            let release = flight.release_shape();
            let flown = fly(flight, 20.0);
            let most = flown.moments.iter().map(|moment| sheet.bend(&moment.sizes).largest).fold(0.0, f64::max);
            let paper =
                if bends { format!("bending ({release:?}, up to {:.0} mm)", most * 1e3) } else { "stiff".to_owned() };
            println!("{speed:5.1} m/s {elevation:4.1}° {paper}: {}", flown.line());
        }
    }
}

/// Question 3: how far the bending model bends the sheet in the owner's two
/// bending throws: the largest way of a point, the corners along the
/// normal, the steepest triangle, and the sizes of the bending shapes.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bend_of_the_sheet_over_the_bending_throws() {
    let sheet = Sheet::new();
    let rest = sheet.mesh.rest();
    for (k, mode) in sheet.flex.modes().iter().enumerate() {
        // Where the shape is largest, and whether it bends along the
        // sheet's length, across it, or twists it.
        let at = (0..rest.len()).max_by(|&a, &b| mode.pattern[a].length().total_cmp(&mode.pattern[b].length()));
        let at = rest[at.expect("points")];
        let bend =
            sheet.bend(&(0..sheet.flex.coordinates()).map(|i| if i == k { 0.01 } else { 0.0 }).collect::<Vec<_>>());
        println!(
            "shape {k}: {:.1} Hz, largest at x {:+.0} mm, z {:+.0} mm; at a size of 10 mm the corners stand at {:?} mm",
            mode.frequency(),
            at.x * 1e3,
            at.z * 1e3,
            bend.corners.map(|c| (c * 1e4).round() / 10.0)
        );
    }
    for throw in [DIVE, GOOD] {
        println!("\nthrow {}: {} m/s, {}° up", throw.number, throw.speed, throw.elevation);
        let flown = fly(sheet.flight(throw.params(), true, Environment::default(), AeroParams::default()), 10.0);
        println!(
            "    t      V    air | largest mm | corners mm: front left, front right, rear left, rear right | slope ° | sizes of the shapes, mm"
        );
        let last = flown.moments.len() - 1;
        for (_, moment) in flown.moments.iter().enumerate().filter(|(i, _)| i % 50 == 0 || *i == last) {
            let (attitude, bend) = (Attitude::of(&moment.state), sheet.bend(&moment.sizes));
            println!(
                "{:5.3} {:6.2} {:+6.1} | {:6.1} | {} | {:5.1} | {}",
                moment.time,
                attitude.speed,
                attitude.attack,
                bend.largest * 1e3,
                bend.corners.map(|c| format!("{:+6.1}", c * 1e3)).join(" "),
                bend.slope,
                moment.sizes.iter().map(|size| format!("{:+.1}", size * 1e3)).collect::<Vec<_>>().join(" "),
            );
        }
        let most =
            flown.moments.iter().map(|moment| sheet.bend(&moment.sizes)).max_by(|a, b| a.largest.total_cmp(&b.largest));
        println!("most bent: {:?}", most.expect("the release"));
    }
}

/// Question 2: is the size of the bend the cause of the dive? The throw at
/// 14 m/s with paper 0.3 to 1000 times as stiff as copy paper (both moduli
/// of `StiffnessParams`), beside the stiff sheet.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hard_throw_by_the_stiffness_of_the_paper() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let paper = StiffnessParams::default();
    for factor in [0.3, 1.0, 3.0, 10.0, 30.0, 100.0, 1000.0] {
        let stiffness = StiffnessParams {
            modulus_machine: paper.modulus_machine * factor,
            modulus_cross: paper.modulus_cross * factor,
            ..paper
        };
        let sheet = Sheet::of(&flat_sheet(), stiffness);
        let flown = fly(sheet.flight(DIVE.params(), true, environment, params), 20.0);
        let bends = flown.moments.iter().map(|moment| sheet.bend(&moment.sizes));
        let (first, most) = (sheet.bend(&flown.moments[0].sizes), bends.map(|b| b.largest).fold(0.0, f64::max));
        let rate = flown.moments.iter().map(|m| m.state.angular_velocity.z).fold(0.0, f64::max);
        let off = flown.moments.iter().take(800).map(|m| Attitude::of(&m.state).off_its_plane()).fold(0.0, f64::max);
        println!(
            "{factor:6.1} times as stiff, {} shapes from {:.1} Hz: released bent by {:.1} mm ({:.1}°), most {:.1} mm; turns at up to {rate:.1} rad/s, air up to {off:.0}° off the sheet in the first 0.4 s; {}",
            sheet.flex.coordinates(),
            sheet.flex.frequencies()[0],
            first.largest * 1e3,
            first.slope,
            most * 1e3,
            flown.line()
        );
    }
    let sheet = Sheet::new();
    let flown = fly(sheet.flight(DIVE.params(), false, environment, params), 20.0);
    let rate = flown.moments.iter().map(|m| m.state.angular_velocity.z).fold(0.0, f64::max);
    println!("stiff: turns at up to {rate:.1} rad/s; {}", flown.line());
}

/// An A4 sheet of `gsm` g/m², flat, flying along its long side: the flat
/// sheet of the fixtures in another paper. The thickness grows with the
/// weight as for the same kind of paper.
fn sheet_of(gsm: f64) -> PlaneGeometry {
    let flat = flat_sheet();
    let paper =
        Paper { grammage: Grammage::from_gsm(gsm), thickness: Thickness::from_mm(0.1 * gsm / 80.0), ..*flat.paper() };
    PlaneGeometry::new(paper, flat.panels().to_vec())
}

/// Question 1, the measurement that decides: a stiff A4 board held on edge,
/// long side upright, and let go from rest with its centre 2 m above the
/// floor, leaning by a small angle. Where the model lands it, for boards
/// of several weights. The flight ends when the lower edge touches the
/// floor, 1.85 m below where it starts; a stone falls that far in 0.61 s.
/// With `SHEET_TERMS=no-lattice-turning`, on the branch
/// `experiment/sheet-terms` (D131), the two tables differ by more than a
/// film from the side can miss.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn a_board_let_go_on_edge() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    println!(
        "g/m²  leaning ° | s to the floor | landed m to the side its lower edge points to | at the floor: m/s, path °, the board ° off plumb, air ° off the board | largest air ° off the board"
    );
    // The last rows: the sheet of copy paper with its bending model.
    for (gsm, bends) in [(80.0, false), (160.0, false), (300.0, false), (600.0, false), (80.0, true)] {
        let sheet = Sheet::of(&sheet_of(gsm), StiffnessParams::default());
        for lean in [1.0, 3.0, 5.0, 10.0, 20.0] {
            // The board leans `lean` degrees off plumb and moves along its
            // own plane at 0.05 m/s, a speed the air does not feel.
            let throw = ThrowParams {
                speed: 0.05,
                elevation: Angle::from_degrees(-90.0 + lean),
                pitch_offset: Angle::ZERO,
                release_height: 2.0,
                ..ThrowParams::default()
            };
            let flown = fly(sheet.flight(throw, bends, environment, params), 20.0);
            let (last, end) = (flown.moments.last().expect("the release"), flown.end());
            let off =
                flown.moments.iter().map(|m| Attitude::of(&m.state).off_its_plane()).skip(100).fold(0.0, f64::max);
            println!(
                "{gsm:4.0}{} {lean:8.1} | {:14.2} | {:+32.2} | {:.1}, {:+.0}, {:+.0}, {:+.1} | {off:.1}",
                if bends { "b" } else { " " },
                last.time,
                last.state.position.x,
                end.speed,
                end.path,
                90.0 + end.nose,
                end.attack,
            );
        }
    }
}

/// Question 2, inside the cause: what the bend does to the air load. The
/// sheet stands in the air of the release of throw 26 (14 m/s, 5° from
/// below), bent by a share of the shape it is let go in, and turns nose up
/// at 0 to 10 rad/s. The load and the torque about the span as the bending
/// model computes them (`bent_load`), then the same for one bending shape
/// at a time.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_load_of_the_bent_sheet_by_bend_and_turning() {
    let sheet = Sheet::new();
    let params = AeroParams::default();
    let flight = sheet.flight(DIVE.params(), true, Environment::default(), params);
    let released = flight.shape().expect("a bending flight").sizes().to_vec();
    let weight = sheet.model.mass() * GRAVITY;
    let load = |sizes: &[f64], rate: f64| {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), ..flow_at(&params, DIVE.speed, 5.0) };
        let load = load_at(&sheet.flex, &flow, sizes);
        (load.force.y / weight, load.torque.z * 1e3)
    };
    let rates = [0.0, 2.0, 5.0, 10.0];
    let row =
        |sizes: &[f64]| rates.map(|rate| load(sizes, rate)).map(|(f, t)| format!("{f:+6.1} {t:+7.1}")).join(" | ");
    println!("load in weights and torque in mN·m at {rates:?} rad/s");
    for share in [0.0, 0.03, 0.1, 0.3, 0.6, 1.0] {
        let sizes: Vec<f64> = released.iter().map(|size| size * share).collect();
        let bend = sheet.bend(&sizes);
        println!(
            "{share:4.2} of the release shape ({:5.1} mm, {:4.1}°): {}",
            bend.largest * 1e3,
            bend.slope,
            row(&sizes)
        );
    }
    for shape in 0..released.len() {
        let sizes: Vec<f64> = (0..released.len()).map(|k| if k == shape { released[k] } else { 0.0 }).collect();
        println!("shape {shape} alone at {:+6.1} mm: {}", released[shape] * 1e3, row(&sizes));
    }
}

/// Questions 2 and 3: how far the bending model bends the sheet by the
/// speed of the throw (nose 5° above the path, 10° up): at the release, at
/// the most, and for how long the steepest paper stands beyond the fold
/// limit of 45° that ends the flight of a plane with parts (D49).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bend_of_the_sheet_by_the_speed_of_the_throw() {
    let sheet = Sheet::new();
    println!("m/s | released bent by mm, steepest paper ° | most mm, ° | s beyond 45° | lands");
    for speed in [3.0, 4.0, 5.0, 6.0, 7.5, 9.0, 10.0, 12.0, 14.0, 16.0] {
        let flight = sheet.flight(thrown(speed, 10.0, 1.8), true, Environment::default(), AeroParams::default());
        let flown = fly(flight, 20.0);
        let bends: Vec<SheetBend> = flown.moments.iter().step_by(10).map(|moment| sheet.bend(&moment.sizes)).collect();
        let most = bends.iter().max_by(|a, b| a.largest.total_cmp(&b.largest)).expect("the release");
        let beyond = bends.iter().filter(|bend| bend.slope > 45.0).count() as f64 * 10.0 * PHYSICS_DT;
        let (distance, seconds) = flown.landing();
        println!(
            "{speed:4.1} | {:6.1} {:5.1} | {:6.1} {:5.1} | {beyond:5.2} | {distance:6.2} m in {seconds:5.2} s, {} stops",
            bends[0].largest * 1e3,
            bends[0].slope,
            most.largest * 1e3,
            most.slope,
            flown.stops().len()
        );
    }
}
