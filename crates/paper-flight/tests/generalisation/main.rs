//! The corpus that asks whether the flight model holds for planes it was
//! not set up on (request 128). This file is the fold test: every program
//! of `planes/` folds, is mirror-symmetric where its source says so, and
//! the expectations are whole. No test of this file flies a plane.
//!
//! The flights are in the modules: [`flight`] is the program that flies an
//! entry and decides it, [`seen`] proves it on the presets, and
//! [`held_out`] flies the corpus. The rules for them are in
//! `docs/flight/corpus.md`.

mod expectation;
mod expectations;
mod flight;
mod held_out;
mod measure;
mod planes;
mod seen;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use paper_fold::{FoldProgram, PlaneGeometry, Preset, Step, flaps, fold, fold_step, parse_program, shape, symmetry};

use expectation::{Claim, Expectation, Relation, Source, Subject, Throw, Trim};
use expectations::{EXPECTATIONS, NOTES};
use measure::{chord_report, level_paper_gap, measures, mirror_gap, upright_paper, wings_above_keel};
use planes::{Family, LARGEST_RISE, Origin, Plane, rises};

fn crate_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn built(program: &FoldProgram) -> Result<PlaneGeometry, String> {
    let packet = fold(program).map_err(|error| format!("{error:?}"))?;
    shape(&packet, &program.shape).map_err(|error| format!("{error:?}"))
}

fn plane_of(plane: Plane) -> PlaneGeometry {
    built(&plane.program()).unwrap_or_else(|error| panic!("{}: {error}", plane.file()))
}

fn preset_of(preset: Preset) -> PlaneGeometry {
    built(&preset.program()).unwrap_or_else(|error| panic!("{}: {error}", preset.id()))
}

fn family(family: Family) -> Vec<Plane> {
    let belongs = |plane: &&Plane| matches!(plane.origin(), Origin::Construction { family: its, .. } if its == family);
    Plane::ALL.iter().filter(belongs).copied().collect()
}

