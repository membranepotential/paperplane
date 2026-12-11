//! The paper meshes on the GPU: the plane's and the ghost's, kept between
//! frames and brought to a new geometry with as little work as the change
//! needs ([`PaperCache::update`]), and what that work cost ([`PaperWork`]).

use paper_fold::PlaneGeometry;

use crate::mesh::{Followed, PaperMesh, Stacking};
use crate::{Exaggeration, Gpu};

use super::buffers::VertexBuffer;
use super::frame::{Bounds, FrameBlock, GhostLook, MOTION_ROOM};

/// What the renderer has spent on paper meshes since it was made. A plane
/// that only moves, or whose folds only turn, adds nothing after its first
/// frame; a test or a diagnostic view can check that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaperWork {
    /// Times the layers of a plane were analysed: the slow part, needed when
    /// the panels or the way they lie on each other change.
    pub analyses: u32,
    /// Times every vertex of a mesh was made anew.
    pub meshes: u32,
    /// Buffers created on the GPU.
    pub allocations: u32,
    /// Bytes written into the vertex buffers of paper meshes. While a fold
    /// turns, a frame writes the joints around it and the shading of the
    /// faces beside it.
    pub vertex_bytes: u64,
}

/// What a paper mesh needs from the renderer to reach the GPU.
pub(super) struct PaperContext<'a> {
    pub(super) gpu: &'a Gpu,
    pub(super) frame_layout: &'a wgpu::BindGroupLayout,
    pub(super) work: &'a mut PaperWork,
}

/// The mesh of the plane last drawn, here and on the GPU. It follows the
/// plane while its panels only move; when the panels or the way they lie on
/// each other change, it is made anew in the buffers it has.
///
/// The vertex shader moves each vertex with its panel. A plane with more
/// panels than [`MOTION_ROOM`] gets its vertices moved here and written
/// whole whenever a panel moves, which still saves making the mesh anew.
#[derive(Debug)]
pub(super) struct PaperCache {
    geometry: PlaneGeometry,
    exaggeration: Exaggeration,
    /// Kept while only the shape changes, since it is the slow part.
    stacking: Stacking,
    mesh: PaperMesh,
    pub(super) buffers: PaperBuffers,
    /// The frame uniform this mesh is drawn with: it holds the motions.
    pub(super) block: FrameBlock,
    pub(super) bounds: Option<Bounds>,
}

/// The two vertex buffers of a paper mesh: [`PaperMesh::vertices`] and
/// [`PaperMesh::shading`], drawn together.
#[derive(Debug)]
pub(super) struct PaperBuffers {
    vertices: VertexBuffer,
    shading: VertexBuffer,
}

impl PaperBuffers {
    fn new(on: &mut PaperContext, mesh: &PaperMesh) -> Self {
        on.work.allocations += 2;
        on.work.vertex_bytes += mesh_bytes(mesh);
        PaperBuffers {
            vertices: VertexBuffer::new(on.gpu, "paper", &mesh.vertices),
            shading: VertexBuffer::new(on.gpu, "paper shading", &mesh.shading),
        }
    }

    /// Writes all of `mesh`; a buffer it does not fit is made anew.
    fn set(&mut self, on: &mut PaperContext, mesh: &PaperMesh) {
        on.work.allocations += u32::from(self.vertices.set(on.gpu, "paper", &mesh.vertices));
        on.work.allocations += u32::from(self.shading.set(on.gpu, "paper shading", &mesh.shading));
        on.work.vertex_bytes += mesh_bytes(mesh);
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.vertices.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
        pass.set_vertex_buffer(1, self.shading.buffer.slice(..));
        pass.draw(0..self.vertices.count, 0..1);
    }
}

/// The bytes of both vertex buffers of `mesh`.
fn mesh_bytes(mesh: &PaperMesh) -> u64 {
    (std::mem::size_of_val(mesh.vertices.as_slice()) + std::mem::size_of_val(mesh.shading.as_slice())) as u64
}

impl PaperCache {
    /// The mesh of `geometry` at `exaggeration`: `cache` if it shows that.
    /// Else `cache` brought to it, with as little work as the change needs.
    pub(super) fn update(
        cache: Option<PaperCache>,
        on: &mut PaperContext,
        geometry: &PlaneGeometry,
        exaggeration: Exaggeration,
    ) -> Self {
        let moved_by_shader = |mesh: &PaperMesh| mesh.panels() <= MOTION_ROOM as usize;
        let mut cache = match cache {
            Some(cache) if cache.exaggeration == exaggeration && cache.geometry == *geometry => return cache,
            Some(mut cache) if cache.stacking.fits(geometry, exaggeration) => {
                match cache.mesh.follow(geometry, exaggeration, &cache.stacking) {
                    Followed::Patched { vertices, shading } => {
                        let (mesh, buffers) = (&cache.mesh, &cache.buffers);
                        // Without room for the motions every vertex is
                        // written below.
                        if moved_by_shader(mesh) {
                            for range in vertices {
                                on.work.vertex_bytes +=
                                    buffers.vertices.patch(on.gpu, range.start, &mesh.vertices[range]);
                            }
                        }
                        for range in shading {
                            on.work.vertex_bytes += buffers.shading.patch(on.gpu, range.start, &mesh.shading[range]);
                        }
                    }
                    Followed::Rebuilt => {
                        on.work.meshes += 1;
                        cache.buffers.set(on, &cache.mesh);
                    }
                }
                cache
            }
            cache => {
                on.work.analyses += 1;
                on.work.meshes += 1;
                let stacking = Stacking::analyse(geometry, exaggeration);
                let mesh = PaperMesh::with_stacking(geometry, exaggeration, &stacking);
                // The buffers of the mesh before serve again; they grow if
                // they must.
                let (buffers, block) = match cache {
                    Some(PaperCache { mut buffers, block, .. }) => {
                        buffers.set(on, &mesh);
                        (buffers, block)
                    }
                    None => {
                        on.work.allocations += 1;
                        (PaperBuffers::new(on, &mesh), FrameBlock::new(on.gpu, on.frame_layout))
                    }
                };
                PaperCache { geometry: geometry.clone(), exaggeration, stacking, mesh, buffers, block, bounds: None }
            }
        };
        if moved_by_shader(&cache.mesh) {
            cache.block.write_motions(on.gpu, &cache.mesh.motions().collect::<Vec<_>>());
        } else {
            let moved = cache.mesh.moved_vertices();
            on.work.allocations += u32::from(cache.buffers.vertices.set(on.gpu, "paper", &moved));
            on.work.vertex_bytes += std::mem::size_of_val(moved.as_slice()) as u64;
            cache.block.write_motions(on.gpu, &[[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]]);
        }
        PaperCache {
            geometry: geometry.clone(),
            exaggeration,
            bounds: Bounds::around(cache.mesh.box_corners()),
            ..cache
        }
    }
}

/// The ghost drawn in every scene until it is cleared: its mesh, and how
/// the frame uniform shows it.
#[derive(Debug)]
pub(super) struct GhostCache {
    pub(super) mesh: PaperCache,
    pub(super) look: GhostLook,
}
