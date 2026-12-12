//! The timber hall of D14 as simple geometry. All detail (parquet, distance
//! marks, wood grain, window bars) comes from the hall shader, so the mesh only
//! says which material each surface has and which way its grain runs.
//!
//! The hall's shape, beams included, is [`paper_geom::HALL`], the one the
//! flight ends at (D93 of the flight docs). This module adds only what the
//! picture needs beyond it: the skylights, the window and the workbench.

use bytemuck::{Pod, Zeroable};
use paper_geom::{Angle, Beam, DVec2, DVec3, Hall};

pub(crate) use paper_geom::HALL;

/// Half the width of the skylight band along the ridge, metres.
const SKYLIGHT_HALF_WIDTH: f64 = 2.6;
/// Roof left closed at each end of a bay, between skylight and arch, metres.
const SKYLIGHT_MARGIN: f64 = 0.8;

// The world record is about 77 m; the marks run to 2 m before the far wall.
const _: () = assert!(HALL.end - 2.0 > 100.0, "the hall must fit a record flight");
const _: () = assert!(HALL.start < -2.0, "the thrower needs room behind the throw line");

/// The workbench of [`Setting::Workbench`](crate::Setting::Workbench): a
/// table behind the throw line with a cutting mat on it, in metres, in the
/// world frame. The mat's long side runs along `X`, as the packet does in
/// the Fold step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BenchShape {
    /// The middle of the table top's upper face.
    pub top: DVec3,
    /// Half the table top's length (`X`) and depth (`Z`).
    pub half_top: DVec2,
    pub top_thickness: f64,
    /// Half the mat's length (`X`) and depth (`Z`).
    pub half_mat: DVec2,
    pub mat_thickness: f64,
    /// The warm lamp above the mat.
    pub lamp: DVec3,
}

pub(crate) const BENCH: BenchShape = BenchShape {
    top: DVec3::new(-3.5, 0.9, 0.0),
    half_top: DVec2::new(0.8, 0.42),
    top_thickness: 0.04,
    half_mat: DVec2::new(0.3, 0.225),
    mat_thickness: 0.002,
    lamp: DVec3::new(-3.85, 1.6, -0.4),
};

const _: () = assert!(BENCH.top.x + BENCH.half_top.x < -1.0, "the bench stands behind the throw line");

impl BenchShape {
    /// The middle of the mat's upper face.
    pub fn mat_top(&self) -> DVec3 {
        self.top + DVec3::Y * self.mat_thickness
    }
}

/// Material codes and the hall's size as WGSL constants, so the shader and
/// the mesh agree.
pub(crate) fn wgsl_constants(shape: &Hall) -> String {
    let materials = Material::ALL.iter().map(|m| format!("const {}: i32 = {};\n", m.wgsl_name(), m.code() as i32));
    let sizes = [
        ("HALL_START", shape.start),
        ("HALL_END", shape.end),
        ("HALL_HALF_WIDTH", shape.half_width),
        ("HALL_RIDGE_HEIGHT", shape.ridge_height()),
        ("HALL_BAY", shape.bay),
        ("SKYLIGHT_HALF_WIDTH", SKYLIGHT_HALF_WIDTH),
        ("SKYLIGHT_MARGIN", SKYLIGHT_MARGIN),
        ("MAT_CENTRE_X", BENCH.top.x),
        ("MAT_CENTRE_Z", BENCH.top.z),
        ("MAT_HALF_X", BENCH.half_mat.x),
        ("MAT_HALF_Z", BENCH.half_mat.y),
    ]
    .map(|(name, value)| format!("const {name}: f32 = {:?};\n", value as f32));
    materials.chain(sizes).collect()
}

/// What a hall surface is made of. The numbers are the codes the shader
/// switches on; [`wgsl_constants`] hands them to WGSL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Material {
    Floor,
    Wall,
    Ceiling,
    Beam,
    Skylight,
    EndWall,
    Window,
    /// The workbench's table: birch plywood.
    Bench,
    /// The cutting mat on the workbench.
    Mat,
}

impl Material {
    pub const ALL: [Material; 9] = [
        Material::Floor,
        Material::Wall,
        Material::Ceiling,
        Material::Beam,
        Material::Skylight,
        Material::EndWall,
        Material::Window,
        Material::Bench,
        Material::Mat,
    ];

    pub fn code(self) -> f32 {
        match self {
            Material::Floor => 0.0,
            Material::Wall => 1.0,
            Material::Ceiling => 2.0,
            Material::Beam => 3.0,
            Material::Skylight => 4.0,
            Material::EndWall => 5.0,
            Material::Window => 6.0,
            Material::Bench => 7.0,
            Material::Mat => 8.0,
        }
    }

