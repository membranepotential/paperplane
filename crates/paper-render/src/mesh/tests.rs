use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
use paper_fold::{Paper, PaperSide, SheetSize};
use paper_geom::{AREA_EPS, ConvexPolygon, DVec2, Grammage, Thickness};

use super::covers::box3;
use super::vertex::Surface;
use super::*;

const EXAGGERATION: f64 = 5.0;

fn mesh(geometry: &PlaneGeometry) -> PaperMesh {
    PaperMesh::build(geometry, Exaggeration::new(EXAGGERATION).expect("valid factor"))
}

/// The triangles that draw something: the padding of joints left out.
fn triangles(mesh: &PaperMesh) -> impl Iterator<Item = &[PaperVertex]> {
    mesh.vertices.chunks_exact(3).filter(|triangle| !is_padding(triangle))
}

/// The vertices of [`triangles`].
fn vertices(mesh: &PaperMesh) -> impl Iterator<Item = &PaperVertex> {
    triangles(mesh).flatten()
}

/// The vertices of [`triangles`] with their shading.
fn shaded(mesh: &PaperMesh) -> impl Iterator<Item = (&PaperVertex, &FoldShading)> {
    let shading = mesh.shading.chunks_exact(3);
    mesh.vertices
        .chunks_exact(3)
        .zip(shading)
        .filter(|(triangle, _)| !is_padding(triangle))
        .flat_map(|(triangle, shading)| triangle.iter().zip(shading))
}

fn position(vertex: &PaperVertex) -> DVec3 {
    DVec3::from(vertex.position.map(f64::from))
}

fn normal(vertex: &PaperVertex) -> DVec3 {
    DVec3::from(vertex.normal.map(f64::from))
}

fn is_face(vertex: &PaperVertex) -> bool {
    vertex.surface != Surface::Rim.code()
}

/// Twice the area times the unit normal of a triangle, from its winding.
fn area_vector(triangle: &[PaperVertex]) -> DVec3 {
    let [a, b, c] = [0, 1, 2].map(|i| position(&triangle[i]));
    (b - a).cross(c - a)
}

/// The shown thickness of the fixtures' paper.
fn shown_thickness(geometry: &PlaneGeometry) -> f64 {
    geometry.paper().thickness.metres() * EXAGGERATION
}

/// The middle of layer `j` of a weighted plate, shown thicker. The pile
/// stands on the lower face of the wing, which lies at height 0, and
/// each layer is one shown thickness high.
fn plate_layer(geometry: &PlaneGeometry, j: u32) -> f64 {
    (0.5 + f64::from(j)) * shown_thickness(geometry)
}

/// Face triangles that lie flat at height `y`, with a normal along `±Y`.
fn flat_faces_at(mesh: &PaperMesh, y: f64) -> Vec<&[PaperVertex]> {
    triangles(mesh)
        .filter(|t| t.iter().all(|v| is_face(v) && (position(v).y - y).abs() < 1e-7 && normal(v).y.abs() > 0.999))
        .collect()
}

#[test]
fn every_triangle_has_area_and_turns_toward_its_normals() {
    for geometry in [flat_sheet(), weighted_plate(3), dart()] {
        let mesh = mesh(&geometry);
        assert_eq!(mesh.vertices.len() % 3, 0);
        for triangle in triangles(&mesh) {
            let area = area_vector(triangle);
            // f32 positions, so the bound is far above the f64 tolerance.
            assert!(area.length() / 2.0 > AREA_EPS * 1e-3, "degenerate triangle {triangle:?}");
            for vertex in triangle {
                assert!(area.normalize().dot(normal(vertex)) > 0.0, "winding disagrees with normal in {triangle:?}");
            }
        }
    }
}

#[test]
fn a_flat_sheet_has_two_faces_and_four_flat_walls() {
    let geometry = flat_sheet();
    let mesh = mesh(&geometry);
    // Two fans of one triangle per edge, two triangles per wall.
    assert_eq!(mesh.vertices.len() / 3, 2 * 4 + 2 * 4);
    assert!(shaded(&mesh).all(|(v, s)| s.crease == 0.0 && v.layers == 1.0));
    let t = shown_thickness(&geometry);
    // The lower face stays where it really is; the sheet grows upward.
    let middle = (t - geometry.paper().thickness.metres()) / 2.0;
    assert_eq!(flat_faces_at(&mesh, middle + t / 2.0).len(), 4);
    assert_eq!(flat_faces_at(&mesh, middle - t / 2.0).len(), 4);
    // The flat sheet shows its front upward.
    let top = flat_faces_at(&mesh, middle + t / 2.0);
    assert!(top.iter().flat_map(|t| t.iter()).all(|v| v.surface == Surface::Face(PaperSide::Front).code()));
}

#[test]
fn exaggeration_spreads_the_stack_so_layers_touch_without_crossing() {
    let geometry = weighted_plate(3);
    let mesh = mesh(&geometry);
    let t = shown_thickness(&geometry);
    // Layer j of the plate is shown one shown thickness thick around its
    // middle, so neighbouring layers touch.
    for layer in 0..=3 {
        let (bottom, top) = (plate_layer(&geometry, layer) - t / 2.0, plate_layer(&geometry, layer) + t / 2.0);
        assert!(!flat_faces_at(&mesh, bottom).is_empty(), "no bottom face of layer {layer}");
        assert!(!flat_faces_at(&mesh, top).is_empty(), "no top face of layer {layer}");
    }
    let highest = vertices(&mesh).map(|v| position(v).y).fold(f64::MIN, f64::max);
    // The joints of the folds may bulge, but not above the stack.
    assert!(highest < plate_layer(&geometry, 3) + t / 2.0 + 1e-7, "the stack reaches {highest}");
}

