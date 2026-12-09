//! The stiffness check (D17, step 1): beam formulas on strips of paper,
//! layers, keels, a thrown sheet and dart, symmetry, and every plane of the
//! fold program corpus.
//!
//! Print the numbers with `cargo test -p paper-flight --test structure -- --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};

use paper_flight::structure::{FlightCondition, Limit, Member, StiffnessParams, StiffnessReport, Structure, Verdict};
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};
use paper_fold::fixtures::{dart, flat_sheet};
use paper_fold::{Panel, Paper, PlaneGeometry, SheetSize, fold, parse_program, shape};
use paper_geom::{Angle, DVec2, DVec3, Grammage, Thickness};

/// Width of the test strips along the fold line, metres.
const WIDTH: f64 = 0.05;
/// Height of the wall the test strips hang from, metres. The wall is heavier
/// than every strip, so the strip is the part that hangs.
const WALL: f64 = 0.3;
/// How far the test strips stick out, metres: the 8 cm of D17.
const REACH: f64 = 0.08;

fn paper(height: f64) -> Paper {
    Paper {
        size: SheetSize { width: WIDTH, height },
        grammage: Grammage::from_gsm(80.0),
        thickness: Thickness::from_mm(0.1),
    }
}

/// A strip of the sheet, `v` from `v0` to `v1` on the paper, placed in space
/// by `place(u, v)`.
fn band(v0: f64, v1: f64, rank: u32, place: impl Fn(f64, f64) -> DVec3) -> Panel {
    let corners = [(0.0, v0), (WIDTH, v0), (WIDTH, v1), (0.0, v1)];
    let outline = corners.iter().map(|&(u, v)| place(u, v)).collect();
    let on_paper = corners.iter().map(|&(u, v)| DVec2::new(u, v)).collect();
    Panel::new(outline, on_paper, rank).expect("a valid band")
}

/// A sheet that hangs down as a wall from a fold line along `x` and then
/// sticks out level along `+z` for [`REACH`], folded back onto itself so
/// that `layers` layers lie on each other.
fn shelf(layers: u32) -> PlaneGeometry {
    let t = 0.0001;
    let mut panels = vec![band(0.0, WALL, 0, |u, v| DVec3::new(u, v - WALL, 0.0))];
    for layer in 0..layers {
        let start = WALL + f64::from(layer) * REACH;
        let y = f64::from(layer) * t;
        // Every second layer runs back toward the wall.
        let out = layer % 2 == 0;
        panels.push(band(start, start + REACH, layer, move |u, v| {
            let along = v - start;
            DVec3::new(u, y, if out { along } else { REACH - along })
        }));
    }
    PlaneGeometry::new(paper(WALL + f64::from(layers) * REACH), panels)
}

/// No air, the plane level, so the shelf carries only its weight.
fn still_air() -> Environment {
    Environment { air_density: 0.0, ..Environment::default() }
}

fn level(speed: f64, angle_of_attack: f64) -> FlightCondition {
    FlightCondition { speed, angle_of_attack: Angle::from_degrees(angle_of_attack), flight_path: Angle::ZERO }
}

fn report(
    plane: &PlaneGeometry,
    params: StiffnessParams,
    condition: FlightCondition,
    environment: &Environment,
) -> StiffnessReport {
    let model = FlightModel::new(plane).expect("a flight model");
    let structure = Structure::new(plane, &model, params).expect("a structure");
    structure.report(&condition, environment, &AeroParams::default()).expect("a report")
}

fn stiff_creases() -> StiffnessParams {
    StiffnessParams { crease_stiffness: 1e9, ..StiffnessParams::default() }
}

#[test]
fn a_strip_held_at_a_fold_sags_as_the_beam_formula_says() {
    let params = StiffnessParams::default();
    let d = params.modulus_machine * 1e-12 / 12.0; // one layer, 0.1 mm, along the machine direction
    let q = 0.08 * Environment::default().gravity; // weight per area, N/m²

    // Bending alone, with creases that do not give.
    let bent = report(&shelf(1), stiff_creases(), level(0.0, 0.0), &still_air());
    assert_eq!(bent.parts.len(), 1, "the strip is the one part");
    let strip = &bent.parts[0];
    let formula = q * REACH.powi(4) / (8.0 * d);
    let slope = q * REACH.powi(3) / (6.0 * d);
    println!(
        "strip of 8 cm, one layer: sag {:.2} mm (q·L⁴/8D = {:.2} mm), tip turns {:.2}° ({:.2}°)",
        strip.bend.sag() * 1e3,
        formula * 1e3,
        strip.bend.angle().degrees(),
        slope.to_degrees()
    );
    assert!((strip.bend.sag() / formula - 1.0).abs() < 0.03, "{} vs {formula}", strip.bend.sag());
    assert!((strip.bend.angle().radians() / slope - 1.0).abs() < 0.03);
    // It sags downward.
    assert!(strip.bend.deflection.y < 0.0);

    // With the creases of the default: the fold turns by `M / (κ·w)`.
    let both = report(&shelf(1), params, level(0.0, 0.0), &still_air());
    let strip = &both.parts[0];
    let turn = q * REACH * REACH / (2.0 * params.crease_stiffness);
    println!(
        "with a crease of {} N: the fold turns {:.1}° ({:.1}°), sag {:.1} mm ({:.1} mm)",
        params.crease_stiffness,
        strip.bend.hinge.length().to_degrees(),
        turn.to_degrees(),
        strip.bend.sag() * 1e3,
        (formula + turn * REACH) * 1e3
    );
    assert!((strip.bend.hinge.length() / turn - 1.0).abs() < 0.03);
    assert!((strip.bend.sag() / (formula + turn * REACH) - 1.0).abs() < 0.03);
}

