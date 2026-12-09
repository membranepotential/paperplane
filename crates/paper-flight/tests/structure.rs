//! The stiffness check (D17, step 1) on whole planes: gravity, keels, a
//! thrown sheet and dart, symmetry, how the fold engine cuts the paper into
//! panels, the folded presets in their glide, and every plane of the fold
//! program corpus. The beam formulas themselves are tested in
//! `src/structure/response.rs`.
//!
//! Print the numbers with `cargo test -p paper-flight --test structure -- --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};

use paper_flight::structure::{
    FlightCondition, LoadLimit, Member, MemberReport, MemberState, Part, StiffnessParams, StiffnessReport, Structure,
    Verdict,
};
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, SurfaceLoad, ThrowParams};
use paper_fold::fixtures::{dart, flat_sheet};
use paper_fold::{Panel, PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DMat2, DVec2, DVec3};

/// The angle of attack of the glides in this file, degrees.
const GLIDE_ANGLE: f64 = 5.0;

fn level(speed: f64, angle_of_attack: f64) -> FlightCondition {
    FlightCondition { speed, angle_of_attack: Angle::from_degrees(angle_of_attack), flight_path: Angle::ZERO }
}

fn structure(plane: &PlaneGeometry) -> (FlightModel, Structure) {
    let model = FlightModel::new(plane).expect("a flight model");
    let structure = Structure::new(plane, &model, StiffnessParams::default()).expect("a structure");
    (model, structure)
}

/// The report in the steady glide at [`GLIDE_ANGLE`], or level at 5 m/s for
/// a plane without lift at that angle.
fn glide_report(plane: &PlaneGeometry) -> (Structure, StiffnessReport) {
    let (model, structure) = structure(plane);
    let (environment, aero) = (Environment::default(), AeroParams::default());
    let condition = FlightCondition::glide(&model, Angle::from_degrees(GLIDE_ANGLE), &environment, &aero)
        .unwrap_or(level(5.0, GLIDE_ANGLE));
    let report = structure.report(&condition, &environment, &aero).expect("a report");
    (structure, report)
}

fn holding(report: &MemberReport) -> &paper_flight::structure::Bend {
    report.state.bend().unwrap_or_else(|| panic!("{:?} does not hold: {:?}", report.member, report.state))
}

#[test]
fn gravity_alone_bends_nothing() {
    // Without air a plane falls freely, every gram alike, and keeps its shape.
    let (model, structure) = structure(&dart());
    let simulation = Simulation::new(model, ThrowParams::default(), Environment::default(), AeroParams::default());
    let surfaces = simulation.unwrap().surface_loads().len();
    let still = SurfaceLoad { force: DVec3::ZERO, torque: DVec3::ZERO, centre_of_pressure: DVec3::ZERO };
    let bending = structure.bending(&vec![still; surfaces]).unwrap();
    for (member, state) in bending.members() {
        assert_eq!(*state, MemberState::Holds(Default::default()), "{member:?}");
    }
}

#[test]
fn a_flat_sheet_keeps_its_shape_under_a_linear_pressure() {
    // Its mass is spread evenly, so the inertial loads of a free flight are
    // linear across it, and they cancel any linear pressure. The check
    // cannot see a flat sheet bend; that needs the real, uneven pressure.
    let verdict = verdict_at_release(&flat_sheet(), 15.0);
    assert_eq!(verdict, Verdict::Holds);
}

fn verdict_at_release(plane: &PlaneGeometry, speed: f64) -> Verdict {
    let (model, structure) = structure(plane);
    let throw = ThrowParams { speed, ..ThrowParams::default() };
    let simulation = Simulation::new(model, throw, Environment::default(), AeroParams::default()).unwrap();
    structure.check_flight(&simulation).unwrap()
}

