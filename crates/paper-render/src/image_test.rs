//! Image tests: draw scenes without a window and check the pictures by their
//! content, loosely enough that another GPU or driver still passes. The
//! expected colours were measured on the development machine. They skip when
//! the machine has no GPU adapter.
//!
//! Set `PAPER_RENDER_TEST_IMAGES` to a folder to keep the pictures.

use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
use paper_geom::{Angle, DVec3};

use crate::renderer::sun_direction;
use crate::{
    Camera, Colour, Exaggeration, Ghost, Gpu, GpuError, OverlayLine, PlacedPlane, Pose, Quality, Renderer, RgbaImage,
    Scene, Setting,
};

const SIZE: [u32; 2] = [480, 270];
const PLANE_AT: DVec3 = DVec3::new(0.6, 0.7, 0.0);
/// A point on the right wing, in the plane frame.
const ON_WING: DVec3 = DVec3::new(0.0, 0.0, 0.018);
/// The middle of the plane's rear half, where wings and keel overlap in the
/// light's view, so its shadow is darkest.
const SHADOW_CORE: DVec3 = DVec3::new(-0.09, 0.0, 0.0);

pub(crate) fn camera() -> Camera {
    Camera { eye: DVec3::new(0.16, 0.86, -0.27), target: PLANE_AT - DVec3::Y * 0.08, fov_y: Angle::from_degrees(50.0) }
}

/// Mean colour, 0 to 1 per channel, of the square of pixels around `centre`.
pub(crate) fn mean_colour(image: &RgbaImage, centre: [u32; 2], radius: u32) -> [f64; 3] {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for y in centre[1] - radius..=centre[1] + radius {
        for x in centre[0] - radius..=centre[0] + radius {
            let pixel = image.pixel(x, y);
            (0..3).for_each(|c| sum[c] += f64::from(pixel[c]) / 255.0);
            count += 1.0;
        }
    }
    sum.map(|s| s / count)
}

pub(crate) fn luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The pixel a world point lands on.
fn pixel_of(point: DVec3) -> [u32; 2] {
    let ndc = camera().to_ndc(point, f64::from(SIZE[0]) / f64::from(SIZE[1])).expect("point in front of the camera");
    assert!(ndc.x.abs() < 0.9 && ndc.y.abs() < 0.9, "{point} lies outside the picture");
    let x = (ndc.x + 1.0) / 2.0 * f64::from(SIZE[0]);
    let y = (1.0 - ndc.y) / 2.0 * f64::from(SIZE[1]);
    [x as u32, y as u32]
}

fn assert_close(actual: [f64; 3], expected: [f64; 3], what: &str) {
    const TOLERANCE: f64 = 0.08;
    let off = (0..3).map(|c| (actual[c] - expected[c]).abs()).fold(0.0, f64::max);
    assert!(off < TOLERANCE, "{what}: mean colour {actual:?}, expected {expected:?} within {TOLERANCE}");
}

/// The headless GPU, or `None` on a machine without any graphics adapter.
pub(crate) fn headless_gpu() -> Option<Gpu> {
    match pollster::block_on(Gpu::headless()) {
        Ok(gpu) => Some(gpu),
        // Only a machine without any graphics adapter may skip. A device that
        // fails to open is a bug in our set-up and must fail the test.
        Err(error @ GpuError::NoAdapter(_)) => {
            eprintln!("SKIPPED the image test: {error}");
            None
        }
        Err(error) => panic!("cannot open the graphics device: {error}"),
    }
}

/// Keeps a picture when `PAPER_RENDER_TEST_IMAGES` names a folder.
pub(crate) fn keep(image: &RgbaImage, name: &str) {
    if let Ok(dir) = std::env::var("PAPER_RENDER_TEST_IMAGES") {
        image.save_png(&std::path::Path::new(&dir).join(name)).expect("writable");
    }
}

/// The pixel's colour as 8-bit sRGB.
pub(crate) fn rgb(image: &RgbaImage, [x, y]: [u32; 2]) -> [u8; 3] {
    let [r, g, b, _] = image.pixel(x, y);
    [r, g, b]
}

/// The centre of the pixels that have exactly the colour `rgb`.
pub(crate) fn centre_of(image: &RgbaImage, colour: [u8; 3]) -> Option<[f64; 2]> {
    let (mut sum, mut count) = ([0.0, 0.0], 0.0);
    for y in 0..image.height() {
        for x in 0..image.width() {
            if rgb(image, [x, y]) == colour {
                sum = [sum[0] + f64::from(x), sum[1] + f64::from(y)];
                count += 1.0;
            }
        }
    }
    (count > 0.0).then(|| sum.map(|s| s / count))
}