#[test]
fn a_panel_facing_down_shows_the_other_side_upward_and_stands_on_its_lower_face() {
    let sheet = flat_sheet();
    let panel = &sheet.panels()[0];
    let mut outline = panel.outline().to_vec();
    let mut paper = panel.paper_points().to_vec();
    outline.reverse();
    paper.reverse();
    let down = Panel::new(outline, paper, 0).expect("a valid panel");
    assert!(down.normal().y < -0.999);
    let geometry = PlaneGeometry::new(*sheet.paper(), vec![down]);
    let mesh = mesh(&geometry);
    let t = shown_thickness(&geometry);
    let middle = (t - geometry.paper().thickness.metres()) / 2.0;
    let lower = flat_faces_at(&mesh, middle - t / 2.0);
    let upper = flat_faces_at(&mesh, middle + t / 2.0);
    assert!(!lower.is_empty() && !upper.is_empty());
    // Reversing both outlines keeps the paper's side along the normal: the
    // face that looks down shows the back, so the front looks up.
    let side_of = |faces: &[&[PaperVertex]]| faces[0][0].surface;
    assert_eq!(side_of(&lower), Surface::Face(down_facing(&geometry)).code());
    assert_ne!(side_of(&upper), side_of(&lower));
    assert!(upper.iter().flat_map(|t| t.iter()).all(|v| normal(v).y > 0.999));
}

fn down_facing(geometry: &PlaneGeometry) -> PaperSide {
    geometry.panels()[0].facing()
}

#[test]
fn the_edge_distance_runs_from_the_edge_to_the_centre() {
    // The plate's wing: 5 cm along x, 15 cm along z, centred.
    let geometry = weighted_plate(0);
    let mesh = mesh(&geometry);
    for vertex in vertices(&mesh).filter(|v| is_face(v)) {
        let p = position(vertex);
        let to_edge = f64::min(0.025 - p.x.abs(), 0.075 - p.z.abs());
        let d = f64::from(vertex.edge_distance);
        if p.x.abs() < 1e-7 && p.z.abs() < 1e-7 {
            // The centre: half the chord to a long edge, half the span to a short one.
            assert!((d - 0.025).abs() < 1e-6 || (d - 0.075).abs() < 1e-6, "centre at {d}");
        } else {
            assert!(d.abs() < 1e-7 && to_edge.abs() < 1e-7, "corner {p} at {d}");
        }
    }
}

#[test]
fn a_fold_is_a_crease_with_a_joint_instead_of_two_caps() {
    // The wing and one strip folded back over its leading edge.
    let geometry = weighted_plate(1);
    let mesh = mesh(&geometry);
    let t = shown_thickness(&geometry);
    let front = 0.025;
    // Every face vertex flagged as beside a crease measures its distance
    // from the fold, and only those carry a bend.
    let face_vertices = || shaded(&mesh).filter(|(v, _)| is_face(v) && v.edge_distance > 0.0);
    let creased: Vec<(&PaperVertex, &FoldShading)> = face_vertices().filter(|(_, s)| s.crease == 1.0).collect();
    assert!(!creased.is_empty(), "no face beside the fold");
    for (vertex, shading) in creased {
        let p = position(vertex);
        assert!((f64::from(vertex.edge_distance) - (front - p.x)).abs() < 1e-6, "{vertex:?} is not beside the fold");
        // Pressed flat: the strip lies on the wing's top face, a groove there.
        let up = normal(vertex).y > 0.0;
        // The middle of the layer this face belongs to: the wing or the strip.
        let below_strip = p.y - normal(vertex).y * t / 2.0 < plate_layer(&geometry, 1) - t / 2.0;
        let expected = if up == below_strip { -1.0 } else { 1.0 };
        assert!((f64::from(shading.bend) - expected).abs() < 1e-3, "bend of {vertex:?}: {shading:?}");
    }
    assert!(face_vertices().filter(|(_, s)| s.crease == 0.0).all(|(_, s)| s.bend == 0.0));
    // No rounded caps: the joint around the fold replaces them.
    assert!(!shaded(&mesh).any(|(v, s)| v.surface == Surface::Rim.code() && s.crease == 1.0));
    // The joint stays within a half circle around the two layers.
    let joint: Vec<DVec3> =
        vertices(&mesh).filter(|v| is_face(v) && position(v).x > front + 1e-7).map(position).collect();
    assert!(!joint.is_empty(), "no joint around the fold");
    let (bottom, top) = (plate_layer(&geometry, 0) - t / 2.0, plate_layer(&geometry, 1) + t / 2.0);
    assert!(joint.iter().all(|p| p.x <= front + t + 1e-7 && (bottom - 1e-7..=top + 1e-7).contains(&p.y)));
}

#[test]
fn the_layer_count_follows_the_folded_strips() {
    let geometry = weighted_plate(3);
    let mesh = mesh(&geometry);
    // The wing's bottom face: four layers under the 5 mm strip at the
    // front, one behind it.
    let bottom = plate_layer(&geometry, 0) - shown_thickness(&geometry) / 2.0;
    for vertex in vertices(&mesh).filter(|v| is_face(v) && (position(v).y - bottom).abs() < 1e-7) {
        let x = position(vertex).x;
        if x > 0.0205 {
            assert_eq!(vertex.layers, 4.0, "at x = {x}");
        } else if x < 0.0195 {
            assert_eq!(vertex.layers, 1.0, "at x = {x}");
        }
    }
}

/// Every face reaches the outsides of the stack where it lies (D82, D94):
/// behind it across its own layer, and ahead of it across the layers that
/// lie on that side at that place. Under the folded strip of the plate the
/// wing's faces reach across all four layers; behind the strip, where the
/// wing lies alone, across the wing only, so the sun's shadow is tested
/// just outside the paper there and not past layers that are not there.
#[test]
fn every_face_reaches_the_outsides_of_its_stack_where_it_lies() {
    let geometry = weighted_plate(3);
    let mesh = mesh(&geometry);
    let t = shown_thickness(&geometry);
    let (bottom, top) = (plate_layer(&geometry, 0) - t / 2.0, plate_layer(&geometry, 3) + t / 2.0);
    // The flat faces: the joints around the folds bend, so a triangle of
    // theirs has normals of more than one direction.
    let flat_faces: Vec<&PaperVertex> = triangles(&mesh)
        .filter(|triangle| triangle.iter().all(|v| is_face(v) && normal(v).y.abs() > 0.999))
        .flatten()
        .collect();
    let (mut under, mut alone) = (0, 0);
    for vertex in flat_faces {
        let (x, y) = (position(vertex).x, position(vertex).y);
        let [behind, ahead] = vertex.stack_reach.map(f64::from);
        // The stack at this place: the strip begins 5 mm behind the edge.
        let high = if x > 0.0205 {
            under += 1;
            top
        } else if x < 0.0195 {
            alone += 1;
            bottom + t
        } else {
            continue;
        };
        let outside = if normal(vertex).y > 0.0 { high - y } else { y - bottom };
        assert!((ahead - outside).abs() < 1e-7, "at {x}, {y}: ahead {ahead}, the outside is {outside} away");
        assert!((behind + ahead - (high - bottom)).abs() < 1e-7, "at {x}, {y}: {behind} + {ahead} is not the stack");
    }
    assert!(under > 0 && alone > 0, "faces under the strip: {under}, beside it: {alone}");
}

