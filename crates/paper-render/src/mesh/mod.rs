//! The paper mesh: from [`PlaneGeometry`] to triangles for the GPU (D15).
//!
//! Each panel becomes a front face and a back face, offset by half the shown
//! thickness along its normal. Exaggerating the thickness spreads each stack
//! of layers from one height, so the faces of neighbouring layers touch
//! instead of crossing (see [`lifts`]).
//!
//! The vertices of a panel stay where the panel lay when the mesh was built.
//! When panels only move, as a flap that turns about its fold does, the mesh
//! keeps its vertices and hands out one rigid motion per panel
//! ([`PaperMesh::follow`]); the vertex shader applies it. Only the joints
//! between panels that moved against each other are made anew.
//!
//! Where two panels meet along a crease, a joint follows the paper around the
//! fold from one panel to the other, one curved surface per side of the paper.
//! Where the panels lie at different heights of the stack, the joint spans
//! the gap, so a fold over many layers stays closed. A sheet edge gets a flat
//! wall; a crease without a partner panel gets a half-round cap.
//!
//! The faces are cut where other layers of the same stack begin, so each
//! piece knows how many layers lie there (for the light that shines through)
//! and how far it is from the edge of a layer lying on it (for the darkening
//! between close layers). The mesh stays in the plane frame; the renderer
//! places it with the plane's pose.

mod covers;
mod creases;
mod crevice;
mod edges;
mod faces;
mod flat;
mod pile;
mod sag;
mod shown;
mod stack;
mod stacking;
mod vertex;

use std::ops::Range;

use glam::{DAffine3, DMat3};
use paper_fold::{Panel, PlaneGeometry};
use paper_geom::DVec3;

use crate::Exaggeration;

use creases::CreaseMatch;
use crevice::{CreviceSlots, SIDES, edge_bends};
use edges::{EdgePiece, JOINT_VERTICES, joint, open_parts, rim};
use faces::{FaceShade, RunKind, edge_steps, faces_of, flat_pieces, stepped_over};
use flat::PanelFrame;
pub use pile::DrawnPile;
use pile::lifts;
pub(crate) use shown::Shown;
pub(crate) use stacking::Stacking;
use vertex::{CREVICE_ROOM, Corner, oriented};
pub(crate) use vertex::{FoldShading, MotionRows, PaperVertex, wgsl_constants};

/// Where a panel lies, with its lift: a frame in its plane. Two placements
/// of the same panel give the rigid motion between them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    origin: DVec3,
    /// The columns are two directions in the panel's plane and its normal.
    axes: DMat3,
}

impl Placement {
    fn new(panel: &Panel, lift: DVec3) -> Self {
        let frame = PanelFrame::new(panel);
        Placement { origin: frame.origin + lift, axes: DMat3::from_cols(frame.u, frame.v, panel.normal()) }
    }

    /// The motion that carries a panel lying here to `to`.
    fn motion_to(&self, to: &Placement) -> DAffine3 {
        let turn = to.axes * self.axes.transpose();
        DAffine3 { matrix3: turn, translation: to.origin - turn * self.origin }
    }

    /// Where `other` lies as seen from here: its origin, its first direction
    /// and its normal in this frame. Equal for two pairs of placements
    /// exactly when the pairs differ by one rigid motion.
    fn relative(&self, other: &Placement) -> [DVec3; 3] {
        let into = self.axes.transpose();
        [into * (other.origin - self.origin), into * other.axes.x_axis, into * other.axes.z_axis]
    }
}

/// True if two results of [`Placement::relative`] differ by rounding only.
fn same_relative(a: &[DVec3; 3], b: &[DVec3; 3]) -> bool {
    // Rigid motions of whole parts move these by rounding only.
    const MOVED: f64 = 1e-9;
    a.iter().zip(b).all(|(a, b)| a.abs_diff_eq(*b, MOVED))
}

/// The face vertices of one panel, in runs that share an edge and a side.
#[derive(Debug, Clone, PartialEq)]
struct PanelFaces {
    vertices: Range<usize>,
    runs: Vec<FaceRun>,
    /// The crevice slots of the face along the normal, and of the other.
    slots: [CreviceSlots; 2],
}