#[test]
fn the_dart_is_drawn_lit_and_casts_a_shadow() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(PLANE_AT), exaggeration: Exaggeration::NONE };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut render = |plane: Option<PlacedPlane>| {
        renderer.render_to_image(&gpu, &Scene { camera: camera(), plane, overlay: &[] }, SIZE).expect("readback works")
    };
    let with_plane = render(Some(plane));
    let empty_hall = render(None);
    keep(&with_plane, "image-test-dart.png");
    keep(&empty_hall, "image-test-hall.png");

    // Not blank: the hall alone is neither black nor white, and has structure.
    let lums: Vec<f64> = empty_hall
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| luminance([p[0], p[1], p[2]].map(|c| f64::from(c) / 255.0)))
        .collect();
    let mean = lums.iter().sum::<f64>() / lums.len() as f64;
    let spread = (lums.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / lums.len() as f64).sqrt();
    assert!((0.15..0.85).contains(&mean), "the hall is too dark or too bright: mean luminance {mean}");
    assert!(spread > 0.015, "the hall is blank: luminance spread {spread}");

    // The plane and its shadow change a plausible share of the picture.
    let changed = with_plane
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(empty_hall.pixels().as_chunks::<4>().0.iter())
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 25))
        .count();
    let share = changed as f64 / f64::from(SIZE[0] * SIZE[1]);
    assert!((0.02..0.4).contains(&share), "plane and shadow cover {share} of the picture");

    // The wing is lit paper: bright and nearly neutral.
    let wing = mean_colour(&with_plane, pixel_of(PLANE_AT + ON_WING), 2);
    assert!(luminance(wing) > 0.6, "the wing is dark: {wing:?}");
    assert_close(wing, [0.89, 0.88, 0.85], "wing");

    // Under the plane, along the light, the floor is darker.
    let caster = PLANE_AT + SHADOW_CORE;
    let shadow = caster - sun_direction() * (caster.y / sun_direction().y);
    let shaded = mean_colour(&with_plane, pixel_of(shadow), 2);
    let unshaded = mean_colour(&empty_hall, pixel_of(shadow), 2);
    assert!(luminance(shaded) < 0.75 * luminance(unshaded), "no shadow: floor {unshaded:?} becomes only {shaded:?}");

    // The floor, far from plane and shadow, keeps its oak colour.
    assert_close(mean_colour(&empty_hall, [40, 250], 6), [0.58, 0.45, 0.31], "floor");
}

/// Overlay dots land where the world frame says, not mirrored, and show the
/// exact 8-bit colour they were given: the line shader undoes the tone
/// mapping and the vignette.
#[test]
fn overlay_dots_show_their_colour_exactly_and_on_the_correct_side() {
    let Some(gpu) = headless_gpu() else { return };
    // Down the hall from behind the throw line: +Z is to the right, +Y up.
    let camera =
        Camera { eye: DVec3::new(-2.0, 1.5, 0.0), target: DVec3::new(3.0, 1.5, 0.0), fov_y: Angle::from_degrees(50.0) };
    let ahead = DVec3::new(3.0, 1.5, 0.0);
    let dot = |at: DVec3, (r, g, b): (u8, u8, u8)| OverlayLine {
        from: at,
        to: at,
        colour: Colour::from_srgb8(r, g, b),
        width: 14.0,
    };
    // The interface's valley blue, mountain red and marker yellow.
    let (right, up, left) = ((0x2B, 0x6C, 0xB0), (0xB2, 0x3A, 0x27), (0xF2, 0xD6, 0x4B));
    let overlay = [
        dot(ahead + DVec3::new(0.0, 0.0, 1.2), right),
        dot(ahead + DVec3::new(0.0, 0.9, 0.0), up),
        dot(ahead + DVec3::new(0.0, -0.4, -1.6), left),
    ];
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let image = renderer
        .render_to_image(&gpu, &Scene { camera, plane: None, overlay: &overlay }, SIZE)
        .expect("readback works");
    keep(&image, "image-test-overlay.png");

    let found =
        |(r, g, b): (u8, u8, u8)| centre_of(&image, [r, g, b]).unwrap_or_else(|| panic!("no pixel of {r}, {g}, {b}"));
    let middle = [f64::from(SIZE[0]) / 2.0, f64::from(SIZE[1]) / 2.0];
    let [right_x, right_y] = found(right);
    let [up_x, up_y] = found(up);
    let [left_x, left_y] = found(left);
    assert!(right_x > middle[0] + 20.0 && (right_y - middle[1]).abs() < 3.0, "+Z dot at {right_x}, {right_y}");
    assert!(up_y < middle[1] - 20.0 && (up_x - middle[0]).abs() < 3.0, "+Y dot at {up_x}, {up_y}");
    assert!(left_x < middle[0] - 20.0 && left_y > middle[1], "-Z, -Y dot at {left_x}, {left_y}");
}