#[test]
fn the_face_beside_a_layer_on_top_darkens_toward_its_edge() {
    let geometry = weighted_plate(1);
    let mesh = mesh(&geometry);
    let t = shown_thickness(&geometry);
    let band =
        Shown::new(geometry.paper().thickness.metres(), Exaggeration::new(EXAGGERATION).expect("valid factor")).band();
    let strip_edge = 0.02;
    let top = plate_layer(&geometry, 0) + t / 2.0;
    for vertex in vertices(&mesh).filter(|v| is_face(v) && (position(v).y - top).abs() < 1e-7) {
        let x = position(vertex).x;
        let covered = f64::from(vertex.covered);
        if x < strip_edge - 1e-6 {
            let expected = (strip_edge - x).min(band);
            assert!((covered - expected).abs() < 1e-6, "at x = {x}: {covered}, expected {expected}");
        }
    }
    // Somewhere the band is cut, so the darkening ends where it should.
    assert!(vertices(&mesh).any(|v| (position(v).x - (strip_edge - band)).abs() < 1e-6));
}

/// A pile of paper lying flat stands on its real lower face, whatever
/// the exaggeration, and is the exaggeration times as high as the real
/// pile. [`DrawnPile`] says where the mesh then lies. Every preset at
/// every step.
#[test]
fn a_flat_packet_stands_on_its_lowest_face_and_grows_upward() {
    use crate::frame_time_test::{flat, packets};
    for preset in paper_fold::Preset::ALL {
        for (step, packet) in packets(&preset.program()).iter().enumerate() {
            let geometry = flat(packet);
            let t = geometry.paper().thickness.metres();
            let middles = || geometry.panels().iter().map(|panel| panel.outline()[0].y);
            let real_bottom = middles().fold(f64::MAX, f64::min) - t / 2.0;
            let real_height = middles().fold(f64::MIN, f64::max) + t / 2.0 - real_bottom;
            for factor in [1.0, 4.0] {
                let exaggeration = Exaggeration::new(factor).expect("a valid factor");
                let pile = DrawnPile::of(&geometry, exaggeration).expect("the packet lies flat");
                let name = format!("{} step {step} at {factor}", preset.id());
                assert!((pile.bottom - real_bottom).abs() < 1e-9, "{name}: bottom {}", pile.bottom);
                assert!((pile.height() - factor * real_height).abs() < 1e-9, "{name}: height {}", pile.height());
                let mesh = PaperMesh::build(&geometry, exaggeration);
                let heights = || vertices(&mesh).map(|v| position(v).y);
                let (lowest, highest) = (heights().fold(f64::MAX, f64::min), heights().fold(f64::MIN, f64::max));
                assert!((lowest - pile.bottom).abs() < 1e-6, "{name}: the mesh starts at {lowest}");
                assert!((highest - pile.top).abs() < 1e-6, "{name}: the mesh ends at {highest}");
            }
        }
    }
    assert_eq!(DrawnPile::of(&dart(), Exaggeration::NONE), None, "a shaped plane is no pile");
}

/// While a fold turns, the mesh keeps its vertices: the panels get new
/// motions, and only the joints around the fold and the shading of the
/// faces beside it are written anew. What the motions make of the
/// vertices is the mesh built from scratch.
///
/// This is also the budget of a frame, counted rather than timed, so it
/// holds on a loaded machine: of the fixed part of the vertices only the
/// joints of panels that turned against each other are written, so no
/// distance on a face is worked out again; of the shading, only the faces
/// of those panels.
#[test]
fn a_turning_fold_moves_panels_and_patches_only_its_joints() {
    use crate::frame_time_test::turning_fold;
    let exaggeration = shown_as_in_the_app();
    for preset in [paper_fold::Preset::ClassicDart, paper_fold::Preset::TheChamp] {
        let program = preset.program();
        // Few frames, and of The Champ's many vertices every seventh:
        // the comparison is slow in a debug build.
        let (frames, every) = match preset {
            paper_fold::Preset::TheChamp => (turning_fold(&program, program.steps.len(), 3), 7),
            _ => (turning_fold(&program, program.steps.len(), 6), 1),
        };
        let stacking = Stacking::analyse(&frames[0], exaggeration);
        let mut mesh = PaperMesh::with_stacking(&frames[0], exaggeration, &stacking);
        let all = mesh.vertices.len();
        for (k, frame) in frames.iter().enumerate().skip(1) {
            let name = format!("{} frame {k}", preset.id());
            assert!(stacking.fits(frame, exaggeration), "{name}: the stacking no longer fits");
            let Followed::Patched { vertices: changed, shading } = mesh.follow(frame, exaggeration, &stacking) else {
                panic!("{name}: the mesh was built anew");
            };
            let joints: Vec<&JointPlace> =
                changed.iter().filter_map(|range| mesh.joints.iter().find(|joint| joint.vertices == *range)).collect();
            assert!(!joints.is_empty() && joints.len() == changed.len(), "{name}: wrote {changed:?}, not joints");
            let turned: std::collections::BTreeSet<usize> =
                joints.iter().flat_map(|joint| [joint.found.a.panel, joint.found.b.panel]).collect();
            let faces: Vec<Range<usize>> = turned.iter().map(|&panel| mesh.faces[panel].vertices.clone()).collect();
            assert_eq!(shading, faces, "{name}: shading written beyond the faces of the panels that turned");
            let written: usize = changed.iter().chain(&shading).map(|range| range.len()).sum();
            assert!(written * 2 < all, "{name}: {written} of {all} vertices written");
            // Compared as surfaces: which slivers are left out depends
            // on where the paper lies, so the triangles do not pair up.
            let placed: Vec<(PaperVertex, FoldShading)> = mesh
                .moved_vertices()
                .chunks_exact(3)
                .zip(mesh.vertices.chunks_exact(3).zip(mesh.shading.chunks_exact(3)))
                .filter(|(_, (kept, _))| !is_padding(kept))
                .flat_map(|(moved, (_, shading))| moved.iter().copied().zip(shading.iter().copied()))
                .collect();
            let fresh = PaperMesh::build(frame, exaggeration);
            let built: Vec<(PaperVertex, FoldShading)> = shaded(&fresh).map(|(v, s)| (*v, *s)).collect();
            for (these, those) in [(&placed, &built), (&built, &placed)] {
                let mut grid = Grid::new(2e-3);
                for triangle in those.chunks_exact(3) {
                    grid.insert(box3(&[0, 1, 2].map(|i| position(&triangle[i].0)), 2e-6), triangle);
                }
                for (vertex, shading) in these.iter().step_by(every) {
                    let found = grid.near(position(vertex)).any(|triangle| {
                        let corners = [0, 1, 2].map(|i| position(&triangle[i].0));
                        let w = closest_on_triangle(position(vertex), corners);
                        let at = corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2];
                        let there = (0..3).map(|i| normal(&triangle[i].0) * w[i]).sum::<DVec3>().normalize_or_zero();
                        let other = &triangle[0].1;
                        at.distance(position(vertex)) < 2e-6
                            && there.distance(normal(vertex)) < 1e-2
                            && other.crease == shading.crease
                            && (other.bend - shading.bend).abs() < 1e-3
                    });
                    assert!(found, "{name}: {vertex:?} {shading:?} lies on one mesh only");
                }
            }
            let corners: Vec<DVec3> = mesh.box_corners().collect();
            let (low, high) = box3(&corners, 2e-6);
            let inside =
                |(v, _): &(PaperVertex, FoldShading)| position(v).cmpge(low).all() && position(v).cmple(high).all();
            assert!(placed.iter().all(inside), "{name}: a vertex lies outside the boxes");
        }
    }
}