#[test]
fn a_dart_thrown_gently_holds_and_thrown_far_too_hard_folds_up() {
    let (_, report) = glide_report(&dart());
    let limit = report.load_limit.expect("air bends the dart").limit;
    let folds_above = limit.folds_above.expect("glued layers bend too");
    println!("dart fixture at {GLIDE_ANGLE}° angle of attack: {limit:?}");
    // The throw releases the dart at the angle of attack of the report.
    assert_eq!(ThrowParams::default().pitch_offset, Angle::from_degrees(GLIDE_ANGLE));
    assert_eq!(verdict_at_release(&dart(), 5.0), Verdict::Holds);
    let speed = folds_above.speed * 1.2;
    assert!(matches!(verdict_at_release(&dart(), speed), Verdict::FoldsUp { .. }), "at {speed} m/s");
    let between = (limit.holds_below.speed + folds_above.speed) / 2.0;
    if folds_above.speed > limit.holds_below.speed * 1.05 {
        assert!(matches!(verdict_at_release(&dart(), between), Verdict::Undecided { .. }), "at {between} m/s");
    }
}

#[test]
fn the_report_of_a_symmetric_plane_is_symmetric() {
    let (structure, report) = glide_report(&dart());
    // The load points decide by rounding whether a point on the very edge of
    // a layer lies on it; that leaves a few hundredths of a percent.
    let alike = |a: f64, b: f64| (a - b).abs() <= 1e-3 * a.max(b) + 1e-12;
    let mirror = |v: DVec3| DVec3::new(v.x, v.y, -v.z);
    assert_eq!(structure.parts().len(), 2, "the two wings hang from the keel");
    for (i, part) in structure.parts().iter().enumerate() {
        let twin = structure
            .parts()
            .iter()
            .position(|other| other.tip().distance(mirror(part.tip())) < 1e-6)
            .unwrap_or_else(|| panic!("part {i} has no mirror image"));
        let (a, b) = (holding(&report.parts[i]), holding(&report.parts[twin]));
        assert!(alike(a.sag(), b.sag()), "part {i}: {a:?} vs part {twin}: {b:?}");
        assert!(a.deflection.distance(mirror(b.deflection)) < 1e-3 * a.sag(), "part {i}: {a:?} vs part {twin}: {b:?}");
    }
    let [_, _, left, right] = &report.halves;
    assert!(alike(holding(left).sag(), holding(right).sag()), "left {left:?} vs right {right:?}");
}

/// Cuts every panel in two along a line through its centre on the paper:
/// the same paper, in the same place, in more pieces.
fn cut_in_two(plane: &PlaneGeometry, angle: f64) -> PlaneGeometry {
    PlaneGeometry::new(*plane.paper(), plane.panels().iter().flat_map(|panel| halves(panel, angle)).collect())
}

fn halves(panel: &Panel, angle: f64) -> Vec<Panel> {
    let (paper, space) = (panel.paper_points(), panel.outline());
    // The paper of a panel lies in space as it lay on the sheet, turned and
    // moved: an affine map from three of its corners.
    let first = paper[1] - paper[0];
    let far = (2..paper.len())
        .max_by(|&a, &b| {
            first.perp_dot(paper[a] - paper[0]).abs().total_cmp(&first.perp_dot(paper[b] - paper[0]).abs())
        })
        .expect("three corners");
    let inverse = DMat2::from_cols(first, paper[far] - paper[0]).inverse();
    let to_space = |p: DVec2| {
        let w = inverse * (p - paper[0]);
        space[0] + (space[1] - space[0]) * w.x + (space[far] - space[0]) * w.y
    };
    let centre = paper.iter().sum::<DVec2>() / paper.len() as f64;
    let across = DVec2::from_angle(angle);
    let pieces = [1.0, -1.0].map(|side| {
        let inside = |p: DVec2| (p - centre).dot(across) * side;
        // One step of Sutherland–Hodgman.
        let mut piece = Vec::new();
        for k in 0..paper.len() {
            let (a, b) = (paper[k], paper[(k + 1) % paper.len()]);
            if inside(a) >= 0.0 {
                piece.push(a);
            }
            if (inside(a) >= 0.0) != (inside(b) >= 0.0) {
                piece.push(a + (b - a) * (inside(a) / (inside(a) - inside(b))));
            }
        }
        Panel::new(piece.iter().map(|&p| to_space(p)).collect(), piece, panel.stack_rank()).ok()
    });
    match pieces {
        [Some(a), Some(b)] => vec![a, b],
        _ => vec![panel.clone()],
    }
}