/// The workbench puts a dark green cutting mat with a pale grid under the
/// packet; the hall alone shows the oak floor there.
#[test]
fn the_workbench_shows_the_packet_on_a_green_mat() {
    let Some(gpu) = headless_gpu() else { return };
    let mat = Setting::Workbench.work_surface().expect("the workbench has a mat");
    let sheet = flat_sheet();
    // The sheet covers 30 x 21 cm of the mat's 60 x 45 cm; look straight
    // down at it from a little behind.
    let camera = Camera { eye: mat + DVec3::new(-0.25, 0.6, 0.0), target: mat, fov_y: Angle::from_degrees(50.0) };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut render = |setting: Setting| {
        renderer.set_setting(setting);
        let plane = PlacedPlane { geometry: &sheet, pose: Pose::at(mat), exaggeration: Exaggeration::NONE };
        renderer
            .render_to_image(&gpu, &Scene { camera, plane: Some(plane), overlay: &[] }, SIZE)
            .expect("readback works")
    };
    let bench = render(Setting::Workbench);
    let hall = render(Setting::Hall);
    keep(&bench, "image-test-workbench.png");
    keep(&hall, "image-test-workbench-hall.png");
    assert_eq!(renderer.setting(), Setting::Hall);

    let pixel = |point: DVec3| {
        let ndc = camera.to_ndc(point, f64::from(SIZE[0]) / f64::from(SIZE[1])).expect("in front of the camera");
        [((ndc.x + 1.0) / 2.0 * f64::from(SIZE[0])) as u32, ((1.0 - ndc.y) / 2.0 * f64::from(SIZE[1])) as u32]
    };
    // Between the sheet's edge (10.5 cm out) and the mat's (22.5 cm).
    let on_mat = pixel(mat + DVec3::new(0.0, 0.0, 0.16));
    let [r, g, b] = mean_colour(&bench, on_mat, 4);
    assert!(g > r && g > 0.9 * b && luminance([r, g, b]) < 0.35, "the mat is not dark green: {:?}", [r, g, b]);
    let [r, g, b] = mean_colour(&hall, on_mat, 4);
    assert!(r > g && g > b, "without the bench the floor is not oak: {:?}", [r, g, b]);
    // The grid: the brightest pixels near that spot stand well above the mean.
    let brightest = (0..=8u32)
        .flat_map(|dy| (0..=8u32).map(move |dx| [on_mat[0] + dx - 4, on_mat[1] + dy - 4]))
        .map(|p| luminance(mean_colour(&bench, p, 0)))
        .fold(0.0, f64::max);
    assert!(brightest > luminance(mean_colour(&bench, on_mat, 4)) + 0.08, "no grid on the mat");
    // The sheet stays paper white on the mat.
    assert!(luminance(mean_colour(&bench, pixel(mat), 3)) > 0.6, "the sheet is dark on the mat");
}

