//! Tests that need the crate's internals: the flat-folding theorems as
//! oracles, property tests over random fold sequences, the dart preset, and
//! the tear rule, which whole flaps can never break. The fuzz test over
//! programs built from landmarks is in `tests/fuzz.rs`.

mod fuzz;
mod layering;
mod mirrored_aligned;
mod moves;
mod paper_through_paper;
mod spine;
mod squash;

use paper_geom::{Angle, DVec2, DVec3, LENGTH_EPS, Line2};
use proptest::prelude::*;

use crate::cut::settle;
use crate::joined::{lies_on, shared_edge};
use crate::piece::cut;
use crate::program::Motion;
use crate::{
    CreaseKind, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LineSpec, Packet, Paper, PlaneGeometry,
    Preset, ReverseWay, Shape, Step, fixtures, fold, fold_step, shape,
};

/// Checks Maekawa's and Kawasaki's theorems at every interior vertex of the
/// crease pattern. Returns the first vertex that fails, with the reason.
fn flat_foldability_violation(packet: &Packet) -> Option<String> {
    let paper = packet.paper();
    let interior = |p: DVec2| {
        let eps = 1e-7;
        p.x > eps && p.y > eps && p.x < paper.size.width - eps && p.y < paper.size.height - eps
    };
    let creases: Vec<_> = packet.creases().into_iter().filter(|c| c.kind != CreaseKind::Guide).collect();
    let mut vertices: Vec<DVec2> = Vec::new();
    for crease in &creases {
        for p in [crease.from, crease.to] {
            if interior(p) && !vertices.iter().any(|v| v.distance(p) < LENGTH_EPS) {
                vertices.push(p);
            }
        }
    }
    for vertex in vertices {
        let mut rays: Vec<(f64, CreaseKind)> = creases
            .iter()
            .filter_map(|c| {
                let other = if c.from.distance(vertex) < LENGTH_EPS {
                    c.to
                } else if c.to.distance(vertex) < LENGTH_EPS {
                    c.from
                } else {
                    return None;
                };
                let d = other - vertex;
                Some((d.y.atan2(d.x), c.kind))
            })
            .collect();
        let mountains = rays.iter().filter(|r| r.1 == CreaseKind::Mountain).count() as i64;
        let valleys = rays.len() as i64 - mountains;
        if (mountains - valleys).abs() != 2 {
            return Some(format!("Maekawa fails at {vertex}: {mountains} mountain, {valleys} valley"));
        }
        rays.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = rays.len();
        let sectors: Vec<f64> =
            (0..n).map(|i| (rays[(i + 1) % n].0 - rays[i].0).rem_euclid(std::f64::consts::TAU)).collect();
        let alternate: f64 = sectors.iter().step_by(2).sum();
        if (alternate - std::f64::consts::PI).abs() > 1e-6 {
            return Some(format!("Kawasaki fails at {vertex}: alternate angles sum to {alternate}"));
        }
    }
    None
}

/// Facets that share an edge on the sheet must meet along it in the packet:
/// the paper is neither torn nor stretched.
fn torn_crease(packet: &Packet) -> Option<(usize, usize)> {
    let facets = packet.facets();
    for a in 0..facets.len() {
        for b in a + 1..facets.len() {
            if let Some((p, q)) = shared_edge(&facets[a].outline, &facets[b].outline) {
                let (fa, fb) = (&facets[a].placement, &facets[b].placement);
                if fa.apply(p).distance(fb.apply(p)) > 1e-9 || fa.apply(q).distance(fb.apply(q)) > 1e-9 {
                    return Some((a, b));
                }
            }
        }
    }
    None
}

fn centre_of_mass(plane: &PlaneGeometry) -> DVec3 {
    let weighted: DVec3 = plane.panels().iter().map(|p| p.centroid() * plane.panel_mass(p)).sum();
    weighted / plane.mass()
}

/// A fold step drawn at random, relative to the packet it is applied to.
#[derive(Debug, Clone)]
struct Recipe {
    /// Where the line passes, as a fraction of the packet's bounding box.
    at: (f64, f64),
    angle: f64,
    /// `None` for a crease.
    motion: Option<Motion>,
    only_top_flap: bool,
}

