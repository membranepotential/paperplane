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

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{DAffine3, DMat2, DMat3};
use paper_fold::{EdgeKind, Panel, PaperSide, PlaneGeometry};
use paper_geom::{ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

use crate::Exaggeration;

/// Segments of the half-round cap on a crease edge without a partner panel.
const CAP_SEGMENTS: usize = 4;
/// Segments of the curve of a joint around a fold.
const JOINT_SEGMENTS: usize = 6;
/// The vertices of the largest joint: two curved sides and two end walls,
/// each two triangles per segment. A joint that shows at all keeps this
/// many, so it can be made anew in place when its fold turns.
const JOINT_VERTICES: usize = 4 * JOINT_SEGMENTS * 2 * 3;
/// Parallel panels closer than this many paper thicknesses belong to one
/// stack. A stack of 30 layers is already thick for a paper plane; separate
/// parts of a plane lie farther apart.
const STACK_REACH_LAYERS: f64 = 32.0;
/// A fold opened less than this, in radians, is no fold: the two panels are
/// pieces of one flat layer, cut where the layers below them change.
const FLAT_ANGLE: f64 = 0.02;

/// The farthest the shade inside a fold reaches from its crease, in metres:
/// deep enough to darken the inner faces of a dart's keel. Nearer where the
/// paper folded over the face is narrower (see [`ClosingFold`]).
const CREVICE_REACH: f64 = 0.045;
/// Width over which the shade inside a fold fades beyond the sides of the
/// paper that hangs over the face, in metres: about the darkened band
/// beside a layer's edge ([`cover_band`]), so a flap pressed flat shows no
/// shade beside it that its edge does not already cast.
const CREVICE_SIDE_FADE: f64 = 0.002;
/// The folds a face's vertices can name for the shade inside them: the
/// width of a `vec4`. Of more folds a face keeps those whose shade shows
/// (see [`CreviceSlots::choose`]).
const CREVICE_ROOM: usize = 4;
/// A fold closed this far (see [`FoldShading::crevice_depth`]) is pressed
/// flat: within [`FLAT_ANGLE`] of lying on the face. Its shade lies under its
/// flap, where no one sees it.
const PRESSED_FLAT: f64 = 1.0 - FLAT_ANGLE / std::f64::consts::PI;

/// Width of the darkened band beside the edge of a layer lying on a face, in
/// metres: a little more than a millimetre plus a few shown thicknesses, so
/// the band grows with the step it stands for.
pub(crate) fn cover_band(shown_thickness: f64) -> f64 {
    0.0012 + 4.0 * shown_thickness
}

/// What part of the paper a vertex belongs to. The shader tints by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    /// A face of the paper, also where it bends around a fold.
    Face(PaperSide),
    /// The cut edge, or the rounded edge of a crease without a partner.
    Rim,
}

impl Surface {
    fn code(self) -> f32 {
        match self {
            Surface::Face(PaperSide::Front) => 0.0,
            Surface::Face(PaperSide::Back) => 1.0,
            Surface::Rim => 2.0,
        }
    }
}

/// The surface codes as WGSL constants, so the shader and the mesh agree.
pub(crate) fn wgsl_constants() -> String {
    [
        ("SURFACE_FRONT", Surface::Face(PaperSide::Front)),
        ("SURFACE_BACK", Surface::Face(PaperSide::Back)),
        ("SURFACE_RIM", Surface::Rim),
    ]
    .iter()
    .map(|(name, surface)| format!("const {name}: f32 = {:?};\n", surface.code()))
    .collect()
}

/// The part of a vertex of the paper mesh that stays as it was built while
/// the panels move, as the shader reads it. The part that the angles of the
/// folds set is a [`FoldShading`], in a vertex buffer of its own.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct PaperVertex {
    /// Plane frame, metres.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Paper coordinates in metres, for grain that stays continuous across folds.
    pub paper: [f32; 2],
    /// On a face: distance in metres to the one panel edge this triangle
    /// touches; the shader draws creases by it. On a rim: 0 at one face, 1 at
    /// the other, so the shader can mark where stacked layers meet.
    pub edge_distance: f32,
    /// How many layers of paper lie at this place, this one included.
    pub layers: f32,
    /// Distance in metres to the edge of the nearest layer lying on this
    /// face, at most [`cover_band`].
    pub covered: f32,
    /// [`Surface::code`].
    pub surface: f32,
    /// The index of the panel whose motion carries this vertex to where it
    /// lies now (see [`PaperMesh::motions`]): a whole number.
    pub panel: f32,
    /// On a face: for each fold in its [crevice slots](CreviceSlots), the
    /// distance from the fold's crease over the reach of its shade, or the
    /// distance beyond the sides of the flap over the fade, whichever is
    /// larger ([`ClosingFold::distance`]). The faces are cut along the
    /// flap's sides and where the fade ends, so each term is linear across
    /// a piece, and the shade follows the crease over the whole panel. 0
    /// elsewhere. It does not change while the fold turns.
    pub crevice_distance: [f32; CREVICE_ROOM],
}

impl PaperVertex {
    /// Locations 4, 5 and 11 are the [`FoldShading`]'s.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32, 6 => Float32,
        7 => Float32, 8 => Float32, 9 => Float32, 10 => Float32x4
    ];

    /// A vertex of a triangle without area, which draws nothing: it fills
    /// the room a joint keeps for its largest form.
    fn padding(panel: f32) -> Self {
        PaperVertex { panel, ..PaperVertex::zeroed() }
    }
}

/// The part of a vertex of the paper mesh that the angles of the folds set,
/// as the shader reads it: in a vertex buffer of its own, so that while a
/// fold turns only this is written, for the faces of the panels that turned
/// (D32, D66). Joints and rims keep theirs: they lie in no fold.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub(crate) struct FoldShading {
    /// 1 if the edge of [`PaperVertex::edge_distance`] is a crease, 0 if it
    /// is the edge of the sheet or the line where one flat layer steps over
    /// the edge of another.
    pub crease: f32,
    /// How far the paper turns at that crease, seen from this face: 0 for a
    /// crease that lies flat, 1 for a fold pressed flat. Positive where the
    /// crease is a ridge on this face (a mountain seen from here), negative
    /// where it is a groove (a valley).
    pub bend: f32,
    /// How far each fold of the face's crevice slots is closed over the
    /// face: 0 open flat, or opening away from it, 1 pressed flat. 0 for an
    /// empty slot and off the faces.
    pub crevice_depth: [f32; CREVICE_ROOM],
}

impl FoldShading {
    /// Between the locations of [`PaperVertex::ATTRIBUTES`].
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![4 => Float32, 5 => Float32, 11 => Float32x4];
}