/// A fold program of the corpus or a preset that folds.
pub(super) struct Folded {
    pub(super) name: String,
    program: paper_fold::FoldProgram,
    packet: paper_fold::Packet,
}

impl Folded {
    /// The packet lying flat, front up, and the plane shaped as its
    /// program says, where they build.
    pub(super) fn geometries(&self) -> Vec<PlaneGeometry> {
        use paper_fold::{LineSpec, Orientation, Shape, Up, shape};
        let middle = self.packet.facets()[0].packet_outline().centroid();
        let flat = Shape {
            hinges: Vec::new(),
            bends: Vec::new(),
            orientation: Orientation {
                axis: LineSpec::Free { point: middle, direction: paper_geom::Angle::from_degrees(90.0) },
                up: Up::TowardViewer,
            },
        };
        [shape(&self.packet, &flat).ok(), shape(&self.packet, &self.program.shape).ok()].into_iter().flatten().collect()
    }
}

/// Every program of the fold corpus and every preset that folds.
pub(super) fn corpus() -> Vec<Folded> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold");
    let files = std::fs::read_dir(folder.join("tests/corpus"))
        .expect("the corpus folder")
        .chain(std::fs::read_dir(folder.join("presets")).expect("the presets folder"))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron") && !path.ends_with("manifest.ron"));
    files
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).expect("readable");
            let program = paper_fold::parse_program(&text).ok()?;
            let packet = paper_fold::fold(&program).ok()?;
            let name = path.strip_prefix(&folder).unwrap_or(&path).display().to_string();
            Some(Folded { name, program, packet })
        })
        .collect()
}

/// Every plane of the fold corpus that builds, flat and shaped, gives a
/// mesh of triangles with area and finite numbers. Moving the shaping
/// sliders a little keeps the stacking, and the mesh built with it is the
/// same as one built from scratch. What that saves is counted in
/// `fix_test.rs` and measured in `frame_time_test.rs`: a time limit here
/// failed whenever other work filled the machine.
#[test]
fn every_plane_of_the_corpus_gives_a_sound_mesh() {
    use paper_fold::shape;
    use paper_geom::Angle;
    let exaggeration = Exaggeration::new(4.0).expect("a valid factor");
    let (mut meshed, mut moved, mut reused) = (0, 0, 0);
    for folded in corpus() {
        let Folded { name, program, packet } = &folded;
        for geometry in folded.geometries() {
            let mesh = PaperMesh::build(&geometry, exaggeration);
            assert!(vertices(&mesh).all(|v| v.position.iter().chain(&v.normal).all(|c| c.is_finite())));
            assert!(triangles(&mesh).all(|t| area_vector(t).length() > 0.0), "{name}");
            meshed += 1;
        }

        // Every slider moved by a few degrees, as while the player drags.
        let mut nudged = program.shape.clone();
        nudged.hinges.iter_mut().for_each(|h| h.angle = Angle::from_degrees(h.angle.degrees() - 3.0));
        nudged.bends.iter_mut().for_each(|b| b.angle = Angle::from_degrees(b.angle.degrees().max(3.0) - 3.0));
        let (Ok(before), Ok(after)) = (shape(packet, &program.shape), shape(packet, &nudged)) else { continue };
        if before == after {
            continue;
        }
        moved += 1;
        let stacking = Stacking::analyse(&before, exaggeration);
        if !stacking.fits(&after, exaggeration) {
            continue;
        }
        reused += 1;
        let again = PaperMesh::with_stacking(&after, exaggeration, &stacking);
        let fresh = PaperMesh::build(&after, exaggeration);
        assert_eq!(again.vertices.len(), fresh.vertices.len(), "{name}");
        let apart = again
            .vertices
            .iter()
            .zip(&fresh.vertices)
            .map(|(a, b)| glam::Vec3::from(a.position).distance(glam::Vec3::from(b.position)));
        assert!(apart.fold(0.0, f32::max) < 1e-6, "{name}: the known stacking moved vertices");
    }
    assert!(meshed > 20, "only {meshed} meshes built");
    assert!(reused * 4 > moved * 3, "the stacking fitted after only {reused} of {moved} slider moves");
}

