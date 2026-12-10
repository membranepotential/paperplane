//! Writes the numbers behind `docs/folding/model.md` and its figures as JSON.
//!
//! This file is not part of the build. It uses the public API of
//! `paper-fold` only. To run it, copy it into the examples of the crate:
//!
//! ```sh
//! mkdir -p crates/paper-fold/examples
//! cp docs/folding/figures/dump.rs crates/paper-fold/examples/model_dump.rs
//! cargo run -p paper-fold --example model_dump > docs/folding/figures/data.json
//! rm -r crates/paper-fold/examples
//! ```

use paper_fold::{
    Bend, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LineSpec, Location, Mark, MirrorLine, Packet,
    Paper, PaperPoint, PaperSide, PlaneGeometry, Preset, ReverseWay, Shape, ShapeError, SheetSize, Step, flaps, fold,
    fold_pair, fold_step, parse_program, partner, preview_step, shape, symmetry,
};
use paper_geom::{Angle, DVec2, DVec3, Grammage, Isometry2, Line2, Thickness};
use serde_json::{Value, json};

fn v2(p: DVec2) -> Value {
    json!([p.x, p.y])
}

fn v3(p: DVec3) -> Value {
    json!([p.x, p.y, p.z])
}

fn line(line: &Line2) -> Value {
    json!({ "point": v2(line.point()), "dir": v2(line.dir()) })
}

/// An isometry as `q = M p + t`: the columns of `M` and `t`.
fn iso(motion: &Isometry2) -> Value {
    json!({
        "col0": v2(motion.apply_dir(DVec2::X)),
        "col1": v2(motion.apply_dir(DVec2::Y)),
        "t": v2(motion.apply(DVec2::ZERO)),
        "mirrored": motion.is_mirrored(),
    })
}

fn mark(mark: &Mark) -> Value {
    match *mark {
        Mark::Point(p) => json!({ "point": v2(p) }),
        Mark::Segment(a, b) => json!({ "segment": [v2(a), v2(b)] }),
    }
}

fn location(at: &Location, packet: &Packet) -> Value {
    json!({
        "facet": at.facet,
        "on_sheet": mark(&at.on_sheet),
        "on_packet": at.on_packet(packet).as_ref().map(mark),
    })
}

fn packet(packet: &Packet) -> Value {
    let facets: Vec<Value> = packet
        .facets()
        .iter()
        .map(|facet| {
            json!({
                "outline": facet.outline.vertices().iter().map(|&v| v2(v)).collect::<Vec<_>>(),
                "on_packet": facet.packet_outline().vertices().iter().map(|&v| v2(v)).collect::<Vec<_>>(),
                "placement": iso(&facet.placement),
                "moved_by": facet.moved_by,
                "area": facet.outline.area(),
            })
        })
        .collect();
    let creases: Vec<Value> = packet
        .creases()
        .iter()
        .map(|crease| json!({ "from": v2(crease.from), "to": v2(crease.to), "kind": format!("{:?}", crease.kind) }))
        .collect();
    let landmarks: Vec<Value> = packet
        .landmarks()
        .iter()
        .map(|landmark| {
            json!({
                "point": v2(landmark.point.0),
                "on_packet": v2(landmark.on_packet),
                "kind": format!("{:?}", landmark.kind),
            })
        })
        .collect();
    let thickest = packet.thickest_place();
    json!({
        "facets": facets,
        "creases": creases,
        "landmarks": landmarks,
        "thickest": { "layers": thickest.layers, "at": v2(thickest.at) },
    })
}

fn plane(plane: &PlaneGeometry) -> Value {
    let panels: Vec<Value> = plane
        .panels()
        .iter()
        .map(|panel| {
            json!({
                "outline": panel.outline().iter().map(|&v| v3(v)).collect::<Vec<_>>(),
                "paper": panel.paper_points().iter().map(|&v| v2(v)).collect::<Vec<_>>(),
                "normal": v3(panel.normal()),
                "stack_rank": panel.stack_rank(),
                "front": panel.facing() == PaperSide::Front,
                "area": panel.area(),
                "centroid": v3(panel.centroid()),
            })
        })
        .collect();
    let centre: DVec3 =
        plane.panels().iter().map(|panel| panel.centroid() * plane.panel_mass(panel)).sum::<DVec3>() / plane.mass();
    json!({ "panels": panels, "mass": plane.mass(), "centre_of_mass": v3(centre) })
}