/// A rigid motion as the vertex shader reads it: the three rows of the
/// matrix that turns and moves a point.
pub(crate) type MotionRows = [[f32; 4]; 3];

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
        for (index, panel) in panels.iter().enumerate() {
            let stack = &stacking.panels[index];
            let bends = edge_bends(panels, stack, index, thickness);
            let slots = SIDES.map(|side| CreviceSlots::choose(&stack.folds, &bends, side));
            let first = vertices.len();
            let mut runs = Vec::new();
            let shade = FaceShade { bends: &bends, folds: &stack.folds, slots: &slots };
            for (edge, side, triangles) in faces_of(panel, lifts[index], &shade, &stack.pieces, &shown) {
                push_triangles(&mut vertices, &mut shading, triangles, index, &in_place);
                runs.push(FaceRun { end: vertices.len(), edge, side });
            }
            faces.push(PanelFaces { vertices: first..vertices.len(), runs, slots });
            for (edge, &kind) in stack.kinds.iter().enumerate() {
                let mut covered: Vec<(f64, f64)> = stack.matches[edge].iter().map(|m| (m.a.from, m.a.to)).collect();
                covered.sort_by(|x, y| x.0.total_cmp(&y.0));
                for (from, to) in gaps(&covered) {
                    let piece = EdgePiece { panel, lift: lifts[index], edge, from, to };
                    let triangles = rim(&piece, kind, &shown, stack.max_layers);
                    push_triangles(&mut vertices, &mut shading, triangles, index, &in_place);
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
            let bends = edge_bends(panels, stack, index, thickness);
            let faces = &mut faces[index];
            for (k, side) in SIDES.into_iter().enumerate() {
                let slots = CreviceSlots::choose(&stack.folds, &bends, side);
                if slots != faces.slots[k] {
                    // Another fold now needs a slot: the distances of this
                    // face are written anew. Only a face inside more than
                    // CREVICE_ROOM folds can get here.
                    faces.slots[k] = slots;
                    for (_, range) in faces.runs().filter(|(run, _)| run.side == side) {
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
                    crevice_depth: depths[usize::from(run.side < 0.0)].map(|depth| depth as f32),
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

/// True for a triangle of [`PaperVertex::padding`].
fn is_padding(triangle: &[PaperVertex]) -> bool {
    triangle[0].position == triangle[1].position && triangle[1].position == triangle[2].position
}

/// The box around the triangles of `vertices`, padding left out; without a
/// triangle it is a box without content, its low corner above its high one.
fn box_around(vertices: &[PaperVertex]) -> (DVec3, DVec3) {
    let shown = vertices.chunks_exact(3).filter(|triangle| !is_padding(triangle)).flatten();
    let points = shown.map(|vertex| glam::Vec3::from(vertex.position).as_dvec3());
    points.fold((DVec3::MAX, DVec3::MIN), |(low, high), point| (low.min(point), high.max(point)))
}

/// How the paper bends at each edge of panel `index`.
fn edge_bends(panels: &[Panel], stack: &PanelStacking, index: usize, thickness: f64) -> Vec<EdgeBend> {
    (0..stack.kinds.len())
        .map(|edge| edge_bend(panels, &stack.matches[edge], index, edge, stack.kinds[edge], thickness))
        .collect()
}

/// The face along a panel's normal, and the face against it, as the sign
/// of the normal.
const SIDES: [f64; 2] = [1.0, -1.0];

/// How the panels of a plane lie on each other and join at creases: the
/// slow part of building the mesh, for a plane of a thousand panels a
/// noticeable fraction of a second.
///
/// It depends only on the panels' outlines on the paper and where they lie
/// relative to the other panels of their stack. Shaping turns whole stacks
/// about hinges and keeps both, so while the player moves a slider the
/// renderer reuses it (see [`Stacking::fits`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stacking {
    band: f64,
    panels: Vec<PanelStacking>,
}

#[derive(Debug, Clone, PartialEq)]
struct PanelStacking {
    paper: Vec<DVec2>,
    kinds: Vec<EdgeKind>,
    /// For each edge, the creases of other panels that continue it.
    matches: Vec<Vec<CreaseMatch>>,
    /// The other panels of its stack that overlap it, as seen when this was
    /// worked out.
    covers: Vec<CoverRef>,
    pieces: Vec<FacePiece>,
    max_layers: u32,
    /// The folds that can close over its faces.
    folds: Vec<ClosingFold>,
}

/// Where another panel of the stack lay: its first corner in this panel's
/// 2D frame, and its height along this panel's normal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CoverRef {
    panel: usize,
    corner: DVec2,
    height: f64,
}

impl Stacking {
    pub fn analyse(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Self {
        let thickness = geometry.paper().thickness.metres();
        let shown = Shown::new(thickness, exaggeration);
        let panels = geometry.panels();
        let frames: Vec<PanelFrame> = panels.iter().map(PanelFrame::new).collect();
        let kinds: Vec<Vec<EdgeKind>> = panels
            .iter()
            .map(|panel| (0..panel.outline().len()).map(|edge| geometry.edge_kind(panel, edge)).collect())
            .collect();
        let mut matches: Vec<Vec<Vec<CreaseMatch>>> = kinds.iter().map(|k| vec![Vec::new(); k.len()]).collect();
        for found in crease_matches(panels, &kinds) {
            matches[found.a.panel][found.a.edge].push(found);
        }
        let covers = all_covers(panels, &frames, thickness * STACK_REACH_LAYERS);
        let panels = panels
            .iter()
            .zip(kinds)
            .zip(matches)
            .zip(covers)
            .enumerate()
            .map(|(index, (((panel, kinds), matches), covers))| {
                let folds = closing_folds(panels, index, &kinds, &matches, thickness);
                let overhangs: Vec<ConvexPolygon> =
                    folds.iter().filter_map(|fold| frames[index].paper_polygon(panel, &fold.overhang)).collect();
                PanelStacking {
                    paper: panel.paper_points().to_vec(),
                    pieces: pieces(panel, &frames[index], &covers, shown.band, &overhangs),
                    kinds,
                    matches,
                    max_layers: 1 + covers.len() as u32,
                    covers: covers.iter().map(|cover| cover.reference).collect(),
                    folds,
                }
            })
            .collect();
        Stacking { band: shown.band, panels }
    }

    /// True if this stacking holds for `geometry`: the same panels on the
    /// paper, the same exaggeration, and every panel of a stack still where
    /// it lay relative to the others. A new stack that forms when two
    /// separate parts come to lie on each other is not noticed; it only
    /// misses the darkening and the layer count there.
    pub fn fits(&self, geometry: &PlaneGeometry, exaggeration: Exaggeration) -> bool {
        // Rigid motions of whole stacks move these by rounding only.
        const MOVED: f64 = 1e-9;
        let thickness = geometry.paper().thickness.metres();
        let panels = geometry.panels();
        self.band == Shown::new(thickness, exaggeration).band
            && self.panels.len() == panels.len()
            && self.panels.iter().zip(panels).all(|(stack, panel)| {
                let frame = PanelFrame::new(panel);
                stack.paper == panel.paper_points()
                    && stack.covers.iter().all(|cover| {
                        let other = &panels[cover.panel];
                        let height = panel.normal().dot(other.outline()[0] - panel.outline()[0]);
                        (height - cover.height).abs() < MOVED
                            && frame.flat(other.outline()[0]).distance(cover.corner) < MOVED
                            && other.normal().dot(panel.normal()).abs() > 1.0 - MOVED
                    })
            })
    }
}

/// The shown thickness: half of it, and the band of [`cover_band`].
#[derive(Debug, Clone, Copy)]
struct Shown {
    half: f64,
    band: f64,
}

impl Shown {
    fn new(thickness: f64, exaggeration: Exaggeration) -> Self {
        let shown = thickness * exaggeration.factor();
        Shown { half: shown / 2.0, band: cover_band(shown) }
    }
}

/// How one stack of layers spreads when the thickness is exaggerated.
///
/// Heights are measured along the stack's normal, turned so that it points
/// up in the plane frame (`+Y`), from the plane through the frame's origin.
/// The stack grows from one height, its anchor. Each layer moves away from
/// the anchor by `factor - 1` times the paper between the anchor and its
/// middle, so the paper is scaled by `factor` about the anchor while gaps
/// keep their width.
///
/// The anchor of a stack that lies flat (normal along `Y`) is its bottom:
/// the lower face of its lowest layer. The pile stands where the real pile
/// stands and grows upward. The anchor of an upright stack (normal
/// horizontal) is the height of the plane frame's origin, or the middle of
/// the layer nearest to it when the plane through the origin misses the
/// stack; a dart's keel then grows to both sides alike. A leaning stack
/// takes the height between the two in proportion to how far it leans, so
/// nothing jumps while a hinge turns.
#[derive(Debug, Clone, PartialEq)]
struct Spread {
    /// The middles of the layers, lowest first.
    levels: Vec<f64>,
    thickness: f64,
    anchor: f64,
    /// `factor - 1`.
    extra: f64,
}

impl Spread {
    /// The spread of a stack with layers at `heights`, at least one, whose
    /// normal has the share `up` (0 to 1) along `+Y`.
    fn new(mut heights: Vec<f64>, thickness: f64, up: f64, exaggeration: Exaggeration) -> Self {
        heights.sort_by(f64::total_cmp);
        // Layers of one level differ by rounding only.
        heights.dedup_by(|later, kept| *later - *kept < thickness / 4.0);
        let (lowest, highest) = (heights[0], heights[heights.len() - 1]);
        let bottom = lowest - thickness / 2.0;
        let through_origin = 0.0_f64.clamp(lowest, highest);
        let anchor = through_origin + (bottom - through_origin) * up;
        Spread { levels: heights, thickness, anchor, extra: exaggeration.factor() - 1.0 }
    }

    /// The paper between the heights `low` and `high`: how much of that
    /// range the layers fill. Layers of two piles that share a height count
    /// once.
    fn paper_between(&self, low: f64, high: f64) -> f64 {
        let mut filled = 0.0;
        let mut reached = low;
        for &level in &self.levels {
            let (from, to) = ((level - self.thickness / 2.0).max(reached), (level + self.thickness / 2.0).min(high));
            if to > from {
                filled += to - from;
                reached = to;
            }
        }
        filled
    }

    /// How far the layer with its middle at `height` moves along the normal.
    fn lift(&self, height: f64) -> f64 {
        let paper = self.paper_between(height.min(self.anchor), height.max(self.anchor));
        if height < self.anchor { -paper * self.extra } else { paper * self.extra }
    }
}

/// Where the paper of a flat packet is drawn when its thickness is
/// exaggerated: the heights of its lowest and its highest face along `+Y` of
/// the plane frame, in metres.
///
/// The bottom is the lower face of the lowest layer, where it really is: the
/// exaggeration does not move it. The top lies `factor` times the height of
/// the real pile above it. A caller that puts the packet on a surface places
/// the plane frame's origin `bottom` below the surface, and draws marks on
/// the paper at `top`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnPile {
    pub bottom: f64,
    pub top: f64,
}

impl DrawnPile {
    /// The pile of `flat` drawn with `exaggeration`. `None` unless `flat`
    /// has panels and every one lies flat, its normal along `+Y` or `-Y`.
    pub fn of(flat: &PlaneGeometry, exaggeration: Exaggeration) -> Option<DrawnPile> {
        let panels = flat.panels();
        if panels.is_empty() || panels.iter().any(|panel| panel.normal().y.abs() < 1.0 - PARALLEL) {
            return None;
        }
        let thickness = flat.paper().thickness.metres();
        // The paper is one piece, so a flat packet is one stack.
        let heights = panels.iter().map(|panel| panel.outline()[0].y).collect();
        let spread = Spread::new(heights, thickness, 1.0, exaggeration);
        let (lowest, highest) = (spread.levels[0], spread.levels[spread.levels.len() - 1]);
        let half = Shown::new(thickness, exaggeration).half;
        Some(DrawnPile { bottom: lowest + spread.lift(lowest) - half, top: highest + spread.lift(highest) + half })
    }

    /// The height of the drawn pile.
    pub fn height(self) -> f64 {
        self.top - self.bottom
    }
}

/// How far each panel moves when the thickness is exaggerated: added to
/// every point of its outline.
///
/// Panels that lie on each other form a stack: parallel panels that overlap
/// within [`STACK_REACH_LAYERS`], or meet at a crease (a fold pressed flat, a
/// layer stepping over the edge of another, a flat layer cut in pieces).
/// Each stack spreads by its own [`Spread`]. So layers that touched still
/// touch and gaps between separate parts keep their width. The rule uses
/// only where the panels lie, not their ranks in the flat packet, so a plane
/// that is mirror-symmetric about an upright plane through its origin stays
/// symmetric.
fn lifts(panels: &[Panel], stacking: &Stacking, thickness: f64, exaggeration: Exaggeration) -> Vec<DVec3> {
    let extra = exaggeration.factor() - 1.0;
    if extra == 0.0 {
        return vec![DVec3::ZERO; panels.len()];
    }
    // The stacks, as sets joined by union-find.
    let mut parent: Vec<usize> = (0..panels.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let parallel = |a: &Panel, b: &Panel| a.normal().dot(b.normal()).abs() > 1.0 - PARALLEL;
    for (index, stack) in stacking.panels.iter().enumerate() {
        let creases = stack.matches.iter().flatten().map(|m| m.b.panel);
        let joined: Vec<usize> = stack
            .covers
            .iter()
            .map(|cover| cover.panel)
            .chain(creases.filter(|&other| parallel(&panels[index], &panels[other])))
            .collect();
        for other in joined {
            let (a, b) = (root(&mut parent, index), root(&mut parent, other));
            parent[a] = b;
        }
    }
    let mut stacks: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for index in 0..panels.len() {
        stacks.entry(root(&mut parent, index)).or_default().push(index);
    }

    let mut lifts = vec![DVec3::ZERO; panels.len()];
    for members in stacks.values() {
        // Heights along the stack's normal that points up, from the plane
        // through the origin.
        let first = panels[members[0]].normal();
        let normal = if first.y < 0.0 { -first } else { first };
        let height = |index: usize| normal.dot(panels[index].outline()[0]);
        let heights = members.iter().map(|&index| height(index)).collect();
        let spread = Spread::new(heights, thickness, normal.y, exaggeration);
        for &index in members {
            lifts[index] = normal * spread.lift(height(index));
        }
    }
    lifts
}

/// Normals of one stack are equal up to rounding; separate parts of a plane
/// differ by far more.
const PARALLEL: f64 = 1e-6;

/// A 2D frame in a panel's plane, for cutting its faces.
#[derive(Debug, Clone, Copy)]
struct PanelFrame {
    origin: DVec3,
    u: DVec3,
    v: DVec3,
}

impl PanelFrame {
    fn new(panel: &Panel) -> Self {
        let outline = panel.outline();
        let u = (outline[1] - outline[0]).normalize();
        PanelFrame { origin: outline[0], u, v: panel.normal().cross(u) }
    }

    /// A point of the panel's plane in its 2D frame. Counter-clockwise seen
    /// from the normal stays counter-clockwise.
    fn flat(&self, point: DVec3) -> DVec2 {
        let d = point - self.origin;
        DVec2::new(d.dot(self.u), d.dot(self.v))
    }

    /// A polygon on the paper of `panel`, the panel this frame belongs to,
    /// in the frame. Folding keeps lengths, so the map is a turn, perhaps
    /// mirrored, and a shift; three corners of the panel fix it.
    fn paper_polygon(&self, panel: &Panel, polygon: &ConvexPolygon) -> Option<ConvexPolygon> {
        let (paper, outline) = (panel.paper_points(), panel.outline());
        let spread = |i: usize| (paper[1] - paper[0]).perp_dot(paper[i] - paper[0]).abs();
        let far = (2..paper.len()).max_by(|&i, &j| spread(i).total_cmp(&spread(j)))?;
        // The frame starts at the panel's first corner.
        let from = DMat2::from_cols(paper[1] - paper[0], paper[far] - paper[0]);
        let to = DMat2::from_cols(self.flat(outline[1]), self.flat(outline[far]));
        let turn = to * from.inverse();
        ConvexPolygon::new(polygon.vertices().iter().map(|&point| turn * (point - paper[0])).collect()).ok()
    }
}

/// A vertex before it is narrowed to `f32`.
#[derive(Debug, Clone, Copy)]
struct Corner {
    position: DVec3,
    normal: DVec3,
    paper: DVec2,
    edge_distance: f64,
    crease: bool,
    bend: f64,
    layers: u32,
    covered: f64,
    surface: Surface,
    crevice: Crevice,
}

impl Corner {
    /// The vertex of panel `panel`, and its shading.
    fn vertex(self, panel: f32) -> (PaperVertex, FoldShading) {
        let narrowed = |values: [f64; CREVICE_ROOM]| values.map(|value| value as f32);
        let vertex = PaperVertex {
            position: self.position.as_vec3().to_array(),
            normal: self.normal.as_vec3().to_array(),
            paper: self.paper.as_vec2().to_array(),
            edge_distance: self.edge_distance as f32,
            layers: self.layers as f32,
            covered: self.covered as f32,
            surface: self.surface.code(),
            panel,
            crevice_distance: narrowed(self.crevice.distance),
        };
        let shading = FoldShading {
            crease: if self.crease { 1.0 } else { 0.0 },
            bend: self.bend as f32,
            crevice_depth: narrowed(self.crevice.depth),
        };
        (vertex, shading)
    }
}

/// Orders a triangle so it turns counter-clockwise seen from where its
/// normals point.
fn oriented(triangle: [Corner; 3]) -> [Corner; 3] {
    let [a, b, c] = triangle;
    let winding = (b.position - a.position).cross(c.position - a.position);
    if winding.dot(a.normal + b.normal + c.normal) < 0.0 { [a, c, b] } else { [a, b, c] }
}

/// One end of a crease match: an edge of a panel and a part of it, as
/// fractions of the way from its first corner to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EdgePart {
    panel: usize,
    edge: usize,
    from: f64,
    to: f64,
}

/// Two panel edges that are the same crease of the paper, as far as they
/// overlap. `a.from` and `b.from` are the same point of the paper.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CreaseMatch {
    a: EdgePart,
    b: EdgePart,
}

/// The ends of an edge in paper coordinates.
fn paper_edge(panel: &Panel, edge: usize) -> (DVec2, DVec2) {
    let points = panel.paper_points();
    (points[edge], points[(edge + 1) % points.len()])
}

fn paper_centre(panel: &Panel) -> DVec2 {
    panel.paper_points().iter().sum::<DVec2>() / panel.paper_points().len() as f64
}

/// Every pair of crease edges that lie on the same line of the paper, overlap
/// there and belong to panels on opposite sides of it, in both orders.
///
/// The edges are sorted by the direction of their line, so only edges of
/// nearly the same direction are compared: a plane of a thousand panels has
/// thousands of crease edges.
fn crease_matches(panels: &[Panel], kinds: &[Vec<EdgeKind>]) -> Vec<CreaseMatch> {
    // Paper coordinates come from exact reflections, far finer than these.
    const ANGLE: f64 = 1e-6;
    const OFFSET: f64 = 1e-6;
    let centres: Vec<DVec2> = panels.iter().map(paper_centre).collect();
    // (direction of the line in 0..π, its distance from the origin, panel, edge)
    let mut lines: Vec<(f64, f64, usize, usize)> = Vec::new();
    for (p, panel) in panels.iter().enumerate() {
        for edge in (0..kinds[p].len()).filter(|&e| kinds[p][e] == EdgeKind::Crease) {
            let (a, b) = paper_edge(panel, edge);
            let Some(line) = Line2::through(a, b) else { continue };
            let dir = if line.dir().y < 0.0 || (line.dir().y == 0.0 && line.dir().x < 0.0) {
                -line.dir()
            } else {
                line.dir()
            };
            let angle = dir.y.atan2(dir.x);
            let offset = dir.perp().dot(a);
            lines.push((angle, offset, p, edge));
            // Directions near π are also near 0, with the offset turned round.
            if angle > std::f64::consts::PI - ANGLE {
                lines.push((angle - std::f64::consts::PI, -offset, p, edge));
            }
        }
    }
    lines.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut pairs = std::collections::BTreeSet::new();
    for (i, &(angle, offset, p, edge)) in lines.iter().enumerate() {
        for &(other_angle, other_offset, q, other_edge) in &lines[i + 1..] {
            if other_angle - angle > ANGLE {
                break;
            }
            if p != q && (offset - other_offset).abs() < OFFSET {
                pairs.insert(((p, edge), (q, other_edge)));
                pairs.insert(((q, other_edge), (p, edge)));
            }
        }
    }
    pairs
        .into_iter()
        .filter_map(|((p, edge), (q, other_edge))| shared_part(panels, &centres, (p, edge), (q, other_edge)))
        .collect()
}

/// The part that two crease edges on one line of the paper share, if their
/// panels lie on opposite sides of it.
fn shared_part(
    panels: &[Panel],
    centres: &[DVec2],
    (p, edge): (usize, usize),
    (q, other_edge): (usize, usize),
) -> Option<CreaseMatch> {
    const ON_LINE: f64 = 1e-7;
    let (a, b) = paper_edge(&panels[p], edge);
    let line = Line2::through(a, b)?;
    if line.signed_distance(centres[p]) * line.signed_distance(centres[q]) >= 0.0 {
        return None;
    }
    let (c, d) = paper_edge(&panels[q], other_edge);
    if line.signed_distance(c).abs() > ON_LINE || line.signed_distance(d).abs() > ON_LINE {
        return None;
    }
    let length = a.distance(b);
    let (sc, sd) = (line.param(c) - line.param(a), line.param(d) - line.param(a));
    let (from, to) = (sc.min(sd).max(0.0), sc.max(sd).min(length));
    if to - from <= ON_LINE {
        return None;
    }
    // Fractions along each edge of the shared part.
    let along_other = |s: f64| (line.at(line.param(a) + s) - c).length() / c.distance(d);
    Some(CreaseMatch {
        a: EdgePart { panel: p, edge, from: from / length, to: to / length },
        b: EdgePart { panel: q, edge: other_edge, from: along_other(from), to: along_other(to) },
    })
}

/// The parts of `0..1` that `covered` (sorted) leaves free.
fn gaps(covered: &[(f64, f64)]) -> Vec<(f64, f64)> {
    const MIN_GAP: f64 = 1e-6;
    let mut free = Vec::new();
    let mut at = 0.0;
    for &(from, to) in covered {
        if from - at > MIN_GAP {
            free.push((at, from));
        }
        at = f64::max(at, to);
    }
    if 1.0 - at > MIN_GAP {
        free.push((at, 1.0));
    }
    free
}

/// How the paper bends at an edge of a panel, for the shading of the faces
/// beside it: what [`FoldShading::crease`] and [`FoldShading::bend`] say.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EdgeBend {
    crease: bool,
    /// [`FoldShading::bend`] seen from the face along the panel's normal.
    bend: f64,
}

/// Where panel `other`, on the other side of edge `edge` of panel `this`,
/// would lie on `this` if their fold were pressed flat: its outline on the
/// paper mirrored across the crease. Folding changes no length on the
/// paper, so this is exact, and it does not change while the fold turns.
fn overhang(this: &Panel, edge: usize, other: &Panel) -> Option<ConvexPolygon> {
    let (a, b) = paper_edge(this, edge);
    let crease = Line2::through(a, b)?;
    ConvexPolygon::new(other.paper_points().iter().map(|&point| crease.reflect(point)).collect()).ok()
}

/// A fold that can close over a face of its panel: a crease of the panel
/// with another panel on its far side. Inside such a fold the face sees less
/// of the sky, the nearer the crease and the further the fold is closed
/// (D66).
///
/// The shade covers the part of the face that the other panel would cover
/// if the fold were pressed flat, its [`overhang`], up to `reach` from the
/// crease, and fades out across [`CREVICE_SIDE_FADE`] beyond its sides. It
/// follows the crease over the whole face, not only over the fan triangle
/// that touches it. Pressed flat, the shade lies under the flap, where no one
/// sees it, and not beside it.
///
/// All of this lies on the paper and is worked out with the [`Stacking`];
/// only how far the fold is closed changes while it turns.
#[derive(Debug, Clone, PartialEq)]
struct ClosingFold {
    /// The panel's edge on the crease.
    edge: usize,
    /// The crease, in paper coordinates.
    crease: Line2,
    /// The [`overhang`], in paper coordinates.
    overhang: ConvexPolygon,
    /// The lines of the overhang's sides.
    sides: Vec<Line2>,
    /// How far the shade reaches from the crease, in metres: as far as the
    /// overhang, at most [`CREVICE_REACH`].
    reach: f64,
}

impl ClosingFold {
    /// The fold at edge `edge` of `this`, with `other` on its far side;
    /// `None` where the other panel hangs over nothing.
    fn new(this: &Panel, edge: usize, other: &Panel) -> Option<Self> {
        let overhang = overhang(this, edge, other)?;
        let (a, b) = paper_edge(this, edge);
        let crease = Line2::through(a, b)?;
        let across = overhang.vertices().iter().map(|&point| crease.signed_distance(point).abs());
        let reach = across.fold(0.0, f64::max).min(CREVICE_REACH);
        (reach > LENGTH_EPS).then(|| ClosingFold { edge, crease, sides: sides(&overhang), overhang, reach })
    }

    /// [`PaperVertex::crevice_distance`] at the point `paper` of the face,
    /// in paper coordinates: the distance from the crease over the reach,
    /// or beyond the overhang's sides over the fade, whichever is larger.
    fn distance(&self, paper: DVec2) -> f64 {
        let from_crease = self.crease.signed_distance(paper).abs() / self.reach;
        let beside = distance_outside(&self.sides, paper) / CREVICE_SIDE_FADE;
        from_crease.max(beside)
    }

    /// [`FoldShading::crevice_depth`] on the face on `side` of [`SIDES`],
    /// where the fold's edge bends by `bend`: how far the fold is closed over
    /// that face, 0 where it opens away from it.
    fn depth(bend: &EdgeBend, side: f64) -> f64 {
        (-bend.bend * side).max(0.0)
    }
}

/// The folds that can close over the faces of panel `index`, whose edges
/// are of `kinds` and continued by `matches`.
fn closing_folds(
    panels: &[Panel],
    index: usize,
    kinds: &[EdgeKind],
    matches: &[Vec<CreaseMatch>],
    thickness: f64,
) -> Vec<ClosingFold> {
    (0..kinds.len())
        .filter(|&edge| edge_bend(panels, &matches[edge], index, edge, kinds[edge], thickness).crease)
        .filter_map(|edge| ClosingFold::new(&panels[index], edge, &panels[longest(&matches[edge])?.b.panel]))
        .collect()
}

/// The shade inside folds at one point of a face, as a vertex holds it:
/// [`PaperVertex::crevice_distance`] and [`FoldShading::crevice_depth`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Crevice {
    distance: [f64; CREVICE_ROOM],
    depth: [f64; CREVICE_ROOM],
}

/// Which of its panel's [`ClosingFold`]s each of the [`CREVICE_ROOM`] slots
/// of one face shows, by their index among the panel's folds. A slot is
/// given to a fold, not to how far it is closed, so while the fold turns its
/// distances stay and only its depth changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct CreviceSlots([Option<usize>; CREVICE_ROOM]);

impl CreviceSlots {
    /// The slots of the face on `side` of [`SIDES`] of a panel with `folds`,
    /// whose edges bend by `bends`. A panel with room for all its folds gives
    /// each a slot, in edge order, whatever their angles. Of more, a face
    /// keeps first the folds that close over it and are not pressed flat,
    /// the most closed first, since their shade shows; then those pressed
    /// flat, whose shade lies under their flap; then those that open away
    /// from it.
    fn choose(folds: &[ClosingFold], bends: &[EdgeBend], side: f64) -> Self {
        let depth = |k: usize| ClosingFold::depth(&bends[folds[k].edge], side);
        let shows = |k: usize| depth(k) > 0.0 && depth(k) < PRESSED_FLAT;
        let mut order: Vec<usize> = (0..folds.len()).collect();
        // Stable: equal folds stay in edge order.
        order.sort_by(|&a, &b| shows(b).cmp(&shows(a)).then(depth(b).total_cmp(&depth(a))));
        order.truncate(CREVICE_ROOM);
        order.sort_unstable();
        let mut slots = [None; CREVICE_ROOM];
        slots.iter_mut().zip(order).for_each(|(slot, k)| *slot = Some(k));
        CreviceSlots(slots)
    }

    /// [`Crevice::distance`] at the point `paper` of the face.
    fn distances(&self, folds: &[ClosingFold], paper: DVec2) -> [f64; CREVICE_ROOM] {
        self.0.map(|slot| slot.map_or(0.0, |k| folds[k].distance(paper)))
    }

    /// [`Crevice::depth`] on the face on `side`, whose edges bend by `bends`.
    fn depths(&self, folds: &[ClosingFold], bends: &[EdgeBend], side: f64) -> [f64; CREVICE_ROOM] {
        self.0.map(|slot| slot.map_or(0.0, |k| ClosingFold::depth(&bends[folds[k].edge], side)))
    }
}

/// Unit vector in the panel's plane, at right angles to `edge`, pointing out
/// of the panel.
fn outward(panel: &Panel, edge: usize) -> DVec3 {
    let outline = panel.outline();
    (outline[(edge + 1) % outline.len()] - outline[edge]).cross(panel.normal()).normalize()
}

/// The crease of another panel that continues an edge over most of it.
fn longest(matches: &[CreaseMatch]) -> Option<&CreaseMatch> {
    matches.iter().max_by(|x, y| (x.a.to - x.a.from).total_cmp(&(y.a.to - y.a.from)))
}

/// `matches` are the creases that continue edge `edge` of panel `panel`.
fn edge_bend(
    panels: &[Panel],
    matches: &[CreaseMatch],
    panel: usize,
    edge: usize,
    kind: EdgeKind,
    thickness: f64,
) -> EdgeBend {
    let Some(found) = longest(matches) else {
        return EdgeBend { crease: kind == EdgeKind::Crease, bend: 0.0 };
    };
    let (this, other) = (&panels[panel], &panels[found.b.panel]);
    let (out_this, out_other) = (outward(this, edge), outward(other, found.b.edge));
    // 0 where the paper goes straight on, π where it folds back on itself.
    let angle = (-out_this.dot(out_other)).clamp(-1.0, 1.0).acos();
    let at_edge = this.outline()[edge];
    let to_other = other.centroid() - at_edge;
    let height = this.normal().dot(other.outline()[found.b.edge] - at_edge);
    if angle < FLAT_ANGLE && height.abs() > thickness / 2.0 {
        // One flat layer stepping over the edge of the layer below: no crease.
        return EdgeBend { crease: false, bend: 0.0 };
    }
    // The other panel lies on this panel's normal side: the crease is a
    // groove on the face along the normal.
    let groove = this.normal().dot(to_other) > 0.0;
    let amount = angle / std::f64::consts::PI;
    EdgeBend { crease: true, bend: if groove { -amount } else { amount } }
}

/// Another panel of the same stack that overlaps a panel, in the panel's 2D
/// frame.
#[derive(Debug, Clone)]
struct Cover {
    polygon: ConvexPolygon,
    /// True if it lies on the normal side of the panel.
    above: bool,
    reference: CoverRef,
}

/// The box around `points`, grown by `margin` on every side.
fn box3(points: &[DVec3], margin: f64) -> (DVec3, DVec3) {
    let start = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let (min, max) = points.iter().fold(start, |(min, max), &p| (min.min(p), max.max(p)));
    (min - DVec3::splat(margin), max + DVec3::splat(margin))
}

/// The covers of every panel. Only panels whose boxes overlap are compared,
/// found by sweeping the boxes along `x`.
fn all_covers(panels: &[Panel], frames: &[PanelFrame], reach: f64) -> Vec<Vec<Cover>> {
    let boxes: Vec<(DVec3, DVec3)> = panels.iter().map(|panel| box3(panel.outline(), reach)).collect();
    let mut order: Vec<usize> = (0..panels.len()).collect();
    order.sort_by(|&a, &b| boxes[a].0.x.total_cmp(&boxes[b].0.x));
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); panels.len()];
    for (k, &i) in order.iter().enumerate() {
        for &j in &order[k + 1..] {
            if boxes[j].0.x >= boxes[i].1.x {
                break;
            }
            let ((a_min, a_max), (b_min, b_max)) = (boxes[i], boxes[j]);
            if a_min.cmplt(b_max).all() && b_min.cmplt(a_max).all() {
                near[i].push(j);
                near[j].push(i);
            }
        }
    }
    // In panel order, so the covers and the cuts do not depend on where the
    // plane lies.
    near.iter_mut().for_each(|list| list.sort_unstable());
    (0..panels.len()).map(|index| covers(panels, &frames[index], index, &near[index], reach)).collect()
}

