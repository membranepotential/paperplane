//! Probe of the round "layers that meet" (D94, D102): the numbers of the
//! breaking test and sections through the keel, for every preset and the
//! random plane of 24 steps. Run by hand:
//!
//! ```text
//! cargo test -p paper-render --release --lib probe -- --ignored --nocapture
//! ```
//!
//! `PROBE_OUT` names the folder for the sections (SVG).

use std::time::{Duration, Instant};

use paper_fold::{Direction, FlapChoice, LineSpec, Packet, Paper, Preset, Shape, Step, build, fold_step, shape};
use paper_geom::{Angle, DVec2};

use super::*;

/// The generator of `paper-fold/tests/timing.rs`, so that the program is
/// the one whose cut facets once gave 221,810 panels.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

pub(super) fn random_packet(seed: u64, steps: usize) -> (usize, Packet) {
    let mut rng = Lcg(seed);
    let mut packet = Packet::unfolded(Paper::A4_80).unwrap();
    let mut done = 0;
    let mut tries = 0;
    while done < steps && tries < steps * 20 {
        tries += 1;
        let corners = packet.facets().iter().flat_map(|f| f.packet_outline().vertices().to_vec());
        let (min, max) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let point = min + (max - min) * DVec2::new(0.05 + 0.9 * rng.next(), 0.05 + 0.9 * rng.next());
        let line = LineSpec::Free { point, direction: Angle::from_degrees(360.0 * rng.next()) };
        let direction = if rng.next() < 0.5 { Direction::Valley } else { Direction::Mountain };
        let flaps = if rng.next() < 0.3 { FlapChoice::Only(vec![0]) } else { FlapChoice::All };
        if let Ok(next) = fold_step(&packet, &Step::Fold { line, direction, flaps }) {
            packet = next;
            done += 1;
        }
    }
    (done, packet)
}

/// The planes of the breaking test: each preset shaped, and the random
/// plane of 24 steps lying flat.
fn planes() -> Vec<(String, PlaneGeometry)> {
    let mut planes: Vec<(String, PlaneGeometry)> =
        Preset::ALL.iter().map(|preset| (preset.id().to_string(), build(&preset.program()).unwrap())).collect();
    let (steps, packet) = random_packet(9, 30);
    planes.push((format!("random-seed-9-{steps}-steps"), shape(&packet, &Shape::default()).unwrap()));
    planes
}

fn timed<T>(runs: usize, mut work: impl FnMut() -> T) -> (T, Duration) {
    let mut times = Vec::new();
    let mut result = None;
    for _ in 0..runs {
        let start = Instant::now();
        result = Some(work());
        times.push(start.elapsed());
    }
    times.sort();
    (result.unwrap(), times[runs / 2])
}

/// Panels, drawn triangles, vertices with padding, and the time of the
/// analysis and of the mesh, for every plane at the app's factor.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_sizes_and_times() {
    let exaggeration = Exaggeration::new(4.0).unwrap();
    for (name, geometry) in planes() {
        let runs = if geometry.panels().len() > 500 { 3 } else { 11 };
        let (stacking, analyse) = timed(runs, || Stacking::analyse(&geometry, exaggeration));
        let (mesh, build) = timed(runs, || PaperMesh::with_stacking(&geometry, exaggeration, &stacking));
        let drawn = mesh.vertices.chunks_exact(3).filter(|t| !is_padding(t)).count();
        println!(
            "{name:28} panels {:5} triangles {:7} vertices {:8} analyse {:9.2?} mesh {:9.2?}",
            geometry.panels().len(),
            drawn,
            mesh.vertices.len(),
            analyse,
            build
        );
    }
}

/// and as the app draws it, with the keel's walls.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_keels_and_folds() {
    for preset in Preset::ALL {
        let geometry = build(&preset.program()).unwrap();
        for factor in [1.0, 4.0] {
            let exaggeration = Exaggeration::new(factor).unwrap();
            let gap = super::keel_gap(&geometry, exaggeration);
            let offset = super::fold_offset(&geometry, exaggeration);
            println!(
                "{:14} k={factor} walls {:?} keel gap {:?} mm over {:?} points, fold offset {:.4} mm",
                preset.id(),
                super::keel_walls(&geometry),
                gap.map(|(gap, _)| gap * 1e3),
                gap.map(|(_, n)| n),
                offset * 1e3
            );
        }
    }
}