#[test]
fn cutting_panels_into_smaller_ones_changes_nothing() {
    let mut planes = presets();
    planes.push(("dart fixture".to_owned(), dart()));
    for (name, plane) in &planes {
        let cut = cut_in_two(plane, 0.37);
        assert!(cut.panels().len() > plane.panels().len() * 3 / 2, "{name}: the panels were not cut");
        let ((whole_structure, whole), (cut_structure, pieces)) = (glide_report(plane), glide_report(&cut));
        assert_eq!(whole_structure.parts().len(), cut_structure.parts().len(), "{name}: the parts");
        let alike = |a: f64, b: f64, floor: f64| (a - b).abs() <= 0.02 * a.abs().max(b.abs()) + floor;
        let same = |a: &MemberReport, b: &MemberReport| match (a.state, b.state) {
            (MemberState::Holds(a), MemberState::Holds(b)) => {
                alike(a.angle().radians(), b.angle().radians(), 1e-4) && alike(a.sag(), b.sag(), 1e-5)
            }
            (a, b) => a == b,
        };
        // A part is the same part if it hangs from the same fold line and
        // its paper has the same centre.
        let centre = |plane: &PlaneGeometry, part: &Part| {
            let panels = part.panels().iter().map(|&i| &plane.panels()[i]);
            let area: f64 = panels.clone().map(Panel::area).sum();
            panels.map(|p| p.centroid() * p.area()).sum::<DVec3>() / area
        };
        for (i, part) in whole_structure.parts().iter().enumerate() {
            let twin = cut_structure
                .parts()
                .iter()
                .position(|other| {
                    other.tip().distance(part.tip()) < 1e-6 && centre(&cut, other).distance(centre(plane, part)) < 1e-6
                })
                .unwrap_or_else(|| panic!("{name}: part {i} is missing after the cut"));
            let (a, b) = (&whole.parts[i], &pieces.parts[twin]);
            assert!(same(a, b), "{name}: part {i}: {a:?} vs {b:?}");
        }
        for (a, b) in whole.halves.iter().zip(&pieces.halves) {
            assert!(same(a, b), "{name}: {a:?} vs {b:?}");
        }
        let limit = |report: &StiffnessReport| report.load_limit.map(|l| l.limit.holds_below.load_factor);
        let (a, b) = (limit(&whole), limit(&pieces));
        assert!(a.zip(b).is_some_and(|(a, b)| alike(a, b, 0.0)), "{name}: load limit {a:?} vs {b:?}");
        println!(
            "{name}: {} panels cut into {}; load limit {:.3} g and {:.3} g",
            plane.panels().len(),
            cut.panels().len(),
            a.unwrap(),
            b.unwrap()
        );
    }
}

/// A load factor that leaves a clear margin over the 1 g of a steady glide:
/// gusts, a pull-up out of a dive and a firm launch reach it.
const MARGIN: f64 = 1.5;

#[test]
fn every_preset_holds_in_its_own_glide_with_a_margin() {
    println!("{}", header());
    for (name, plane) in presets() {
        let (structure, report) = glide_report(&plane);
        println!("{}", row(&name, &structure, &report));
        for member in report.members() {
            let bend = holding(member);
            assert!(bend.angle() < Angle::from_degrees(20.0), "{name}: {:?} turns {:?}", member.member, bend.angle());
        }
        let LoadLimit { member, limit } = report.load_limit.expect("air bends the plane");
        assert!(
            limit.holds_below.load_factor > MARGIN,
            "{name}: {member:?} may fold up at {:.2} g",
            limit.holds_below.load_factor
        );
    }
}