fn recipe() -> impl Strategy<Value = Recipe> {
    let direction = || prop_oneof![Just(Direction::Valley), Just(Direction::Mountain)];
    let motion = prop_oneof![
        3 => Just(None),
        10 => direction().prop_map(|direction| Some(Motion::Fold(direction))),
        3 => direction().prop_map(|direction| Some(Motion::Tuck(direction))),
        4 => prop_oneof![Just(ReverseWay::Inside), Just(ReverseWay::Outside)].prop_map(|way| Some(Motion::Reverse(way))),
    ];
    (0.05..0.95_f64, 0.05..0.95_f64, 0.0..360.0_f64, motion, any::<bool>())
        .prop_map(|(x, y, angle, motion, only_top_flap)| Recipe { at: (x, y), angle, motion, only_top_flap })
}

impl Recipe {
    fn step(&self, packet: &Packet) -> Step {
        let corners = packet.facets().iter().flat_map(|f| f.packet_outline().vertices().to_vec());
        let (min, max) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let point = min + (max - min) * DVec2::new(self.at.0, self.at.1);
        let line = LineSpec::Free { point, direction: Angle::from_degrees(self.angle) };
        let flaps = if self.only_top_flap { FlapChoice::Only(vec![0]) } else { FlapChoice::All };
        match self.motion {
            None => Step::Crease(line),
            Some(motion) => motion.step(line, flaps),
        }
    }
}

/// Applies the recipes that are legal and skips the others. Returns the
/// program of legal steps and the packet after each of them.
fn legal_sequence(recipes: &[Recipe]) -> (FoldProgram, Vec<Packet>) {
    let paper = Paper::A4_80;
    let mut packets = vec![Packet::unfolded(paper).unwrap()];
    let mut steps = Vec::new();
    for recipe in recipes {
        let current = packets.last().expect("starts with the sheet");
        let step = recipe.step(current);
        if let Ok(next) = fold_step(current, &step) {
            steps.push(step);
            packets.push(next);
        }
    }
    (FoldProgram { paper, steps, shape: Shape::default(), mirror: crate::MirrorLine::default() }, packets)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn folding_keeps_the_paper_whole(recipes in prop::collection::vec(recipe(), 1..8)) {
        let (program, packets) = legal_sequence(&recipes);
        // Every packet: the area, no torn crease, Maekawa and Kawasaki, the
        // recorded crease, and the layer order, checked from the definition.
        for (step, packet) in packets.iter().enumerate().skip(1) {
            if let Err(why) = fuzz::check_packet(packet) {
                prop_assert!(false, "after step {}: {}", step - 1, why);
            }
        }
        let packet = packets.last().unwrap();
        let paper = packet.paper();

        let plane = shape(packet, &Shape::default()).expect("a flat packet always shapes");
        prop_assert!((plane.mass() - paper.mass()).abs() < 1e-12);

        // The last fold is never locked or blocked, so it always opens.
        let last_fold = program.steps.iter().rposition(|s| matches!(s, Step::Fold { .. }))
            .filter(|&fold| program.steps[fold + 1..].iter().all(|later| !later.is_fold()));
        if let Some(step) = last_fold {
            let open = Shape { hinges: vec![HingeAngle { step, angle: Angle::from_degrees(90.0) }], ..Shape::default() };
            let plane = shape(packet, &open).expect("the last fold opens");
            prop_assert!((plane.mass() - paper.mass()).abs() < 1e-12);
        }

        let text = ron::to_string(&program).expect("a program writes as text");
        prop_assert_eq!(crate::parse_program(&text).expect("the text reads back"), program.clone());

        let file: serde_json::Value = serde_json::from_str(&packet.to_fold_json()).expect("valid JSON");
        prop_assert_eq!(file["edges_vertices"].as_array().map(Vec::len), file["edges_assignment"].as_array().map(Vec::len));
    }
}

