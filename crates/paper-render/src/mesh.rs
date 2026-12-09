//! The paper mesh: from [`PlaneGeometry`] to triangles for the GPU.
//!
//! Each panel becomes a front face, a back face and a wall around its rim. A
//! wall on a sheet edge is a flat strip; a wall on a crease is a half-round
//! cap, which is where the paper turns over. The mesh stays in the plane
//! frame; the renderer places it with the plane's pose.

use bytemuck::{Pod, Zeroable};
use paper_fold::{EdgeKind, Panel, PaperSide, PlaneGeometry};
use paper_geom::{DVec2, DVec3};

use crate::Exaggeration;

/// Segments of the half-round cap on a crease.
const CAP_SEGMENTS: usize = 4;

/// What part of the paper a vertex belongs to. The shader tints by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Face(PaperSide),
    /// The cut edge or the rounded crease, seen side-on.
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

/// One vertex of the paper mesh, as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct PaperVertex {
    /// Plane frame, metres.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Paper coordinates in metres, for grain that stays continuous across folds.
    pub paper: [f32; 2],
    /// Distance in metres to the one panel edge this triangle touches. The
    /// shader darkens creases by it.
    pub edge_distance: f32,
    /// 1 if that edge is a crease, 0 if it is the edge of the sheet.
    pub crease: f32,
    /// [`Surface::code`].
    pub surface: f32,
}

impl PaperVertex {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32, 4 => Float32, 5 => Float32];
}

/// A triangle list; every three vertices form one triangle, counter-clockwise
/// seen from where the normals point.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PaperMesh {
    pub vertices: Vec<PaperVertex>,
}

impl PaperMesh {
    pub fn build(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Self {
        let half_thickness = geometry.paper().thickness.metres() * exaggeration.factor() / 2.0;
        let vertices = geometry
            .panels()
            .iter()
            .flat_map(|panel| {
                let kinds: Vec<EdgeKind> =
                    (0..panel.outline().len()).map(|edge| geometry.edge_kind(panel, edge)).collect();
                panel_triangles(panel, &kinds, half_thickness)
            })
            .flatten()
            .collect();
        PaperMesh { vertices }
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
    surface: Surface,
}

impl Corner {
    fn vertex(self) -> PaperVertex {
        PaperVertex {
            position: self.position.as_vec3().to_array(),
            normal: self.normal.as_vec3().to_array(),
            paper: self.paper.as_vec2().to_array(),
            edge_distance: self.edge_distance as f32,
            crease: if self.crease { 1.0 } else { 0.0 },
            surface: self.surface.code(),
        }
    }
}

fn panel_triangles(panel: &Panel, kinds: &[EdgeKind], half_thickness: f64) -> Vec<[PaperVertex; 3]> {
    let normal = panel.normal();
    let facing = panel.facing();
    let away = match facing {
        PaperSide::Front => PaperSide::Back,
        PaperSide::Back => PaperSide::Front,
    };
    let front = face(panel, kinds, normal * half_thickness, normal, Surface::Face(facing));
    let back = face(panel, kinds, -normal * half_thickness, -normal, Surface::Face(away));
    let rim = (0..kinds.len()).flat_map(|edge| rim(panel, edge, kinds[edge], half_thickness));
    front.chain(back).chain(rim).map(|triangle| triangle.map(Corner::vertex)).collect()
}

/// One face of a panel as a fan around its centre. Each triangle of the fan
/// touches exactly one edge, so the distance to that edge is an attribute the
/// GPU can interpolate exactly: it is linear across the triangle.
fn face<'a>(
    panel: &'a Panel,
    kinds: &'a [EdgeKind],
    offset: DVec3,
    normal: DVec3,
    surface: Surface,
) -> impl Iterator<Item = [Corner; 3]> + 'a {
    let outline = panel.outline();
    let paper = panel.paper_points();
    let n = outline.len();
    // The mean of the corners lies inside a convex polygon, and the map from
    // space to paper is affine, so the two means correspond.
    let centre = outline.iter().sum::<DVec3>() / n as f64;
    let paper_centre = paper.iter().sum::<DVec2>() / n as f64;
    let flip = normal.dot(panel.normal()) < 0.0;
    (0..n).map(move |i| {
        let j = (i + 1) % n;
        let along = (outline[j] - outline[i]).normalize();
        let to_centre = centre - outline[i];
        let distance = (to_centre - along * along.dot(to_centre)).length();
        let crease = kinds[i] == EdgeKind::Crease;
        let corner = |position: DVec3, paper: DVec2, edge_distance: f64| Corner {
            position: position + offset,
            normal,
            paper,
            edge_distance,
            crease,
            surface,
        };
        let middle = corner(centre, paper_centre, distance);
        let (a, b) = (corner(outline[i], paper[i], 0.0), corner(outline[j], paper[j], 0.0));
        // The back face is seen from the other side, so it turns the other way.
        if flip { [middle, b, a] } else { [middle, a, b] }
    })
}