impl PanelFaces {
    /// Each run with its range of vertices.
    fn runs(&self) -> impl Iterator<Item = (FaceRun, Range<usize>)> + '_ {
        self.runs.iter().scan(self.vertices.start, |start, run| {
            let range = *start..run.end;
            *start = run.end;
            Some((*run, range))
        })
    }
}

/// Face vertices of one fan triangle and one side of the paper: they end
/// before vertex `end` and start where the run before them ends.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FaceRun {
    end: usize,
    /// The edge of the panel whose crease these vertices show.
    edge: usize,
    /// 1 on the face along the panel's normal, -1 on the other.
    side: f64,
    /// Face pieces take the shade of the folds over them, risers none.
    kind: RunKind,
}

/// The room a joint has in the vertex list, and what it was made for.
#[derive(Debug, Clone, PartialEq)]
struct JointPlace {
    found: CreaseMatch,
    layers: u32,
    vertices: Range<usize>,
    /// [`Placement::relative`] of its two panels when it was made.
    relative: [DVec3; 3],
}

/// What [`PaperMesh::follow`] did to the vertices.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Followed {
    /// These ranges of [`PaperMesh::vertices`] and of [`PaperMesh::shading`]
    /// changed; the rest only moves with its panel.
    Patched { vertices: Vec<Range<usize>>, shading: Vec<Range<usize>> },
    /// A joint outgrew its room, so every vertex was made anew.
    Rebuilt,
}

/// A triangle list; every three vertices form one triangle, counter-clockwise
/// seen from where the normals point. A triangle whose corners coincide is
/// padding and draws nothing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PaperMesh {
    /// Each vertex lies where its panel lay when the mesh was built.
    pub vertices: Vec<PaperVertex>,
    /// What the folds' angles set, one per vertex.
    pub shading: Vec<FoldShading>,
    /// Where each panel lay then.
    built: Vec<Placement>,
    /// From where each panel lay then to where it lies now.
    motions: Vec<DAffine3>,
    /// The box around each panel's vertices, where the panel lay then.
    boxes: Vec<(DVec3, DVec3)>,
    faces: Vec<PanelFaces>,
    joints: Vec<JointPlace>,
}