    pub fn wgsl_name(self) -> &'static str {
        match self {
            Material::Floor => "MATERIAL_FLOOR",
            Material::Wall => "MATERIAL_WALL",
            Material::Ceiling => "MATERIAL_CEILING",
            Material::Beam => "MATERIAL_BEAM",
            Material::Skylight => "MATERIAL_SKYLIGHT",
            Material::EndWall => "MATERIAL_END_WALL",
            Material::Window => "MATERIAL_WINDOW",
            Material::Bench => "MATERIAL_BENCH",
            Material::Mat => "MATERIAL_MAT",
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct HallVertex {
    /// World frame, metres.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Direction of the wood grain or the boards.
    pub tangent: [f32; 3],
    /// [`Material::code`].
    pub material: f32,
}

impl HallVertex {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32];
}

/// A vertex before it is narrowed to `f32`.
#[derive(Debug, Clone, Copy)]
struct Point {
    position: DVec3,
    normal: DVec3,
}

/// Collects triangles, each with its corners ordered to face along the normal.
#[derive(Debug, Default)]
struct Builder {
    vertices: Vec<HallVertex>,
}

impl Builder {
    fn triangle(&mut self, corners: [Point; 3], tangent: DVec3, material: Material) {
        let [a, b, c] = corners;
        let facing = (b.position - a.position).cross(c.position - a.position).dot(a.normal + b.normal + c.normal);
        let ordered = if facing < 0.0 { [a, c, b] } else { [a, b, c] };
        self.vertices.extend(ordered.map(|p| HallVertex {
            position: p.position.as_vec3().to_array(),
            normal: p.normal.as_vec3().to_array(),
            tangent: tangent.as_vec3().to_array(),
            material: material.code(),
        }));
    }

    /// Corners in order around the quad.
    fn quad(&mut self, corners: [Point; 4], tangent: DVec3, material: Material) {
        let [a, b, c, d] = corners;
        self.triangle([a, b, c], tangent, material);
        self.triangle([a, c, d], tangent, material);
    }

    /// A flat quad with one normal.
    fn flat_quad(&mut self, corners: [DVec3; 4], normal: DVec3, tangent: DVec3, material: Material) {
        self.quad(corners.map(|position| Point { position, normal }), tangent, material);
    }

