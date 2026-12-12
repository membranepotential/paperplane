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
        let drawn = mesh.vertices.as_chunks::<3>().0.iter().filter(|t| !is_padding(t)).count();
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
    for triangle in mesh.vertices.as_chunks::<3>().0.iter() {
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

/// A flap while it turns (weakness 47), at the app's factor: the fold
/// offset and the largest change of a panel's lift between neighbouring
/// frames, at the turn's two ends (the flap landing on the pile and leaving
/// it) and inside it. The Champ's last fold and the dart's third and last.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_turning_flaps() {
    use crate::frame_time_test::{on_the_bench, packets};
    use paper_fold::HingeAngle;
    let exaggeration = Exaggeration::new(4.0).unwrap();
    let cases = [
        (Preset::TheChamp, Preset::TheChamp.program().steps.len()),
        (Preset::ClassicDart, 3),
        (Preset::ClassicDart, Preset::ClassicDart.program().steps.len()),
    ];
    for (preset, step) in cases {
        let program = preset.program();
        let packets = packets(&program);
        let middle = |packet: &Packet| {
            let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
            let (low, high) = corners.fold((DVec2::MAX, DVec2::MIN), |(low, high), p| (low.min(p), high.max(p)));
            (low + high) / 2.0
        };
        let (from, to) = (middle(&packets[step - 1]), middle(&packets[step]));
        let shares = [0.0, 1e-4, 0.25, 0.5, 0.75, 0.999, 0.9999, 1.0];
        let frames: Vec<(f64, PlaneGeometry)> = shares
            .iter()
            .filter_map(|&share| {
                let hinges = if share == 1.0 {
                    Vec::new()
                } else {
                    vec![HingeAngle { step: step - 1, angle: Angle::from_degrees(share * 180.0) }]
                };
                on_the_bench(&packets[step], from.lerp(to, share), hinges).map(|geometry| (share, geometry))
            })
            .collect();
        let lifted: Vec<Vec<DVec3>> = frames
            .iter()
            .map(|(_, geometry)| {
                let stacking = Stacking::analyse(geometry, exaggeration);
                lifts(geometry.panels(), &stacking, geometry.paper().thickness.metres(), exaggeration)
            })
            .collect();
        for (pair, lifts) in frames.windows(2).zip(lifted.windows(2)) {
            let jump = lifts[0].iter().zip(&lifts[1]).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            println!(
                "{:14} step {step}: {:7.3}° -> {:7.3}°: largest lift change {:.4} mm, fold offset {:.4} mm",
                preset.id(),
                pair[0].0 * 180.0,
                pair[1].0 * 180.0,
                jump * 1e3,
                super::fold_offset(&pair[1].1, exaggeration) * 1e3
            );
        }
    }
}

/// The lifts of the shaped Champ at the app's factor: every panel whose
/// lift is longer than 1 mm, with its normal and stack.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_champ_lifts() {
    use super::super::stack::{Hanging, stacks};
    let geometry = build(&Preset::TheChamp.program()).unwrap();
    let panels = geometry.panels();
    let exaggeration = Exaggeration::new(4.0).unwrap();
    let stacking = Stacking::analyse(&geometry, exaggeration);
    let lifted = lifts(panels, &stacking, geometry.paper().thickness.metres(), exaggeration);
    let found = stacks(panels, |index| stacking.panels[index].links());
    let hanging = Hanging::new(panels, &found, |index| &stacking.panels[index].matches[..]);
    println!("stacks {} order {:?}", found.len(), hanging.order);
    for (number, members) in found.iter().enumerate() {
        let n = panels[members[0]].normal();
        let longest = members.iter().map(|&i| lifted[i].length()).fold(0.0, f64::max);
        println!(
            "stack {number:2} members {members:?} normal ({:+.2},{:+.2},{:+.2}) hangs on {:?} longest lift {:.3} mm",
            n.x,
            n.y,
            n.z,
            hanging.on[number].first().map(|m| hanging.stack_of[m.a.panel]),
            longest * 1e3
        );
    }
}