impl PaperMesh {
    /// The mesh of `geometry` from scratch. The renderer keeps the stacking
    /// instead and calls [`PaperMesh::with_stacking`].
    #[cfg(test)]
    pub fn build(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Self {
        PaperMesh::with_stacking(geometry, exaggeration, &Stacking::analyse(geometry, exaggeration))
    }

    /// The mesh of `geometry`, with `stacking` worked out for it, or for a
    /// geometry it [fits](Stacking::fits). Its vertices lie where the panels
    /// of `geometry` lie, so every motion is the identity.
    pub fn with_stacking(geometry: &PlaneGeometry, exaggeration: Exaggeration, stacking: &Stacking) -> Self {
        let thickness = geometry.paper().thickness.metres();
        let shown = Shown::new(thickness, exaggeration);
        let panels = geometry.panels();
        let lifts = lifts(panels, stacking, thickness, exaggeration);
        let built: Vec<Placement> =
            panels.iter().zip(&lifts).map(|(panel, &lift)| Placement::new(panel, lift)).collect();
        let in_place = DAffine3::IDENTITY;
        let mut vertices = Vec::new();
        let mut shading = Vec::new();
        let mut faces = Vec::with_capacity(panels.len());
        let mut joints = Vec::new();
        let mut boxes = Vec::with_capacity(panels.len());
        let frames: Vec<PanelFrame> = panels.iter().map(PanelFrame::new).collect();
        let flat: Vec<_> =
            panels.iter().zip(&stacking.panels).map(|(panel, stack)| flat_pieces(panel, &stack.pieces)).collect();
        // Most panels do not step at all.
        let stepping: Vec<bool> =
            stacking.panels.iter().map(|stack| stack.steps.iter().any(|&step| step != 0.0)).collect();
        for (index, panel) in panels.iter().enumerate() {
            let stack = &stacking.panels[index];
            // How far the layer of panel `other` has stepped over the piece
            // with these corners, at least and at most, along this panel's
            // normal.
            let stepped = |other: usize, corners: &[DVec3]| {
                if !stepping[other] {
                    return (0.0, 0.0);
                }
                let layer = (&panels[other], &frames[other]);
                stepped_over(layer, (&flat[other], &stacking.panels[other].steps), corners, panel.normal())
            };
            let bends = edge_bends(panels, index, &stack.kinds, &stack.matches, thickness);
            let slots = SIDES.map(|side| CreviceSlots::choose(&stack.folds, &bends, side));
            let first = vertices.len();
            let mut runs = Vec::new();
            let shade = FaceShade { bends: &bends, folds: &stack.folds, slots: &slots };
            let steps = &stack.steps;
            let pieces = (stack.pieces.as_slice(), stack.seams.as_slice());
            for run in faces_of(panel, lifts[index], &stack.sag, &shade, pieces, (steps, stepped), &shown) {
                push_triangles(&mut vertices, &mut shading, run.triangles, index, &in_place);
                runs.push(FaceRun { end: vertices.len(), edge: run.edge, side: run.side, kind: run.kind });
            }
            faces.push(PanelFaces { vertices: first..vertices.len(), runs, slots });
            for (edge, &kind) in stack.kinds.iter().enumerate() {
                let along = edge_steps(&stack.pieces, steps, edge);
                for (from, to) in open_parts(&stack.matches[edge]) {
                    // The rim follows the steps of the pieces along the edge.
                    for (from, to, step) in rim_parts(from, to, &along) {
                        let lift = lifts[index] + panel.normal() * step;
                        let piece = EdgePiece { panel, lift, edge, from, to };
                        let triangles = rim(&piece, kind, &shown, stack.max_layers);
                        push_triangles(&mut vertices, &mut shading, triangles, index, &in_place);
                    }
                }
            }
            for found in stack.matches.iter().flatten().filter(|m| m.a.panel < m.b.panel) {
                let layers = stack.max_layers.max(stacking.panels[found.b.panel].max_layers);
                let start = vertices.len();
                let triangles = joint(panels, &lifts, found, &shown, layers);
                push_triangles(&mut vertices, &mut shading, triangles, index, &in_place);
                if vertices.len() > start {
                    vertices.resize(start + JOINT_VERTICES, PaperVertex::padding(index as f32));
                    shading.resize(start + JOINT_VERTICES, FoldShading::default());
                }
                let relative = built[index].relative(&built[found.b.panel]);
                joints.push(JointPlace { found: *found, layers, vertices: start..vertices.len(), relative });
            }
            boxes.push(box_around(&vertices[first..]));
        }
        PaperMesh { vertices, shading, motions: vec![in_place; built.len()], built, boxes, faces, joints }
    }

    /// Brings the mesh to `geometry`, which `stacking` must
    /// [fit](Stacking::fits): the panels get their new motions, and what
    /// lies between panels that moved against each other is made anew, in
    /// the room it has. That is the joint around their fold, and the
    /// [`FoldShading`] of their faces, which shows how far the fold is open.
    /// The rest of a face vertex is fixed on the paper and stays.
    pub fn follow(&mut self, geometry: &PlaneGeometry, exaggeration: Exaggeration, stacking: &Stacking) -> Followed {
        let thickness = geometry.paper().thickness.metres();
        let shown = Shown::new(thickness, exaggeration);
        let panels = geometry.panels();
        let lifts = lifts(panels, stacking, thickness, exaggeration);
        let placed: Vec<Placement> =
            panels.iter().zip(&lifts).map(|(panel, &lift)| Placement::new(panel, lift)).collect();
        let motions: Vec<DAffine3> = self.built.iter().zip(&placed).map(|(from, to)| from.motion_to(to)).collect();
        let (mut changed, mut shaded) = (Vec::new(), Vec::new());
        let mut turned = vec![false; panels.len()];
        for k in 0..self.joints.len() {
            let place = &self.joints[k];
            let (a, b) = (place.found.a.panel, place.found.b.panel);
            let relative = placed[a].relative(&placed[b]);
            if same_relative(&relative, &place.relative) {
                continue;
            }
            let room = place.vertices.clone();
            // A joint lies in no fold: its shading stays all zero.
            let (mut fresh, mut unshaded) = (Vec::new(), Vec::new());
            let triangles = joint(panels, &lifts, &place.found, &shown, place.layers);
            push_triangles(&mut fresh, &mut unshaded, triangles, a, &motions[a].inverse());
            if fresh.len() > room.len() {
                *self = PaperMesh::with_stacking(geometry, exaggeration, stacking);
                return Followed::Rebuilt;
            }
            let (low, high) = box_around(&fresh);
            self.boxes[a] = (self.boxes[a].0.min(low), self.boxes[a].1.max(high));
            fresh.resize(room.len(), PaperVertex::padding(a as f32));
            self.vertices[room.clone()].copy_from_slice(&fresh);
            changed.push(room);
            self.joints[k].relative = relative;
            (turned[a], turned[b]) = (true, true);
        }
        let PaperMesh { vertices, shading, faces, .. } = self;
        for index in (0..panels.len()).filter(|&index| turned[index]) {
            let stack = &stacking.panels[index];
            let bends = edge_bends(panels, index, &stack.kinds, &stack.matches, thickness);
            let faces = &mut faces[index];
            for (k, side) in SIDES.into_iter().enumerate() {
                let slots = CreviceSlots::choose(&stack.folds, &bends, side);
                if slots != faces.slots[k] {
                    // Another fold now needs a slot: the distances of this
                    // face are written anew. Only a face inside more than
                    // CREVICE_ROOM folds can get here.
                    faces.slots[k] = slots;
                    let shaded_runs = faces.runs().filter(|(run, _)| run.side == side && run.kind == RunKind::Face);
                    for (_, range) in shaded_runs {
                        for vertex in &mut vertices[range] {
                            let paper = glam::Vec2::from(vertex.paper).as_dvec2();
                            vertex.crevice_distance = slots.distances(&stack.folds, paper).map(|d| d as f32);
                        }
                    }
                    changed.push(faces.vertices.clone());
                }
            }
            let depths = [0, 1].map(|k| faces.slots[k].depths(&stack.folds, &bends, SIDES[k]));
            for (run, range) in faces.runs() {
                let bend = &bends[run.edge];
                shading[range].fill(FoldShading {
                    crease: if bend.crease { 1.0 } else { 0.0 },
                    bend: (bend.bend * run.side) as f32,
                    crevice_depth: match run.kind {
                        RunKind::Face => depths[usize::from(run.side < 0.0)].map(|depth| depth as f32),
                        RunKind::Riser => [0.0; CREVICE_ROOM],
                    },
                });
            }
            shaded.push(faces.vertices.clone());
        }
        self.motions = motions;
        Followed::Patched { vertices: changed, shading: shaded }
    }

    /// The motion of each panel from where its vertices lie to where the
    /// panel lies now, in the plane frame.
    pub fn motions(&self) -> impl ExactSizeIterator<Item = MotionRows> + '_ {
        self.motions.iter().map(|motion| {
            let (turn, shift) = (motion.matrix3, motion.translation);
            [0, 1, 2].map(|row| {
                [turn.x_axis[row] as f32, turn.y_axis[row] as f32, turn.z_axis[row] as f32, shift[row] as f32]
            })
        })
    }

