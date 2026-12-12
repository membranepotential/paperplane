//! The plane's shadow as the renderer draws it, checked against a reference
//! worked out on the CPU (D83): for each pixel, a ray from the camera finds
//! the point it sees, on the paper or on the floor, and a ray from that
//! point toward the sun tells whether the paper is in the way. Both rays go
//! through the triangles of the same paper mesh the renderer draws. The
//! renderer draws the share of the sun the plane lets through
//! ([`Renderer::show_plane_shadow_only`]); a pixel disagrees when one says
//! shadow and the other light.
//!
//! The reference casts a ray against every triangle, with a box around each
//! panel to skip most of them: slow, but plainly right.
//!
//! Set `PAPER_RENDER_TEST_IMAGES` to a folder to keep the pictures: the
//! renderer's, the reference's, and the pixels that disagree in red.

use paper_fold::{PlaneGeometry, Preset, build};
use paper_geom::{Angle, DQuat, DVec3};

use crate::image_test::{headless_gpu, keep};
use crate::mesh::PaperMesh;
use crate::renderer::sun_direction;
use crate::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Renderer, RgbaImage, Scene};

const SIZE: [u32; 2] = [320, 240];
/// The paper is drawn four times as thick as it is, as the app draws it.
const FACTOR: f64 = 4.0;
/// Where the plane frame's origin hangs: low enough that its shadow on the
/// floor is crisp and in the picture.
const PLANE_AT: DVec3 = DVec3::new(2.0, 0.3, 1.0);

/// One triangle of the paper mesh in the world, and the panel it belongs to.
struct Triangle {
    corners: [DVec3; 3],
    panel: usize,
}

/// The paper mesh in the world, as the reference casts rays through it.
struct Paper {
    triangles: Vec<Triangle>,
    /// The box around each panel's triangles.
    boxes: Vec<(DVec3, DVec3)>,
    /// The box around them all.
    around: (DVec3, DVec3),
    /// For each panel, the panels of its stack: parallel and less than
    /// `STACK_GAP` apart. A ray that leaves a face toward the sun crosses
    /// the paper of its own stack, which lets light through (or, for a face
    /// toward the sun, lies behind it); only other paper casts a shadow.
    stack: Vec<usize>,
}

/// Panels this close and parallel lie in one stack: more than the eight
/// layers of the dart's keel (0.7 mm), less than the depth of its keel.
const STACK_GAP: f64 = 0.002;

