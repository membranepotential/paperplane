//! The FOLD file export (`Packet::to_fold_json`): the fold angle of each
//! edge. Found by the mutation run of 2026-12-11
//! (docs/architecture/test-quality.md, weakness row 120): no test read
//! `edges_foldAngle`.

use paper_fold::{Direction, FlapChoice, LineSpec, Packet, Paper, Step, fold_step};
use paper_geom::{Angle, DVec2};
use serde_json::Value;

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

/// The FOLD specification, version 1.2
/// (<https://edemaine.github.io/fold/doc/spec.html>, read on 2026-12-11),
/// says of `edges_foldAngle`: "The fold angle is positive for valley folds,
/// negative for mountain folds, and zero for flat, unassigned, and border
/// folds", in degrees from −180 to 180. A fold pressed flat turns the paper
/// by the full 180°.
///
/// The sheet: a crease step along y = 0.25 (a flat crease, "F"), the bottom
/// strip folded up in front along y = 0.05 (a valley, "V"), and the top
/// folded behind along y = 0.2 (a mountain, "M"). Each letter goes with its
/// angle, and each crease has the letter of its fold.
#[test]
fn each_edge_of_the_fold_file_has_the_angle_of_its_assignment() {
    let steps = [
        Step::Crease(free(0.0, 0.25, 0.0)),
        Step::Fold { line: free(0.0, 0.05, 180.0), direction: Direction::Valley, flaps: FlapChoice::All },
        Step::Fold { line: free(0.0, 0.2, 0.0), direction: Direction::Mountain, flaps: FlapChoice::All },
    ];
    let packet = steps.iter().fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| {
        fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"))
    });
    let file: Value = serde_json::from_str(&packet.to_fold_json()).unwrap();
    let vertices = file["vertices_coords"].as_array().unwrap();
    let letters = file["edges_assignment"].as_array().unwrap();
    let angles = file["edges_foldAngle"].as_array().unwrap();
    assert_eq!(angles.len(), letters.len());
    let height = |vertex: &Value| vertices[vertex.as_u64().unwrap() as usize][1].as_f64().unwrap();
    let mut seen = Vec::new();
    for ((edge, letter), angle) in file["edges_vertices"].as_array().unwrap().iter().zip(letters).zip(angles) {
        let (letter, angle) = (letter.as_str().unwrap(), angle.as_f64().unwrap());
        let wanted = match letter {
            "V" => 180.0,
            "M" => -180.0,
            "F" | "B" => 0.0,
            other => panic!("no letter {other} expected"),
        };
        assert_eq!(angle, wanted, "a {letter} edge has the fold angle {angle}");
        let (from, to) = (height(&edge[0]), height(&edge[1]));
        for (y, kind) in [(0.05, "V"), (0.2, "M"), (0.25, "F")] {
            if (from - y).abs() < 1e-9 && (to - y).abs() < 1e-9 {
                assert_eq!(letter, kind, "the crease along y = {y}");
            }
        }
        seen.push(letter);
    }
    for letter in ["B", "F", "M", "V"] {
        assert!(seen.contains(&letter), "no {letter} edge");
    }
}

/// The specification: a boundary edge ("B") has only one incident face.
/// So every "B" edge lies on the edge of the sheet; one inside the sheet
/// would mean two faces that meet there were not joined. Checked for every
/// preset and every program of the corpus that folds.
#[test]
fn boundary_edges_lie_on_the_edge_of_the_sheet() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut programs: Vec<(String, paper_fold::FoldProgram)> =
        paper_fold::Preset::ALL.iter().map(|preset| (preset.id().to_string(), preset.program())).collect();
    for entry in std::fs::read_dir(root.join("tests/corpus")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        if let Ok(program) = paper_fold::parse_program(&text) {
            programs.push((path.display().to_string(), program));
        }
    }
    let mut checked = 0;
    for (name, program) in programs {
        let Ok(packet) = paper_fold::fold(&program) else { continue };
        let size = program.paper.size;
        let file: Value = serde_json::from_str(&packet.to_fold_json()).unwrap();
        let vertices = file["vertices_coords"].as_array().unwrap();
        let point = |vertex: &Value| {
            let at = &vertices[vertex.as_u64().unwrap() as usize];
            DVec2::new(at[0].as_f64().unwrap(), at[1].as_f64().unwrap())
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let on_one_side = |a: DVec2, b: DVec2| {
            (near(a.x, 0.0) && near(b.x, 0.0))
                || (near(a.y, 0.0) && near(b.y, 0.0))
                || (near(a.x, size.width) && near(b.x, size.width))
                || (near(a.y, size.height) && near(b.y, size.height))
        };
        let edges = file["edges_vertices"].as_array().unwrap();
        for (edge, letter) in edges.iter().zip(file["edges_assignment"].as_array().unwrap()) {
            if letter == "B" {
                let (a, b) = (point(&edge[0]), point(&edge[1]));
                assert!(on_one_side(a, b), "{name}: a boundary edge from {a} to {b} inside the sheet");
            }
        }
        checked += 1;
    }
    assert!(checked > 40, "only {checked} programs folded");
}