#[test]
fn loose_layers_add_their_stiffness() {
    // Under its own weight a stack of loose layers sags as much as one
    // layer: weight and stiffness both grow with the number of layers. Glued
    // layers would be 9 times stiffer and sag a ninth.
    let one = report(&shelf(1), stiff_creases(), level(0.0, 0.0), &still_air()).parts[0].bend.sag();
    let three = report(&shelf(3), stiff_creases(), level(0.0, 0.0), &still_air()).parts[0].bend.sag();
    println!("own weight: one layer sags {:.2} mm, three loose layers {:.2} mm", one * 1e3, three * 1e3);
    assert!((three / one - 1.0).abs() < 0.03, "{three} vs {one}");

    // Under the same air load and no weight, three layers sag a third.
    let weightless = Environment { gravity: 0.0, ..Environment::default() };
    let air = |layers| report(&shelf(layers), stiff_creases(), level(10.0, 8.0), &weightless).parts[0].bend.sag();
    let (one, three) = (air(1), air(3));
    println!("air at 10 m/s: one layer sags {:.2} mm, three loose layers {:.2} mm", one * 1e3, three * 1e3);
    assert!(one > 0.0);
    assert!((three * 3.0 / one - 1.0).abs() < 0.05, "{three} vs {one}");
}

#[test]
fn a_keel_makes_the_plane_far_stiffer_along_its_length() {
    let lengthwise = |plane: &PlaneGeometry| {
        let report = report(plane, StiffnessParams::default(), level(0.0, 0.0), &still_air());
        let [nose, tail, ..] = &report.halves;
        nose.bend.angle().degrees().max(tail.bend.angle().degrees())
    };
    let (sheet, keeled) = (lengthwise(&flat_sheet()), lengthwise(&dart()));
    println!("held at the centre of mass, own weight: the flat sheet bends {sheet:.1}°, the dart {keeled:.4}°");
    assert!(sheet > 100.0 * keeled, "{sheet} vs {keeled}");
}

fn verdict_at_release(plane: &PlaneGeometry, speed: f64) -> Verdict {
    let model = FlightModel::new(plane).unwrap();
    let structure = Structure::new(plane, &model, StiffnessParams::default()).unwrap();
    let throw = ThrowParams { speed, ..ThrowParams::default() };
    let environment = Environment::default();
    let simulation = Simulation::new(model, throw, environment, AeroParams::default()).unwrap();
    structure.check_flight(&simulation, environment.gravity).unwrap()
}

#[test]
fn a_flat_sheet_thrown_hard_folds_up_and_a_dart_thrown_gently_does_not() {
    let sheet = verdict_at_release(&flat_sheet(), 15.0);
    let dart_gently = verdict_at_release(&dart(), 5.0);
    println!("flat sheet at 15 m/s: {sheet:?}; dart at 5 m/s: {dart_gently:?}");
    assert!(matches!(sheet, Verdict::FoldsUp { .. }));
    assert_eq!(dart_gently, Verdict::Holds);
}

#[test]
fn the_report_of_a_symmetric_plane_is_symmetric() {
    let plane = dart();
    let model = FlightModel::new(&plane).unwrap();
    let environment = Environment::default();
    let glide = FlightCondition::glide(&model, Angle::from_degrees(5.0), &environment, &AeroParams::default()).unwrap();
    let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
    let report = structure.report(&glide, &environment, &AeroParams::default()).unwrap();
    // The air loads of the force model are mirror images to 1e-18. The load
    // points of the stiffness check decide by rounding whether a point on
    // the very edge of a layer lies on it; that leaves 0.04 %.
    let alike = |a: f64, b: f64| (a - b).abs() <= 1e-3 * a.max(b) + 1e-12;
    let mirror = |v: DVec3| DVec3::new(v.x, v.y, -v.z);
    assert_eq!(structure.parts().len(), 2, "the two wings hang from the keel");
    for (i, part) in structure.parts().iter().enumerate() {
        let mirrored = mirror(part.tip());
        let twin = structure
            .parts()
            .iter()
            .position(|other| other.tip().distance(mirrored) < 1e-6)
            .unwrap_or_else(|| panic!("part {i} has no mirror image"));
        let (a, b) = (&report.parts[i].bend, &report.parts[twin].bend);
        assert!(alike(a.sag(), b.sag()), "part {i}: {a:?} vs part {twin}: {b:?}");
        assert!(a.deflection.distance(mirror(b.deflection)) < 1e-3 * a.sag(), "part {i}: {a:?} vs part {twin}: {b:?}");
    }
    let [_, _, left, right] = &report.halves;
    assert!(alike(left.bend.sag(), right.bend.sag()), "left {left:?} vs right {right:?}");
    assert_eq!(left.limit.is_some(), right.limit.is_some());
}