fn shaped(folded: &Packet, wanted: &Shape) -> Value {
    match shape(folded, wanted) {
        Ok(built) => plane(&built),
        Err(error) => json!({ "error": format!("{error:?}"), "message": error.to_string() }),
    }
}

/// The line of a construction, for a step that the engine refuses.
fn constructed(folded: &Packet, spec: &LineSpec) -> Option<Line2> {
    let at = |point: PaperPoint| folded.locate(point);
    match *spec {
        LineSpec::Through(a, b) => Line2::through(at(a)?, at(b)?),
        LineSpec::PointOnto { moving, target } => Line2::bisector(at(moving)?, at(target)?),
        LineSpec::Free { point, direction } => Line2::new(point, DVec2::from_angle(direction.radians())),
        LineSpec::EdgeOnto { .. } => None,
    }
}

/// Every step of a program: its line, its flaps, what moves, the packet after it.
fn steps(program: &FoldProgram) -> (Vec<Value>, Packet) {
    let mut folded = Packet::unfolded(program.paper).expect("the paper is in range");
    let mut out = Vec::new();
    for (index, step) in program.steps.iter().enumerate() {
        // `direction` is the direction of a fold or tuck, the way of a reverse fold.
        let (spec, kind, direction, choice) = match step {
            Step::Crease(spec) => (spec, "Crease", None, None),
            Step::Fold { line, direction, flaps } => (line, "Fold", Some(format!("{direction:?}")), Some(flaps)),
            Step::Tuck { line, direction, flaps } => (line, "Tuck", Some(format!("{direction:?}")), Some(flaps)),
            Step::Reverse { line, way, flaps } => (line, "Reverse", Some(format!("{way:?}")), Some(flaps)),
        };
        let offered = flaps(&folded, spec).expect("the line is defined");
        let preview = preview_step(&folded, step).expect("the step folds");
        out.push(json!({
            "index": index,
            "kind": kind,
            "direction": direction,
            "choice": choice.map(|choice| format!("{choice:?}")),
            "spec": format!("{spec:?}"),
            "constructed": line(&preview.line.constructed),
            "line": line(&preview.line.line),
            "snapped_to": preview.line.snapped_to.iter().map(|at| location(at, &folded)).collect::<Vec<_>>(),
            "flaps": offered.iter().map(|flap| flap.facets.clone()).collect::<Vec<_>>(),
            "moving": preview.moving.iter().map(|piece| json!({
                "facet": piece.facet,
                "outline": piece.outline.vertices().iter().map(|&v| v2(v)).collect::<Vec<_>>(),
                "from": iso(&piece.from),
                "to": iso(&piece.to),
            })).collect::<Vec<_>>(),
            "after": packet(&preview.after),
        }));
        folded = preview.after;
    }
    (out, folded)
}

