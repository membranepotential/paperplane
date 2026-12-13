//! Prints every answer of the fold engine for a fixed set of programs, so that
//! a refactoring can prove it changed no result: dump before, dump after,
//! compare the two files byte for byte.
//!
//! The programs are every preset, corpus and fuzz-finding program of this
//! crate and a set of random programs, built like the fuzz test builds them.
//! For each, every public query is printed with `{:?}`, which writes floats
//! exactly: the line of each step, its flaps, partner and preview, the
//! landmarks, creases and layers of the packet, its FOLD file, the shape at
//! several hinge angles, the partner of each bend, and the symmetry. The
//! squash fold (`squash`) is tried at the line of every fold step and on
//! every reverse fold followed by a fold, as a stored squash is written.
//!
//! ```text
//! cargo run --release -p paper-fold --example engine_dump -- <out-file> [random programs, default 400]
//! ```
//!
//! With 400 random programs the file is about 95 MB and takes about two minutes.

use std::error::Error;
use std::fmt::Debug;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use paper_fold::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineSpec, MirrorLine, Packet, Paper, PaperPoint, ReverseWay,
    Shape, SheetSize, Step, ViewFrom, flaps, fold, fold_pair, parse_program, partner, partner_bend, preview_step,
    resolve_line, shape, squash, symmetry,
};
use paper_geom::{Angle, DVec2, Grammage, Thickness};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Out(BufWriter<File>);

impl Out {
    fn put(&mut self, label: &str, value: impl Debug) -> Result<()> {
        writeln!(self.0, "{label}: {value:?}")?;
        Ok(())
    }
}

fn dump_steps(out: &mut Out, program: &FoldProgram, extra: &[Step]) -> Result<Packet> {
    let mut packet = Packet::unfolded(program.paper)?;
    let all: Vec<&Step> = program.steps.iter().chain(extra).collect();
    for (i, step) in all.iter().copied().enumerate() {
        out.put(&format!("step {i} resolve"), resolve_line(&packet, step.line()))?;
        out.put(&format!("step {i} flaps"), flaps(&packet, step.line()))?;
        out.put(&format!("step {i} partner"), partner(&packet, &program.mirror, step))?;
        out.put(&format!("step {i} pair"), fold_pair(&packet, &program.mirror, step))?;
        dump_squashes(out, i, &packet, step, all.get(i + 1))?;
        let preview = preview_step(&packet, step);
        out.put(&format!("step {i} preview"), &preview)?;
        if let Ok(preview) = preview
            && i < program.steps.len()
        {
            packet = preview.after;
        }
    }
    Ok(packet)
}

/// The squashes that `squash` folds on the packet before `step`: at the line
/// of every fold, and where a reverse fold is followed by a fold, the squash
/// whose two steps they may be (the hinge and direction of the fold, the
/// spine of the reverse fold).
fn dump_squashes(out: &mut Out, i: usize, packet: &Packet, step: &Step, next: Option<&&Step>) -> Result<()> {
    if let Step::Fold { line, direction, flaps: chosen } = step {
        out.put(&format!("step {i} squash at the fold"), squash(packet, line, chosen, *direction, None))?;
    }
    if let (Step::Reverse { spine, .. }, Some(Step::Fold { line, direction, .. })) = (step, next) {
        out.put(
            &format!("step {i} squash of reverse and fold"),
            squash(packet, line, &FlapChoice::All, *direction, *spine),
        )?;
        out.put(
            &format!("step {i} squash of reverse and fold, no spine"),
            squash(packet, line, &FlapChoice::All, *direction, None),
        )?;
    }
    Ok(())
}