/// `point` mirrored across the plane `z = 0`, which the plane frame's
/// `x` (to the nose) and `y` (up) span.
fn mirrored(point: DVec3) -> DVec3 {
    DVec3::new(point.x, point.y, -point.z)
}

/// Items in the cells of a grid that their boxes touch, to find the
/// ones near a point quickly.
struct Grid<T> {
    cell: f64,
    cells: std::collections::HashMap<[i64; 3], Vec<T>>,
}

impl<T: Copy> Grid<T> {
    fn new(cell: f64) -> Self {
        Grid { cell, cells: Default::default() }
    }

    fn key(&self, point: DVec3) -> [i64; 3] {
        (point / self.cell).floor().as_i64vec3().to_array()
    }

    /// Puts `item` into every cell the box from `min` to `max` touches.
    fn insert(&mut self, (min, max): (DVec3, DVec3), item: T) {
        let ([x0, y0, z0], [x1, y1, z1]) = (self.key(min), self.key(max));
        for key in (x0..=x1).flat_map(|x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z]))) {
            self.cells.entry(key).or_default().push(item);
        }
    }

    /// The items whose boxes may hold `point`.
    fn near(&self, point: DVec3) -> impl Iterator<Item = T> + '_ {
        self.cells.get(&self.key(point)).into_iter().flatten().copied()
    }
}

/// True if every panel has a partner that is its mirror image across
/// `z = 0`, with edges of the same kinds: a sheet edge where the panel
/// has a sheet edge, a crease where it has a crease.
fn mirror_symmetric(geometry: &PlaneGeometry) -> bool {
    const APART: f64 = 1e-9;
    let panels = geometry.panels();
    let edges = |panel: &Panel| {
        let outline = panel.outline();
        let n = outline.len();
        (0..n).map(move |i| (outline[i], outline[(i + 1) % n], geometry.edge_kind(panel, i))).collect::<Vec<_>>()
    };
    panels.iter().all(|panel| {
        panels.iter().any(|other| {
            let theirs = edges(other);
            other.outline().len() == panel.outline().len()
                && edges(panel).iter().all(|&(from, to, kind)| {
                    // In either order: mirroring turns the order of the
                    // corners round, unless the partner's normal is turned too.
                    let (from, to) = (mirrored(from), mirrored(to));
                    theirs.iter().any(|&(other_from, other_to, other_kind)| {
                        let same = from.distance(other_from) < APART && to.distance(other_to) < APART;
                        let turned = from.distance(other_to) < APART && to.distance(other_from) < APART;
                        (same || turned) && kind == other_kind
                    })
                })
        })
    })
}

/// The thickness exaggerated four times, as the app shows a plane.
fn shown_as_in_the_app() -> Exaggeration {
    Exaggeration::new(4.0).expect("a valid factor")
}

/// A fold pressed flat that opens keeps the stacking found while it lay
/// flat for at most [`MAX_TILT`](super::covers::MAX_TILT): tested on the last
/// pressed fold of each preset that opens, from 180° in steps of 0.1°.
/// While [`Stacking::fits`] keeps the stacking, its layers lie where a
/// fresh analysis finds them, or the flap has turned by no more than the
/// limit; after that the stacking is analysed anew. With the corners alone
/// the stale layers stayed up to 1.2° (Suzanne) to 4.0° (Front Four).
#[test]
fn a_flap_that_opens_from_pressed_flat_leaves_its_stack_within_the_tilt_limit() {
    use paper_fold::{HingeAngle, Preset, fold, shape};
    use paper_geom::Angle;
    let exaggeration = shown_as_in_the_app();
    let limit = super::covers::MAX_TILT.degrees();
    // For each panel, the panels that lie on it.
    let lying = |stacking: &Stacking| -> Vec<Vec<usize>> {
        let sorted = |mut panels: Vec<usize>| {
            panels.sort_unstable();
            panels
        };
        stacking.panels.iter().map(|stack| sorted(stack.covers.iter().map(|cover| cover.panel).collect())).collect()
    };
    for preset in Preset::ALL {
        let program = preset.program();
        let packet = fold(&program).expect("a preset folds");
        let pressed = shape(&packet, &program.shape).expect("a preset takes its shape");
        let stacking = Stacking::analyse(&pressed, exaggeration);
        let opened = |step: usize, by: f64| {
            let mut open = program.shape.clone();
            open.hinges.push(HingeAngle { step, angle: Angle::from_degrees(180.0 - by) });
            shape(&packet, &open).ok().filter(|geometry| *geometry != pressed)
        };
        let shaped: Vec<usize> = program.shape.hinges.iter().map(|hinge| hinge.step).collect();
        let step = (0..program.steps.len())
            .rev()
            .find(|&step| program.steps[step].is_fold() && !shaped.contains(&step) && opened(step, 0.1).is_some())
            .expect("a fold pressed flat opens");
        let mut analysed_anew = false;
        for tenths in 1..=100 {
            let by = f64::from(tenths) / 10.0;
            let Some(open) = opened(step, by) else { break };
            if !stacking.fits(&open, exaggeration) {
                analysed_anew = true;
                break;
            }
            let stale = lying(&Stacking::analyse(&open, exaggeration)) != lying(&stacking);
            assert!(
                !stale || by <= limit + 1e-9,
                "{}: the layers of the pressed fold are kept at {by:.1}°",
                preset.name()
            );
        }
        assert!(analysed_anew, "{}: the opening fold of step {step} kept its stacking up to 10°", preset.name());
    }
}

/// The shade inside folds at a vertex, as the paper shader works it out.
fn crevice_shade((vertex, shading): (&PaperVertex, &FoldShading)) -> f32 {
    let smoothstep = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    (shading.crevice_depth.iter().zip(vertex.crevice_distance))
        .map(|(depth, distance)| depth * (1.0 - smoothstep(distance)))
        .fold(0.0, f32::max)
}