/// The folders with fold programs, relative to this crate.
const PROGRAM_DIRS: [&str; 2] = ["../paper-fold/presets", "../paper-fold/tests/corpus"];

fn corpus() -> Vec<(String, PlaneGeometry)> {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = PROGRAM_DIRS
        .iter()
        .flat_map(|dir| fs::read_dir(crate_root.join(dir)).expect("a corpus folder"))
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ron"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let program = parse_program(&fs::read_to_string(&path).ok()?).ok()?;
            let geometry = shape(&fold(&program).ok()?, &program.shape).ok()?;
            Some((path.file_stem()?.to_string_lossy().into_owned(), geometry))
        })
        .collect()
}

/// The angle of attack of the glide in the table, degrees.
const GLIDE_ANGLE: f64 = 5.0;

/// Every corpus plane in a steady glide at [`GLIDE_ANGLE`]. The table has
/// one row per plane: the number of parts, the speed and flight path of the
/// glide, the sag and turn of the part whose tip moves furthest, the larger
/// turn of the nose and tail halves, the larger turn of the left and right
/// halves, and the load limit at the attitude of the glide. A plane without
/// lift at that angle is reported level at 5 m/s.
#[test]
fn every_corpus_plane_gives_a_finite_report() {
    let planes = corpus();
    assert!(planes.len() >= 30, "only {} corpus planes fold and shape", planes.len());
    let environment = Environment::default();
    let aero = AeroParams::default();
    let rows: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = planes
            .iter()
            .map(|(name, plane)| {
                scope.spawn(move || {
                    let model = FlightModel::new(plane).unwrap_or_else(|e| panic!("{name}: {e}"));
                    let structure = Structure::new(plane, &model, StiffnessParams::default())
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    let condition =
                        FlightCondition::glide(&model, Angle::from_degrees(GLIDE_ANGLE), &environment, &aero)
                            .unwrap_or(level(5.0, GLIDE_ANGLE));
                    let report =
                        structure.report(&condition, &environment, &aero).unwrap_or_else(|e| panic!("{name}: {e}"));
                    for member in report.members() {
                        let bend = &member.bend;
                        assert!(
                            bend.deflection.is_finite() && bend.rotation.is_finite() && bend.hinge.is_finite(),
                            "{name}: {:?} bends by {bend:?}",
                            member.member
                        );
                        if let Some(Limit::Speed { speed, load_factor }) = member.limit {
                            assert!(speed.is_finite() && speed > 0.0 && load_factor.is_finite(), "{name}: {member:?}");
                        }
                    }
                    row(name, &structure, &report)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("a report panicked")).collect()
    });
    println!(
        "{:<34} {:>5} {:>6} {:>5} {:>8} {:>7} {:>7} {:>7}  load limit",
        "plane", "parts", "m/s", "path°", "worst mm", "worst°", "nose°", "side°"
    );
    for row in rows {
        println!("{row}");
    }
}

fn row(name: &str, structure: &Structure, report: &StiffnessReport) -> String {
    let worst = report.worst_part();
    let [nose, tail, left, right] = &report.halves;
    let lengthwise = nose.bend.angle().degrees().max(tail.bend.angle().degrees());
    let crosswise = left.bend.angle().degrees().max(right.bend.angle().degrees());
    let limit = match report.load_limit {
        None => "none".to_owned(),
        Some(limit) => {
            let member = match limit.member {
                Member::Part(i) => format!("part {i} ({:.0} mm)", structure.parts()[i].length() * 1e3),
                Member::Half(half) => format!("{half:?}"),
            };
            match limit.limit {
                Limit::Always => format!("always, {member}"),
                Limit::Speed { speed, load_factor } => format!("{speed:.1} m/s, {load_factor:.1} g, {member}"),
            }
        }
    };
    format!(
        "{:<34} {:>5} {:>6.2} {:>5.1} {:>8.2} {:>7.1} {:>7.2} {:>7.2}  {}",
        name,
        report.parts.len(),
        report.condition.speed,
        report.condition.flight_path.degrees(),
        worst.map_or(0.0, |w| w.bend.sag() * 1e3),
        worst.map_or(0.0, |w| w.bend.angle().degrees()),
        lengthwise,
        crosswise,
        limit
    )
}