    /// An axis-aligned box from `low` to `high`, its faces turned outward.
    fn cuboid(&mut self, low: DVec3, high: DVec3, tangent: DVec3, material: Material) {
        let corner = |x: bool, y: bool, z: bool| {
            DVec3::new(if x { high.x } else { low.x }, if y { high.y } else { low.y }, if z { high.z } else { low.z })
        };
        for axis in 0..3 {
            for side in [false, true] {
                // The four corners of the face where `axis` is at `side`, in
                // order around it.
                let at = |u: bool, v: bool| match axis {
                    0 => corner(side, u, v),
                    1 => corner(u, side, v),
                    _ => corner(u, v, side),
                };
                let normal = DVec3::AXES[axis] * if side { 1.0 } else { -1.0 };
                self.flat_quad(
                    [at(false, false), at(true, false), at(true, true), at(false, true)],
                    normal,
                    tangent,
                    material,
                );
            }
        }
    }
}

/// A point of the cross-section in (`Z`, `Y`), with the normal pointing into
/// the hall.
#[derive(Debug, Clone, Copy)]
struct SectionPoint {
    at: DVec2,
    inward: DVec2,
}

fn world(x: f64, section: DVec2) -> DVec3 {
    DVec3::new(x, section.y, section.x)
}

fn world_direction(section: DVec2) -> DVec3 {
    DVec3::new(0.0, section.y, section.x)
}

const ARC_SEGMENTS: usize = 40;

/// The inner outline of the hall from the left foot of the wall, over the
/// ridge, to the right foot.
fn section(shape: &Hall) -> Vec<SectionPoint> {
    let arc = (0..=ARC_SEGMENTS).map(|i| {
        let angle = Angle::from_radians(std::f64::consts::PI * (1.0 - i as f64 / ARC_SEGMENTS as f64));
        // The vertical walls join the roof's normal smoothly.
        SectionPoint { at: shape.roof_point(angle), inward: shape.roof_inward(angle) }
    });
    let left_foot = SectionPoint { at: DVec2::new(-shape.half_width, 0.0), inward: DVec2::X };
    let right_foot = SectionPoint { at: DVec2::new(shape.half_width, 0.0), inward: -DVec2::X };
    std::iter::once(left_foot).chain(arc).chain(std::iter::once(right_foot)).collect()
}

/// The hall as a triangle list in the world frame.
pub(crate) fn hall_mesh(shape: &Hall) -> Vec<HallVertex> {
    let mut builder = Builder::default();
    let section = section(shape);
    floor(&mut builder, shape);
    shell(&mut builder, shape, &section);
    end_walls(&mut builder, shape, &section);
    for x in shape.arches() {
        arch(&mut builder, x, shape.arch, &section);
    }
    purlins(&mut builder, shape);
    builder.vertices
}

/// The triangles of [`HALL`] as it is drawn, in the world frame: floor,
/// walls, roof, arches and purlins. For the test that holds the flight to
/// the picture (D93).
pub fn hall_triangles() -> Vec<[DVec3; 3]> {
    let position = |v: &HallVertex| DVec3::from(v.position.map(f64::from));
    hall_mesh(&HALL).as_chunks::<3>().0.iter().map(|t| [position(&t[0]), position(&t[1]), position(&t[2])]).collect()
}

/// The workbench of `bench` as a triangle list in the world frame: a table
/// top on four legs, and the cutting mat on it.
pub(crate) fn bench_mesh(bench: &BenchShape) -> Vec<HallVertex> {
    const LEG: f64 = 0.05;
    const LEG_INSET: f64 = 0.06;
    let mut builder = Builder::default();
    let half_top = DVec3::new(bench.half_top.x, 0.0, bench.half_top.y);
    let under = bench.top - DVec3::Y * bench.top_thickness;
    builder.cuboid(under - half_top, bench.top + half_top, DVec3::X, Material::Bench);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let centre = DVec3::new(
            bench.top.x + sx * (bench.half_top.x - LEG_INSET),
            0.0,
            bench.top.z + sz * (bench.half_top.y - LEG_INSET),
        );
        let half = DVec3::new(LEG / 2.0, 0.0, LEG / 2.0);
        builder.cuboid(centre - half, DVec3::new(centre.x, under.y, centre.z) + half, DVec3::Y, Material::Bench);
    }
    let half_mat = DVec3::new(bench.half_mat.x, 0.0, bench.half_mat.y);
    builder.cuboid(bench.top - half_mat, bench.mat_top() + half_mat, DVec3::X, Material::Mat);
    builder.vertices
}

/// The triangles of `mesh` that cast shadows: arches and purlins. The shell
/// does not cast, since the sun stands in for the light of the skylights.
pub(crate) fn casters(mesh: &[HallVertex]) -> Vec<HallVertex> {
    mesh.as_chunks::<3>()
        .0
        .iter()
        .filter(|triangle| triangle[0].material == Material::Beam.code())
        .flatten()
        .copied()
        .collect()
}

fn floor(builder: &mut Builder, shape: &Hall) {
    let (s, e, w) = (shape.start, shape.end, shape.half_width);
    let corners = [DVec3::new(s, 0.0, -w), DVec3::new(e, 0.0, -w), DVec3::new(e, 0.0, w), DVec3::new(s, 0.0, w)];
    builder.flat_quad(corners, DVec3::Y, DVec3::X, Material::Floor);
}

/// Side walls and roof: each segment of the section, drawn the whole length
/// of the hall, except in the ridge band, where skylights alternate with roof.
fn shell(builder: &mut Builder, shape: &Hall, section: &[SectionPoint]) {
    let ridge_band = |a: &SectionPoint, b: &SectionPoint| (a.at.x + b.at.x).abs() / 2.0 < SKYLIGHT_HALF_WIDTH;
    for pair in section.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let is_wall = a.at.y < shape.wall_height - 1e-9 || b.at.y < shape.wall_height - 1e-9;
        let strip = |builder: &mut Builder, x0: f64, x1: f64, material: Material| {
            let point =
                |x: f64, p: &SectionPoint| Point { position: world(x, p.at), normal: world_direction(p.inward) };
            let tangent = if is_wall { DVec3::Y } else { DVec3::X };
            builder.quad([point(x0, &a), point(x1, &a), point(x1, &b), point(x0, &b)], tangent, material);
        };
        if is_wall {
            strip(builder, shape.start, shape.end, Material::Wall);
        } else if ridge_band(&a, &b) {
            let mut x = shape.start;
            while x < shape.end - 1e-9 {
                let next = x + shape.bay;
                strip(builder, x, x + SKYLIGHT_MARGIN, Material::Ceiling);
                strip(builder, x + SKYLIGHT_MARGIN, next - SKYLIGHT_MARGIN, Material::Skylight);
                strip(builder, next - SKYLIGHT_MARGIN, next, Material::Ceiling);
                x = next;
            }
        } else {
            strip(builder, shape.start, shape.end, Material::Ceiling);
        }
    }
}