/// The wall along one edge, from the front face to the back face.
fn rim(panel: &Panel, edge: usize, kind: EdgeKind, half_thickness: f64) -> Vec<[Corner; 3]> {
    let outline = panel.outline();
    let paper = panel.paper_points();
    let j = (edge + 1) % outline.len();
    let normal = panel.normal();
    // Counter-clockwise seen from the normal, so this points out of the panel.
    let outward = (outline[j] - outline[edge]).cross(normal).normalize();
    // Directions across the wall from the front face (first) to the back face
    // (last), each with the surface normal there.
    let profile: Vec<(DVec3, DVec3)> = match kind {
        EdgeKind::SheetEdge => vec![(normal, outward), (-normal, outward)],
        EdgeKind::Crease => (0..=CAP_SEGMENTS)
            .map(|k| {
                let angle = std::f64::consts::PI * k as f64 / CAP_SEGMENTS as f64;
                let direction = normal * angle.cos() + outward * angle.sin();
                (direction, direction)
            })
            .collect(),
    };
    let corner = |at: usize, (direction, surface_normal): (DVec3, DVec3)| Corner {
        position: outline[at] + direction * half_thickness,
        normal: surface_normal,
        paper: paper[at],
        edge_distance: 0.0,
        crease: kind == EdgeKind::Crease,
        surface: Surface::Rim,
    };
    profile
        .windows(2)
        .flat_map(|pair| {
            let (a0, a1) = (corner(edge, pair[0]), corner(edge, pair[1]));
            let (b0, b1) = (corner(j, pair[0]), corner(j, pair[1]));
            [[a0, a1, b1], [a0, b1, b0]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
    use paper_geom::AREA_EPS;

    use super::*;

    const EXAGGERATION: f64 = 5.0;

    fn mesh(geometry: &PlaneGeometry) -> PaperMesh {
        PaperMesh::build(geometry, Exaggeration::new(EXAGGERATION).expect("valid factor"))
    }

    fn triangles(mesh: &PaperMesh) -> impl Iterator<Item = &[PaperVertex]> {
        mesh.vertices.chunks_exact(3)
    }

    fn position(vertex: &PaperVertex) -> DVec3 {
        DVec3::from(vertex.position.map(f64::from))
    }

    fn normal(vertex: &PaperVertex) -> DVec3 {
        DVec3::from(vertex.normal.map(f64::from))
    }

    /// Twice the area times the unit normal of a triangle, from its winding.
    fn area_vector(triangle: &[PaperVertex]) -> DVec3 {
        let [a, b, c] = [0, 1, 2].map(|i| position(&triangle[i]));
        (b - a).cross(c - a)
    }

    /// Triangles of one panel: two fans with one triangle per edge, two for a
    /// flat wall on a sheet edge, two per cap segment on a crease.
    fn expected_triangles(edges: usize, creases: usize) -> usize {
        2 * edges + 2 * (edges - creases) + 2 * CAP_SEGMENTS * creases
    }

    #[test]
    fn a_flat_sheet_has_two_faces_and_four_flat_walls() {
        let mesh = mesh(&flat_sheet());
        assert_eq!(mesh.vertices.len() % 3, 0);
        assert_eq!(mesh.vertices.len() / 3, expected_triangles(4, 0));
        assert!(mesh.vertices.iter().all(|v| v.crease == 0.0));
    }

    #[test]
    fn a_folded_strip_gets_a_rounded_crease() {
        // Wing and one folded strip; each panel has one crease edge.
        let mesh = mesh(&weighted_plate(1));
        assert_eq!(mesh.vertices.len() / 3, 2 * expected_triangles(4, 1));
    }

    #[test]
    fn every_triangle_has_area() {
        for geometry in [flat_sheet(), weighted_plate(3), dart()] {
            let mesh = mesh(&geometry);
            for triangle in triangles(&mesh) {
                // f32 positions, so the bound is far above the f64 tolerance.
                assert!(area_vector(triangle).length() / 2.0 > AREA_EPS, "degenerate triangle {triangle:?}");
            }
        }
    }

    #[test]
    fn faces_carry_the_panel_normals_and_winding_agrees_with_normals() {
        let geometry = dart();
        let mesh = mesh(&geometry);
        let panel_normals: Vec<DVec3> = geometry.panels().iter().map(Panel::normal).collect();
        for triangle in triangles(&mesh) {
            let winding = area_vector(triangle).normalize();
            for vertex in triangle {
                assert!(winding.dot(normal(vertex)) > 0.5, "winding disagrees with normal in {triangle:?}");
                if vertex.surface != Surface::Rim.code() {
                    let n = normal(vertex);
                    assert!(
                        panel_normals.iter().any(|p| n.distance(*p) < 1e-6 || n.distance(-*p) < 1e-6),
                        "face normal {n} is no panel normal"
                    );
                }
            }
        }
    }

    #[test]
    fn faces_sit_half_the_shown_thickness_off_the_middle_of_the_paper() {
        let geometry = flat_sheet();
        let half = geometry.paper().thickness.metres() * EXAGGERATION / 2.0;
        let mesh = mesh(&geometry);
        let heights: Vec<f64> =
            mesh.vertices.iter().filter(|v| v.surface != Surface::Rim.code()).map(|v| position(v).y).collect();
        assert!(heights.iter().all(|y| (y.abs() - half).abs() < 1e-7));
        // The flat sheet shows its front upward.
        let top = mesh.vertices.iter().find(|v| v.position[1] > 0.0 && v.surface != Surface::Rim.code());
        assert_eq!(top.map(|v| v.surface), Some(Surface::Face(PaperSide::Front).code()));
    }

    #[test]
    fn paper_coordinates_stay_on_the_sheet() {
        let geometry = dart();
        let size = geometry.paper().size;
        // Widened by the rounding to f32.
        let on_sheet = |value: f32, length: f64| (-1e-6..=length + 1e-6).contains(&f64::from(value));
        for vertex in mesh(&geometry).vertices {
            let [u, v] = vertex.paper;
            assert!(on_sheet(u, size.width) && on_sheet(v, size.height), "({u}, {v}) lies off the sheet");
        }
    }
}