#[test]
fn every_corpus_plane_gives_a_finite_report() {
    let planes = corpus();
    assert!(planes.len() >= 40, "only {} corpus planes fold and shape", planes.len());
    let rows: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = planes
            .iter()
            .map(|(name, plane)| {
                scope.spawn(move || {
                    let (structure, report) = glide_report(plane);
                    for member in report.members() {
                        if let Some(bend) = member.state.bend() {
                            assert!(
                                bend.deflection.is_finite() && bend.rotation.is_finite() && bend.hinge.is_finite(),
                                "{name}: {:?} bends by {bend:?}",
                                member.member
                            );
                        }
                        if let Some(limit) = member.limit {
                            let first = limit.holds_below;
                            assert!(first.speed.is_finite() && first.speed > 0.0, "{name}: {member:?}");
                            assert!(limit.folds_above.is_none_or(|last| last.speed >= first.speed), "{name}");
                        }
                    }
                    row(name, &structure, &report)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("a report panicked")).collect()
    });
    println!("{}", header());
    for row in rows {
        println!("{row}");
    }
}

fn header() -> String {
    format!(
        "{:<34} {:>5} {:>6} {:>5} {:>9} {:>6} {:>6} {:>6}  load limit: holds below; folds above; member",
        "plane", "parts", "m/s", "path°", "worst mm", "turn°", "nose°", "side°"
    )
}

/// One row of a table: the number of parts, the speed and flight path, the
/// sag and turn of the part whose tip moves furthest, the larger turn of the
/// nose and tail halves and of the left and right halves, and the loads
/// below which the weakest member holds and above which it folds up.
fn row(name: &str, structure: &Structure, report: &StiffnessReport) -> String {
    let state = |report: &MemberReport| match report.state {
        MemberState::Holds(bend) => format!("{:.2}", bend.angle().degrees()),
        MemberState::Undecided => "undec.".to_owned(),
        MemberState::FoldsUp => "folds".to_owned(),
    };
    let worst = report.worst_part();
    let (sag, turn) = match worst.map(|w| w.state) {
        Some(MemberState::Holds(bend)) => {
            (format!("{:.2}", bend.sag() * 1e3), format!("{:.1}", bend.angle().degrees()))
        }
        Some(other) => (format!("{other:?}"), String::new()),
        None => ("-".to_owned(), String::new()),
    };
    let [nose, tail, left, right] = &report.halves;
    let pair = |a: &MemberReport, b: &MemberReport| {
        let angle = |m: &MemberReport| m.state.bend().map_or(f64::INFINITY, |b| b.angle().degrees());
        if angle(a) >= angle(b) { state(a) } else { state(b) }
    };
    let limit = match report.load_limit {
        None => "none".to_owned(),
        Some(LoadLimit { member, limit }) => {
            let member = match member {
                Member::Part(i) => format!("part {i} ({:.0} mm)", structure.parts()[i].length() * 1e3),
                Member::Half(half) => format!("{half:?}"),
            };
            let last = limit.folds_above.map_or("never".to_owned(), |t| format!("{:.1} g", t.load_factor));
            let first = limit.holds_below;
            format!("{:.1} m/s, {:.1} g; {last}; {member}", first.speed, first.load_factor)
        }
    };
    format!(
        "{:<34} {:>5} {:>6.2} {:>5.1} {:>9} {:>6} {:>6} {:>6}  {}",
        name,
        report.parts.len(),
        report.condition.speed,
        report.condition.flight_path.degrees(),
        sag,
        turn,
        pair(nose, tail),
        pair(left, right),
        limit
    )
}

/// The folders with fold programs, relative to this crate.
const PRESETS: &str = "../paper-fold/presets";
const CORPUS: &str = "../paper-fold/tests/corpus";

fn programs(dir: &str) -> Vec<(String, PlaneGeometry)> {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = fs::read_dir(crate_root.join(dir))
        .expect("a program folder")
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

fn presets() -> Vec<(String, PlaneGeometry)> {
    let presets = programs(PRESETS);
    assert_eq!(presets.len(), 8, "every preset folds and shapes");
    presets
}

fn corpus() -> Vec<(String, PlaneGeometry)> {
    let mut planes = presets();
    planes.extend(programs(CORPUS));
    planes
}