#[test]
fn every_file_of_the_folder_is_a_plane_of_the_list() {
    let folder = crate_root().join("tests/generalisation/planes");
    let files: BTreeSet<String> = fs::read_dir(&folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .map(|entry| entry.expect("a readable folder entry").file_name().to_string_lossy().into_owned())
        .collect();
    let listed: BTreeSet<String> = Plane::ALL.iter().map(|plane| format!("{}.ron", plane.file())).collect();
    assert_eq!(files, listed, "`planes/` and `Plane::ALL` name the same files");
}

#[test]
fn every_plane_folds_from_one_whole_sheet() {
    for &plane in Plane::ALL {
        let program = plane.program();
        let folded = plane_of(plane);
        let area: f64 = folded.panels().iter().map(|panel| panel.area()).sum();
        assert!((area - program.paper.size.area()).abs() < 1e-9, "{}: the panels cover {area} m²", plane.file());
        assert!((folded.mass() - program.paper.mass()).abs() < 1e-12, "{}: {} kg", plane.file(), folded.mass());
    }
}

/// Mirror images may lie this far apart, in metres. The fold engine puts
/// every point within 0.02 mm of its construction; a layer more or less
/// under a wing is 0.1 mm and must show.
const MIRROR_TOLERANCE: f64 = 5e-5;

/// Panics unless the program is symmetric and the folded plane is its own
/// mirror image, up to the layers that cross on this plane.
fn assert_mirror_image(plane: Plane, program: &FoldProgram, what: &str) {
    let judged = symmetry(program).unwrap_or_else(|error| panic!("{}, {what}: {error:?}", plane.file()));
    assert!(judged.is_symmetric(), "{}, {what}: the program is not symmetric: {:?}", plane.file(), judged.broken);
    let folded = built(program).unwrap_or_else(|error| panic!("{}, {what}: {error}", plane.file()));
    let allowed = MIRROR_TOLERANCE + f64::from(plane.crossing_layers()) * program.paper.thickness.metres();
    let gap = mirror_gap(&folded);
    assert!(gap <= allowed, "{}, {what}: a panel lies {:.3} mm from its mirror image", plane.file(), gap * 1e3);
}

/// Every source shows a plane with two equal halves, and every
/// construction is one.
#[test]
fn every_plane_is_its_own_mirror_image() {
    for &plane in Plane::ALL {
        assert_mirror_image(plane, &plane.program(), "as in its file");
    }
}

/// The keel hangs below the wings: no program is upside down.
#[test]
fn every_plane_is_the_right_way_up() {
    for &plane in Plane::ALL {
        let above = wings_above_keel(&plane_of(plane));
        assert!(above > 0.0, "{}: the wings lie {:.1} mm above the keel", plane.file(), above * 1e3);
    }
}

/// The trim rule can set the elevator of every plane that has one: each
/// rise of the rule gives a plane that is still its own mirror image, and
/// the rear corners of both wing tips go up by that rise, nothing else
/// moves down.
#[test]
fn the_trim_rule_bends_every_elevator_up() {
    for &plane in Plane::ALL {
        let Some(flat) = plane.with_elevator(0.0) else { continue };
        assert_eq!(flat, plane.program(), "{}: the file holds the plane with a flat elevator", plane.file());
        assert_eq!(flat.shape.bends.len(), 2, "{}: one bend on each wing", plane.file());
        let flat = built(&flat).unwrap_or_else(|error| panic!("{}: {error}", plane.file()));
        for rise in rises().skip(1) {
            let what = format!("with the elevator up by {:.1} mm", rise * 1e3);
            let program = plane.with_elevator(rise).expect("a plane with an elevator");
            assert_mirror_image(plane, &program, &what);
            let bent = built(&program).unwrap_or_else(|error| panic!("{}, {what}: {error}", plane.file()));
            assert_eq!(bent.panels().len(), flat.panels().len(), "{}, {what}", plane.file());
            // The same panels in the same order: a corner moves, or it stays.
            let moved = |side: f64| {
                let corners = bent.panels().iter().zip(flat.panels()).flat_map(|(bent, flat)| {
                    bent.outline().iter().zip(flat.outline()).map(|(bent, flat)| (*bent - *flat, flat.z))
                });
                let lifts = corners.filter(|(_, z)| z * side > 0.0).map(|(by, _)| by.y);
                lifts.fold((f64::MAX, f64::MIN), |(lowest, highest), lift| (lowest.min(lift), highest.max(lift)))
            };
            for side in [-1.0, 1.0] {
                let (lowest, highest) = moved(side);
                assert!(lowest > -SAME_PLACE, "{}, {what}: a corner sinks by {lowest} m", plane.file());
                // The wing may be tilted by up to 25°, which shortens the rise.
                let fits = (0.9 * rise..=1.01 * rise + SAME_PLACE).contains(&highest);
                assert!(fits, "{}, {what}: the highest corner rises by {highest} m", plane.file());
            }
        }
        assert!((rises().last().expect("nine rises") - LARGEST_RISE).abs() < 1e-12);
    }
}

/// Two planes whose corners lie closer together than this have the same
/// shape, in metres: the finest detail of the fold engine (0.01 mm). The
/// programs of the constructions write the dart's wing fold with six
/// decimals where the preset constructs it, so they differ by 0.001 mm.
const SAME_PLACE: f64 = 1e-5;

/// Two areas closer together than this are the same, m² (0.01 cm²): the
/// plan area is summed over chord lines 0.05 mm apart, which gives it that
/// closely (`measure::AREA_STEP`).
const SAME_AREA: f64 = 1e-6;

/// Request 132: the dart with the rear bottom corner of its keel pushed in
/// has the wings of the plain dart, and only its keel differs.
#[test]
fn the_pushed_in_keel_corner_leaves_the_wings_of_the_dart() {
    let dart = preset_of(Preset::ClassicDart);
    let plain = measures(&dart);
    let (keel_area, keel_centre) = upright_paper(&dart);
    let mut last_centre_of_mass = plain.centre_of_mass;
    let mut last_keel_centre = keel_centre;
    for plane in family(Family::KeelCorner) {
        let folded = plane_of(plane);
        // The same wings, bends included, at the same places.
        let gap = level_paper_gap(&folded, &dart);
        assert!(gap < SAME_PLACE, "{}: a wing panel lies {:.4} mm from the dart's", plane.file(), gap * 1e3);
        let measured = measures(&folded);
        assert!((measured.plan_area - plain.plan_area).abs() < SAME_AREA, "{}: {measured:?}", plane.file());
        assert!((measured.span - plain.span).abs() < SAME_PLACE, "{}: {measured:?}", plane.file());
        // The keel holds the same paper, further forward; so does the plane.
        let (area, centre) = upright_paper(&folded);
        assert!((area - keel_area).abs() < SAME_AREA, "{}: the keel has {area} m²", plane.file());
        assert!(centre > last_keel_centre, "{}: the keel's paper moved forward", plane.file());
        assert!(measured.centre_of_mass < last_centre_of_mass, "{}: {measured:?}", plane.file());
        last_centre_of_mass = measured.centre_of_mass;
        last_keel_centre = centre;
    }
}

/// Each construction changes one thing on the dart, and the fold shows it.
#[test]
fn each_construction_changes_what_its_name_says() {
    let dart = Preset::ClassicDart.program();
    let plain = measures(&preset_of(Preset::ClassicDart));
    let measured = |plane: Plane| measures(&plane_of(plane));

    // Dihedral: the same folds and bends, the wings at another angle.
    for (plane, angle) in [(Plane::DartAnhedral10, 100.0), (Plane::DartDihedral10, 80.0), (Plane::DartDihedral20, 70.0)]
    {
        let program = plane.program();
        assert_eq!(program.steps.len(), dart.steps.len(), "{}", plane.file());
        assert_eq!(program.shape.bends, dart.shape.bends, "{}", plane.file());
        for hinge in &program.shape.hinges {
            assert!((hinge.angle.degrees() - angle).abs() < 1e-9, "{}: {hinge:?}", plane.file());
        }
        let tilt = (90.0 - angle).to_radians();
        let span = measured(plane).span;
        assert!((span - plain.span * tilt.cos()).abs() < 5e-4, "{}: span {span}", plane.file());
    }

    // The wing fold: more plan area and span, or less, from the same sheet.
    let (wide, narrow) = (measured(Plane::DartWingWide), measured(Plane::DartWingNarrow));
    assert!(wide.plan_area > 1.25 * plain.plan_area && wide.span > 1.25 * plain.span, "{wide:?}");
    assert!(narrow.plan_area < 0.8 * plain.plan_area && narrow.span < 0.8 * plain.span, "{narrow:?}");

    // The nose: the plane is shorter by the fold, seen along the wing fold
    // (11.25° from the centre fold), and loses little of its plan area.
    for (plane, back) in [(Plane::DartNoseFolded20, 0.020), (Plane::DartNoseFolded40, 0.040)] {
        let folded = measured(plane);
        let shorter = plain.length - folded.length;
        assert!((shorter - back * 11.25_f64.to_radians().cos()).abs() < 2e-4, "{}: {shorter} m shorter", plane.file());
        assert!(folded.plan_area > 0.98 * plain.plan_area, "{}: {folded:?}", plane.file());
    }
}

/// The expectations are whole: every plane has one, every bound is a
/// number that can hold, every text is there.
#[test]
fn the_expectations_can_be_decided() {
    for &plane in Plane::ALL {
        let about = |subject: &Subject| *subject == Subject::Corpus(plane);
        let mentioned =
            EXPECTATIONS.iter().any(|entry| about(&entry.about)) || NOTES.iter().any(|note| about(&note.about));
        assert!(mentioned, "{}: no expectation and no note", plane.file());
    }
    for entry in EXPECTATIONS {
        check(entry).unwrap_or_else(|problem| panic!("{:?}, \"{}\": {problem}", entry.about, entry.says));
    }
    for note in NOTES {
        assert!(!note.says.is_empty() && !note.place.is_empty() && !note.why.is_empty(), "{note:?}");
    }
}

fn check(entry: &Expectation) -> Result<(), String> {
    let text = |name: &str, text: &str| if text.trim().is_empty() { Err(format!("no {name}")) } else { Ok(()) };
    text("statement", entry.says)?;
    text("miss", entry.miss)?;
    match entry.source {
        Source::Stated { place, .. } => text("place", place)?,
        Source::Physics { reasoning } => text("reasoning", reasoning)?,
    }
    // The trim rule needs an elevator to set.
    let ruled = |subject: &Subject| matches!(subject, Subject::Corpus(plane) if plane.elevator_lever().is_some());
    if entry.trim == Trim::ByRule && !ruled(&entry.about) {
        return Err("the trim rule has no elevator to set on this plane".to_owned());
    }
    // A throw the simulation takes: 0 to 60 m/s, from above the floor.
    let throw = |throw: &Throw| {
        let fine = (0.0..=60.0).contains(&throw.speed) && throw.elevation.abs() <= 90.0 && throw.height > 0.0;
        if fine { Ok(()) } else { Err(format!("{throw:?} cannot be thrown")) }
    };
    match &entry.claim {
        Claim::Class { throw: from, one_of } => {
            throw(from)?;
            if one_of.is_empty() { Err("no class".to_owned()) } else { Ok(()) }
        }
        Claim::Balance { one_of } => {
            if one_of.is_empty() {
                Err("no verdict".to_owned())
            } else {
                Ok(())
            }
        }
        Claim::Number { from, to, .. } => {
            if from <= to {
                Ok(())
            } else {
                Err(format!("{from} to {to} is no range"))
            }
        }
        Claim::TakesSpeeds { from, to } => {
            if 0.0 < *from && from <= to {
                Ok(())
            } else {
                Err(format!("{from} to {to} m/s is no range"))
            }
        }
        Claim::Compared { relation, than, .. } => {
            if *than == entry.about {
                return Err("compared with itself".to_owned());
            }
            match relation {
                Relation::Ratio { from, to } if !(0.0 < *from && from <= to) => {
                    Err(format!("{from} to {to} is no range of a ratio"))
                }
                _ => Ok(()),
            }
        }
    }
}

/// One row of the table of `docs/flight/corpus.md`, "What the fold says".
fn table_row(name: &str, plane: &PlaneGeometry) -> String {
    let measured = measures(plane);
    format!(
        "| `{name}` | {} | {:.1} | {} | {} | {:.1} | {:.1} | {:.2} | {:.0} | {:.1} |",
        measured.front_layers,
        measured.front_thickness_mm(plane),
        measured.upper_steps,
        measured.lower_steps,
        measured.plan_area * 1e4,
        measured.span * 1e3,
        measured.mass * 1e3,
        measured.wing_loading(),
        measured.centre_of_mass * 100.0,
    )
}

fn table() -> Vec<String> {
    let presets = Preset::ALL.iter().map(|preset| table_row(preset.id(), &preset_of(*preset)));
    let planes = Plane::ALL.iter().map(|plane| table_row(plane.file(), &plane_of(*plane)));
    presets.chain(planes).collect()
}

/// The page shows the numbers that the fold gives today.
#[test]
fn the_table_of_the_page_shows_what_the_fold_says() {
    let path = crate_root().join("../../docs/flight/corpus.md");
    let page = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    for row in table() {
        assert!(
            page.contains(&row),
            "docs/flight/corpus.md lacks the row\n{row}\nprint all rows with `print_the_table`"
        );
    }
}

/// Prints the rows of the table of `docs/flight/corpus.md`, and a longer
/// line per plane with the numbers that the page quotes in its text.
///
/// ```sh
/// cargo test -p paper-flight --test generalisation -- --ignored --nocapture print_the_table
/// ```
#[test]
#[ignore = "a tool: prints the table of the corpus page"]
fn print_the_table() {
    for row in table() {
        println!("{row}");
    }
    let presets = Preset::ALL.iter().map(|preset| (preset.id(), preset_of(*preset)));
    let planes = Plane::ALL.iter().map(|plane| (plane.file(), plane_of(*plane)));
    for (name, plane) in presets.chain(planes) {
        println!("{}", details(name, &plane));
    }
}

fn details(name: &str, plane: &PlaneGeometry) -> String {
    let measured = measures(plane);
    let (upright_area, upright_centre) = upright_paper(plane);
    format!(
        "{name}: length {:.1} mm, span {:.1} mm, plan {:.2} cm², centre of mass {:.2} % ({:.2} mm before the tail), \
         centre of plan area {:.2} % ({:.2} mm before the tail), front {} layers, most {}, steps up {} down {}, upright \
         paper {:.1} cm² centred at x = {:.2} mm, mirror gap {:.3} mm, wings {:.1} mm above the keel",
        measured.length * 1e3,
        measured.span * 1e3,
        measured.plan_area * 1e4,
        measured.centre_of_mass * 100.0,
        (1.0 - measured.centre_of_mass) * measured.length * 1e3,
        measured.centre_of_area * 100.0,
        (1.0 - measured.centre_of_area) * measured.length * 1e3,
        measured.front_layers,
        measured.most_layers,
        measured.upper_steps,
        measured.lower_steps,
        upright_area * 1e4,
        upright_centre * 1e3,
        mirror_gap(plane) * 1e3,
        wings_above_keel(plane) * 1e3,
    )
}

/// Prints each flap with the middle of its largest facet on the sheet, in
/// mm, and the steps that moved that facet: enough to tell the flaps apart.
fn describe_flaps(packet: &paper_fold::Packet, offered: &[paper_fold::Flap]) {
    for (number, flap) in offered.iter().enumerate() {
        let largest = flap
            .facets
            .iter()
            .map(|&facet| &packet.facets()[facet])
            .max_by(|a, b| a.outline.area().total_cmp(&b.outline.area()));
        let about = largest.map(|facet| {
            let middle = facet.outline.centroid() * 1e3;
            format!(
                "largest facet at ({:.0}, {:.0}) on the sheet, moved by steps {:?}",
                middle.x, middle.y, facet.moved_by
            )
        });
        println!("    flap {number}: {} facets, {}", flap.facets.len(), about.unwrap_or_default());
    }
}

/// A tool for whoever writes a fold program: folds the file named by the
/// variable `PLANE` step by step and prints, for each step, how many flaps
/// its line has and whether it folds; then the shape and the numbers of
/// the fold. With `FLAPS=1` it also prints the facets of each flap.
///
/// ```sh
/// PLANE=/path/to/plane.ron cargo test -p paper-flight --test generalisation -- --ignored --nocapture show_one
/// ```
#[test]
#[ignore = "a tool: prints what a fold program does, step by step"]
fn show_one_program() {
    let Ok(path) = std::env::var("PLANE") else { return };
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let program = parse_program(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    let list_flaps = std::env::var("FLAPS").is_ok();
    let mut packet = paper_fold::Packet::unfolded(program.paper).expect("a sheet");
    for (index, step) in program.steps.iter().enumerate() {
        let (Step::Crease(line) | Step::Fold { line, .. } | Step::Tuck { line, .. } | Step::Reverse { line, .. }) =
            step;
        let offered = flaps(&packet, line);
        let folded = fold_step(&packet, step);
        match &folded {
            Ok(next) => {
                println!(
                    "step {index}: {:?} flaps, {} facets after",
                    offered.as_ref().map(Vec::len),
                    next.facets().len()
                );
            }
            Err(error) => println!("step {index}: {:?} flaps, REFUSED: {error:?}", offered.as_ref().map(Vec::len)),
        }
        if list_flaps {
            describe_flaps(&packet, offered.as_deref().unwrap_or_default());
        }
        match folded {
            Ok(next) => packet = next,
            Err(_) => return,
        }
    }
    println!("thickest place: {:?}", packet.thickest_place());
    for (index, bend) in program.shape.bends.iter().enumerate() {
        let offered = flaps(&packet, &bend.line);
        println!("bend {index}: {:?} flaps", offered.as_ref().map(Vec::len));
        if list_flaps {
            describe_flaps(&packet, offered.as_deref().unwrap_or_default());
        }
    }
    match shape(&packet, &program.shape) {
        Ok(plane) => {
            println!("{}", details(&path, &plane));
            println!("the layers along the chord line at mid-span, from the rear:");
            for line in chord_report(&plane) {
                println!("    {line}");
            }
        }
        Err(error) => println!("shape REFUSED: {error:?}"),
    }
    println!("symmetry of the program: {:?}", symmetry(&program).map(|symmetry| symmetry.broken));
}