impl Paper {
    fn new(geometry: &PlaneGeometry, pose: Pose) -> Self {
        let mesh = PaperMesh::build(geometry, Exaggeration::new(FACTOR).expect("a valid factor"));
        let triangles: Vec<Triangle> = mesh
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|corners| Triangle {
                corners: [0, 1, 2].map(|k| pose.transform_point(glam::Vec3::from(corners[k].position).as_dvec3())),
                panel: corners[0].panel as usize,
            })
            .collect();
        let panels = geometry.panels();
        let mut boxes = vec![(DVec3::MAX, DVec3::MIN); panels.len()];
        for triangle in &triangles {
            let (low, high) = &mut boxes[triangle.panel];
            for corner in triangle.corners {
                (*low, *high) = (low.min(corner), high.max(corner));
            }
        }
        let first_of_stack = |index: usize| {
            let (normal, at) = (panels[index].normal(), panels[index].outline()[0]);
            (0..=index)
                .find(|&other| {
                    let parallel = normal.dot(panels[other].normal()).abs() > 1.0 - 1e-9;
                    parallel && normal.dot(panels[other].outline()[0] - at).abs() < STACK_GAP
                })
                .expect("a panel lies in its own stack")
        };
        let stack = (0..panels.len()).map(first_of_stack).collect();
        let around = boxes.iter().fold((DVec3::MAX, DVec3::MIN), |(low, high), b| (low.min(b.0), high.max(b.1)));
        Paper { triangles, boxes, around, stack }
    }

    /// The nearest paper along the ray from `origin` in `direction`, as its
    /// distance and panel, leaving out the panels `skip` names.
    fn hit(&self, origin: DVec3, direction: DVec3, skip: impl Fn(usize) -> bool) -> Option<(f64, usize)> {
        let near_box = |&(low, high): &(DVec3, DVec3)| ray_meets_box(origin, direction, low, high);
        if !near_box(&self.around) {
            return None;
        }
        let open: Vec<bool> =
            self.boxes.iter().enumerate().map(|(panel, bounds)| !skip(panel) && near_box(bounds)).collect();
        self.triangles
            .iter()
            .filter(|triangle| open[triangle.panel])
            .filter_map(|triangle| {
                ray_meets_triangle(origin, direction, &triangle.corners).map(|t| (t, triangle.panel))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// Whether the ray meets the box (slab test).
fn ray_meets_box(origin: DVec3, direction: DVec3, low: DVec3, high: DVec3) -> bool {
    let inverse = direction.recip();
    let (a, b) = ((low - origin) * inverse, (high - origin) * inverse);
    let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
    far >= near.max(0.0)
}

/// The distance along the ray to the triangle (Möller and Trumbore), if it
/// meets it in front of its origin.
fn ray_meets_triangle(origin: DVec3, direction: DVec3, [a, b, c]: &[DVec3; 3]) -> Option<f64> {
    let (ab, ac) = (*b - *a, *c - *a);
    let p = direction.cross(ac);
    let determinant = ab.dot(p);
    if determinant.abs() < 1e-18 {
        return None;
    }
    let to_origin = origin - *a;
    let u = to_origin.dot(p) / determinant;
    let q = to_origin.cross(ab);
    let v = direction.dot(q) / determinant;
    let t = ac.dot(q) / determinant;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

/// What the camera sees at a pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    Paper { panel: usize, shadowed: bool },
    Floor { shadowed: bool },
    Nothing,
}

impl Seen {
    fn shadowed(self) -> Option<bool> {
        match self {
            Seen::Paper { shadowed, .. } | Seen::Floor { shadowed } => Some(shadowed),
            Seen::Nothing => None,
        }
    }

    /// Paper and floor; pixels where the two meet mix both in the picture.
    fn surface(self) -> u8 {
        match self {
            Seen::Paper { .. } => 1,
            Seen::Floor { .. } => 2,
            Seen::Nothing => 0,
        }
    }
}

/// The reference at every pixel, row by row from the top left.
fn reference(paper: &Paper, camera: &Camera) -> Vec<Seen> {
    let [width, height] = SIZE.map(f64::from);
    let to_world = camera.view_projection(width / height).inverse();
    let sun = sun_direction();
    let mut seen = Vec::with_capacity((SIZE[0] * SIZE[1]) as usize);
    for row in 0..SIZE[1] {
        for column in 0..SIZE[0] {
            let ndc = DVec3::new(
                (f64::from(column) + 0.5) / width * 2.0 - 1.0,
                1.0 - (f64::from(row) + 0.5) / height * 2.0,
                0.5,
            );
            let direction = (to_world.project_point3(ndc) - camera.eye).normalize();
            let on_floor = (direction.y < 0.0).then(|| -camera.eye.y / direction.y);
            let on_paper = paper.hit(camera.eye, direction, |_| false);
            seen.push(match (on_paper, on_floor) {
                (Some((t, panel)), floor) if floor.is_none_or(|floor| t < floor) => {
                    let point = camera.eye + direction * t;
                    let own = paper.stack[panel];
                    let shadowed = paper.hit(point, sun, |other| paper.stack[other] == own).is_some();
                    Seen::Paper { panel, shadowed }
                }
                (_, Some(t)) => {
                    Seen::Floor { shadowed: paper.hit(camera.eye + direction * t, sun, |_| false).is_some() }
                }
                _ => Seen::Nothing,
            });
        }
    }
    seen
}

/// Of the pixels on the paper and on the floor: how many disagree, and how
/// many were compared.
#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    paper: [u32; 2],
    floor: [u32; 2],
}

impl Tally {
    fn add(self, other: Tally) -> Tally {
        let sum = |a: [u32; 2], b: [u32; 2]| [a[0] + b[0], a[1] + b[1]];
        Tally { paper: sum(self.paper, other.paper), floor: sum(self.floor, other.floor) }
    }

    fn share([wrong, all]: [u32; 2]) -> f64 {
        f64::from(wrong) / f64::from(all.max(1))
    }
}

/// The share of the sun the renderer drew at a pixel, 0 to 1: the grey of
/// [`Renderer::show_plane_shadow_only`], decoded from sRGB.
fn drawn_light(image: &RgbaImage, column: u32, row: u32) -> f64 {
    let encoded = f64::from(image.pixel(column, row)[0]) / 255.0;
    if encoded <= 0.04045 { encoded / 12.92 } else { ((encoded + 0.055) / 1.055).powf(2.4) }
}

/// Compares the renderer with the reference in one view, and keeps the
/// pictures under `name`.
fn compare(
    gpu: &Gpu,
    renderer: &mut Renderer,
    geometry: &PlaneGeometry,
    pose: Pose,
    camera: Camera,
    name: &str,
) -> Tally {
    let plane = PlacedPlane { geometry, pose, exaggeration: Exaggeration::new(FACTOR).expect("a valid factor") };
    let scene = Scene { camera, plane: Some(plane), overlay: &[] };
    let drawn = renderer.render_to_image(gpu, &scene, SIZE).expect("the scene draws");
    let seen = reference(&Paper::new(geometry, pose), &camera);
    let at = |column: u32, row: u32| seen[(row * SIZE[0] + column) as usize];
    let mut tally = Tally::default();
    let mut marks = drawn.pixels().to_vec();
    let mut truth = vec![0u8; marks.len()];
    for row in 1..SIZE[1] - 1 {
        for column in 1..SIZE[0] - 1 {
            let here = at(column, row);
            let Some(shadowed) = here.shadowed() else { continue };
            let index = ((row * SIZE[0] + column) * 4) as usize;
            truth[index..index + 4].copy_from_slice(&if shadowed { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
            // Pixels at the paper's outline mix paper and floor.
            let neighbours = [(column - 1, row), (column + 1, row), (column, row - 1), (column, row + 1)];
            if neighbours.iter().any(|&(c, r)| at(c, r).surface() != here.surface()) {
                continue;
            }
            let disagrees = (drawn_light(&drawn, column, row) < 0.5) != shadowed;
            let count = if matches!(here, Seen::Paper { .. }) { &mut tally.paper } else { &mut tally.floor };
            count[1] += 1;
            if disagrees {
                count[0] += 1;
                marks[index..index + 4].copy_from_slice(&[230, 30, 30, 255]);
            }
        }
    }
    keep(&drawn, &format!("shadow-{name}-drawn.png"));
    let picture = |pixels: Vec<u8>| RgbaImage::new(SIZE[0], SIZE[1], pixels).expect("four bytes per pixel");
    keep(&picture(truth), &format!("shadow-{name}-reference.png"));
    keep(&picture(marks), &format!("shadow-{name}-disagree.png"));
    eprintln!(
        "{name}: paper {} of {} pixels disagree, floor {} of {}",
        tally.paper[0], tally.paper[1], tally.floor[0], tally.floor[1]
    );
    tally
}

/// The eye `distance` from `target`, turned `yaw` about the vertical from
/// behind the target (looking down the hall) and `pitch` above it.
fn eye_on(target: DVec3, distance: f64, yaw: f64, pitch: f64) -> Camera {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    let from = DVec3::new(-yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
    Camera { eye: target + from * distance, target, fov_y: Angle::from_degrees(45.0) }
}

/// The classic dart level, diving at 60° and rolled by 90°, each seen close
/// from the sun's side, from the other side and from below, and from above
/// with its shadow on the floor. Each view has its own limit for the
/// paper's pixels, so that a new error in one view does not hide behind the
/// others (R14).
#[test]
fn the_plane_s_shadow_matches_rays_cast_toward_the_sun() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    renderer.show_plane_shadow_only(true);
    let geometry = build(&Preset::ClassicDart.program()).expect("the classic dart builds");
    let attitudes = [
        ("level", DQuat::IDENTITY),
        ("diving", DQuat::from_rotation_z(-Angle::from_degrees(60.0).radians())),
        ("rolled", DQuat::from_rotation_x(Angle::from_degrees(90.0).radians())),
    ];
    let sun = sun_direction();
    let mut total = Tally::default();
    for (attitude, rotation) in attitudes {
        let pose = Pose { rotation, translation: PLANE_AT };
        let shadow = PLANE_AT - sun * (PLANE_AT.y / sun.y);
        // The most of the paper's pixels that may disagree in each view,
        // about one point above the most of the three attitudes. The
        // views lit by the sun disagree least (0.6 %); from the other side
        // and from below most (5.5 %): there the sun grazes the keel and
        // the faces turned away from it, where the texel steps of the map
        // show. From above, the paper is a few hundred pixels (4.6 %).
        let views = [
            ("sun-side", eye_on(PLANE_AT, 0.45, -70.0, 35.0), 0.015),
            ("shade-side", eye_on(PLANE_AT, 0.45, 120.0, 25.0), 0.065),
            ("below", eye_on(PLANE_AT, 0.4, 150.0, -35.0), 0.065),
            ("floor", eye_on((PLANE_AT + shadow) / 2.0, 1.2, 60.0, 55.0), 0.06),
        ];
        for (view, camera, limit) in views {
            let name = format!("{attitude}-{view}");
            let tally = compare(&gpu, &mut renderer, &geometry, pose, camera, &name);
            let share = Tally::share(tally.paper);
            assert!(share < limit, "{name}: {:.2} % of the paper's pixels disagree", share * 100.0);
            total = total.add(tally);
        }
    }
    let (paper, floor) = (Tally::share(total.paper), Tally::share(total.floor));
    eprintln!(
        "disagree: {:.2} % of {} pixels on the paper, {:.2} % of {} on the floor",
        paper * 100.0,
        total.paper[1],
        floor * 100.0,
        total.floor[1]
    );
    // The renderer draws 2.8 % of the paper's pixels other than the rays
    // (D82): thin lines along the edges of shadows, where its filter blurs
    // over two texels of the map and the rays cut sharply, and the texel
    // steps of a shadow cast at a grazing angle. Before D82 it was 6.8 % on
    // the same views without the ones from below: the test point left the
    // paper too little for coarse levels, so the far side of a diving plane
    // shadowed itself in patches, and too far at the nose, past the wing
    // above the keel. With the risers of D94 and before walls kept their
    // test point off their own paper, it was 3.9 %: rims, joints and risers
    // turned away from the sun shadowed themselves along their length. More
    // than 3.5 % means a new kind of error.
    assert!(paper < 0.035, "{:.2} % of the paper's pixels disagree", paper * 100.0);
    // 0.02 %: single pixels at the shadow's outline.
    assert!(floor < 0.001, "{:.3} % of the floor's pixels disagree", floor * 100.0);
}