/// The panels among `near` that belong to the stack of panel `index` and
/// overlap it.
fn covers(panels: &[Panel], frame: &PanelFrame, index: usize, near: &[usize], reach: f64) -> Vec<Cover> {
    let panel = &panels[index];
    let flat: Vec<DVec2> = panel.outline().iter().map(|&p| frame.flat(p)).collect();
    let own_box = Box2::around(&flat);
    let Ok(own) = ConvexPolygon::new(flat) else {
        return Vec::new();
    };
    near.iter()
        .map(|&other| (other, &panels[other]))
        .filter(|(_, other)| other.normal().dot(panel.normal()).abs() > 1.0 - PARALLEL)
        .filter_map(|(index, other)| {
            let height = panel.normal().dot(other.outline()[0] - panel.outline()[0]);
            if height.abs() > reach || height.abs() < 1e-12 {
                return None;
            }
            let flat: Vec<DVec2> = other.outline().iter().map(|&p| frame.flat(p)).collect();
            if !own_box.overlaps(&Box2::around(&flat)) {
                return None;
            }
            if !overlap(&own, &flat) {
                return None;
            }
            let reference = CoverRef { panel: index, corner: flat[0], height };
            let polygon = ConvexPolygon::new(flat).ok()?;
            Some(Cover { polygon, above: height > 0.0, reference })
        })
        .collect()
}