#[test]
fn the_dart_preset_matches_the_dart_fixture() {
    let program = Preset::ClassicDart.program();
    let packet = fold(&program).expect("the dart folds");
    assert_eq!(flat_foldability_violation(&packet), None);
    assert_eq!(torn_crease(&packet), None);

    let plane = shape(&packet, &program.shape).expect("the dart shapes");
    assert!((plane.mass() - plane.paper().mass()).abs() < 1e-12);
    let fixture = fixtures::dart();
    let offset = centre_of_mass(&plane).distance(centre_of_mass(&fixture));
    assert!(offset < 0.001, "the centres of mass are {offset} m apart");

    // Level wings and a vertical keel, as in the fixture. The preset also
    // bends the rear corners of its wings up by 6° for trim.
    let bent = 6f64.to_radians().cos() - 1e-5;
    for panel in plane.panels() {
        let n = panel.normal();
        assert!(n.y.abs() > bent || n.y.abs() < 1e-9, "a panel is tilted: normal {n}");
    }
    // Each wing is 53.5 mm wide at its widest point and starts on the face
    // of the keel. The keel is up to 16 layers thick at the nose, so the
    // span is wider by up to that stack.
    let sides = plane.panels().iter().flat_map(|p| p.outline()).map(|c| c.z);
    let (left, right) = sides.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let stack = 16.0 * plane.paper().thickness.metres();
    assert!((0.107..0.107 + stack).contains(&(right - left)), "span {}", right - left);
}

#[test]
fn a_partial_flap_would_tear() {
    // Fold a strip up along the bottom, then cut both layers with a line
    // across it and try to move only the strip's part on the left.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let strip = Step::Fold {
        line: LineSpec::Free { point: DVec2::new(0.0, 0.1), direction: Angle::from_degrees(180.0) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&sheet, &strip).unwrap();
    let line = Line2::new(DVec2::new(0.1, 0.0), DVec2::Y).unwrap();
    let pieces = cut(packet.facets(), &line);
    let strip_left =
        (0..pieces.len()).find(|&i| pieces[i].left && pieces[i].facet.moved_by == [0]).expect("the strip is cut");
    // The strip's left part is joined to the sheet's left part along the
    // strip's crease, which does not lie on the line.
    let sheet_left = (0..pieces.len()).find(|&i| pieces[i].left && i != strip_left).unwrap();
    let joint = shared_edge(&pieces[strip_left].facet.outline, &pieces[sheet_left].facet.outline).unwrap();
    assert!(!lies_on(&pieces[strip_left].facet, joint, &line));

    let parts = settle(packet.facets(), pieces, &[strip_left].into());
    let result = crate::step::move_parts(&packet, parts, &line, crate::program::Motion::Fold(Direction::Valley), None);
    assert!(matches!(result, Err(FoldError::WouldTear { .. })));
}

#[test]
fn edges_that_are_almost_parallel_fold_onto_each_other_exactly() {
    // Found by a fuzz run as a whole flap that "would tear". Two folds at a
    // tenth of a degree to the long side of a strip leave edges that are
    // almost parallel: their lines cross 15,000 km away.
    let free = |x: f64, y: f64, degrees: f64| LineSpec::Free {
        point: DVec2::new(x, y),
        direction: Angle::from_degrees(degrees),
    };
    let fold_along = |line: LineSpec, direction: Direction, flaps: FlapChoice| Step::Fold { line, direction, flaps };
    let corner = |x: f64, y: f64| crate::PaperPoint(DVec2::new(x, y));
    let paper = Paper { size: crate::SheetSize { width: 0.02, height: 0.05 }, ..Paper::A4_80 };
    let steps = [
        fold_along(free(0.02, 0.0, 90.05005422153036), Direction::Valley, FlapChoice::All),
        fold_along(free(0.019956319440376354, 0.05, -89.89989163334154), Direction::Mountain, FlapChoice::All),
        fold_along(
            LineSpec::EdgeOnto {
                moving: (corner(0.0, 0.05), corner(0.0, 0.0)),
                target: (corner(0.019956319440376354, 0.05), corner(0.019956319507049906, 0.0)),
            },
            Direction::Mountain,
            FlapChoice::All,
        ),
    ];
    let packet = steps.iter().fold(Packet::unfolded(paper).unwrap(), |packet, step| fold_step(&packet, step).unwrap());
    // The halves of the strip meet along their crease to a nanometre.
    assert_eq!(torn_crease(&packet), None);
    // So a fold of a whole flap across that crease tears nothing.
    let across = free(0.013037063414084803, 0.017195033762461575, 162.48811117529291);
    assert!(fold_step(&packet, &fold_along(across, Direction::Mountain, FlapChoice::Only(vec![0]))).is_ok());
}
