//! The vertices of the paper mesh as the GPU reads them, and the corners the
//! builders make them from. A vertex is split in two buffers: [`PaperVertex`]
//! holds what stays while a fold turns, [`FoldShading`] what the fold's angle
//! sets (D76). The codes the shader reads (`Surface`) are generated into the
//! shaders' constants from here.

use bytemuck::{Pod, Zeroable};
use paper_fold::PaperSide;
use paper_geom::{DVec2, DVec3};

/// The folds a face's vertices can name for the shade inside them: the
/// width of a `vec4`. Of more folds a face keeps those whose shade shows
/// (see [`CreviceSlots::choose`](super::crevice::CreviceSlots::choose)).
pub(super) const CREVICE_ROOM: usize = 4;

/// What part of the paper a vertex belongs to. The shader tints by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    /// A face of the paper, also where it bends around a fold.
    Face(PaperSide),
    /// The cut edge, or the rounded edge of a crease without a partner.
    Rim,
}

impl Surface {
    pub(super) fn code(self) -> f32 {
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
    /// [`StackReach`]: how far the paper stacked with this surface reaches
    /// behind it and in front of it, in metres as drawn. The shader tests
    /// the sun's shadow on the stack's side toward the sun (D82).
    pub stack_reach: [f32; 2],
    /// Distance in metres to the edge of the nearest layer lying on this
    /// face, at most the band ([`Shown::band`](super::shown::Shown::band)).
    pub covered: f32,
    /// [`Surface::code`].
    pub surface: f32,
    /// The index of the panel whose motion carries this vertex to where it
    /// lies now (see [`PaperMesh::motions`](crate::mesh::PaperMesh::motions)): a whole number.
    pub panel: f32,
    /// On a face: for each fold in its [crevice slots](super::crevice::CreviceSlots), the
    /// distance from the fold's crease over the reach of its shade, or the
    /// distance beyond the sides of the flap over the fade, whichever is
    /// larger ([`ClosingFold::distance`]). The faces are cut along the
    /// flap's sides and where the fade ends, so each term is linear across
    /// a piece, and the shade follows the crease over the whole panel. 0
    /// elsewhere. It does not change while the fold turns.
    ///
    /// [`ClosingFold::distance`]: super::crevice::ClosingFold::distance
    pub crevice_distance: [f32; CREVICE_ROOM],
}

impl PaperVertex {
    /// Locations 4, 5 and 11 are the [`FoldShading`]'s.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 10] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32, 6 => Float32,
        12 => Float32x2, 7 => Float32, 8 => Float32, 9 => Float32, 10 => Float32x4
    ];

    /// A vertex of a triangle without area, which draws nothing: it fills
    /// the room a joint keeps for its largest form.
    pub(super) fn padding(panel: f32) -> Self {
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

/// The shade inside folds at one point of a face, as a vertex holds it:
/// [`PaperVertex::crevice_distance`] and [`FoldShading::crevice_depth`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Crevice {
    pub(super) distance: [f64; CREVICE_ROOM],
    pub(super) depth: [f64; CREVICE_ROOM],
}

/// How far the paper stacked with a surface reaches from it, in metres as
/// drawn, as [`PaperVertex::stack_reach`] holds it. Light shines through
/// the paper of a surface's own stack, so the shader tests the sun's shadow
/// past it, on the stack's side toward the sun (D82).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum StackReach {
    /// A face, whose normal runs across its stack.
    Face {
        /// Against the face's normal, across the face's own layer: where
        /// the stack's other side lies.
        behind: f64,
        /// Along the normal: 0 on the stack's outside.
        ahead: f64,
    },
    /// A wall: a rim, a joint or a riser, whose normal runs along its stack
    /// or out of it. Against its normal lies its own paper, so the shader
    /// never moves a wall's test point that way; `across` is the stack's
    /// thickness.
    Wall { across: f64 },
}

impl StackReach {
    /// As [`PaperVertex::stack_reach`] holds it: `[behind, ahead]` for a
    /// face, `[-across, across]` for a wall, which the shader tells by the
    /// sign.
    fn narrowed(self) -> [f32; 2] {
        match self {
            StackReach::Face { behind, ahead } => [behind as f32, ahead as f32],
            StackReach::Wall { across } => [-across as f32, across as f32],
        }
    }
}

/// A vertex before it is narrowed to `f32`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Corner {
    pub(super) position: DVec3,
    pub(super) normal: DVec3,
    pub(super) paper: DVec2,
    pub(super) edge_distance: f64,
    pub(super) crease: bool,
    pub(super) bend: f64,
    pub(super) layers: u32,
    pub(super) stack_reach: StackReach,
    pub(super) covered: f64,
    pub(super) surface: Surface,
    pub(super) crevice: Crevice,
}

impl Corner {
    /// The vertex of panel `panel`, and its shading.
    pub(super) fn vertex(self, panel: f32) -> (PaperVertex, FoldShading) {
        let narrowed = |values: [f64; CREVICE_ROOM]| values.map(|value| value as f32);
        let vertex = PaperVertex {
            position: self.position.as_vec3().to_array(),
            normal: self.normal.as_vec3().to_array(),
            paper: self.paper.as_vec2().to_array(),
            edge_distance: self.edge_distance as f32,
            layers: self.layers as f32,
            stack_reach: self.stack_reach.narrowed(),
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
pub(super) fn oriented(triangle: [Corner; 3]) -> [Corner; 3] {
    let [a, b, c] = triangle;
    let winding = (b.position - a.position).cross(c.position - a.position);
    if winding.dot(a.normal + b.normal + c.normal) < 0.0 { [a, c, b] } else { [a, b, c] }
}