fn dart() -> Value {
    let program = Preset::ClassicDart.program();
    let (steps, folded) = steps(&program);
    let opened = |degrees: f64| Shape {
        hinges: vec![6, 7].into_iter().map(|step| HingeAngle { step, angle: Angle::from_degrees(degrees) }).collect(),
        ..program.shape.clone()
    };
    let no_bends = |shape: Shape| Shape { bends: Vec::new(), ..shape };
    let found = symmetry(&program).expect("the dart folds");
    // The partner that the engine finds for steps 1 and 6.
    let partner_of = |step: usize| {
        let before = fold(&FoldProgram { steps: program.steps[..step].to_vec(), ..program.clone() }).expect("folds");
        match partner(&before, &MirrorLine::default(), &program.steps[step]) {
            Ok(partner) => format!("{partner:?}"),
            Err(none) => format!("NoPartner::{none:?}"),
        }
    };
    let file: Value = serde_json::from_str(&folded.to_fold_json()).expect("the FOLD file is JSON");
    let count = |key: &str| file[key].as_array().map_or(0, Vec::len);
    let fold_file = json!({
        "file_spec": file["file_spec"],
        "frame_unit": file["frame_unit"],
        "vertices": count("vertices_coords"),
        "edges": count("edges_vertices"),
        "faces": count("faces_vertices"),
        "edges_assignment": file["edges_assignment"],
        "edges_foldAngle": file["edges_foldAngle"],
    });
    let text = ron::to_string(&program).expect("the program writes as text");
    let round_trip = parse_program(&text).as_ref() == Ok(&program);
    json!({
        "paper": {
            "width": program.paper.size.width,
            "height": program.paper.size.height,
            "thickness": program.paper.thickness.metres(),
            "mass": program.paper.mass(),
        },
        "steps": steps,
        "packet": packet(&folded),
        "fold_file": fold_file,
        "shapes": {
            "flat": shaped(&folded, &Shape { orientation: program.shape.orientation, ..Shape::default() }),
            "preset": shaped(&folded, &program.shape),
            "level_no_bends": shaped(&folded, &no_bends(opened(90.0))),
            "dihedral_70": shaped(&folded, &opened(70.0)),
            "open_45": shaped(&folded, &no_bends(opened(45.0))),
            "corner_opened": shaped(&folded, &Shape {
                hinges: vec![HingeAngle { step: 1, angle: Angle::from_degrees(90.0) }],
                ..program.shape.clone()
            }),
        },
        "symmetry": {
            "pairs": found.pairs,
            "bend_pairs": found.bend_pairs,
            "symmetric": found.is_symmetric(),
        },
        "partners": { "1": partner_of(1), "3": partner_of(3), "5": partner_of(5), "6": partner_of(6) },
        "ron_round_trip": round_trip,
    })
}

/// A program of the corpus, folded as far as it goes, with the refusal.
fn refusal(file: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus").join(file);
    let text = std::fs::read_to_string(path).expect("the corpus file is readable");
    let program = parse_program(&text).expect("the corpus file parses");
    let mut folded = Packet::unfolded(program.paper).expect("the paper is in range");
    for (index, step) in program.steps.iter().enumerate() {
        match preview_step(&folded, step) {
            Ok(preview) => folded = preview.after,
            Err(error) => {
                let spec = step.line();
                let at = match &error {
                    FoldError::Sliver { at, .. } | FoldError::WouldTear { at, .. } => Some(location(at, &folded)),
                    FoldError::Blocked { at, .. } | FoldError::TooThick { at, .. } => Some(location(at, &folded)),
                    FoldError::PassesThrough { at, .. } | FoldError::NoSpine { at } => Some(location(at, &folded)),
                    _ => None,
                };
                let instead = match &error {
                    FoldError::Sliver { instead: Some(instead), .. } => Some(line(instead)),
                    _ => None,
                };
                return json!({
                    "paper": { "width": program.paper.size.width, "height": program.paper.size.height,
                        "thickness": program.paper.thickness.metres() },
                    "step": index,
                    "error": format!("{error:?}"),
                    "message": error.to_string(),
                    "at": at,
                    "instead": instead,
                    "constructed": constructed(&folded, spec).as_ref().map(line),
                    "flaps": flaps(&folded, spec).ok().map(|f| f.iter().map(|f| f.facets.clone()).collect::<Vec<_>>()),
                    "before": packet(&folded),
                });
            }
        }
    }
    let error = shape(&folded, &program.shape).err();
    let at = match &error {
        Some(ShapeError::Collides { at, .. } | ShapeError::BendCollides { at, .. }) => Some(location(at, &folded)),
        _ => None,
    };
    json!({
        "paper": { "width": program.paper.size.width, "height": program.paper.size.height,
            "thickness": program.paper.thickness.metres() },
        "error": error.as_ref().map(|error| format!("{error:?}")),
        "message": error.as_ref().map(ToString::to_string),
        "at": at,
        "before": packet(&folded),
    })
}