/// The keel gap where only the walls lie and the fold offset as the mesh
/// before D94 and D102 drew them: each stack spread from its D31 anchor,
/// no steps, no shifts.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_before() {
    use super::super::stack::{Anchor, Spread, edge_middle, stacks};
    for preset in Preset::ALL {
        let geometry = build(&preset.program()).unwrap();
        let panels = geometry.panels();
        let t = geometry.paper().thickness.metres();
        for factor in [1.0, 4.0] {
            let exaggeration = Exaggeration::new(factor).unwrap();
            let stacking = Stacking::analyse(&geometry, exaggeration);
            let found = stacks(panels, |index| stacking.panels[index].links());
            let mut old = vec![DVec3::ZERO; panels.len()];
            let mut stack_of = vec![0; panels.len()];
            for (number, members) in found.iter().enumerate() {
                let first = panels[members[0]].normal();
                let normal = if first.y < 0.0 { -first } else { first };
                let heights = members.iter().map(|&i| normal.dot(panels[i].outline()[0])).collect();
                let spread = Spread::new(heights, t, Anchor::Leaning { up: normal.y }, exaggeration);
                for &i in members {
                    old[i] = normal * spread.lift(normal.dot(panels[i].outline()[0]));
                    stack_of[i] = number;
                }
            }
            let offset = stacking
                .panels
                .iter()
                .flat_map(|stack| stack.matches.iter().flatten())
                .filter(|m| stack_of[m.a.panel] != stack_of[m.b.panel])
                .map(|m| {
                    let (p, q) = (&panels[m.a.panel], &panels[m.b.panel]);
                    let real = edge_middle(p, m.a) - edge_middle(q, m.b);
                    let off = real + old[m.a.panel] - old[m.b.panel] - real * factor;
                    let o = p.outline();
                    let axis = (o[(m.a.edge + 1) % o.len()] - o[m.a.edge]).normalize();
                    (off - axis * axis.dot(off)).length()
                })
                .fold(0.0, f64::max);
            let gap = super::keel_walls(&geometry).map(|(low, high)| {
                let z = |i: usize| panels[i].outline()[0].z + old[i].z;
                z(high) - z(low) - factor * t
            });
            println!(
                "{:14} k={factor} before: walls apart {:?} mm, fold offset {:.4} mm",
                preset.id(),
                gap.map(|g| g * 1e3),
                offset * 1e3
            );
        }
    }
}

/// Where the plane `x = at` cuts the mesh: segments with the surface and
/// panel of their triangle.
fn section(mesh: &PaperMesh, at: f64) -> Vec<(DVec3, DVec3, f32)> {
    let mut cut = Vec::new();
    for triangle in mesh.vertices.chunks_exact(3) {
        let p: Vec<DVec3> = triangle.iter().map(|v| glam::Vec3::from(v.position).as_dvec3()).collect();
        let crossing: Vec<DVec3> = (0..3)
            .filter_map(|i| {
                let (a, b) = (p[i], p[(i + 1) % 3]);
                ((a.x - at) * (b.x - at) < 0.0).then(|| a + (b - a) * ((at - a.x) / (b.x - a.x)))
            })
            .collect();
        if let [a, b] = crossing[..] {
            cut.push((a, b, triangle[0].surface));
        }
    }
    cut
}