/// True if a convex polygon and convex corners share some area: no edge of
/// either separates them. Allocates nothing, unlike a full intersection.
fn overlap(polygon: &ConvexPolygon, corners: &[DVec2]) -> bool {
    let separates = |a: DVec2, b: DVec2, inside: &[DVec2], other: &[DVec2]| {
        let normal = (b - a).perp();
        let length = normal.length();
        if length < 1e-15 {
            return false;
        }
        // The side of the edge where its own polygon lies.
        let sign = inside
            .iter()
            .map(|&p| normal.dot(p - a))
            .fold(0.0, |acc: f64, d| if d.abs() > acc.abs() { d } else { acc })
            .signum();
        other.iter().all(|&p| sign * normal.dot(p - a) / length <= LENGTH_EPS)
    };
    let own = polygon.vertices();
    let edges = |points: &[DVec2]| {
        let n = points.len();
        (0..n).map(move |i| (points[i], points[(i + 1) % n])).collect::<Vec<_>>()
    };
    !edges(own).into_iter().any(|(a, b)| separates(a, b, own, corners))
        && !edges(corners).into_iter().any(|(a, b)| separates(a, b, corners, own))
}

/// The lines through the sides of a convex polygon, counter-clockwise, for
/// [`distance_outside`].
fn sides(polygon: &ConvexPolygon) -> Vec<Line2> {
    polygon.edges().filter_map(|(a, b)| Line2::through(a, b)).collect()
}