/// The rectangle of the packet on the table.
fn packet_bounds(packet: &Packet) -> (DVec2, DVec2) {
    let corners = packet.facets().iter().flat_map(|f| f.packet_outline().vertices().to_vec());
    corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn dump_packet(out: &mut Out, packet: &Packet) -> Result<()> {
    out.put("landmarks", packet.landmarks())?;
    out.put("creases", packet.creases())?;
    out.put("thickest", packet.thickest_place())?;
    out.put("fold json", packet.to_fold_json())?;
    let (lo, hi) = packet_bounds(packet);
    for i in 0..5 {
        for j in 0..5 {
            let at = lo + (hi - lo) * DVec2::new(0.1 + 0.2 * i as f64, 0.1 + 0.2 * j as f64);
            out.put("layers above", packet.layers_at(at, ViewFrom::Above))?;
            out.put("layers below", packet.layers_at(at, ViewFrom::Below))?;
            out.put("locate", packet.locate(PaperPoint(at)))?;
        }
    }
    Ok(())
}

fn dump_shapes(out: &mut Out, program: &FoldProgram, packet: &Packet) -> Result<()> {
    out.put("shape", shape(packet, &program.shape))?;
    let flat = Shape { hinges: Vec::new(), bends: Vec::new(), orientation: program.shape.orientation };
    out.put("shape flat", shape(packet, &flat))?;
    for degrees in [0.0, 1.0, 30.0, 90.0, 150.0, 179.0] {
        let hinges =
            program.shape.hinges.iter().map(|h| HingeAngle { step: h.step, angle: Angle::from_degrees(degrees) });
        let all = Shape { hinges: hinges.collect(), ..program.shape.clone() };
        out.put(&format!("shape all at {degrees}"), shape(packet, &all))?;
    }
    for (step, item) in program.steps.iter().enumerate().take(packet.step_count()) {
        if !item.is_fold() {
            continue;
        }
        for degrees in [0.0, 90.0] {
            let alone = Shape {
                hinges: vec![HingeAngle { step, angle: Angle::from_degrees(degrees) }],
                ..program.shape.clone()
            };
            out.put(&format!("shape step {step} at {degrees}"), shape(packet, &alone))?;
        }
    }
    for (index, bend) in program.shape.bends.iter().enumerate() {
        out.put(
            &format!("partner bend {index}"),
            partner_bend(packet, &program.mirror, &program.shape.bends[..index], bend),
        )?;
    }
    out.put("symmetry", symmetry(program))?;
    out.put("fold", fold(program).map(|p| p.facets().len()))
}

/// Dumps a program and, after its own steps, the steps in `extra` tried on
/// its last packet.
fn dump_program(out: &mut Out, program: &FoldProgram, extra: &[Step]) -> Result<()> {
    out.put("ron", ron::to_string(program)?)?;
    out.put("ron pretty", ron::ser::to_string_pretty(program, ron::ser::PrettyConfig::default())?)?;
    let packet = dump_steps(out, program, extra)?;
    out.put("packet", &packet)?;
    dump_packet(out, &packet)?;
    dump_shapes(out, program, &packet)
}

/// Every program file: presets, corpus, fuzz findings, sorted by path.
fn program_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for dir in ["presets", "tests/corpus", "tests/fuzz_findings"] {
        let mut here: Vec<PathBuf> = std::fs::read_dir(root.join(dir))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "ron") && !p.ends_with("manifest.ron"))
            .collect();
        here.sort();
        files.extend(here);
    }
    Ok(files)
}

/// A seeded generator of numbers in [0, 1), the same on every machine.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

fn papers() -> Vec<Paper> {
    vec![
        Paper::A4_80,
        Paper { size: SheetSize::LETTER, grammage: Grammage::from_gsm(75.0), thickness: Thickness::from_mm(0.1) },
        Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(300.0), thickness: Thickness::from_mm(0.4) },
        Paper {
            size: SheetSize { width: 0.15, height: 0.15 },
            grammage: Grammage::from_gsm(70.0),
            thickness: Thickness::from_mm(0.08),
        },
    ]
}

fn random_line(rng: &mut Lcg, packet: &Packet) -> LineSpec {
    let marks = packet.landmarks();
    let pick = |rng: &mut Lcg| marks[rng.below(marks.len())].point;
    match rng.below(4) {
        0 => LineSpec::Through(pick(rng), pick(rng)),
        1 => LineSpec::PointOnto { moving: pick(rng), target: pick(rng) },
        2 => LineSpec::EdgeOnto { moving: (pick(rng), pick(rng)), target: (pick(rng), pick(rng)) },
        _ => {
            let (lo, hi) = packet_bounds(packet);
            let point = lo + (hi - lo) * DVec2::new(rng.next(), rng.next());
            LineSpec::Free { point, direction: Angle::from_degrees(360.0 * rng.next()) }
        }
    }
}