/// Sections through the classic dart, as SVG in `PROBE_OUT`: at the root of
/// the wings and halfway down the keel, behind the nose and toward the
/// tail, at the real thickness and as the app draws it.
#[test]
#[ignore = "a probe, run by hand"]
fn probe_sections() {
    let folder = std::env::var("PROBE_OUT").expect("PROBE_OUT names a folder");
    let geometry = build(&Preset::ClassicDart.program()).unwrap();
    for factor in [1.0, 4.0] {
        let mesh = PaperMesh::build(&geometry, Exaggeration::new(factor).unwrap());
        for at in [0.10, 0.02, -0.06, -0.14] {
            let cut = section(&mesh, at);
            for (window, middle) in [("root", -2.0), ("keel", -28.0)] {
                // 12 mm square around (z = 0, y = middle), 60 px per mm.
                let scale = 60.0;
                let mut svg = String::from(
                    "<svg xmlns='http://www.w3.org/2000/svg' width='720' height='760' viewBox='-360 -400 720 760' style='background:white'>\n\
                     <line x1='-360' y1='0' x2='360' y2='0' stroke='#ddd'/><line x1='0' y1='-360' x2='0' y2='360' stroke='#ddd'/>\n",
                );
                for (a, b, surface) in &cut {
                    let colour = match *surface as i32 {
                        0 => "#c33",
                        1 => "#33c",
                        _ => "#393",
                    };
                    let (ax, ay) = (a.z * 1e3 * scale, -(a.y * 1e3 - middle) * scale);
                    let (bx, by) = (b.z * 1e3 * scale, -(b.y * 1e3 - middle) * scale);
                    svg += &format!(
                        "<line x1='{ax:.2}' y1='{ay:.2}' x2='{bx:.2}' y2='{by:.2}' stroke='{colour}' stroke-width='1.5'/>\n"
                    );
                }
                svg += &format!(
                    "<text x='-350' y='-375' font-size='16'>classic dart, x = {:.0} mm, y around {middle} mm, factor {factor}</text>\
                     <text x='-350' y='350' font-size='14'>1 mm = 60 px; red front face, blue back face, green rim</text></svg>",
                    at * 1e3
                );
                std::fs::write(format!("{folder}/dart-{window}-x{:+04.0}mm-factor{factor}.svg", at * 1e3), svg)
                    .unwrap();
            }
        }
    }
}

/// A section through the packet of the fix test (the Champ, packet 6) at
/// the centre of its highest panel, as SVG in `PROBE_OUT`.
#[test]
#[ignore = "a probe, run by hand"]
fn probe_pile_section() {
    use crate::frame_time_test::{flat, packets};
    let folder = std::env::var("PROBE_OUT").expect("PROBE_OUT names a folder");
    let geometry = flat(&packets(&Preset::TheChamp.program())[6]);
    let highest = geometry.panels().iter().max_by(|a, b| a.outline()[0].y.total_cmp(&b.outline()[0].y)).unwrap();
    let at = highest.centroid().x;
    for factor in [1.0, 4.0] {
        let mesh = PaperMesh::build(&geometry, Exaggeration::new(factor).unwrap());
        let cut = section(&mesh, at);
        let (lo, hi) =
            cut.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), (a, b, _)| (lo.min(a.min(*b)), hi.max(a.max(*b))));
        // z across, y up, stretched: 1 mm of height is 200 px.
        let (sx, sy) = (1400.0 / (hi.z - lo.z), 200e3);
        let height = (hi.y - lo.y) * sy + 40.0;
        let mut svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1440' height='{height:.0}' style='background:white'>\n"
        );
        for (a, b, surface) in &cut {
            let colour = match *surface as i32 {
                0 => "#c33",
                1 => "#33c",
                _ => "#393",
            };
            let x = |p: &DVec3| 20.0 + (p.z - lo.z) * sx;
            let y = |p: &DVec3| 20.0 + (hi.y - p.y) * sy;
            svg += &format!(
                "<line x1='{:.2}' y1='{:.2}' x2='{:.2}' y2='{:.2}' stroke='{colour}' stroke-width='1.5'/>\n",
                x(a),
                y(a),
                x(b),
                y(b)
            );
        }
        svg += "</svg>";
        std::fs::write(format!("{folder}/pile-x{:+.0}mm-factor{factor}.svg", at * 1e3), svg).unwrap();
    }
}

/// The fold offset of a flap while it turns (weakness 47): the Champ's last
/// fold and the dart's third, at the app's factor.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_turning_flaps() {
    use crate::frame_time_test::turning_fold;
    for (preset, step) in [(Preset::TheChamp, Preset::TheChamp.program().steps.len()), (Preset::ClassicDart, 3)] {
        let frames = turning_fold(&preset.program(), step, 6);
        let offsets: Vec<String> = frames
            .iter()
            .map(|geometry| format!("{:.4}", super::fold_offset(geometry, Exaggeration::new(4.0).unwrap()) * 1e3))
            .collect();
        println!("{:14} step {step}: fold offset per frame {} mm", preset.id(), offsets.join(", "));
    }
}