/// Distance from `point` to the outside of a convex polygon with these
/// [`sides`], 0 inside it: the largest distance beyond one of its sides.
/// Near a corner this is a little less than the true distance, which only
/// rounds the corner of the darkened band.
fn distance_outside(sides: &[Line2], point: DVec2) -> f64 {
    sides.iter().map(|side| -side.signed_distance(point)).fold(0.0, f64::max)
}

/// An axis-aligned box around 2D points, to skip polygons that cannot meet.
#[derive(Debug, Clone, Copy)]
struct Box2 {
    min: DVec2,
    max: DVec2,
}

impl Box2 {
    fn around(points: &[DVec2]) -> Self {
        let start = Box2 { min: DVec2::splat(f64::INFINITY), max: DVec2::splat(f64::NEG_INFINITY) };
        points.iter().fold(start, |b, &p| Box2 { min: b.min.min(p), max: b.max.max(p) })
    }

    /// True if `point` lies inside or on the boundary.
    fn contains(&self, point: DVec2) -> bool {
        (self.min.x..=self.max.x).contains(&point.x) && (self.min.y..=self.max.y).contains(&point.y)
    }

    /// True if the boxes share more than a boundary.
    fn overlaps(&self, other: &Box2) -> bool {
        self.min.x < other.max.x && other.min.x < self.max.x && self.min.y < other.max.y && other.min.y < self.max.y
    }
}