/// Both end walls fill the section. The far one has a large window, cut out
/// of the wall: the wall and the window share one plane and no point, so
/// they cannot fight for depth, however far away and through however narrow
/// a lens they are seen.
fn end_walls(builder: &mut Builder, shape: &Hall, section: &[SectionPoint]) {
    let outline: Vec<DVec2> = section.iter().map(|point| point.at).collect();
    let mut fan = |x: f64, inward: DVec3, polygon: &[DVec2], material: Material| {
        for pair in polygon.windows(2).skip(1) {
            let corners = [polygon[0], pair[0], pair[1]].map(|p| Point { position: world(x, p), normal: inward });
            builder.triangle(corners, DVec3::Y, material);
        }
    };
    fan(shape.start, DVec3::X, &outline, Material::EndWall);
    // Two lines across and two lines up cut the far wall into nine parts;
    // the middle one is the window. Every cut runs through the whole wall,
    // so neighbours share their corners and no gap opens between them.
    let (half_width, bottom, top) = (shape.half_width * 0.55, shape.wall_height * 0.6, shape.ridge_height() * 0.8);
    let across = [f64::NEG_INFINITY, -half_width, half_width, f64::INFINITY];
    let up = [f64::NEG_INFINITY, bottom, top, f64::INFINITY];
    for column in 0..3 {
        for row in 0..3 {
            let part = [
                (DVec2::X, across[column]),
                (-DVec2::X, -across[column + 1]),
                (DVec2::Y, up[row]),
                (-DVec2::Y, -up[row + 1]),
            ]
            .into_iter()
            .filter(|(_, least)| least.is_finite())
            .fold(outline.clone(), |polygon, (along, least)| cut(&polygon, along, least));
            let material = if (column, row) == (1, 1) { Material::Window } else { Material::EndWall };
            fan(shape.end, -DVec3::X, &part, material);
        }
    }
}

/// The part of a convex polygon where `point.dot(along) >= least`.
fn cut(polygon: &[DVec2], along: DVec2, least: f64) -> Vec<DVec2> {
    let side = |point: DVec2| point.dot(along) - least;
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (&from, &to) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (a, b) = (side(from), side(to));
        if a >= 0.0 {
            kept.push(from);
        }
        if (a >= 0.0) != (b >= 0.0) {
            kept.push(from + (to - from) * (a / (a - b)));
        }
    }
    kept
}

/// One glulam arch: an inner face and two side faces, swept along the section.
fn arch(builder: &mut Builder, x: f64, beam: Beam, section: &[SectionPoint]) {
    let half = beam.width / 2.0;
    for pair in section.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let tangent = world_direction(b.at - a.at).normalize();
        let inner = |p: &SectionPoint| p.at + p.inward * beam.depth;
        let point = |x: f64, at: DVec2, normal: DVec3| Point { position: world(x, at), normal };
        let (na, nb) = (world_direction(a.inward), world_direction(b.inward));
        builder.quad(
            [
                point(x - half, inner(&a), na),
                point(x + half, inner(&a), na),
                point(x + half, inner(&b), nb),
                point(x - half, inner(&b), nb),
            ],
            tangent,
            Material::Beam,
        );
        for (side, normal) in [(x - half, -DVec3::X), (x + half, DVec3::X)] {
            let corners = [world(side, a.at), world(side, inner(&a)), world(side, inner(&b)), world(side, b.at)];
            builder.flat_quad(corners, normal, tangent, Material::Beam);
        }
    }
}