/// Pictures of every shaped preset in the hall, as PNG in `PROBE_OUT`, at
/// each factor of `PROBE_FACTORS` (default "4"): from above, from behind
/// and from ahead, 20° above, and a close view of The Champ's leading edge.
/// `PROBE_TAG` goes into the names, to tell two builds apart.
#[test]
#[ignore = "a probe, run by hand"]
fn probe_render_planes() {
    use crate::image_test::headless_gpu;
    use crate::{Camera, PlacedPlane, Pose, Renderer, Scene, Setting};
    use paper_geom::Angle;
    let Some(gpu) = headless_gpu() else { return };
    let folder = std::env::var("PROBE_OUT").expect("PROBE_OUT names a folder");
    let tag = std::env::var("PROBE_TAG").unwrap_or_default();
    let factors: Vec<f64> = std::env::var("PROBE_FACTORS")
        .unwrap_or_else(|_| "4".to_owned())
        .split(',')
        .map(|f| f.parse().expect("a factor"))
        .collect();
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    renderer.set_setting(Setting::Hall);
    let spot = DVec3::new(1.2, 0.7, 0.0);
    // The eye `distance` from `target`, turned `yaw` about the vertical from
    // behind the plane and `pitch` above it.
    let eye_on = |target: DVec3, distance: f64, yaw: f64, pitch: f64| {
        let (yaw, pitch) = (f64::to_radians(yaw), f64::to_radians(pitch));
        let from = DVec3::new(-yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
        Camera { eye: target + from * distance, target, fov_y: Angle::from_degrees(40.0) }
    };
    for preset in Preset::ALL {
        let geometry = build(&preset.program()).unwrap();
        let corners = geometry.panels().iter().flat_map(|panel| panel.outline().to_vec());
        let (low, high) = corners.fold((DVec3::MAX, DVec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let (centre, radius) = ((low + high) / 2.0, (high - low).length() / 2.0);
        let mut views = vec![
            ("above", eye_on(spot + centre, radius * 3.0, 0.0, 80.0)),
            ("behind", eye_on(spot + centre, radius * 3.0, 0.0, 20.0)),
            ("ahead", eye_on(spot + centre, radius * 3.0, 180.0, 20.0)),
        ];
        if preset == Preset::TheChamp {
            // The leading edge of the left wing, from ahead and above.
            let edge = spot + DVec3::new(high.x - 0.04, high.y, low.z * 0.5);
            views.push(("leading-edge", eye_on(edge, radius * 0.9, 160.0, 35.0)));
        }
        for &factor in &factors {
            let exaggeration = Exaggeration::new(factor).unwrap();
            for (view, camera) in &views {
                let plane = Some(PlacedPlane { geometry: &geometry, pose: Pose::at(spot), exaggeration });
                let picture = renderer
                    .render_to_image(&gpu, &Scene { camera: *camera, plane, overlay: &[] }, [1280, 800])
                    .unwrap();
                let name = format!("{folder}/{}-k{factor}-{view}{tag}.png", preset.id());
                picture.save_png(std::path::Path::new(&name)).unwrap();
            }
        }
    }
}

/// The pieces of the dart's low keel wall: how far the levels ask each to
/// step, how far it steps, and which reach the rim.
#[test]
#[ignore = "a probe, run by hand in a release build"]
fn probe_keel_wall_pieces() {
    use super::super::edges::open_parts;
    let geometry = build(&Preset::ClassicDart.program()).unwrap();
    let (low, _) = super::keel_walls(&geometry).unwrap();
    let panel = &geometry.panels()[low];
    for factor in [1.0, 4.0] {
        let stacking = Stacking::analyse(&geometry, Exaggeration::new(factor).unwrap());
        let stack = &stacking.panels[low];
        let open: Vec<Vec<(f64, f64)>> = stack.matches.iter().map(|found| open_parts(found)).collect();
        println!("k={factor} pieces {} seams {} open {:?}", stack.pieces.len(), stack.seams.len(), open);
        let frame = super::super::flat::PanelFrame::new(panel);
        let outline: Vec<DVec2> = panel.outline().iter().map(|&p| frame.flat(p)).collect();
        for (index, piece) in stack.pieces.iter().enumerate() {
            let fan = [
                outline.iter().sum::<DVec2>() / outline.len() as f64,
                outline[piece.fan],
                outline[(piece.fan + 1) % outline.len()],
            ];
            let points: Vec<DVec2> =
                piece.corners.iter().map(|&[a, b, c]| fan[0] * a + fan[1] * b + fan[2] * c).collect();
            let middle = points.iter().sum::<DVec2>() / points.len() as f64;
            let neighbours: Vec<usize> = stack.seams.iter().filter(|s| s.piece == index).map(|s| s.other).collect();
            println!(
                "  piece {index:2} fan {} asks {:+.3} holds {} steps {:+.3} mm neighbours {neighbours:?}",
                piece.fan,
                stack.sag.offset(middle) * 1e3,
                stack.sag.holds(middle),
                stack.steps[index] * 1e3
            );
        }
    }
}

/// The piece of panel `PROBE_PANEL` of Nakamura Lock at the app's factor
/// that holds the point `PROBE_AT` (x,y in the plane frame), with its step
/// and the pieces of the layers on it.
#[test]
#[ignore = "a probe, run by hand"]
fn probe_piece_reach() {
    use super::super::faces::flat_pieces;
    use super::super::flat::PanelFrame;
    let geometry = build(&Preset::NakamuraLock.program()).unwrap();
    let stacking = Stacking::analyse(&geometry, shown_as_in_the_app());
    let panels = geometry.panels();
    let index: usize = std::env::var("PROBE_PANEL").unwrap().parse().unwrap();
    let xy: Vec<f64> = std::env::var("PROBE_AT").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    let panel = &panels[index];
    let world = DVec3::new(xy[0], xy[1], panel.outline()[0].z);
    for other in std::iter::once(index).chain(stacking.panels[index].covers.iter().map(|c| c.panel)) {
        let frame = PanelFrame::new(&panels[other]);
        let q = frame.flat(world);
        let flat = flat_pieces(&panels[other], &stacking.panels[other].pieces);
        let holds = |corners: &[DVec2]| {
            let n = corners.len();
            (0..n).all(|c| (corners[(c + 1) % n] - corners[c]).perp_dot(q - corners[c]) >= -1e-12)
        };
        let found = flat.iter().position(|(corners, _)| holds(corners));
        let z = panels[other].outline()[0].z;
        println!(
            "panel {other} z {:.3} mm normal z {:+.0}: piece {found:?} step {:?} mm",
            z * 1e3,
            panels[other].normal().z,
            found.map(|p| stacking.panels[other].steps[p] * 1e3)
        );
    }
}