/// `polygon` grown outward by `by` on every side.
fn widened(polygon: &ConvexPolygon, by: f64) -> Option<ConvexPolygon> {
    let vertices = polygon.vertices();
    let n = vertices.len();
    // Edges run counter-clockwise, so the outward normal is on the right.
    let outward = |i: usize| -(vertices[(i + 1) % n] - vertices[i]).normalize().perp();
    let grown = (0..n).map(|i| {
        let (before, after) = (outward((i + n - 1) % n), outward(i));
        // The corner moves along the bisector so both edges move by `by`.
        vertices[i] + (before + after) * by / (1.0 + before.dot(after)).max(0.1)
    });
    ConvexPolygon::new(grown.collect()).ok()
}

/// Cuts each piece that overlaps `outline` into the part inside it and
/// convex parts outside it. A piece that does not overlap stays whole, so
/// pieces multiply only where layers actually overlap.
fn cut_along(pieces: Vec<ConvexPolygon>, outline: &ConvexPolygon) -> Vec<ConvexPolygon> {
    let outline_box = Box2::around(outline.vertices());
    pieces
        .into_iter()
        .flat_map(|piece| {
            if !outline_box.overlaps(&Box2::around(piece.vertices())) {
                return vec![piece];
            }
            // Wholly inside, or wholly beyond one edge: nothing to cut. Most
            // pieces are one or the other, and this test allocates nothing.
            let mut inside = true;
            for (a, b) in outline.edges() {
                let Some(edge) = Line2::through(a, b) else { continue };
                let distances = piece.vertices().iter().map(|&v| edge.signed_distance(v));
                let (low, high) = distances.fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
                if high <= LENGTH_EPS {
                    return vec![piece];
                }
                inside &= low >= -LENGTH_EPS;
            }
            if inside {
                return vec![piece];
            }
            let mut parts = Vec::new();
            let mut rest = piece.clone();
            for (a, b) in outline.edges() {
                let Some(edge) = Line2::through(a, b) else { continue };
                let split = rest.split(&edge);
                parts.extend(split.right);
                match split.left {
                    Some(inside) => rest = inside,
                    None => return vec![piece],
                }
            }
            if parts.is_empty() {
                return vec![piece];
            }
            parts.push(rest);
            parts
        })
        .collect()
}

/// Barycentric coordinates of `point` in the 2D triangle `t`.
fn barycentric(t: [DVec2; 3], point: DVec2) -> [f64; 3] {
    let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
    let b = (point - t[0]).perp_dot(t[2] - t[0]) / area;
    let c = (t[1] - t[0]).perp_dot(point - t[0]) / area;
    [1.0 - b - c, b, c]
}

/// A part of a panel where the same layers lie.
#[derive(Debug, Clone)]
struct Region {
    polygon: ConvexPolygon,
    bounds: Box2,
    /// Layers of paper here, the panel's own included.
    layers: u32,
    /// Whether a layer lies on the face along the normal, and against it.
    hidden: [bool; 2],
}

/// A layer lying on one face: the [`sides`] of its outline, and the box its
/// darkened band fits in.
struct Neighbour {
    sides: Vec<Line2>,
    reach: Box2,
}

/// A convex part of one fan triangle of a panel's faces (see [`faces`]),
/// where the same layers lie.
#[derive(Debug, Clone, PartialEq)]
struct FacePiece {
    /// The fan triangle: the one on edge `fan` of the panel.
    fan: usize,
    /// The corners, counter-clockwise, as weights of the fan triangle's
    /// corners: the panel's centre, and the start and end of edge `fan`.
    corners: Vec<[f64; 3]>,
    layers: u32,
    /// Per face (along the normal, against it), per corner: the distance to
    /// the nearest layer lying on that face, at most the band; 0 under one.
    covered: [Vec<f64>; 2],
}

/// The fan triangles of a panel cut where the layers that overlap it begin
/// and end, and where the darkened band beside them ends; also where the
/// shade inside its folds ends, along their `overhangs` in the panel's 2D
/// frame (see [`ClosingFold`]).
///
/// First the panel is cut into regions along those outlines; then each fan
/// triangle is intersected with each region it meets.
fn pieces(
    panel: &Panel,
    frame: &PanelFrame,
    covers: &[Cover],
    band: f64,
    overhangs: &[ConvexPolygon],
) -> Vec<FacePiece> {
    let outline = panel.outline();
    let n = outline.len();
    let flat_outline: Vec<DVec2> = outline.iter().map(|&p| frame.flat(p)).collect();
    let Ok(whole) = ConvexPolygon::new(flat_outline.clone()) else { return Vec::new() };

    let faded: Vec<Option<ConvexPolygon>> =
        overhangs.iter().map(|overhang| widened(overhang, CREVICE_SIDE_FADE)).collect();
    let widened: Vec<Option<ConvexPolygon>> = covers.iter().map(|cover| widened(&cover.polygon, band)).collect();
    let cuts =
        (widened.iter().chain(&faded).flatten()).chain(covers.iter().map(|cover| &cover.polygon)).chain(overhangs);
    let regions: Vec<Region> = cuts
        .fold(vec![whole], cut_along)
        .into_iter()
        .map(|polygon| {
            let inside = polygon.centroid();
            let lying = |above: bool| covers.iter().any(|c| c.above == above && c.polygon.contains(inside));
            Region {
                bounds: Box2::around(polygon.vertices()),
                layers: 1 + covers.iter().filter(|cover| cover.polygon.contains(inside)).count() as u32,
                hidden: [lying(true), lying(false)],
                polygon,
            }
        })
        .collect();
    // The layers lying on each face: above for the face along the normal.
    let neighbours: [Vec<Neighbour>; 2] = [true, false].map(|above| {
        covers
            .iter()
            .zip(&widened)
            .filter(|(cover, _)| cover.above == above)
            .map(|(cover, wide)| Neighbour {
                sides: sides(&cover.polygon),
                reach: Box2::around(wide.as_ref().unwrap_or(&cover.polygon).vertices()),
            })
            .collect()
    });
    let covered = |k: usize, region: &Region, point: DVec2| {
        if region.hidden[k] {
            return 0.0;
        }
        neighbours[k]
            .iter()
            .filter(|neighbour| neighbour.reach.contains(point))
            .map(|neighbour| distance_outside(&neighbour.sides, point))
            .fold(band, f64::min)
    };

    let centre = flat_outline.iter().sum::<DVec2>() / n as f64;
    let mut pieces = Vec::new();
    for i in 0..n {
        let flat = [centre, flat_outline[i], flat_outline[(i + 1) % n]];
        let Ok(fan) = ConvexPolygon::new(flat.to_vec()) else { continue };
        let fan_bounds = Box2::around(fan.vertices());
        for region in regions.iter().filter(|region| region.bounds.overlaps(&fan_bounds)) {
            let Some(piece) = region.polygon.intersection(&fan) else { continue };
            let vertices = piece.vertices();
            pieces.push(FacePiece {
                fan: i,
                corners: vertices.iter().map(|&point| barycentric(flat, point)).collect(),
                layers: region.layers,
                covered: [0, 1].map(|k| vertices.iter().map(|&point| covered(k, region, point)).collect()),
            });
        }
    }
    pieces
}

/// What shades the faces of a panel besides its layers: how its edges bend,
/// the folds that can close over it and the crevice slots of each face.
struct FaceShade<'a> {
    bends: &'a [EdgeBend],
    folds: &'a [ClosingFold],
    slots: &'a [CreviceSlots; 2],
}

