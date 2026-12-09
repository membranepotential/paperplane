//! Image test: draws the dart in the hall without a window and checks the
//! picture by its content, loosely enough that another GPU or driver still
//! passes. The expected colours were measured on the development machine.
//! Skips when the machine has no GPU adapter.
//!
//! Set `PAPER_RENDER_TEST_IMAGES` to a folder to keep the pictures.

use paper_fold::fixtures::dart;
use paper_geom::{Angle, DVec3};

use crate::renderer::sun_direction;
use crate::{Camera, Exaggeration, Gpu, GpuError, PlacedPlane, Pose, Renderer, RgbaImage, Scene};

const SIZE: [u32; 2] = [480, 270];
const PLANE_AT: DVec3 = DVec3::new(0.6, 0.7, 0.0);
/// A point on the right wing, in the plane frame.
const ON_WING: DVec3 = DVec3::new(-0.03, 0.0, 0.04);
/// The middle of the plane's rear half, where wings and keel overlap in the
/// light's view, so its shadow is darkest.
const SHADOW_CORE: DVec3 = DVec3::new(-0.09, 0.0, 0.0);

fn camera() -> Camera {
    Camera { eye: DVec3::new(0.16, 0.86, -0.27), target: PLANE_AT - DVec3::Y * 0.08, fov_y: Angle::from_degrees(50.0) }
}

/// Mean colour, 0 to 1 per channel, of the square of pixels around `centre`.
fn mean_colour(image: &RgbaImage, centre: [u32; 2], radius: u32) -> [f64; 3] {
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

fn luminance([r, g, b]: [f64; 3]) -> f64 {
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

#[test]
fn the_dart_is_drawn_lit_and_casts_a_shadow() {
    let gpu = match pollster::block_on(Gpu::headless()) {
        Ok(gpu) => gpu,
        // Only a machine without any graphics adapter may skip. A device that
        // fails to open is a bug in our set-up and must fail the test.
        Err(error @ GpuError::NoAdapter(_)) => {
            eprintln!("SKIPPED the image test: {error}");
            return;
        }
        Err(error) => panic!("cannot open the graphics device: {error}"),
    };
    let geometry = dart();
    let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(PLANE_AT), exaggeration: Exaggeration::NONE };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut render = |plane: Option<PlacedPlane>| {
        renderer.render_to_image(&gpu, &Scene { camera: camera(), plane, overlay: &[] }, SIZE).expect("readback works")
    };
    let with_plane = render(Some(plane));
    let empty_hall = render(None);
    if let Ok(dir) = std::env::var("PAPER_RENDER_TEST_IMAGES") {
        let dir = std::path::Path::new(&dir);
        with_plane.save_png(&dir.join("image-test-dart.png")).expect("writable");
        empty_hall.save_png(&dir.join("image-test-hall.png")).expect("writable");
    }

    // Not blank: the hall alone is neither black nor white, and has structure.
    let lums: Vec<f64> = empty_hall
        .pixels()
        .chunks_exact(4)
        .map(|p| luminance([p[0], p[1], p[2]].map(|c| f64::from(c) / 255.0)))
        .collect();
    let mean = lums.iter().sum::<f64>() / lums.len() as f64;
    let spread = (lums.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / lums.len() as f64).sqrt();
    assert!((0.15..0.85).contains(&mean), "the hall is too dark or too bright: mean luminance {mean}");
    assert!(spread > 0.015, "the hall is blank: luminance spread {spread}");

    // The plane and its shadow change a plausible share of the picture.
    let changed = with_plane
        .pixels()
        .chunks_exact(4)
        .zip(empty_hall.pixels().chunks_exact(4))
        .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 25))
        .count();
    let share = changed as f64 / f64::from(SIZE[0] * SIZE[1]);
    assert!((0.02..0.4).contains(&share), "plane and shadow cover {share} of the picture");

    // The wing is lit paper: bright and nearly neutral.
    let wing = mean_colour(&with_plane, pixel_of(PLANE_AT + ON_WING), 2);
    assert!(luminance(wing) > 0.6, "the wing is dark: {wing:?}");
    assert_close(wing, [0.83, 0.81, 0.76], "wing");

    // Under the plane, along the light, the floor is darker.
    let caster = PLANE_AT + SHADOW_CORE;
    let shadow = caster - sun_direction() * (caster.y / sun_direction().y);
    let shaded = mean_colour(&with_plane, pixel_of(shadow), 2);
    let unshaded = mean_colour(&empty_hall, pixel_of(shadow), 2);
    assert!(luminance(shaded) < 0.75 * luminance(unshaded), "no shadow: floor {unshaded:?} becomes only {shaded:?}");

    // The floor, far from plane and shadow, keeps its oak colour.
    assert_close(mean_colour(&empty_hall, [40, 250], 6), [0.58, 0.45, 0.31], "floor");
}