/// A mirror-symmetric plane looks mirror-symmetric from straight above and
/// from straight ahead, with the thickness exaggerated as in the app. The
/// dart is turned so that its nose points away from the sun: the sun then
/// lies in its plane of symmetry and lights both wings alike, and its
/// shadow falls along that plane. The test compares the silhouette (where
/// the picture differs from the empty hall) and the brightness of the paper
/// with their mirror images.
#[test]
fn a_symmetric_plane_looks_symmetric_from_above_and_ahead() {
    let Some(gpu) = headless_gpu() else { return };
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets/classic_dart.ron");
    let program = paper_fold::parse_program(&std::fs::read_to_string(path).expect("the preset")).expect("parses");
    let geometry = paper_fold::build(&program).expect("the dart builds");
    let away_from_sun = DVec3::new(-sun_direction().x, 0.0, -sun_direction().z).normalize();
    let rotation = paper_geom::DQuat::from_rotation_arc(DVec3::X, away_from_sun);
    let pose = Pose { rotation, translation: DVec3::new(2.0, 1.0, 0.0) };
    let corners = geometry.panels().iter().flat_map(|panel| panel.outline().iter().copied());
    let (min, max) = corners.fold((DVec3::MAX, DVec3::MIN), |(min, max), p| (min.min(p), max.max(p)));
    let middle = pose.transform_point((min + max) / 2.0);
    let size = [480, 360];
    // In the plane of symmetry, so the picture's middle column is its image.
    let views = [("above", rotation * DVec3::new(-0.001, 0.3, 0.0)), ("ahead", rotation * DVec3::new(0.3, 0.08, 0.0))];
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    for (name, offset) in views {
        let camera = Camera { eye: middle + offset, target: middle, fov_y: Angle::from_degrees(50.0) };
        let plane = PlacedPlane { geometry: &geometry, pose, exaggeration: Exaggeration::new(4.0).expect("valid") };
        let mut render =
            |plane| renderer.render_to_image(&gpu, &Scene { camera, plane, overlay: &[] }, size).expect("readback");
        let (with_plane, empty) = (render(Some(plane)), render(None));
        keep(&with_plane, &format!("image-test-symmetry-{name}.png"));

        let mirrored = |[x, y]: [u32; 2]| [size[0] - 1 - x, y];
        let paper = |p: [u32; 2]| {
            let (a, b) = (with_plane.pixel(p[0], p[1]), empty.pixel(p[0], p[1]));
            (0..3).any(|c| a[c].abs_diff(b[c]) > 25)
        };
        // A pixel on the paper's edge mixes paper and background, and the
        // background is not symmetric: such a pixel may count as paper on
        // one side only. So a pixel lacks its mirror image only if no pixel
        // around the mirrored place shows paper either.
        let near_paper = |[x, y]: [u32; 2]| {
            let around = |centre: u32, end: u32| centre.saturating_sub(1)..=(centre + 1).min(end - 1);
            around(y, size[1]).any(|y| around(x, size[0]).any(|x| paper([x, y])))
        };
        let pixels = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| [x, y]));
        let (mut either, mut both, mut brightness) = (0, 0, 0.0);
        for p in pixels {
            match (paper(p), paper(mirrored(p))) {
                (true, true) => {
                    both += 1;
                    let lum = |q: [u32; 2]| luminance(mean_colour(&with_plane, q, 0));
                    brightness += (lum(p) - lum(mirrored(p))).abs();
                }
                (true, false) if !near_paper(mirrored(p)) => either += 1,
                _ => {}
            }
        }
        let silhouette = f64::from(either) / f64::from(either + both);
        let brightness = brightness / f64::from(both);
        assert!(both > 2000, "{name}: the plane covers only {both} pixels");
        assert!(silhouette < 0.003, "{name}: {silhouette} of the silhouette lacks its mirror image");
        assert!(brightness < 0.015, "{name}: mirrored pixels differ in brightness by {brightness} on average");
    }
}