/// Both faces of a panel: the side along the normal and the side against
/// it. Each is a fan around the panel's centre, so each triangle touches
/// exactly one edge and the distance to that edge is linear across it.
///
/// The triangles come in runs that share the edge they touch and the side
/// of the paper: `(edge, side, triangles)`, the side 1 along the normal and
/// -1 against it.
fn faces_of(
    panel: &Panel,
    lift: DVec3,
    shade: &FaceShade,
    pieces: &[FacePiece],
    shown: &Shown,
) -> Vec<(usize, f64, Vec<[Corner; 3]>)> {
    let outline = panel.outline();
    let paper = panel.paper_points();
    let n = outline.len();
    // The mean of the corners lies inside a convex polygon, and the map from
    // space to paper is affine, so the two means correspond.
    let centre = outline.iter().sum::<DVec3>() / n as f64;
    let paper_centre = paper.iter().sum::<DVec2>() / n as f64;
    // The distance from the centre to each edge.
    let distances: Vec<f64> = (0..n)
        .map(|i| {
            let along = (outline[(i + 1) % n] - outline[i]).normalize();
            let to_centre = centre - outline[i];
            (to_centre - along * along.dot(to_centre)).length()
        })
        .collect();
    let facing = panel.facing();
    let away = match facing {
        PaperSide::Front => PaperSide::Back,
        PaperSide::Back => PaperSide::Front,
    };
    let FaceShade { bends, folds, slots } = shade;
    let depths = [0, 1].map(|k| slots[k].depths(folds, bends, SIDES[k]));
    let mut runs = Vec::new();
    for piece in pieces {
        let (i, j) = (piece.fan, (piece.fan + 1) % n);
        let bend = &bends[i];
        for (k, (side, paper_side)) in SIDES.into_iter().zip([facing, away]).enumerate() {
            let normal = panel.normal() * side;
            let offset = lift + normal * shown.half;
            let corner = |c: usize| {
                let [w0, w1, w2] = piece.corners[c];
                let on_paper = paper_centre * w0 + paper[i] * w1 + paper[j] * w2;
                Corner {
                    position: centre * w0 + outline[i] * w1 + outline[j] * w2 + offset,
                    normal,
                    paper: on_paper,
                    edge_distance: distances[i] * w0,
                    crease: bend.crease,
                    bend: bend.bend * side,
                    layers: piece.layers,
                    covered: piece.covered[k][c],
                    surface: Surface::Face(paper_side),
                    crevice: Crevice { distance: slots[k].distances(folds, on_paper), depth: depths[k] },
                }
            };
            let triangles = (1..piece.corners.len() - 1).map(|c| [corner(0), corner(c), corner(c + 1)]).collect();
            runs.push((i, side, triangles));
        }
    }
    runs
}

/// A part of one edge of a panel, as fractions of the way along it.
struct EdgePiece<'a> {
    panel: &'a Panel,
    lift: DVec3,
    edge: usize,
    from: f64,
    to: f64,
}

impl EdgePiece<'_> {
    /// The point at fraction `s` of the edge, in space and on the paper.
    fn at(&self, s: f64) -> (DVec3, DVec2) {
        let (outline, paper) = (self.panel.outline(), self.panel.paper_points());
        let j = (self.edge + 1) % outline.len();
        (outline[self.edge].lerp(outline[j], s) + self.lift, paper[self.edge].lerp(paper[j], s))
    }
}

/// The wall along a part of an edge, from the face along the normal to the
/// other: flat on a sheet edge, half-round on a crease without a partner.
fn rim(piece: &EdgePiece, kind: EdgeKind, shown: &Shown, layers: u32) -> Vec<[Corner; 3]> {
    let normal = piece.panel.normal();
    let out = outward(piece.panel, piece.edge);
    // Directions across the wall from one face to the other, each with the
    // surface normal there and the fraction of the way across.
    let profile: Vec<(DVec3, DVec3, f64)> = match kind {
        EdgeKind::SheetEdge => vec![(normal, out, 0.0), (-normal, out, 1.0)],
        EdgeKind::Crease => (0..=CAP_SEGMENTS)
            .map(|k| {
                let across = k as f64 / CAP_SEGMENTS as f64;
                let angle = std::f64::consts::PI * across;
                let direction = normal * angle.cos() + out * angle.sin();
                (direction, direction, across)
            })
            .collect(),
    };
    let corner = |s: f64, (direction, surface_normal, across): (DVec3, DVec3, f64)| {
        let (position, paper) = piece.at(s);
        Corner {
            position: position + direction * shown.half,
            normal: surface_normal,
            paper,
            edge_distance: across,
            crease: kind == EdgeKind::Crease,
            bend: 0.0,
            layers,
            covered: shown.band,
            surface: Surface::Rim,
            crevice: Crevice::default(),
        }
    };
    profile
        .windows(2)
        .flat_map(|pair| {
            let (a0, a1) = (corner(piece.from, pair[0]), corner(piece.from, pair[1]));
            let (b0, b1) = (corner(piece.to, pair[0]), corner(piece.to, pair[1]));
            [[a0, a1, b1], [a0, b1, b0]]
        })
        .collect()
}

/// Points across a joint, each with its normal and paper coordinates.
type Curve = Vec<(DVec3, DVec3, DVec2)>;

/// The paper between two panels that meet at a crease: for each side of the
/// paper, a curve from the face of one panel to the face of the other that
/// shows the same side, swept along the shared part of the crease.
///
/// Each curve is a cubic Bézier that leaves the first panel straight out
/// across its edge and enters the second the same way. Its handles grow from
/// a third of the gap, which keeps a step between two flat layers straight,
/// to two thirds, which turns a fold pressed flat into a half circle.
///
/// A wall closes each end of the joint between the two curves, as a rim
/// closes a sheet edge.
fn joint(panels: &[Panel], lifts: &[DVec3], found: &CreaseMatch, shown: &Shown, layers: u32) -> Vec<[Corner; 3]> {
    let (a, b) = (&panels[found.a.panel], &panels[found.b.panel]);
    let ends = [
        EdgePiece { panel: a, lift: lifts[found.a.panel], edge: found.a.edge, from: found.a.from, to: found.a.to },
        EdgePiece { panel: b, lift: lifts[found.b.panel], edge: found.b.edge, from: found.b.from, to: found.b.to },
    ];
    let (out_a, out_b) = (outward(a, found.a.edge), outward(b, found.b.edge));
    let turn = out_a.dot(-out_b).clamp(-1.0, 1.0).acos();
    let handle = 1.0 / 3.0 + turn / (3.0 * std::f64::consts::PI);
    let axis = (a.outline()[(found.a.edge + 1) % a.outline().len()] - a.outline()[found.a.edge]).normalize();

    let mut triangles = Vec::new();
    let push = |triangles: &mut Vec<[Corner; 3]>, triangle: [Corner; 3]| {
        let area = (triangle[1].position - triangle[0].position).cross(triangle[2].position - triangle[0].position);
        if area.length() > 1e-14 {
            triangles.push(triangle);
        }
    };
    // The curves at both ends of the shared part, per side of the paper,
    // with normals that may still point into the paper.
    let mut sides: Vec<(PaperSide, [Curve; 2])> = Vec::new();
    for paper_side in [PaperSide::Front, PaperSide::Back] {
        let sign = |panel: &Panel| if panel.facing() == paper_side { 1.0 } else { -1.0 };
        let (face_a, face_b) = (a.normal() * sign(a), b.normal() * sign(b));
        // The curve at fraction `s` of the shared part: points with normals.
        let curve = |s: f64| -> Option<Curve> {
            let (start, paper) = ends[0].at(ends[0].from + (ends[0].to - ends[0].from) * s);
            let (end, _) = ends[1].at(ends[1].from + (ends[1].to - ends[1].from) * s);
            let (p0, p3) = (start + face_a * shown.half, end + face_b * shown.half);
            let gap = p0.distance(p3);
            if gap < 1e-9 {
                return None;
            }
            // Where the far face lies behind the way the curve leaves (only
            // in approximate geometry, such as hand-made fixtures), a curve
            // would loop; a straight strip closes the gap instead.
            let ahead = (p3 - p0).dot(out_a) > -0.25 * gap && (p0 - p3).dot(out_b) > -0.25 * gap;
            let reach = if ahead { gap * handle } else { 0.0 };
            let (p1, p2) = (p0 + out_a * reach, p3 + out_b * reach);
            let points = (0..=JOINT_SEGMENTS).map(|k| {
                let t = k as f64 / JOINT_SEGMENTS as f64;
                let u = 1.0 - t;
                let point = p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t);
                let tangent = (p1 - p0) * (3.0 * u * u) + (p2 - p1) * (6.0 * u * t) + (p3 - p2) * (3.0 * t * t);
                let tangent = if tangent.length() > 1e-12 { tangent } else { p3 - p0 };
                let across = tangent.cross(axis).try_normalize().unwrap_or(face_a);
                (point, across, paper)
            });
            Some(points.collect())
        };
        if let (Some(first), Some(last)) = (curve(0.0), curve(1.0)) {
            sides.push((paper_side, [first, last]));
        }
    }
    // Normals point away from the middle of the paper. With both sides, the
    // middle lies between their curves. A straight strip across a step can
    // run nearly along the faces' normals, so the faces alone cannot tell.
    // Where the two curves cross evenly, as the strips between layers whose
    // shown thickness runs into each other can, the middle is on neither
    // side. Then the face at one end of the curve decides: that of the panel
    // that lies flatter, which is the same panel in a mirror image of the
    // joint, whichever of the two the joint starts from.
    const NO_SIDE: f64 = 1e-12;
    let middles: Vec<f64> = sides
        .iter()
        .enumerate()
        .map(|(k, (paper_side, curves))| {
            let face = |panel: &Panel| if panel.facing() == *paper_side { panel.normal() } else { -panel.normal() };
            let from_face = if a.normal().y.abs() >= b.normal().y.abs() {
                curves[0][0].1.dot(face(a))
            } else {
                curves[0][JOINT_SEGMENTS].1.dot(face(b))
            };
            let [(_, front), (_, back)] = sides.as_slice() else { return from_face };
            let other = if k == 0 { back } else { front };
            let pairs = curves.iter().zip(other).flat_map(|(mine, theirs)| mine.iter().zip(theirs));
            let from_middle: f64 = pairs.map(|(&(point, normal, _), &(far, _, _))| normal.dot(point - far)).sum();
            if from_middle.abs() > NO_SIDE { from_middle } else { from_face }
        })
        .collect();
    let mut ends_by_side = Vec::new();
    for ((paper_side, curves), middle) in sides.into_iter().zip(middles) {
        let flip = if middle < 0.0 { -1.0 } else { 1.0 };
        let [first, last] =
            curves.map(|curve| curve.into_iter().map(|(p, n, paper)| (p, n * flip, paper)).collect::<Vec<_>>());
        let corner = |(position, normal, paper): (DVec3, DVec3, DVec2)| Corner {
            position,
            normal,
            paper,
            edge_distance: 0.0,
            crease: false,
            bend: 0.0,
            layers,
            covered: shown.band,
            surface: Surface::Face(paper_side),
            crevice: Crevice::default(),
        };
        for k in 0..JOINT_SEGMENTS {
            let (a0, a1, b0, b1) = (corner(first[k]), corner(first[k + 1]), corner(last[k]), corner(last[k + 1]));
            push(&mut triangles, [a0, a1, b1]);
            push(&mut triangles, [a0, b1, b0]);
        }
        ends_by_side.push([first, last]);
    }
    let [front, back] = ends_by_side.as_slice() else { return triangles };
    for (end, outward) in [(0, -axis), (1, axis)] {
        let wall = |point: &(DVec3, DVec3, DVec2), across: f64| Corner {
            position: point.0,
            normal: outward,
            paper: point.2,
            edge_distance: across,
            crease: false,
            bend: 0.0,
            layers,
            covered: shown.band,
            surface: Surface::Rim,
            crevice: Crevice::default(),
        };
        for k in 0..JOINT_SEGMENTS {
            let (f0, f1) = (wall(&front[end][k], 0.0), wall(&front[end][k + 1], 0.0));
            let (b0, b1) = (wall(&back[end][k], 1.0), wall(&back[end][k + 1], 1.0));
            // Split along the shorter diagonal: the same two triangles
            // whichever end the joint is walked from, so a mirrored joint
            // gets a mirrored wall even where the two curves touch.
            if f0.position.distance_squared(b1.position) <= f1.position.distance_squared(b0.position) {
                push(&mut triangles, [f0, f1, b1]);
                push(&mut triangles, [f0, b1, b0]);
            } else {
                push(&mut triangles, [f0, f1, b0]);
                push(&mut triangles, [f1, b1, b0]);
            }
        }
    }
    triangles
}