/// Each preset pressed flat: the shade of a fold lies under its flap
/// (D66). A face where no layer lies on it, nor within the darkened
/// band beside one, is not shaded by any fold, however near a crease.
/// The faces that a closed fold shades still exist: under the flaps.
#[test]
fn pressed_flat_the_shade_of_a_fold_lies_under_its_flap() {
    let exaggeration = shown_as_in_the_app();
    let presets: Vec<Folded> = corpus().into_iter().filter(|folded| folded.name.starts_with("presets")).collect();
    assert_eq!(presets.len(), paper_fold::Preset::ALL.len(), "every preset folds");
    for folded in &presets {
        let flat = &folded.geometries()[0];
        let band = Shown::new(flat.paper().thickness.metres(), exaggeration).band() as f32;
        let mesh = PaperMesh::build(flat, exaggeration);
        let open = shaded(&mesh).filter(|(v, _)| is_face(v) && v.covered >= band * 0.999);
        let darkest = open.map(crevice_shade).fold(0.0, f32::max);
        assert!(darkest < 0.02, "{}: a face in the open has {darkest:.3} of the shade of a fold", folded.name);
        let under = shaded(&mesh).filter(|&(v, s)| is_face(v) && crevice_shade((v, s)) > 0.5).count();
        assert!(under > 0, "{}: no fold shades the face it closes over", folded.name);
    }
}

/// The point of a triangle closest to `point`, as weights of its corners.
fn closest_on_triangle(point: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let normal = (b - a).cross(c - a);
    let foot = point - normal * normal.dot(point - a) / normal.length_squared();
    let area = |p: DVec3, q: DVec3, r: DVec3| (q - p).cross(r - p).dot(normal);
    let whole = area(a, b, c);
    let inside = [area(foot, b, c), area(a, foot, c), area(a, b, foot)].map(|part| part / whole);
    if inside.iter().all(|&w| w >= 0.0) {
        return inside;
    }
    // Outside: the closest point of the nearest edge.
    let on_edge = |p: DVec3, q: DVec3| ((point - p).dot(q - p) / (q - p).length_squared()).clamp(0.0, 1.0);
    let candidates = [
        {
            let t = on_edge(a, b);
            [1.0 - t, t, 0.0]
        },
        {
            let t = on_edge(b, c);
            [0.0, 1.0 - t, t]
        },
        {
            let t = on_edge(c, a);
            [t, 0.0, 1.0 - t]
        },
    ];
    let at = |w: &[f64; 3]| a * w[0] + b * w[1] + c * w[2];
    candidates.into_iter().min_by(|x, y| at(x).distance(point).total_cmp(&at(y).distance(point))).unwrap_or(inside)
}

/// A plane that is mirror-symmetric across `z = 0` gives a mirror-
/// symmetric mesh with the thickness exaggerated: the mirror image of
/// every vertex lies on the mesh, where the mesh has the mirrored normal.
/// Flat faces may be cut into triangles differently on the two sides.
/// Checked on every plane of the presets and the corpus whose paper is
/// symmetric.
#[test]
fn a_symmetric_plane_gives_a_symmetric_mesh() {
    // f32 positions of a plane some 30 cm long.
    const APART: f64 = 1e-6;
    let mut symmetric = Vec::new();
    for folded in corpus() {
        for geometry in folded.geometries().iter().filter(|geometry| mirror_symmetric(geometry)) {
            let mesh = PaperMesh::build(geometry, shown_as_in_the_app());
            let cell = 2e-3;
            let mut grid = Grid::new(cell);
            for triangle in triangles(&mesh) {
                grid.insert(box3(&[0, 1, 2].map(|i| position(&triangle[i])), APART), triangle);
            }
            for vertex in vertices(&mesh) {
                let (image, image_normal) = (mirrored(position(vertex)), mirrored(normal(vertex)));
                let partner = grid.near(image).any(|triangle| {
                    let corners = [0, 1, 2].map(|i| position(&triangle[i]));
                    let w = closest_on_triangle(image, corners);
                    let at = corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2];
                    let there = (0..3).map(|i| normal(&triangle[i]) * w[i]).sum::<DVec3>().normalize_or_zero();
                    at.distance(image) < APART && there.distance(image_normal) < 1e-2
                });
                let nearest = grid
                    .near(image)
                    .map(|triangle| {
                        let corners = [0, 1, 2].map(|i| position(&triangle[i]));
                        let w = closest_on_triangle(image, corners);
                        (corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2]).distance(image)
                    })
                    .fold(f64::MAX, f64::min);
                assert!(partner, "{}: no mesh at the mirror image of {vertex:?}, nearest {nearest}", folded.name);
            }
            symmetric.push(folded.name.clone());
        }
    }
    assert!(symmetric.iter().any(|name| name.ends_with("classic_dart.ron")), "symmetric planes: {symmetric:?}");
}