fn random_flaps(rng: &mut Lcg) -> FlapChoice {
    match rng.below(10) {
        0..=5 => FlapChoice::All,
        6 | 7 => FlapChoice::Only(vec![0]),
        8 => FlapChoice::Only(vec![1]),
        _ => FlapChoice::Only(vec![0, 1]),
    }
}

fn random_direction(rng: &mut Lcg) -> Direction {
    if rng.next() < 0.5 { Direction::Valley } else { Direction::Mountain }
}

/// A random program of steps that fold, built like the fuzz test does, with
/// the steps the engine refused kept apart so the dump can show their errors.
fn random_program(seed: u64, rounds: usize) -> Result<(FoldProgram, Vec<Step>)> {
    let mut rng = Lcg(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xDEADBEEF);
    let papers = papers();
    let paper = papers[rng.below(papers.len())];
    let mut packet = Packet::unfolded(paper)?;
    let mut steps = Vec::new();
    let mut refused = Vec::new();
    for _ in 0..rounds {
        let line = random_line(&mut rng, &packet);
        let flaps = random_flaps(&mut rng);
        let step = match rng.below(20) {
            0..=2 => Step::Crease(line),
            3..=12 => Step::Fold { line, direction: random_direction(&mut rng), flaps },
            13..=15 => Step::Tuck { line, direction: random_direction(&mut rng), flaps },
            _ => Step::Reverse {
                line,
                way: if rng.next() < 0.5 { ReverseWay::Inside } else { ReverseWay::Outside },
                flaps,
                spine: None,
            },
        };
        match preview_step(&packet, &step) {
            Ok(preview) => {
                packet = preview.after;
                steps.push(step);
            }
            Err(_) => refused.push(step),
        }
    }
    let folds: Vec<usize> = (0..steps.len()).filter(|&i| steps[i].is_fold()).collect();
    let angles = [0.0, 45.0, 90.0, 135.0, 179.5, 10.0];
    let mut hinges = Vec::new();
    for &step in &folds {
        if rng.next() < 0.4 {
            hinges.push(HingeAngle { step, angle: Angle::from_degrees(angles[rng.below(angles.len())]) });
        }
    }
    let bends = (0..rng.below(3))
        .map(|_| Bend {
            line: random_line(&mut rng, &packet),
            direction: random_direction(&mut rng),
            angle: Angle::from_degrees(5.0 + 30.0 * rng.next()),
            flaps: random_flaps(&mut rng),
        })
        .collect();
    let program = FoldProgram {
        paper,
        steps,
        shape: Shape { hinges, bends, ..Shape::default() },
        mirror: if rng.next() < 0.8 {
            MirrorLine::LongCentreLine
        } else {
            MirrorLine::Through(PaperPoint(DVec2::ZERO), PaperPoint(DVec2::new(paper.size.width, paper.size.height)))
        },
    };
    Ok((program, refused))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        return Err("usage: engine_dump <out-file> [random programs, default 400]".into());
    };
    let randoms: u64 = args.get(2).map_or(Ok(400), |n| n.parse())?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Out(BufWriter::new(File::create(path)?));
    for file in program_files(root)? {
        let text = std::fs::read_to_string(&file)?;
        out.put("== file", file.strip_prefix(root)?.display().to_string())?;
        let parsed = parse_program(&text);
        out.put("parse", parsed.as_ref().map(|_| ()).map_err(|e| (e.to_string(), format!("{e:?}"))))?;
        if let Ok(program) = parsed {
            dump_program(&mut out, &program, &[])?;
        }
    }
    for seed in 0..randoms {
        let (program, refused) = random_program(seed, 9)?;
        out.put("== random", seed)?;
        dump_program(&mut out, &program, &refused)?;
    }
    out.0.flush()?;
    Ok(())
}