#[cfg(test)]
mod tests {
    use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
    use paper_fold::{Paper, SheetSize};
    use paper_geom::{AREA_EPS, Grammage, Thickness};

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
                    assert!(
                        area.normalize().dot(normal(vertex)) > 0.0,
                        "winding disagrees with normal in {triangle:?}"
                    );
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
            assert!(
                (f64::from(vertex.edge_distance) - (front - p.x)).abs() < 1e-6,
                "{vertex:?} is not beside the fold"
            );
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

    #[test]
    fn the_face_beside_a_layer_on_top_darkens_toward_its_edge() {
        let geometry = weighted_plate(1);
        let mesh = mesh(&geometry);
        let t = shown_thickness(&geometry);
        let band = cover_band(t);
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

    /// An upright stack grows to both sides of the plane through the origin
    /// alike, and a stack that leans grows from a height between that and
    /// its bottom.
    #[test]
    fn a_stack_spreads_from_its_bottom_the_more_the_flatter_it_lies() {
        let exaggeration = Exaggeration::new(4.0).expect("a valid factor");
        let t = 1e-4;
        let heights = vec![-1.5 * t, -0.5 * t, 0.5 * t, 1.5 * t];
        let upright = Spread::new(heights.clone(), t, 0.0, exaggeration);
        assert!((upright.lift(1.5 * t) + upright.lift(-1.5 * t)).abs() < 1e-12);
        assert!((upright.lift(0.5 * t) - 1.5 * t).abs() < 1e-12);
        let flat = Spread::new(heights.clone(), t, 1.0, exaggeration);
        assert!((flat.lift(-1.5 * t) - 1.5 * t).abs() < 1e-12, "the lowest layer rises by half its extra thickness");
        let leaning = Spread::new(heights, t, 0.5, exaggeration);
        assert!(leaning.lift(0.5 * t) > upright.lift(0.5 * t) && leaning.lift(0.5 * t) < flat.lift(0.5 * t));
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
                let Followed::Patched { vertices: changed, shading } = mesh.follow(frame, exaggeration, &stacking)
                else {
                    panic!("{name}: the mesh was built anew");
                };
                let joints: Vec<&JointPlace> = changed
                    .iter()
                    .filter_map(|range| mesh.joints.iter().find(|joint| joint.vertices == *range))
                    .collect();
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
                            let there =
                                (0..3).map(|i| normal(&triangle[i].0) * w[i]).sum::<DVec3>().normalize_or_zero();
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
    struct Folded {
        name: String,
        program: paper_fold::FoldProgram,
        packet: paper_fold::Packet,
    }

    impl Folded {
        /// The packet lying flat, front up, and the plane shaped as its
        /// program says, where they build.
        fn geometries(&self) -> Vec<PlaneGeometry> {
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
            [shape(&self.packet, &flat).ok(), shape(&self.packet, &self.program.shape).ok()]
                .into_iter()
                .flatten()
                .collect()
        }
    }

    /// Every program of the fold corpus and every preset that folds.
    fn corpus() -> Vec<Folded> {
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
            let band = Shown::new(flat.paper().thickness.metres(), exaggeration).band as f32;
            let mesh = PaperMesh::build(flat, exaggeration);
            let open = shaded(&mesh).filter(|(v, _)| is_face(v) && v.covered >= band * 0.999);
            let darkest = open.map(crevice_shade).fold(0.0, f32::max);
            assert!(darkest < 0.02, "{}: a face in the open has {darkest:.3} of the shade of a fold", folded.name);
            let under = shaded(&mesh).filter(|&(v, s)| is_face(v) && crevice_shade((v, s)) > 0.5).count();
            assert!(under > 0, "{}: no fold shades the face it closes over", folded.name);
        }
    }

    /// A face inside more folds than it has slots gives them first to the
    /// folds whose shade shows: those that close over it and are not pressed
    /// flat, the most closed first; then those pressed flat, whose shade lies
    /// under their flap; then those that open away from it. With room for
    /// all, each fold keeps the slot of its edge whatever its angle.
    #[test]
    fn a_face_inside_more_folds_than_it_has_slots_keeps_those_whose_shade_shows() {
        let square = ConvexPolygon::new(vec![DVec2::ZERO, DVec2::X * 0.01, DVec2::ONE * 0.01, DVec2::Y * 0.01])
            .expect("a square");
        let crease = Line2::through(DVec2::ZERO, DVec2::X).expect("a line");
        let fold = |edge| ClosingFold { edge, crease, sides: sides(&square), overhang: square.clone(), reach: 0.01 };
        let folds: Vec<ClosingFold> = (0..6).map(fold).collect();
        // Seen from the face along the normal, a negative bend closes over
        // it: edges 0 and 2 pressed flat, 1, 4 and 5 half closed, 3 opening.
        let bends = [-1.0, -0.5, -1.0, 0.4, -0.3, -0.6].map(|bend| EdgeBend { crease: true, bend });
        let along = CreviceSlots::choose(&folds, &bends, 1.0);
        assert_eq!(along, CreviceSlots([Some(0), Some(1), Some(4), Some(5)]), "edge 2 lies flat under its flap");
        let against = CreviceSlots::choose(&folds, &bends, -1.0);
        assert_eq!(against, CreviceSlots([Some(0), Some(1), Some(2), Some(3)]), "only edge 3 closes over the back");
        assert_eq!(along.depths(&folds, &bends, 1.0), [1.0, 0.5, 0.3, 0.6]);
        let few = CreviceSlots::choose(&folds[..3], &bends, -1.0);
        assert_eq!(few, CreviceSlots([Some(0), Some(1), Some(2), None]), "with room, every fold keeps its edge's slot");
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
                    assert!(partner, "{}: no mesh at the mirror image of {vertex:?}", folded.name);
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
}