/// Distance from `point` to a panel, a flat convex polygon.
fn distance_to_panel(panel: &Panel, point: DVec3) -> f64 {
    let outline = panel.outline();
    let normal = panel.normal();
    let height = normal.dot(point - outline[0]);
    let foot = point - normal * height;
    let n = outline.len();
    let inside = (0..n).all(|i| (outline[(i + 1) % n] - outline[i]).cross(foot - outline[i]).dot(normal) >= 0.0);
    if inside {
        return height.abs();
    }
    (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let t = ((point - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            point.distance(a.lerp(b, t))
        })
        .fold(f64::INFINITY, f64::min)
}

/// No vertex lies farther from the paper than its stacks, exaggerated,
/// reach: a face, rim or joint that strays from the panels would show as
/// a stray strip. The bound is the shown thickness of the most layers
/// that lie on each other anywhere on the plane, and one more for the
/// bulge of a joint.
#[test]
fn every_vertex_stays_near_the_paper() {
    let exaggeration = shown_as_in_the_app();
    let mut checked = 0;
    for folded in corpus() {
        for geometry in folded.geometries() {
            let stacking = Stacking::analyse(&geometry, exaggeration);
            let mesh = PaperMesh::with_stacking(&geometry, exaggeration, &stacking);
            let layers = stacking.panels.iter().map(|stack| stack.max_layers).max().unwrap_or(1);
            let reach = f64::from(layers + 1) * geometry.paper().thickness.metres() * exaggeration.factor();
            // Each panel in every cell its box, grown by the reach, touches.
            let mut grid = Grid::new(0.01);
            for panel in geometry.panels() {
                grid.insert(box3(panel.outline(), reach), panel);
            }
            for vertex in vertices(&mesh) {
                let point = position(vertex);
                let distance =
                    grid.near(point).map(|panel| distance_to_panel(panel, point)).fold(f64::INFINITY, f64::min);
                assert!(
                    distance <= reach + 1e-6,
                    "{}: a vertex lies {distance} m from the paper, more than {reach} m: {vertex:?}",
                    folded.name
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 20, "only {checked} planes checked");
}

#[test]
fn paper_coordinates_stay_on_the_sheet() {
    let geometry = dart();
    let size = geometry.paper().size;
    // Widened by the rounding to f32.
    let on_sheet = |value: f32, length: f64| (-1e-6..=length + 1e-6).contains(&f64::from(value));
    let mesh = mesh(&geometry);
    for vertex in vertices(&mesh) {
        let [u, v] = vertex.paper;
        assert!(on_sheet(u, size.width) && on_sheet(v, size.height), "({u}, {v}) lies off the sheet");
    }
}

#[test]
fn a_sheet_of_another_size_keeps_its_faces_inside_its_outline() {
    let paper = Paper {
        size: SheetSize { width: 0.1, height: 0.1 },
        grammage: Grammage::from_gsm(80.0),
        thickness: Thickness::from_mm(0.1),
    };
    let outline = vec![DVec3::ZERO, DVec3::Z * 0.1, DVec3::new(0.1, 0.0, 0.1), DVec3::X * 0.1];
    let points = vec![DVec2::ZERO, DVec2::X * 0.1, DVec2::ONE * 0.1, DVec2::Y * 0.1];
    let panel = Panel::new(outline, points, 2).expect("a valid panel");
    let mesh = mesh(&PlaneGeometry::new(paper, vec![panel]));
    for vertex in vertices(&mesh).filter(|v| is_face(v)) {
        let p = position(vertex);
        assert!((-1e-7..=0.1 + 1e-7).contains(&p.x) && (-1e-7..=0.1 + 1e-7).contains(&p.z));
    }
}

/// A preset as the app shows it: folded and shaped.
fn preset_geometry(preset: paper_fold::Preset) -> PlaneGeometry {
    paper_fold::build(&preset.program()).expect("every preset builds")
}

/// The two walls of a plane's keel: the outermost panels of the upright
/// stack around the plane of symmetry (`z = 0`), the one at `-z` first.
/// `None` for a plane without a keel.
pub(super) fn keel_walls(geometry: &PlaneGeometry) -> Option<(usize, usize)> {
    use super::stack::stacks;
    let stacking = Stacking::analyse(geometry, shown_as_in_the_app());
    let panels = geometry.panels();
    let found = stacks(panels, |index| stacking.panels[index].links());
    let keel = found.into_iter().filter(|members| members.len() >= 2).find(|members| {
        let upright = members.iter().all(|&i| panels[i].normal().z.abs() > 0.999);
        let z = |i: usize| panels[i].outline()[0].z;
        upright && members.iter().any(|&i| z(i) < 0.0) && members.iter().any(|&i| z(i) > 0.0)
    })?;
    let z = |i: &&usize| panels[**i].outline()[0].z;
    let low = *keel.iter().min_by(|a, b| z(a).total_cmp(&z(b)))?;
    let high = *keel.iter().max_by(|a, b| z(a).total_cmp(&z(b)))?;
    Some((low, high))
}

/// Where a line along `z` through `(x, y)` meets the faces of panel
/// `panel` of the mesh: the `z` of each crossing.
fn crossings_along_z(mesh: &PaperMesh, panel: usize, (x, y): (f64, f64)) -> Vec<f64> {
    let moved = mesh.moved_vertices();
    let mut hits = Vec::new();
    for (triangle, kept) in moved.chunks_exact(3).zip(mesh.vertices.chunks_exact(3)) {
        if kept[0].panel as usize != panel || !kept.iter().all(is_face) {
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|i| position(&triangle[i]));
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area.abs() < 1e-14 {
            continue;
        }
        let wb = ((x - a.x) * (c.y - a.y) - (c.x - a.x) * (y - a.y)) / area;
        let wc = ((b.x - a.x) * (y - a.y) - (x - a.x) * (b.y - a.y)) / area;
        if wb >= 0.0 && wc >= 0.0 && wb + wc <= 1.0 {
            hits.push(a.z + (b.z - a.z) * wb + (c.z - a.z) * wc);
        }
    }
    hits
}

/// The widest gap between neighbouring layers of a keel, from one wall's
/// inner face to the other's, drawn with `exaggeration`: at points 2 mm
/// apart on both walls, half a millimetre from where any layer of the keel
/// ends, and outside the band beside the creases of its layers, where they
/// keep their joints. With the number of points measured. `None` for a
/// plane without a keel.
pub(super) fn keel_gap(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Option<(f64, usize)> {
    let (low, high) = keel_walls(geometry)?;
    let panels = geometry.panels();
    let mesh = PaperMesh::build(geometry, exaggeration);
    let stacking = Stacking::analyse(geometry, exaggeration);
    let band = Shown::new(geometry.paper().thickness.metres(), exaggeration).band();
    let flat = |panel: &Panel| -> Vec<DVec2> { panel.outline().iter().map(|p| DVec2::new(p.x, p.y)).collect() };
    let polygon = |panel: &Panel| ConvexPolygon::new(flat(panel)).ok();
    let (wall, other) = (polygon(&panels[low])?, polygon(&panels[high])?);
    // The other layers of the keel, and the walls' creases.
    let mut members: Vec<usize> =
        stacking.panels[low].covers.iter().chain(&stacking.panels[high].covers).map(|cover| cover.panel).collect();
    members.extend([low, high]);
    members.sort_unstable();
    members.dedup();
    let inner: Vec<ConvexPolygon> =
        members.iter().filter(|&&i| i != low && i != high).filter_map(|&i| polygon(&panels[i])).collect();
    let creases: Vec<(DVec2, DVec2)> = members
        .iter()
        .flat_map(|&layer| stacking.panels[layer].matches.iter().flatten())
        .map(|found| {
            let outline = flat(&panels[found.a.panel]);
            let (a, b) = (outline[found.a.edge], outline[(found.a.edge + 1) % outline.len()]);
            (a.lerp(b, found.a.from), a.lerp(b, found.a.to))
        })
        .collect();
    let clear = |point: DVec2| {
        let within = |(a, b): (DVec2, DVec2), reach: f64| {
            let along = b - a;
            let share = ((point - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            point.distance(a + along * share) < reach
        };
        let near_end = inner.iter().any(|layer| layer.edges().any(|edge| within(edge, 5e-4)));
        let near_crease = creases.iter().any(|&crease| within(crease, band + 5e-4));
        wall.contains(point) && other.contains(point) && !near_end && !near_crease
    };
    let (min, max) = wall.vertices().iter().fold((DVec2::MAX, DVec2::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let step = 0.002;
    let mut widest: (f64, usize) = (0.0, 0);
    let mut x = min.x + step / 2.0;
    while x < max.x {
        let mut y = min.y + step / 2.0;
        while y < max.y {
            if clear(DVec2::new(x, y)) {
                // Each layer there, from its lower face to its upper one.
                let mut layers: Vec<(f64, f64)> = members
                    .iter()
                    .map(|&panel| crossings_along_z(&mesh, panel, (x, y)))
                    .filter(|hits| hits.len() >= 2)
                    .map(|hits| hits.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &z| (lo.min(z), hi.max(z))))
                    .collect();
                layers.sort_by(|a, b| a.0.total_cmp(&b.0));
                let gap = layers.windows(2).map(|pair| pair[1].0 - pair[0].1).fold(0.0, f64::max);
                widest = (widest.0.max(gap), widest.1 + 1);
            }
            y += step;
        }
        x += step;
    }
    Some(widest)
}

/// How far each fold between two stacks is drawn from the real fold grown
/// by the exaggeration about its axis (D102): across the crease, the
/// distance between the drawn ends of the two panels against `factor`
/// times the real one. The largest over all creases between stacks, in
/// metres.
pub(super) fn fold_offset(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> f64 {
    use super::stack::{edge_middle, stacks};
    let panels = geometry.panels();
    let stacking = Stacking::analyse(geometry, exaggeration);
    let lifts = lifts(panels, &stacking, geometry.paper().thickness.metres(), exaggeration);
    let found = stacks(panels, |index| stacking.panels[index].links());
    let mut stack_of = vec![0; panels.len()];
    for (number, members) in found.iter().enumerate() {
        members.iter().for_each(|&index| stack_of[index] = number);
    }
    stacking
        .panels
        .iter()
        .flat_map(|stack| stack.matches.iter().flatten())
        .filter(|found| stack_of[found.a.panel] != stack_of[found.b.panel])
        .map(|found| {
            let (p, q) = (&panels[found.a.panel], &panels[found.b.panel]);
            let real = edge_middle(p, found.a) - edge_middle(q, found.b);
            let drawn = real + lifts[found.a.panel] - lifts[found.b.panel];
            let outline = p.outline();
            let axis = (outline[(found.a.edge + 1) % outline.len()] - outline[found.a.edge]).normalize();
            let off = drawn - real * exaggeration.factor();
            (off - axis * axis.dot(off)).length()
        })
        .fold(0.0, f64::max)
}

/// The layers of every keel touch from wall to wall (D94): no gap between
/// neighbouring layers, so the two walls touch where only they lie, drawn
/// at the paper's real thickness and as the app draws it.
#[test]
fn the_layers_of_every_keel_touch_from_wall_to_wall() {
    let mut keels = 0;
    for preset in paper_fold::Preset::ALL {
        let geometry = preset_geometry(preset);
        for exaggeration in [Exaggeration::new(1.0).expect("a factor"), shown_as_in_the_app()] {
            let Some((gap, measured)) = keel_gap(&geometry, exaggeration) else { continue };
            keels += 1;
            assert!(measured > 0, "{}: no point measured", preset.id());
            assert!(gap < 1e-6, "{} at {}: layers of the keel lie {gap} apart", preset.id(), exaggeration.factor());
        }
    }
    assert!(keels >= 8, "only {keels} keels measured");
}

/// Where a stack hangs on another at a crease, the drawn fold is the real
/// fold grown by the exaggeration (D102): a wing meets the keel wall it is
/// folded from without a lip and without reaching into it, at the nose and
/// at the tail. Checked on every preset.
#[test]
fn every_fold_between_stacks_is_the_real_fold_grown() {
    for preset in paper_fold::Preset::ALL {
        let offset = fold_offset(&preset_geometry(preset), shown_as_in_the_app());
        assert!(offset < 1e-5, "{}: a fold lies {:.3} mm off", preset.id(), offset * 1e3);
    }
}

/// The plane of 24 random steps (1,242 panels) stays within the bounds of
/// the breaking test of D94: at most twice the triangles and vertices of
/// the mesh before steps and risers (828,912 and 2,516,328), and at most
/// twice its time for the analysis and the mesh together (3.0 s in a
/// release build on the build machine).
#[test]
#[ignore = "takes minutes in a test build; run with --release"]
fn a_plane_of_many_steps_stays_within_the_bounds_of_its_breaking_test() {
    use paper_fold::{Shape, shape};
    let (steps, packet) = probe::random_packet(9, 30);
    assert_eq!(steps, 24, "the generator still makes the same plane");
    let geometry = shape(&packet, &Shape::default()).expect("the plane shapes");
    assert_eq!(geometry.panels().len(), 1242);
    let exaggeration = shown_as_in_the_app();
    let start = std::time::Instant::now();
    let stacking = Stacking::analyse(&geometry, exaggeration);
    let mesh = PaperMesh::with_stacking(&geometry, exaggeration, &stacking);
    let taken = start.elapsed();
    let drawn = mesh.vertices.chunks_exact(3).filter(|triangle| !is_padding(triangle)).count();
    assert!(drawn <= 2 * 828_912, "{drawn} triangles");
    assert!(mesh.vertices.len() <= 2 * 2_516_328, "{} vertices", mesh.vertices.len());
    assert!(taken.as_secs_f64() <= 2.0 * 3.02, "analysis and mesh took {taken:?}");
}

mod probe;