/// The largest difference of a colour channel between two pictures of the
/// same size, in 8-bit steps, over the pixels `within` selects.
pub(crate) fn largest_difference(a: &RgbaImage, b: &RgbaImage, within: impl Fn(u32, u32) -> bool) -> u8 {
    (0..a.height())
        .flat_map(|y| (0..a.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| within(x, y))
        .flat_map(|(x, y)| {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            (0..3).map(move |c| p[c].abs_diff(q[c]))
        })
        .max()
        .unwrap_or(0)
}

/// A scene texture holds the picture that an image of the same scene shows,
/// and egui draws it in a panel unchanged: the browser gets the gallery's
/// pictures without reading pixels back. egui knows it until it is freed.
#[test]
fn a_scene_texture_holds_the_picture_and_egui_shows_it() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(PLANE_AT), exaggeration: Exaggeration::NONE };
    let scene = Scene { camera: camera(), plane: Some(plane), overlay: &[] };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let texture = renderer.create_scene_texture(&gpu, SIZE);
    assert_eq!(texture.size(), SIZE);
    assert!(matches!(texture.id(), egui::TextureId::User(_)), "not a texture of ours: {:?}", texture.id());
    renderer.render_to_texture(&gpu, &scene, &texture).expect("the GPU draws");
    let image = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    let in_texture = renderer.read_scene_texture(&gpu, &texture);
    keep(&in_texture, "image-test-scene-texture.png");
    // The shader's sRGB curve and the hardware's round differently.
    let off = largest_difference(&in_texture, &image, |_, _| true);
    assert!(off <= 2, "the texture differs from the image by up to {off} steps");

    // egui shows the texture over the left half of an empty hall.
    let ctx = egui::Context::default();
    let half = [SIZE[0] / 2, SIZE[1]];
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0] as f32, SIZE[1] as f32))),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        let picture = egui::load::SizedTexture::new(texture.id(), egui::vec2(half[0] as f32, half[1] as f32));
        let image = egui::Image::new(picture).uv(egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(0.5, 1.0)));
        ui.put(egui::Rect::from_min_size(egui::Pos2::ZERO, picture.size), image);
    });
    let ui = crate::UiFrame {
        primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
        textures_delta: output.textures_delta,
        pixels_per_point: output.pixels_per_point,
    };
    let empty = Scene { camera: camera(), plane: None, overlay: &[] };
    let shown = renderer.render_frame_to_image(&gpu, &empty, crate::ViewRect::FULL, SIZE, Some(ui)).expect("readback");
    keep(&shown, "image-test-scene-texture-in-egui.png");
    // Off the edges, where egui's filter blends in the next texel.
    let inside = |x: u32, y: u32| x > 1 && x + 2 < half[0] && y > 1 && y + 2 < half[1];
    let off = largest_difference(&shown, &in_texture, inside);
    assert!(off <= 3, "egui shows the texture with differences up to {off} steps");
    // The right half still shows the hall, without the plane.
    let plane_pixel = pixel_of(PLANE_AT + ON_WING);
    assert!(plane_pixel[0] > half[0], "the wing must lie in the right half for this check");
    assert!(luminance(mean_colour(&shown, plane_pixel, 1)) < luminance(mean_colour(&image, plane_pixel, 1)) - 0.1);

    let id = texture.id();
    assert!(renderer.knows_texture(id));
    renderer.free_scene_texture(texture);
    assert!(!renderer.knows_texture(id));
}

/// A ghost shows translucent over the hall with its own pose, in the
/// colours it is given, and leaves the scene as it was once cleared.
#[test]
fn a_ghost_shows_translucent_until_cleared() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(PLANE_AT), exaggeration: Exaggeration::NONE };
    let scene = Scene { camera: camera(), plane: Some(plane), overlay: &[] };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let without = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");

    // A flat sheet beside the dart, one layer everywhere, in the
    // interface's ghost style.
    let sheet = flat_sheet();
    let beside = DVec3::new(0.05, -0.1, 0.3);
    let fill = [0xED, 0xF1, 0xE7];
    let ghost = Ghost {
        plane: PlacedPlane { geometry: &sheet, pose: Pose::at(PLANE_AT + beside), ..plane },
        fill: Colour::from_srgb8(fill[0], fill[1], fill[2]),
        outline: Colour::from_srgb8(0x1F, 0x2A, 0x2E),
        opacity: 0.45,
    };
    renderer.set_ghost(&gpu, Some(ghost));
    let with = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    keep(&with, "image-test-ghost.png");

    // Over the floor, each changed pixel lies the share `share` of the way
    // from the floor to the fill: about the opacity on the faces, below 0 on
    // the dark outline.
    let full = luminance(fill.map(|c| f64::from(c) / 255.0));
    let pixels = (2..SIZE[1] - 2).flat_map(|y| (2..SIZE[0] - 2).map(move |x| [x, y]));
    let mut shares: Vec<f64> = pixels
        .filter(|&[x, y]| (0..3).any(|c| with.pixel(x, y)[c].abs_diff(without.pixel(x, y)[c]) > 25))
        .map(|p| {
            let floor = luminance(mean_colour(&without, p, 0));
            (luminance(mean_colour(&with, p, 0)) - floor) / (full - floor)
        })
        .collect();
    shares.sort_by(f64::total_cmp);
    assert!(shares.len() > 1000, "the ghost covers only {} pixels", shares.len());
    let median = shares[shares.len() / 2];
    assert!((0.3..0.6).contains(&median), "the ghost covers the floor by {median}, not about 0.45");
    let outline = shares.iter().filter(|&&share| share < 0.0).count() as f64 / shares.len() as f64;
    assert!((0.02..0.4).contains(&outline), "{outline} of the ghost is outline");
    // The real dart stays as it was.
    let wing = pixel_of(PLANE_AT + ON_WING);
    assert_close(mean_colour(&with, wing, 1), mean_colour(&without, wing, 1), "the real wing");

    renderer.set_ghost(&gpu, None);
    let cleared = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    assert!(cleared.pixels() == without.pixels(), "the cleared ghost leaves a trace");
}