/// A sheet of thick card, so that sections through the layers can be drawn
/// to scale: 5 mm is the thickest paper that the engine accepts.
fn card() -> Paper {
    Paper {
        size: SheetSize { width: 0.2, height: 0.1 },
        grammage: Grammage::from_gsm(2000.0),
        thickness: Thickness::from_mm(5.0),
    }
}

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn fold_along(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

/// One fold of the card, opened to several angles, valley and mountain.
fn hinge_sections() -> Value {
    let mut out = serde_json::Map::new();
    for (name, direction) in [("valley", Direction::Valley), ("mountain", Direction::Mountain)] {
        // The paper left of a line directed toward -y is the part with
        // x > 0.12: a flap 80 mm wide.
        let step = fold_along(free(0.12, 0.0, -90.0), direction);
        let folded = fold_step(&Packet::unfolded(card()).expect("card"), &step).expect("the card folds");
        let axis = Shape {
            orientation: paper_fold::Orientation { axis: free(0.0, 0.05, 90.0), up: paper_fold::Up::TowardViewer },
            ..Shape::default()
        };
        let mut angles = serde_json::Map::new();
        for degrees in [180.0, 150.0, 120.0, 90.0, 60.0, 30.0, 0.0] {
            let wanted =
                Shape { hinges: vec![HingeAngle { step: 0, angle: Angle::from_degrees(degrees) }], ..axis.clone() };
            angles.insert(format!("{degrees}"), shaped(&folded, &wanted));
        }
        out.insert(name.to_string(), json!({ "packet": packet(&folded), "angles": angles }));
    }
    Value::Object(out)
}

/// A stack of card: three folds, for the picture of the layer heights, and
/// the same with a hinge opened.
fn stack() -> Value {
    let paper = Paper { size: SheetSize { width: 0.4, height: 0.1 }, ..card() };
    let program = FoldProgram {
        paper,
        steps: vec![
            // 0: the right 150 mm over, onto the sheet.
            fold_along(free(0.25, 0.0, -90.0), Direction::Valley),
            // 1: the left 40 mm over, onto the sheet, beside the first flap.
            fold_along(free(0.04, 0.0, 90.0), Direction::Valley),
            // 2: the end of the first flap back, 50 mm. Flap 0 is the sheet
            // with the small flap, which lies on top; flap 1 is that end.
            Step::Fold { line: free(0.15, 0.0, 90.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![1]) },
        ],
        shape: Shape {
            orientation: paper_fold::Orientation { axis: free(0.0, 0.05, 90.0), up: paper_fold::Up::TowardViewer },
            ..Shape::default()
        },
        mirror: MirrorLine::default(),
    };
    let (steps, folded) = steps(&program);
    let hinge = |step: usize, degrees: f64| HingeAngle { step, angle: Angle::from_degrees(degrees) };
    let open = |hinges: Vec<HingeAngle>| shaped(&folded, &Shape { hinges, ..program.shape.clone() });
    json!({
        "paper": { "width": paper.size.width, "height": paper.size.height, "thickness": paper.thickness.metres() },
        "steps": steps,
        "packet": packet(&folded),
        "flat": open(vec![]),
        "outer_60": open(vec![hinge(0, 60.0)]),
        "inner_90": open(vec![hinge(2, 90.0)]),
        "both": open(vec![hinge(0, 60.0), hinge(2, 90.0)]),
    })
}

/// A bend at the rear edge of the card.
fn bend() -> Value {
    let paper = card();
    let folded = Packet::unfolded(paper).expect("card");
    let bent = |degrees: f64, direction: Direction| {
        let bend = Bend {
            line: free(0.14, 0.0, -90.0),
            direction,
            angle: Angle::from_degrees(degrees),
            flaps: FlapChoice::All,
        };
        let orientation = paper_fold::Orientation { axis: free(0.0, 0.05, 90.0), up: paper_fold::Up::TowardViewer };
        shaped(&folded, &Shape { hinges: Vec::new(), bends: vec![bend], orientation })
    };
    json!({
        "paper": { "width": paper.size.width, "height": paper.size.height, "thickness": paper.thickness.metres() },
        "valley_20": bent(20.0, Direction::Valley),
        "mountain_20": bent(20.0, Direction::Mountain),
    })
}

/// A pair of folds on an open sheet and on a sheet folded in half.
fn pairs() -> Value {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let sheet = Packet::unfolded(Paper::A4_80).expect("A4");
    let corner =
        fold_along(LineSpec::PointOnto { moving: at(0.0, 0.297), target: at(0.105, 0.192) }, Direction::Valley);
    let open = fold_pair(&sheet, &MirrorLine::default(), &corner).expect("the pair folds");
    let half = fold_step(&sheet, &fold_along(LineSpec::Through(at(0.105, 0.0), at(0.105, 0.297)), Direction::Valley))
        .expect("folds in half");
    let wing = Step::Fold {
        // Directed toward the bottom of the sheet, so that the wing, not the
        // centre fold, lies on its left.
        line: LineSpec::Through(at(0.07, 0.297), at(0.07, 0.0)),
        direction: Direction::Valley,
        flaps: FlapChoice::Only(vec![0]),
    };
    let closed = fold_pair(&half, &MirrorLine::default(), &wing).expect("the pair folds");
    let alone = fold_pair(&sheet, &MirrorLine::default(), &fold_along(free(0.0, 0.2, 0.0), Direction::Valley))
        .expect("folds alone");
    json!({
        "open": { "first": format!("{corner:?}"), "partner": format!("{:?}", open.partner), "after": packet(&open.after) },
        "closed": {
            "before": packet(&half),
            "first": format!("{wing:?}"),
            "partner": format!("{:?}", closed.partner),
            "after_first": packet(&fold_step(&half, &wing).expect("folds")),
            "after": packet(&closed.after),
        },
        "alone": { "partner": format!("{:?}", alone.partner) },
    })
}

/// The error of a step that the engine refuses, with the place it names.
fn refused(before: &Packet, step: &Step) -> Value {
    let Err(error) = fold_step(before, step) else { return json!({ "error": null }) };
    let at = match &error {
        FoldError::Sliver { at, .. } | FoldError::WouldTear { at, .. } | FoldError::Blocked { at, .. } => Some(at),
        FoldError::TooThick { at, .. } | FoldError::PassesThrough { at, .. } | FoldError::NoSpine { at } => Some(at),
        _ => None,
    };
    json!({ "error": format!("{error:?}"), "message": error.to_string(), "at": at.map(|at| location(at, before)) })
}

/// How far the facet that holds the paper point `tip` turned its paper
/// direction +y, in degrees: for a reverse fold, the turn of its spine.
fn tip_turn(after: &Packet, tip: DVec2) -> Option<f64> {
    let facet = after.facets().iter().find(|facet| facet.outline.contains(tip))?;
    Some(facet.placement.apply_dir(DVec2::Y).angle_to(DVec2::Y).abs().to_degrees())
}

/// Tucks and reverse folds (D43, D44) on A4, as the tests of
/// `src/tests/moves.rs` fold them.
fn moves() -> Value {
    let a4 = || Packet::unfolded(Paper::A4_80).expect("A4");
    let after = |packet: &Packet, step: &Step| fold_step(packet, step).expect("the move folds");
    let width = 0.21;
    // Tucks. The top of the sheet folded down along y = 0.2 is the roof of
    // a pocket that opens downwards; the bottom 8 cm go into it.
    let roof = after(&a4(), &fold_along(free(0.0, 0.2, 0.0), Direction::Valley));
    let bottom = free(0.0, 0.08, 180.0);
    let tuck = Step::Tuck { line: bottom, direction: Direction::Valley, flaps: FlapChoice::All };
    let same_fold = fold_along(bottom, Direction::Valley);
    // The line y = 0.12 cuts the roof too: flap 1 is the sheet below it.
    let deep = free(0.0, 0.12, 180.0);
    let deep_tuck = Step::Tuck { line: deep, direction: Direction::Valley, flaps: FlapChoice::Only(vec![1]) };
    let deep_fold = Step::Fold { line: deep, direction: Direction::Valley, flaps: FlapChoice::Only(vec![1]) };
    let behind = after(&a4(), &fold_along(free(0.0, 0.2, 0.0), Direction::Mountain));
    let mountain_tuck = Step::Tuck { line: bottom, direction: Direction::Mountain, flaps: FlapChoice::All };

    // Reverse folds. The sheet folded in half along its long centre line;
    // the spine meets the fold line at V. The tip side of the line makes
    // the angle theta with the spine above V.
    let half = after(&a4(), &fold_along(free(width / 2.0, 0.0, 270.0), Direction::Valley));
    let v = DVec2::new(width / 2.0, 0.2);
    let reverse = |theta: f64, way: ReverseWay| Step::Reverse {
        line: free(v.x, v.y, 270.0 + theta),
        way,
        flaps: FlapChoice::All,
    };
    let tip = DVec2::new(0.104, 0.296);
    let turns: Vec<Value> = [
        (20.0, ReverseWay::Inside),
        (45.0, ReverseWay::Inside),
        (60.0, ReverseWay::Inside),
        (90.0, ReverseWay::Inside),
        (90.0, ReverseWay::Outside),
        (120.0, ReverseWay::Outside),
        (135.0, ReverseWay::Outside),
        (160.0, ReverseWay::Outside),
    ]
    .into_iter()
    .map(|(theta, way)| {
        json!({ "theta": theta, "way": format!("{way:?}"), "turn": tip_turn(&after(&half, &reverse(theta, way)), tip) })
    })
    .collect();

    // A fin: the reverse fold at 30°, shaped flat, and its hinges refused.
    let fin_program = FoldProgram {
        paper: Paper::A4_80,
        steps: vec![fold_along(free(width / 2.0, 0.0, 270.0), Direction::Valley), reverse(30.0, ReverseWay::Inside)],
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let fin = fold(&fin_program).expect("the fin folds");
    let open =
        |step: usize| Shape { hinges: vec![HingeAngle { step, angle: Angle::from_degrees(90.0) }], ..Shape::default() };
    let refusal_of = |wanted: &Shape| shape(&fin, wanted).err().map(|error| format!("{error:?}"));
    let flat = shape(&fin, &Shape::default()).expect("the fin shapes");
    let point = |x: f64, y: f64| {
        let mut found = flat.panels().iter().flat_map(|panel| panel.paper_points().iter().zip(panel.outline()));
        found.find(|(paper, _)| paper.distance(DVec2::new(x, y)) < 1e-9).map(|(_, &at)| at).expect("a corner")
    };
    let (foot, meet, top) = (point(v.x, 0.0), point(v.x, v.y), point(v.x, 0.297));
    let fin_angle = (top - meet).angle_between(meet - foot).to_degrees();

    // Two spines: the sheet folded in half twice, the corner where both end.
    let quarters = after(&half, &fold_along(free(0.0, 0.15, 180.0), Direction::Valley));
    let corner = Step::Reverse { line: free(0.08, 0.15, 45.0), way: ReverseWay::Inside, flaps: FlapChoice::All };
    let strips = Step::Reverse { line: free(0.05, 0.0, 90.0), way: ReverseWay::Inside, flaps: FlapChoice::All };
    let line_of = |packet: &Packet, step: &Step| line(&preview_step(packet, step).expect("folds").line.line);

    json!({
        "tuck": {
            "roof": packet(&roof),
            "line": line_of(&roof, &tuck),
            "tucked": packet(&after(&roof, &tuck)),
            "folded": packet(&after(&roof, &same_fold)),
            "deep_fold": refused(&roof, &deep_fold),
            "deep_tuck": refused(&roof, &deep_tuck),
            "behind": packet(&behind),
            "mountain_tucked": packet(&after(&behind, &mountain_tuck)),
        },
        "reverse": {
            "half": packet(&half),
            "v": v2(v),
            "inside_45": packet(&after(&half, &reverse(45.0, ReverseWay::Inside))),
            "inside_45_line": line_of(&half, &reverse(45.0, ReverseWay::Inside)),
            "outside_135": packet(&after(&half, &reverse(135.0, ReverseWay::Outside))),
            "outside_135_line": line_of(&half, &reverse(135.0, ReverseWay::Outside)),
            "fold_45": packet(&after(&half, &fold_along(free(v.x, v.y, 315.0), Direction::Valley))),
            "inside_135": refused(&half, &reverse(135.0, ReverseWay::Inside)),
            "outside_45": refused(&half, &reverse(45.0, ReverseWay::Outside)),
            "turns": turns,
            "quarters": packet(&quarters),
            "no_spine": {
                "one_layer": refused(&a4(), &reverse(45.0, ReverseWay::Inside)),
                "beside_the_spine": refused(&half, &strips),
                "two_spines": refused(&quarters, &corner),
            },
        },
        "fin": {
            "packet": packet(&fin),
            "open_reverse": refusal_of(&open(1)),
            "open_spine": refusal_of(&open(0)),
            "fin_angle": fin_angle,
            "foot": v3(foot),
            "meet": v3(meet),
            "top": v3(top),
        },
    })
}

/// Fold'N Fly's Zip Dart from the corpus, the worked example of tucks and
/// reverse folds.
fn zip_dart() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/zip_dart.ron");
    let program = parse_program(&std::fs::read_to_string(path).expect("readable")).expect("parses");
    let (steps, folded) = steps(&program);
    let built = shape(&folded, &program.shape).expect("the Zip Dart shapes");
    let found = symmetry(&program).expect("the Zip Dart folds");
    let partner_of = |step: usize| {
        let before = fold(&FoldProgram { steps: program.steps[..step].to_vec(), ..program.clone() }).expect("folds");
        match partner(&before, &program.mirror, &program.steps[step]) {
            Ok(partner) => format!("{partner:?}"),
            Err(none) => format!("NoPartner::{none:?}"),
        }
    };
    let xs: Vec<f64> = built.panels().iter().flat_map(|panel| panel.outline().iter().map(|c| c.x)).collect();
    let (tail, nose) = xs.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    let centre: f64 =
        built.panels().iter().map(|panel| panel.centroid().x * panel.area()).sum::<f64>() / program.paper.size.area();
    let opened_reverse =
        Shape { hinges: vec![HingeAngle { step: 3, angle: Angle::from_degrees(90.0) }], ..program.shape.clone() };
    let text = ron::to_string(&program).expect("the program writes as text");
    json!({
        "paper": { "width": program.paper.size.width, "height": program.paper.size.height,
            "thickness": program.paper.thickness.metres() },
        "steps": steps,
        "packet": packet(&folded),
        "plane": plane(&built),
        "facets": folded.facets().len(),
        "panels": built.panels().len(),
        "folds": program.steps.iter().filter(|step| step.is_fold()).count(),
        "centre_of_mass_from_nose": (nose - centre) / (nose - tail),
        "length": nose - tail,
        "symmetry": { "pairs": found.pairs, "bend_pairs": found.bend_pairs, "symmetric": found.is_symmetric() },
        "partners": { "3": partner_of(3), "5": partner_of(5), "7": partner_of(7), "10": partner_of(10) },
        "open_reverse": shape(&folded, &opened_reverse).err().map(|error| format!("{error:?}")),
        "ron_round_trip": parse_program(&text).as_ref() == Ok(&program),
    })
}

/// Every preset in short: sizes, pairs, the lines that were moved onto
/// corners, and the crease pattern.
fn presets() -> Value {
    let mut out = serde_json::Map::new();
    for preset in Preset::ALL {
        let program = preset.program();
        let mut folded = Packet::unfolded(program.paper).expect("the paper is in range");
        let mut moved_lines = Vec::new();
        let mut moved_points = Vec::new();
        for (index, step) in program.steps.iter().enumerate() {
            let preview = preview_step(&folded, step).expect("a preset folds");
            // A point of a construction within 0.01 mm of a corner means the
            // corner: the line of the engine then differs from the line
            // through the points as they are written in the file.
            let spec = step.line();
            if let Some(as_written) = constructed(&folded, spec) {
                let corners = folded.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
                let asked = preview.line.constructed;
                let off = corners
                    .map(|corner| asked.reflect(corner).distance(as_written.reflect(corner)) / 2.0)
                    .fold(0.0, f64::max);
                if off > 1e-9 {
                    moved_points.push(json!({ "step": index, "off": off, "spec": format!("{spec:?}") }));
                }
            }
            if preview.line.is_snapped() {
                // How far the fold along the line used puts a corner of the
                // packet from where the constructed line puts it, halved.
                let corners = folded.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
                let (asked, used) = (preview.line.constructed, preview.line.line);
                let strays = corners
                    .map(|corner| asked.reflect(corner).distance(used.reflect(corner)) / 2.0)
                    .fold(0.0, f64::max);
                moved_lines.push(json!({
                    "step": index,
                    "strays": strays,
                    "constructed": line(&asked),
                    "line": line(&used),
                    "onto": preview.line.snapped_to.iter().map(|at| location(at, &folded)).collect::<Vec<_>>(),
                }));
            }
            folded = preview.after;
        }
        let built = shape(&folded, &program.shape).expect("a preset shapes");
        let found = symmetry(&program).expect("a preset folds");
        let thickest = folded.thickest_place();
        let folds = program.steps.iter().filter(|step| step.is_fold()).count();
        let xs: Vec<f64> = built.panels().iter().flat_map(|panel| panel.outline().iter().map(|c| c.x)).collect();
        let (tail, nose) = xs.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        let centre: f64 = built.panels().iter().map(|panel| panel.centroid().x * panel.area()).sum::<f64>()
            / program.paper.size.area();
        out.insert(
            preset.id().to_string(),
            json!({
                "name": preset.name(),
                "paper": { "width": program.paper.size.width, "height": program.paper.size.height,
                    "thickness": program.paper.thickness.metres(), "gsm": program.paper.grammage.gsm() },
                "steps": program.steps.len(),
                "folds": folds,
                "facets": folded.facets().len(),
                "panels": built.panels().len(),
                "landmarks": folded.landmarks().len(),
                "thickest_layers": thickest.layers,
                "highest_rank": built.panels().iter().map(|panel| panel.stack_rank()).max(),
                "pairs": found.pairs,
                "bend_pairs": found.bend_pairs,
                "symmetric": found.is_symmetric(),
                "hinges": program.shape.hinges.iter().map(|h| json!([h.step, h.angle.degrees()])).collect::<Vec<_>>(),
                "bends": program.shape.bends.iter().map(|b| b.angle.degrees()).collect::<Vec<_>>(),
                "centre_of_mass_from_nose": (nose - centre) / (nose - tail),
                "mass": built.mass(),
                "sheet_mass": program.paper.mass(),
                "moved_lines": moved_lines,
                "moved_points": moved_points,
                "creases": folded.creases().iter().map(|crease| json!({
                    "from": v2(crease.from), "to": v2(crease.to), "kind": format!("{:?}", crease.kind),
                })).collect::<Vec<_>>(),
            }),
        );
    }
    Value::Object(out)
}

fn main() {
    let refusals: serde_json::Map<String, Value> = [
        "refuse_line_misses_paper.ron",
        "refuse_sliver.ron",
        "refuse_snap_turns_line.ron",
        "refuse_blocked.ron",
        "refuse_too_thick.ron",
        "refuse_no_such_flap.ron",
        "refuse_hinge_locked.ron",
        "refuse_shape_collides.ron",
        "refuse_bend_crosses_hinge.ron",
    ]
    .into_iter()
    .map(|file| (file.trim_end_matches(".ron").to_string(), refusal(file)))
    .collect();
    let all = json!({
        "dart": dart(),
        "refusals": refusals,
        "hinge": hinge_sections(),
        "stack": stack(),
        "bend": bend(),
        "pairs": pairs(),
        "presets": presets(),
        "moves": moves(),
        "zip_dart": zip_dart(),
    });
    // One line per entry of the first two levels: short enough to store,
    // and a change of one example changes few lines.
    let Value::Object(all) = all else { unreachable!("the dump is an object") };
    let entries: Vec<String> = all
        .iter()
        .map(|(key, value)| match value {
            Value::Object(inner) => {
                let lines: Vec<String> = inner.iter().map(|(name, item)| format!("    {name:?}: {item}")).collect();
                format!("  {key:?}: {{\n{}\n  }}", lines.join(",\n"))
            }
            other => format!("  {key:?}: {other}"),
        })
        .collect();
    println!("{{\n{}\n}}", entries.join(",\n"));
}