    /// The corners of the boxes around the panels where they lie now, in
    /// the plane frame: every vertex lies in their hull.
    pub fn box_corners(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.boxes.iter().zip(&self.motions).filter(|((low, high), _)| low.cmple(*high).all()).flat_map(
            |(&(low, high), motion)| {
                (0..8).map(move |corner| {
                    let pick = |bit: usize, axis: usize| if corner & bit == 0 { low[axis] } else { high[axis] };
                    motion.transform_point3(DVec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
                })
            },
        )
    }

    /// How many panels the mesh has motions for.
    pub fn panels(&self) -> usize {
        self.motions.len()
    }

    /// The vertices where they lie now, in the plane frame: what the vertex
    /// shader makes of them, each with the index of panel 0, to be drawn
    /// with a motion there that leaves it in place.
    pub fn moved_vertices(&self) -> Vec<PaperVertex> {
        self.vertices
            .iter()
            .map(|vertex| {
                let motion = &self.motions[vertex.panel as usize];
                let position = motion.transform_point3(glam::Vec3::from(vertex.position).as_dvec3());
                let normal = motion.matrix3 * glam::Vec3::from(vertex.normal).as_dvec3();
                PaperVertex {
                    position: position.as_vec3().to_array(),
                    normal: normal.as_vec3().to_array(),
                    panel: 0.0,
                    ..*vertex
                }
            })
            .collect()
    }
}

/// Appends `triangles` as vertices of panel `panel`, each brought by
/// `to_built` to where the panel lay when the mesh was built, and their
/// shading.
///
/// Cutting and the joints can leave slivers without area; they draw nothing
/// and are left out. Tested after the narrowing to `f32`, which can flatten
/// more.
fn push_triangles(
    vertices: &mut Vec<PaperVertex>,
    shading: &mut Vec<FoldShading>,
    triangles: Vec<[Corner; 3]>,
    panel: usize,
    to_built: &DAffine3,
) {
    let placed = |corner: Corner| Corner {
        position: to_built.transform_point3(corner.position),
        normal: to_built.matrix3 * corner.normal,
        ..corner
    };
    let narrowed = triangles
        .into_iter()
        .map(|triangle| oriented(triangle.map(placed)).map(|corner| corner.vertex(panel as f32)))
        .filter(|[(a, _), (b, _), (c, _)]| {
            let [a, b, c] = [a, b, c].map(|v| glam::Vec3::from(v.position));
            (b - a).cross(c - a).length() > 1e-12
        });
    for (vertex, shade) in narrowed.flatten() {
        vertices.push(vertex);
        shading.push(shade);
    }
}

/// The parts of `from..to` along an edge, each with the step of the piece
/// beside it: `along` are the parts the pieces touch, in order
/// ([`edge_steps`]). Where no piece touches, the part takes no step;
/// neighbouring parts with the same step are one.
fn rim_parts(from: f64, to: f64, along: &[(f64, f64, f64)]) -> Vec<(f64, f64, f64)> {
    let mut stops: Vec<f64> = along.iter().flat_map(|&(a, b, _)| [a, b]).filter(|&s| s > from && s < to).collect();
    stops.extend([from, to]);
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    stops
        .windows(2)
        .map(|part| {
            let middle = (part[0] + part[1]) / 2.0;
            let step = along.iter().find(|&&(a, b, _)| a <= middle && middle <= b).map_or(0.0, |&(_, _, step)| step);
            (part[0], part[1], step)
        })
        .fold(Vec::new(), |mut parts: Vec<(f64, f64, f64)>, (from, to, step)| {
            match parts.last_mut() {
                // Parts that take the same step are one wall.
                Some(last) if last.2 == step => last.1 = to,
                _ => parts.push((from, to, step)),
            }
            parts
        })
}

/// True for a triangle of [`PaperVertex::padding`].
fn is_padding(triangle: &[PaperVertex; 3]) -> bool {
    triangle[0].position == triangle[1].position && triangle[1].position == triangle[2].position
}

/// The box around the triangles of `vertices`, padding left out; without a
/// triangle it is a box without content, its low corner above its high one.
fn box_around(vertices: &[PaperVertex]) -> (DVec3, DVec3) {
    let shown = vertices.as_chunks::<3>().0.iter().filter(|triangle| !is_padding(triangle)).flatten();
    let points = shown.map(|vertex| glam::Vec3::from(vertex.position).as_dvec3());
    points.fold((DVec3::MAX, DVec3::MIN), |(low, high), point| (low.min(point), high.max(point)))
}

#[cfg(test)]
mod tests;