/// The low quality draws the same scene with coarser shadows and edges, and
/// switching back gives the high quality's picture again.
#[test]
fn the_low_quality_draws_the_same_scene() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(PLANE_AT), exaggeration: Exaggeration::NONE };
    let scene = Scene { camera: camera(), plane: Some(plane), overlay: &[] };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    assert_eq!(renderer.quality(), Quality::High);
    let high = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    renderer.set_quality(&gpu, Quality::Low);
    let low = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    keep(&low, "image-test-low-quality.png");
    let caster = PLANE_AT + SHADOW_CORE;
    let shadow = caster - sun_direction() * (caster.y / sun_direction().y);
    for (what, point) in [("wing", PLANE_AT + ON_WING), ("shadow", shadow)] {
        let spot = pixel_of(point);
        assert_close(mean_colour(&low, spot, 2), mean_colour(&high, spot, 2), what);
    }
    renderer.set_quality(&gpu, Quality::High);
    let again = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
    assert!(again.pixels() == high.pixels(), "the high quality changed after a switch");
}

/// A stack of layers seen edge-on reads as layers: with the thickness
/// exaggerated it grows on screen by about that factor, and lines mark
/// where the layers meet.
#[test]
fn a_stack_of_layers_grows_with_the_exaggeration_and_shows_its_layers() {
    let Some(gpu) = headless_gpu() else { return };
    const FOLDS: u32 = 8;
    let plate = weighted_plate(FOLDS);
    let at = DVec3::new(1.0, 0.5, 0.0);
    // The folded leading edge, at +X, seen from 3 cm in front, level with
    // the plate's lower face so that no face shows, only the edge.
    let edge = at + DVec3::new(0.025, 0.0, 0.0);
    let camera = Camera { eye: edge + DVec3::new(0.03, 0.0, 0.0), target: edge, fov_y: Angle::from_degrees(40.0) };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut render = |factor: Option<f64>| {
        let plane = factor.map(|factor| PlacedPlane {
            geometry: &plate,
            pose: Pose::at(at),
            exaggeration: Exaggeration::new(factor).expect("valid factor"),
        });
        renderer.render_to_image(&gpu, &Scene { camera, plane, overlay: &[] }, SIZE).expect("readback works")
    };
    let real = render(Some(1.0));
    let thick = render(Some(4.0));
    let empty = render(None);
    keep(&real, "image-test-stack-real.png");
    keep(&thick, "image-test-stack-thick.png");

    // The rows of the middle column that the stack covers.
    let middle = SIZE[0] / 2;
    let stack_rows = |image: &RgbaImage| -> Vec<u32> {
        (0..SIZE[1])
            .filter(|&y| {
                let (a, b) = (image.pixel(middle, y), empty.pixel(middle, y));
                (0..3).any(|c| a[c].abs_diff(b[c]) > 12)
            })
            .collect()
    };
    let (real_rows, thick_rows) = (stack_rows(&real), stack_rows(&thick));
    // Nine layers of 0.1 mm, 3 cm away: about 11 rows.
    assert!((6..20).contains(&real_rows.len()), "the real stack is {} rows tall", real_rows.len());
    let growth = thick_rows.len() as f64 / real_rows.len() as f64;
    assert!((3.0..5.0).contains(&growth), "the stack grows from {} to {} rows", real_rows.len(), thick_rows.len());
    // The plate's strips fold alternately at the front and the back, so the
    // front shows a rounded fold for every second layer, lit at its top and
    // shaded below: count the rows where the brightness jumps up.
    let lums: Vec<f64> = (0..SIZE[1]).map(|y| luminance(mean_colour(&thick, [middle, y], 0))).collect();
    let (top, bottom) = (thick_rows[0] as usize, thick_rows[thick_rows.len() - 1] as usize);
    let folds = (top + 1..=bottom).filter(|&y| lums[y] > lums[y - 1] + 0.15).count();
    assert!(folds >= FOLDS as usize / 2, "only {folds} folds show at the front of {} layers", FOLDS + 1);
}
