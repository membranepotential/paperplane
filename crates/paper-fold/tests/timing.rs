//! Panel counts and running times for random programs with many layers.
//!
//! The first shaping stage cut every facet wherever the pile under it
//! changed, which gave hundreds of panels per facet and took most of a
//! minute for a long program. These tests fail if that comes back.

use std::time::{Duration, Instant};

use paper_fold::{Direction, FlapChoice, LineSpec, Packet, Paper, Preset, Shape, Step, fold, fold_step, shape};
use paper_geom::{Angle, DVec2};

/// A small random number generator, so that the programs are the same on
/// every run and every machine.
struct Lcg(u64);

impl Lcg {
    /// The next number between 0 and 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

/// Folds free lines through the packet until `steps` of them were legal.
fn random_packet(seed: u64, steps: usize) -> (Vec<Step>, Packet) {
    let mut rng = Lcg(seed);
    let mut packet = Packet::unfolded(Paper::A4_80).unwrap();
    let mut done = Vec::new();
    let mut tries = 0;
    while done.len() < steps && tries < steps * 20 {
        tries += 1;
        let corners = packet.facets().iter().flat_map(|f| f.packet_outline().vertices().to_vec());
        let (min, max) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let point = min + (max - min) * DVec2::new(0.05 + 0.9 * rng.next(), 0.05 + 0.9 * rng.next());
        let line = LineSpec::Free { point, direction: Angle::from_degrees(360.0 * rng.next()) };
        let direction = if rng.next() < 0.5 { Direction::Valley } else { Direction::Mountain };
        let flaps = if rng.next() < 0.3 { FlapChoice::Only(vec![0]) } else { FlapChoice::All };
        let step = Step::Fold { line, direction, flaps };
        if let Ok(next) = fold_step(&packet, &step) {
            packet = next;
            done.push(step);
        }
    }
    (done, packet)
}

#[test]
fn every_facet_is_one_panel() {
    for (seed, steps) in [(1, 6), (2, 6), (3, 8), (4, 8), (5, 10), (6, 10), (7, 12), (8, 12)] {
        let (_, packet) = random_packet(seed, steps);
        let plane = shape(&packet, &Shape::default()).unwrap();
        assert_eq!(plane.panels().len(), packet.facets().len(), "seed {seed}");
    }
    // The dart has 16 facets. Each of its two bends cuts one facet in two.
    let dart = Preset::ClassicDart.program();
    let packet = fold(&dart).unwrap();
    let plane = shape(&packet, &dart.shape).unwrap();
    assert_eq!(packet.facets().len(), 16);
    assert_eq!(plane.panels().len(), packet.facets().len() + dart.shape.bends.len());
}

/// The sheet with `lines` creases along each side: a grid of
/// `(lines + 1)²` faces.
fn creased_grid(lines: usize) -> Packet {
    let (size, at) = (Paper::A4_80.size, |i: usize| i as f64 / (lines + 1) as f64);
    let upright = (1..=lines)
        .map(|i| LineSpec::Free { point: DVec2::new(size.width * at(i), 0.0), direction: Angle::from_degrees(90.0) });
    let level = (1..=lines)
        .map(|i| LineSpec::Free { point: DVec2::new(0.0, size.height * at(i)), direction: Angle::from_degrees(0.0) });
    upright
        .chain(level)
        .fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, line| fold_step(&packet, &Step::Crease(line)).unwrap())
}

/// The crease pattern is built anew for every query, so its cost must grow
/// about in step with its size. The first version compared every corner
/// with every other one: this grid took 1.3 s in a release build and far
/// over a minute in a test build. It now takes 40 ms and about a second.
#[test]
fn the_crease_pattern_of_a_fine_grid_is_found_fast() {
    let packet = creased_grid(80);
    let start = Instant::now();
    let landmarks = packet.landmarks();
    let creases = packet.creases();
    let taken = start.elapsed();
    println!("grid of 80 by 80 creases: {} landmarks and {} creases in {taken:?}", landmarks.len(), creases.len());
    // The corners, ends and crossings, and the middle of every piece of a
    // line between two of them.
    assert_eq!(landmarks.len(), 82 * 82 + 2 * 81 * 82);
    // Each of the 2 × 80 lines is cut into 81 pieces.
    assert_eq!(creases.len(), 2 * 80 * 81);
    assert!(taken < Duration::from_secs(20), "the crease pattern took {taken:?}");
}

/// Prints the numbers of the table of whole programs, folded and shaped,
/// in `docs/folding/model.md`. Run it in a
/// release build for times that mean something:
/// `cargo test -p paper-fold --release --test timing -- --ignored --nocapture`.
#[test]
#[ignore = "takes over a minute in a test build"]
fn long_programs_fold_and_shape_fast() {
    let dart = Preset::ClassicDart.program();
    let packet = fold(&dart).unwrap();
    let start = Instant::now();
    for _ in 0..100 {
        fold(&dart).unwrap();
    }
    println!("dart: fold of {} steps in {:?}", dart.steps.len(), start.elapsed() / 100);
    let start = Instant::now();
    for _ in 0..100 {
        shape(&packet, &dart.shape).unwrap();
    }
    println!("dart: {} facets, shape in {:?}", packet.facets().len(), start.elapsed() / 100);

    for seed in [9, 10, 11] {
        let (steps, packet) = random_packet(seed, 30);
        let start = Instant::now();
        let again =
            steps.iter().try_fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| fold_step(&packet, step));
        let folding = start.elapsed();
        assert_eq!(again.as_ref(), Ok(&packet));
        let start = Instant::now();
        let plane = shape(&packet, &Shape::default()).unwrap();
        let shaping = start.elapsed();
        let (facets, panels) = (packet.facets().len(), plane.panels().len());
        println!(
            "seed {seed}: {} steps, {facets} facets, {panels} panels, fold {folding:?}, shape {shaping:?}",
            steps.len()
        );
        assert_eq!(panels, facets);
        // A release build needs some tens of milliseconds, a test build
        // about ten times as long.
        assert!(shaping < Duration::from_secs(1), "seed {seed}: shaping took {shaping:?}");
    }
}