/// Lengthwise beams that carry the roof between the arches.
fn purlins(builder: &mut Builder, shape: &Hall) {
    let (depth, half_width) = (shape.purlin.depth, shape.purlin.width / 2.0);
    for angle in shape.purlin_angles {
        let (at, inward) = (shape.roof_point(angle), shape.roof_inward(angle));
        let along = inward.perp();
        let (s, e) = (shape.start, shape.end);
        let outer_a = at + along * half_width;
        let outer_b = at - along * half_width;
        let (inner_a, inner_b) = (outer_a + inward * depth, outer_b + inward * depth);
        let faces = [(inner_a, inner_b, inward), (outer_a, inner_a, along), (outer_b, inner_b, -along)];
        for (p, q, normal) in faces {
            builder.flat_quad(
                [world(s, p), world(e, p), world(e, q), world(s, q)],
                world_direction(normal),
                DVec3::X,
                Material::Beam,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(v: &HallVertex) -> DVec3 {
        DVec3::from(v.position.map(f64::from))
    }

    #[test]
    fn every_triangle_faces_its_normal_and_stays_inside_the_hall() {
        let vertices = hall_mesh(&HALL);
        assert_eq!(vertices.len() % 3, 0);
        for triangle in vertices.as_chunks::<3>().0.iter() {
            let [a, b, c] = [0, 1, 2].map(|i| position(&triangle[i]));
            let winding = (b - a).cross(c - a);
            assert!(winding.length() > 1e-9, "degenerate triangle {triangle:?}");
            let normal = DVec3::from(triangle[0].normal.map(f64::from));
            assert!(winding.normalize().dot(normal) > 0.5, "triangle faces away from its normal: {triangle:?}");
            for p in [a, b, c] {
                assert!(p.y >= -1e-6 && p.y <= HALL.ridge_height() + 1e-3);
                assert!(p.z.abs() <= HALL.half_width + 1e-3);
                assert!((HALL.start - 1e-3..=HALL.end + 1e-3).contains(&p.x));
            }
        }
    }

    #[test]
    fn each_end_wall_covers_the_whole_section_and_the_far_one_shares_it_with_its_window() {
        // Area of the section: the rectangle of the walls plus half an ellipse.
        let section_area =
            2.0 * HALL.half_width * HALL.wall_height + std::f64::consts::FRAC_PI_2 * HALL.half_width * HALL.rise;
        let vertices = hall_mesh(&HALL);
        let area_at = |x: f64, material: Material| -> f64 {
            vertices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|triangle| triangle.iter().all(|v| v.material == material.code()))
                .map(|triangle| [0, 1, 2].map(|i| position(&triangle[i])))
                .filter(|corners| corners.iter().all(|p| (p.x - x).abs() < 1e-6))
                .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
                .sum()
        };
        let window = area_at(HALL.end, Material::Window);
        let wanted = 2.0 * 0.55 * HALL.half_width * (0.8 * HALL.ridge_height() - 0.6 * HALL.wall_height);
        // The vertices are stored as `f32`.
        assert!((window / wanted - 1.0).abs() < 1e-6, "the window has {window} of {wanted} m²");
        // The wall and the window lie in one plane; were they to overlap,
        // their areas would add up to more than the section.
        for (x, glass) in [(HALL.start, 0.0), (HALL.end, window)] {
            let covered = area_at(x, Material::EndWall) + glass;
            // The arc is drawn with straight segments, which lose a little area.
            assert!(
                (covered / section_area - 1.0).abs() < 2e-3,
                "end wall at x = {x} covers {covered} of {section_area} m²"
            );
        }
    }

    #[test]
    fn the_bench_is_closed_boxes_that_face_outward_and_hold_the_mat_on_top() {
        let vertices = bench_mesh(&BENCH);
        let mut mat_top_area = 0.0;
        for triangle in vertices.as_chunks::<3>().0.iter() {
            let [a, b, c] = [0, 1, 2].map(|i| position(&triangle[i]));
            let normal = DVec3::from(triangle[0].normal.map(f64::from));
            assert!((b - a).cross(c - a).normalize().dot(normal) > 0.99, "{triangle:?}");
            assert!([a, b, c].iter().all(|p| p.y >= -1e-6 && p.y <= BENCH.mat_top().y + 1e-6));
            if triangle[0].material == Material::Mat.code() && normal.y > 0.5 {
                assert!([a, b, c].iter().all(|p| (p.y - BENCH.mat_top().y).abs() < 1e-6));
                mat_top_area += (b - a).cross(c - a).length() / 2.0;
            }
        }
        let expected = 4.0 * BENCH.half_mat.x * BENCH.half_mat.y;
        assert!((mat_top_area - expected).abs() < 1e-6, "the mat's top has {mat_top_area} m², not {expected}");
    }

    #[test]
    fn the_section_joins_wall_and_roof_without_a_kink() {
        let section = section(&HALL);
        let eave = section[1];
        assert!((eave.at - DVec2::new(-HALL.half_width, HALL.wall_height)).length() < 1e-9);
        assert!((eave.inward - DVec2::X).length() < 1e-9);
    }
}
