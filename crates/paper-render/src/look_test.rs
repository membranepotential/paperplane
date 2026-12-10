//! Image tests for the look: each draws a small scene and measures one
//! property a player sees, such as a shadow, the haze or the grain of the
//! paper. They compare parts of pictures with each other, not pictures with
//! stored ones, so they hold on every backend. They skip when the machine
//! has no GPU adapter.

use std::f64::consts::PI;

use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
use paper_geom::{Angle, DQuat, DVec3};

use crate::image_test::{headless_gpu, keep, rgb};
use crate::renderer::SceneColour;
use crate::{
    Camera, Colour, Exaggeration, Gpu, OverlayLine, PlacedPlane, Pose, Quality, Renderer, RgbaImage, Scene,
    sun_direction,
};

const SIZE: [u32; 2] = [480, 270];
const MIDDLE: [u32; 2] = [SIZE[0] / 2, SIZE[1] / 2];
/// A place above the hall's floor in the sun: it and the floor around the
/// point below it are clear of the beams' shadows. Off the hall's middle,
/// where the floor seen from above mirrors little of the skylights.
const SPOT: DVec3 = DVec3::new(28.5, 1.0, 8.7);

/// The light of a pixel: its linear luminance, 0 to 1.
fn light(image: &RgbaImage, at: [u32; 2]) -> f64 {
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let [r, g, b] = rgb(image, at).map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The mean light of the square of pixels up to `radius` from `centre`.
fn mean_light(image: &RgbaImage, centre: [u32; 2], radius: u32) -> f64 {
    let pixels = pixels_in([centre[0] - radius, centre[1] - radius], [centre[0] + radius + 1, centre[1] + radius + 1]);
    let (sum, count) = pixels.fold((0.0, 0.0), |(sum, count), at| (sum + light(image, at), count + 1.0));
    sum / count
}

fn pixels_in(from: [u32; 2], to: [u32; 2]) -> impl Iterator<Item = [u32; 2]> {
    (from[1]..to[1]).flat_map(move |y| (from[0]..to[0]).map(move |x| [x, y]))
}

fn all_pixels() -> impl Iterator<Item = [u32; 2]> {
    pixels_in([0, 0], SIZE)
}

/// A camera `height` above `target` that looks straight down; `+X` is up in
/// its picture.
fn above(target: DVec3, height: f64, fov_degrees: f64) -> Camera {
    Camera { eye: target + DVec3::Y * height, target, fov_y: Angle::from_degrees(fov_degrees) }
}

fn draw(renderer: &mut Renderer, gpu: &Gpu, camera: Camera, plane: Option<PlacedPlane>) -> RgbaImage {
    renderer.render_to_image(gpu, &Scene { camera, plane, overlay: &[] }, SIZE).expect("readback works")
}

fn placed(geometry: &paper_fold::PlaneGeometry, pose: Pose) -> Option<PlacedPlane<'_>> {
    Some(PlacedPlane { geometry, pose, exaggeration: Exaggeration::NONE })
}

/// The arches and purlins cast soft shadows on the floor: seen from above,
/// bands across the hall are darker than the floor between them.
#[test]
fn the_beams_of_the_hall_shade_the_floor() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let image = draw(&mut renderer, &gpu, above(DVec3::new(30.0, 0.0, 4.0), 14.0, 50.0), None);
    keep(&image, "look-test-beam-shadows.png");
    // `+X` runs up the picture: the mean of a row of pixels is the light of
    // a strip across the hall, and the planks even out over it. The columns
    // are those beside the lane of the numbers. The inlaid lines across the
    // hall are a pixel or two wide, the shadows many: the median of seven
    // rows drops the lines and keeps the shadows.
    let rows: Vec<f64> = (0..SIZE[1]).map(|y| (250..430).map(|x| light(&image, [x, y])).sum::<f64>() / 180.0).collect();
    let strips: Vec<f64> = rows
        .windows(7)
        .map(|around| {
            let mut sorted = around.to_vec();
            sorted.sort_by(f64::total_cmp);
            sorted[3]
        })
        .collect();
    let (darkest, brightest) =
        strips.iter().fold((f64::MAX, 0.0_f64), |(low, high), &strip| (low.min(strip), high.max(strip)));
    // Without the shadows the strips differ too, by the light of the
    // skylights: the darkest then has 0.72 of the brightest, with them 0.49.
    assert!(darkest < 0.6 * brightest, "strips of the floor have {darkest:.3} to {brightest:.3} of light");
}

/// The floor straight below a plane in flight is a little darker, so that
/// its height reads; without a plane it is not.
#[test]
fn a_plane_in_flight_darkens_the_floor_straight_below_it() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let geometry = dart();
    let below = DVec3::new(SPOT.x, 0.0, SPOT.z);
    let camera = Camera { eye: below + DVec3::new(-1.2, 1.4, -1.2), target: below, fov_y: Angle::from_degrees(30.0) };
    let with = draw(&mut renderer, &gpu, camera, placed(&geometry, Pose::at(SPOT)));
    let without = draw(&mut renderer, &gpu, camera, None);
    keep(&with, "look-test-blob.png");
    let ratio = mean_light(&with, MIDDLE, 3) / mean_light(&without, MIDDLE, 3);
    assert!((0.6..0.93).contains(&ratio), "the floor below the plane has {ratio:.3} of its light");
}

/// The shadow of the flat sheet held at `pose`, seen from straight above
/// with `field` metres of floor from top to bottom of the picture.
struct SheetShadow {
    picture: RgbaImage,
    /// Per pixel, the share of its light the floor keeps.
    shares: Vec<f64>,
    /// The light the middle of the shadow keeps: the median of the darker
    /// half of the picture's darkest pixels.
    inside: f64,
    metres_per_pixel: f64,
}

impl SheetShadow {
    fn draw(renderer: &mut Renderer, gpu: &Gpu, pose: Pose, field: f64, name: &str) -> Self {
        let sheet = flat_sheet();
        // Where the light through the sheet's middle meets the floor.
        let on_floor = pose.translation - sun_direction() * (pose.translation.y / sun_direction().y);
        let camera = above(on_floor, field / (2.0 * 15.0_f64.to_radians().tan()), 30.0);
        let picture = draw(renderer, gpu, camera, placed(&sheet, pose));
        let without = draw(renderer, gpu, camera, None);
        keep(&picture, name);
        let shares: Vec<f64> = all_pixels().map(|at| light(&picture, at) / light(&without, at).max(1e-3)).collect();
        let mut sorted = shares.clone();
        sorted.sort_by(f64::total_cmp);
        SheetShadow { picture, inside: sorted[1000], shares, metres_per_pixel: field / f64::from(SIZE[1]) }
    }

    /// How deep the shadow is at a pixel that keeps `share` of its light:
    /// 0 in the open, 1 as deep as inside.
    fn depth(&self, share: f64) -> f64 {
        (1.0 - share) / (1.0 - self.inside)
    }

    /// The pixels in the shadow, at least half as deep as inside.
    fn dark(&self) -> usize {
        self.shares.iter().filter(|&&share| self.depth(share) > 0.5).count()
    }

    /// The width of the middle 60 % of the soft edge in metres: the pixels
    /// between 20 % and 80 % deep, over the sheet's outline.
    fn soft_edge(&self) -> f64 {
        let edge = self.shares.iter().filter(|&&share| (0.2..=0.8).contains(&self.depth(share))).count();
        let paper = flat_sheet().paper().size;
        edge as f64 * self.metres_per_pixel / (2.0 * (paper.width + paper.height) / self.metres_per_pixel)
    }
}

/// A sheet held 0.5 m above the floor casts a shadow of its own shape and
/// size with a narrow soft edge; a sheet under the ridge still casts one;
/// and the shadow does not crawl when the sheet turns by a hair.
#[test]
fn the_shadow_of_a_sheet_has_its_shape_and_a_narrow_soft_edge() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let low = Pose::at(DVec3::new(SPOT.x, 0.5, SPOT.z));
    let shadow = SheetShadow::draw(&mut renderer, &gpu, low, 1.2, "look-test-sheet-shadow.png");
    let paper = flat_sheet().paper().size;
    let area = paper.width * paper.height / shadow.metres_per_pixel.powi(2);
    let (inside, dark, width) = (shadow.inside, shadow.dark() as f64, shadow.soft_edge());
    assert!(inside < 0.75, "the shadow keeps {inside:.3} of the light");
    assert!((0.9..1.1).contains(&(dark / area)), "the shadow covers {dark} pixels, the sheet {area:.0}");
    // The middle 60 % of the soft edge: soft, and far narrower than the sheet.
    assert!((0.003..0.025).contains(&width), "the soft edge is {:.1} mm wide", width * 1000.0);

    // Turned by 0.02°, the shadow moves by less than a pixel: few change.
    let turned = Pose { rotation: DQuat::from_rotation_y(0.02_f64.to_radians()), ..low };
    let other = SheetShadow::draw(&mut renderer, &gpu, turned, 1.2, "look-test-sheet-shadow-turned.png");
    let changed = all_pixels()
        .filter(|&at| (0..3).any(|c| rgb(&shadow.picture, at)[c].abs_diff(rgb(&other.picture, at)[c]) > 12))
        .count();
    assert!(changed <= 12, "{changed} pixels change when the sheet turns by 0.02°");

    // Under the ridge, so that its shadow falls inside the hall. There the
    // sheet covers a few of the 4 × 4 texels of the coarsest level, and how
    // dark its shadow is depends on how it lies on them (D75): 0.905 of the
    // light with the map's grid on the plane, below 0.85 where the grid in
    // the hall happened to lie. The shadow must not vanish.
    let high = Pose::at(DVec3::new(SPOT.x, 14.5, -2.0));
    let shadow = SheetShadow::draw(&mut renderer, &gpu, high, 1.2, "look-test-sheet-shadow-high.png");
    let deepest = shadow.shares.iter().copied().fold(f64::MAX, f64::min);
    assert!(deepest < 0.95, "a sheet 14.5 m up leaves the floor {deepest:.3} of its light");
}

/// The soft edge of a sheet's shadow widens with the sheet's height, as the
/// penumbra of the sun does, from a crisp edge just above the floor to a
/// wide one 4 m up (D33). Each picture shows the shadow and room for its
/// edge at a few pixels per edge width.
#[test]
fn the_soft_edge_of_a_shadow_grows_with_height() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let widths = [0.1, 0.5, 1.0, 2.0, 4.0].map(|height| {
        let pose = Pose::at(DVec3::new(SPOT.x, height, SPOT.z));
        let field = 0.4 + 0.1 * height;
        let name = format!("look-test-penumbra-{:03}cm.png", (height * 100.0).round());
        SheetShadow::draw(&mut renderer, &gpu, pose, field, &name).soft_edge()
    });
    let millimetres = widths.map(|width| (width * 1000.0 * 10.0).round() / 10.0);
    assert!(widths[0] < 0.004, "10 cm up the soft edge is {millimetres:?} mm wide");
    // At 4 m the soft edges of the sheet's opposite sides begin to meet,
    // which narrows the measured edge: the last step grows less.
    for (lower, higher) in widths.iter().zip(&widths[1..]) {
        assert!(higher > &(1.25 * lower), "the soft edge does not grow with height: {millimetres:?} mm");
    }
    assert!(widths[4] > 2.5 * widths[2], "from 1 to 4 m the soft edge grows too little: {millimetres:?} mm");
}

/// The shadow of a plane flying high keeps its darkness while the plane
/// moves: the dart at 3 m and at 5 m, moved along the hall in steps of 5 mm,
/// leaves the floor the same light from frame to frame, within 2 % (D33,
/// D75). It changes by 0.05 %. When the plane's map lay on a grid fixed in
/// the hall, the plane slid across the few texels of the coarse levels that
/// covered it, and the shadow's darkness jumped by 6 % at 3 m and 28 % at
/// 5 m.
#[test]
fn the_shadow_of_a_high_plane_keeps_its_darkness_while_the_plane_moves() {
    /// Steps between two frames, and their number.
    const STEP: f64 = 0.005;
    const STEPS: usize = 20;
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let geometry = dart();
    let floor = DVec3::new(SPOT.x, 0.0, SPOT.z);
    // 1.2 m of floor: the shadow, its soft edge and the way it moves.
    let camera = above(floor, 1.2 / (2.0 * 15.0_f64.to_radians().tan()), 30.0);
    let without = draw(&mut renderer, &gpu, camera, None);
    for height in [3.0, 5.0] {
        let darkness: Vec<f64> = (0..STEPS)
            .map(|step| {
                let along = DVec3::X * (step as f64 - STEPS as f64 / 2.0) * STEP;
                let pose = Pose::at(floor + sun_direction() * (height / sun_direction().y) + along);
                let picture = draw(&mut renderer, &gpu, camera, placed(&geometry, pose));
                keep(&picture, &format!("look-test-moving-{height:.0}m-{step}.png"));
                all_pixels().map(|at| (1.0 - light(&picture, at) / light(&without, at).max(1e-3)).max(0.0)).sum()
            })
            .collect();
        let mean = darkness.iter().sum::<f64>() / darkness.len() as f64;
        let largest = darkness.windows(2).map(|pair| (pair[1] - pair[0]).abs() / mean).fold(0.0, f64::max);
        assert!(mean > 100.0, "{height} m up the dart casts almost no shadow: {mean:.0}");
        assert!(largest < 0.02, "{height} m up the shadow's darkness changes by {largest:.3} in a frame");
    }
}

/// The soft edge of a high plane's shadow fades out smoothly all round: the
/// blur of a coarse level of the plane's map reaches past the box the plane
/// is drawn in, into the empty border around each level (D33). Without the
/// border the shadow of the dart 9 m and 13 m up was cut off along a
/// straight line where its blur left the map: a step of 19 % and 26 % of
/// the light between two pixels, against at most 3 % with it.
#[test]
fn the_soft_edge_of_a_high_shadow_has_no_cut() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let geometry = dart();
    let floor = DVec3::new(SPOT.x, 0.0, SPOT.z);
    for height in [9.0, 13.0] {
        // The shadow and its soft edge, 0.2 m wide at 9 m, fill the picture.
        let camera = above(floor, 2.0 / (2.0 * 15.0_f64.to_radians().tan()), 30.0);
        let pose = Pose::at(floor + sun_direction() * (height / sun_direction().y));
        let picture = draw(&mut renderer, &gpu, camera, placed(&geometry, pose));
        let without = draw(&mut renderer, &gpu, camera, None);
        keep(&picture, &format!("look-test-high-shadow-{height:.0}m.png"));
        let share = |at: [u32; 2]| light(&picture, at) / light(&without, at).max(1e-3);
        let darkest = all_pixels().map(share).fold(f64::MAX, f64::min);
        // The largest change of the shadow from one pixel to the next.
        let steepest = pixels_in([0, 0], [SIZE[0] - 1, SIZE[1] - 1])
            .map(|[x, y]| {
                let here = share([x, y]);
                (here - share([x + 1, y])).abs().max((here - share([x, y + 1])).abs())
            })
            .fold(0.0, f64::max);
        assert!(darkest < 0.9, "{height} m up the dart leaves the floor {darkest:.3} of its light");
        assert!(steepest < 0.08, "{height} m up the shadow changes by {steepest:.3} between two pixels");
    }
}

/// The shadow an arch's post casts on the sunlit wall is as long as the
/// post is deep: it ends where the light that grazes the post's front edge
/// meets the wall. The floor and the walls test the hall's shadow map where
/// they are, since nothing of them is drawn into it; only the beams, the
/// bench and the mat, which are, move their test off the surface so that
/// they do not shadow themselves. With that move on the wall too, the shadow
/// ended 58 cm beside the post instead of 73 cm.
#[test]
fn the_shadow_of_a_post_on_the_wall_is_as_long_as_the_post_is_deep() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    // The arch at x = 33 m: its post, 0.24 m wide, stands 0.55 m deep
    // against the sunlit wall at z = 15 m. Its shadow falls on the wall
    // toward +x, from its side face at 33.12 m to where the sun's ray past
    // its front edge meets the wall.
    let (face, wall, depth) = (33.12, 15.0, 0.55);
    let sun = sun_direction();
    let end = face + depth * sun.x / sun.z;
    let camera = Camera {
        eye: DVec3::new(33.7, 0.9, 12.0),
        target: DVec3::new(33.7, 0.5, wall),
        fov_y: Angle::from_degrees(40.0),
    };
    let picture = draw(&mut renderer, &gpu, camera, None);
    keep(&picture, "look-test-post-shadow.png");
    let aspect = f64::from(SIZE[0]) / f64::from(SIZE[1]);
    // The light of the wall 0.6 m above the floor, at `x`.
    let wall_light = |x: f64| {
        let ndc = camera.to_ndc(DVec3::new(x, 0.6, wall), aspect).expect("in front of the camera");
        let pixel = [(ndc.x + 1.0) / 2.0 * f64::from(SIZE[0]), (1.0 - ndc.y) / 2.0 * f64::from(SIZE[1])];
        mean_light(&picture, pixel.map(|c| c as u32), 1)
    };
    // Centimetre by centimetre from inside the shadow into the open.
    let lights: Vec<(f64, f64)> =
        (20..=120).map(|cm| face + f64::from(cm) / 100.0).map(|x| (x, wall_light(x))).collect();
    let inside = lights.iter().map(|&(_, light)| light).fold(f64::MAX, f64::min);
    let open = lights[lights.len() - 1].1;
    assert!(inside < 0.7 * open, "the post casts no shadow on the wall: {inside:.3} against {open:.3} in the open");
    let half = lights.iter().rev().find(|&&(_, light)| light < (inside + open) / 2.0).expect("a shadow").0;
    assert!(
        (half - end).abs() < 0.04,
        "the post's shadow ends {:.0} cm beside it, not {:.0} cm",
        (half - face) * 100.0,
        (end - face) * 100.0
    );
}

/// The sheet seen from 9 cm, so that it fills the picture: its front, or
/// turned over, its back.
fn sheet_close_up(renderer: &mut Renderer, gpu: &Gpu, turned_over: bool) -> RgbaImage {
    let sheet = flat_sheet();
    let rotation = if turned_over { DQuat::from_rotation_x(PI) } else { DQuat::IDENTITY };
    draw(renderer, gpu, above(SPOT, 0.09, 50.0), placed(&sheet, Pose { rotation, translation: SPOT }))
}

/// The paper has a fine grain, its back is greyer than its warm front, and
/// the picture darkens toward its corners.
#[test]
fn paper_has_grain_a_greyer_back_and_the_picture_a_vignette() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let front = sheet_close_up(&mut renderer, &gpu, false);
    let back = sheet_close_up(&mut renderer, &gpu, true);
    keep(&front, "look-test-paper-front.png");
    keep(&back, "look-test-paper-back.png");

    // Grain: neighbouring pixels differ, more than the last bit of 8.
    let patch: Vec<f64> = pixels_in([200, 115], [280, 155]).map(|at| light(&front, at)).collect();
    let mean = patch.iter().sum::<f64>() / patch.len() as f64;
    let spread = (patch.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / patch.len() as f64).sqrt() / mean;
    // Warmth: red over blue.
    let warmth = |image: &RgbaImage| {
        let sums = pixels_in([200, 115], [280, 155]).fold([0.0; 3], |mut sums, at| {
            (0..3).for_each(|c| sums[c] += f64::from(rgb(image, at)[c]));
            sums
        });
        sums[0] / sums[2]
    };
    let corner = mean_light(&front, [12, 12], 8) / mean_light(&front, MIDDLE, 8);
    assert!(spread > 0.006, "the paper's light varies by {spread:.4} of its mean");
    assert!(warmth(&front) > warmth(&back) + 0.02, "front {:.3}, back {:.3}", warmth(&front), warmth(&back));
    assert!((0.75..0.93).contains(&corner), "the corner has {corner:.3} of the middle's light");
}

/// The sun shines through a single sheet: its far side is brighter when it
/// faces away from the sun than when the sheet stands edge-on to the sun at
/// the same slope.
#[test]
fn sunlight_shines_through_a_single_sheet() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let sheet = flat_sheet();
    let sun = sun_direction();
    // Two directions for the sheet's lower face with the same slope: away
    // from the sun, and square to the sun.
    let level = DVec3::new(sun.x, 0.0, sun.z).normalize();
    let away = -sun;
    let square = (level * (sun.y * sun.y / level.dot(sun)) - DVec3::Y * sun.y).normalize();
    assert!(square.dot(sun).abs() < 1e-9 && (square.y - away.y).abs() < 1e-9);
    let mut far_side = |facing: DVec3, name: &str| {
        let pose = Pose { rotation: DQuat::from_rotation_arc(-DVec3::Y, facing), translation: SPOT };
        let camera = Camera { eye: SPOT + facing * 0.09, target: SPOT, fov_y: Angle::from_degrees(50.0) };
        let image = draw(&mut renderer, &gpu, camera, placed(&sheet, pose));
        keep(&image, name);
        mean_light(&image, MIDDLE, 20)
    };
    let (lit, unlit) = (far_side(away, "look-test-through-lit.png"), far_side(square, "look-test-through-unlit.png"));
    assert!(lit > 1.2 * unlit, "the far side has {lit:.3} with the sun behind it and {unlit:.3} without");
}

/// A fold shows. The plate has its leading edge folded over twice into a
/// strip that lies on it. From above, along a line from the strip onto the
/// plate: a dark line marks the crease at the strip's edge; the plate is
/// shaded beside the strip, where the step down to it is; and the plate's
/// face that runs into the fold is darker than its face elsewhere.
#[test]
fn folded_layers_show_a_crease_a_step_and_a_crevice() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let plate = weighted_plate(2);
    let exaggeration = Exaggeration::new(4.0).expect("a valid factor");
    // 3.6 cm of the plate from top to bottom: the strip's fold at the top.
    let target = SPOT + DVec3::X * 0.015;
    let plane = Some(PlacedPlane { geometry: &plate, pose: Pose::at(SPOT), exaggeration });
    let image = draw(&mut renderer, &gpu, above(target, 0.05, 40.0), plane);
    keep(&image, "look-test-plate.png");
    let down: Vec<f64> = (0..SIZE[1]).map(|y| (239..242).map(|x| light(&image, [x, y])).sum::<f64>() / 3.0).collect();
    // The strip ends where the light drops most within two pixels.
    let drop = |y: usize| down[y] - down[y + 2];
    let end = (80..130).max_by(|&a, &b| drop(a).total_cmp(&drop(b))).expect("rows");
    let strip = down[end - 30..end - 14].iter().sum::<f64>() / 16.0;
    let crease = down[end - 8..end].iter().copied().fold(f64::MAX, f64::min);
    assert!(drop(end) > 0.3 * strip, "no step from the strip to the plate: {:?}", &down[80..130]);
    assert!(crease < 0.9 * strip, "the crease has {crease:.3} of light, the strip {strip:.3}");
    let (beside, further) = (down[end + 5], down[end + 28]);
    assert!(beside < 0.8 * further, "beside the strip the plate has {beside:.3} of light, further on {further:.3}");
    // The fold is pressed flat: its shade lies under the strip and ends
    // with it (D66). Beyond the strip's step, from 28 pixels (3.7 mm) on,
    // the plate is as light as a flat sheet in its place. The plate's faces
    // are fans around its middle, and the one at the fold fills the middle
    // of the picture: a shade that spread over it would darken it all.
    let sheet = flat_sheet();
    let flat = draw(&mut renderer, &gpu, above(target, 0.05, 40.0), placed(&sheet, Pose::at(SPOT)));
    let (darkest, row) = (end + 28..SIZE[1] as usize - 8)
        .map(|y| (down[y] / (239..242).map(|x| light(&flat, [x, y as u32])).sum::<f64>() * 3.0, y))
        .fold((f64::MAX, 0), |least, next| if next.0 < least.0 { next } else { least });
    assert!(darkest > 0.95, "{} pixels beyond the strip the plate has {darkest:.3} of a sheet's light", row - end);
}

/// `weighted_plate(1)` with its strip stood up at right angles to the
/// plate: turned about the crease at the plate's front edge by 90° from
/// lying on the plate.
fn plate_with_a_standing_strip() -> paper_fold::PlaneGeometry {
    let plate = weighted_plate(1);
    let [wing, strip] = plate.panels() else { panic!("the plate has a wing and one strip") };
    let front = wing.outline().iter().map(|corner| corner.x).fold(f64::MIN, f64::max);
    let hinge = DVec3::new(front, (wing.outline()[0].y + strip.outline()[0].y) / 2.0, 0.0);
    let turn = DQuat::from_rotation_z(-PI / 2.0);
    let outline = strip.outline().iter().map(|&corner| hinge + turn * (corner - hinge)).collect();
    let stood = paper_fold::Panel::new(outline, strip.paper_points().to_vec(), strip.stack_rank())
        .expect("the turned strip is a valid panel");
    paper_fold::PlaneGeometry::new(*plate.paper(), vec![wing.clone(), stood])
}

/// A fold half open shades the face it closes over, the more the nearer
/// the crease, and only as far as the flap over it reaches (D66). The
/// plate's 5 mm strip stands up at its front edge; from above, the plate
/// within the strip's width of the crease is darker than a flat sheet in
/// its place, and farther away it is not.
#[test]
fn a_half_open_fold_shades_the_face_inside_it_as_far_as_its_flap() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let plate = plate_with_a_standing_strip();
    let front = plate.panels()[0].outline().iter().map(|corner| corner.x).fold(f64::MIN, f64::max);
    // 3.6 cm of the plate from top to bottom, the crease 5 mm above the
    // middle; +X runs up the picture.
    let target = SPOT + DVec3::X * (front - 0.005);
    let (height, fov) = (0.05, 40.0_f64);
    let metres_per_pixel = 2.0 * height * (fov / 2.0).to_radians().tan() / f64::from(SIZE[1]);
    let row = |behind_crease: f64| (f64::from(MIDDLE[1]) - (0.005 - behind_crease) / metres_per_pixel).round() as u32;
    let image = draw(&mut renderer, &gpu, above(target, height, fov), placed(&plate, Pose::at(SPOT)));
    keep(&image, "look-test-plate-open.png");
    let sheet = flat_sheet();
    let flat = draw(&mut renderer, &gpu, above(target, height, fov), placed(&sheet, Pose::at(SPOT)));
    let share = |y: u32| mean_light(&image, [MIDDLE[0], y], 2) / mean_light(&flat, [MIDDLE[0], y], 2);
    // Between 1.5 and 3 mm from the crease: clear of the crease's line.
    let inside = (row(0.0015)..=row(0.003)).map(share).fold(f64::MAX, f64::min);
    // From 7 mm on: beyond the strip's 5 mm and the fade at its edge.
    let beyond = (row(0.007)..SIZE[1] - 8).map(share).fold(f64::MAX, f64::min);
    assert!(inside < 0.92, "inside the fold the plate has {inside:.3} of a sheet's light");
    assert!(beyond > 0.97, "beyond the strip's reach the plate has {beyond:.3} of a sheet's light");
}

/// With multisampling, the edge of the paper against the dark wall has
/// pixels of mixed colour along its whole length.
#[test]
fn the_edge_of_the_paper_is_smoothed() {
    let Some(gpu) = headless_gpu() else { return };
    let format = wgpu::TextureFormat::Rgba16Float;
    if !gpu.adapter().get_texture_format_features(format).flags.sample_count_supported(4) {
        eprintln!("skipped: no multisampling on this device");
        return;
    }
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let sheet = flat_sheet();
    // The sheet stands on its long edge, turned a little, before the wall.
    let rotation = DQuat::from_rotation_y(0.3) * DQuat::from_rotation_z(0.2) * DQuat::from_rotation_x(PI / 2.0);
    let camera = Camera { eye: SPOT + DVec3::new(0.0, 0.0, -0.6), target: SPOT, fov_y: Angle::from_degrees(40.0) };
    let image = draw(&mut renderer, &gpu, camera, placed(&sheet, Pose { rotation, translation: SPOT }));
    let empty = draw(&mut renderer, &gpu, camera, None);
    keep(&image, "look-test-edge.png");
    // Rows the sheet crosses: on each, the pixels between wall and paper.
    let mut mixed_rows = 0;
    let mut rows = 0;
    for y in 40..SIZE[1] - 40 {
        let paper = (0..SIZE[0]).map(|x| light(&image, [x, y])).fold(0.0, f64::max);
        let Some(first) = (0..SIZE[0]).find(|&x| light(&image, [x, y]) > light(&empty, [x, y]) + 0.02) else {
            continue;
        };
        let wall = light(&empty, [first, y]);
        let share = (light(&image, [first, y]) - wall) / (paper - wall);
        rows += 1;
        mixed_rows += i32::from((0.1..0.9).contains(&share));
    }
    assert!(rows > 100 && mixed_rows * 2 > rows, "{mixed_rows} of {rows} rows of the edge are smoothed");
}

/// Haze takes contrast from what is far away: the bars of the far window
/// against its panes, seen from the other end of the hall and from 5 m, at
/// the same size in the picture.
#[test]
fn haze_takes_contrast_from_the_far_end() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let on_window = DVec3::new(111.0, 7.0, 0.5);
    let mut contrast = |distance: f64, name: &str| {
        // 1.4 m of the window from top to bottom of the picture.
        let fov_y = Angle::from_radians(2.0 * (0.7 / distance).atan());
        let camera = Camera { eye: on_window - DVec3::X * distance, target: on_window, fov_y };
        let image = draw(&mut renderer, &gpu, camera, None);
        keep(&image, name);
        let row: Vec<f64> = (40..SIZE[0] - 40).map(|x| mean_light(&image, [x, MIDDLE[1]], 1)).collect();
        row.iter().copied().fold(0.0, f64::max) - row.iter().copied().fold(f64::MAX, f64::min)
    };
    let (near, far) = (contrast(5.0, "look-test-haze-near.png"), contrast(110.0, "look-test-haze-far.png"));
    assert!(near > 0.1, "no bar of the window in the picture: contrast {near:.3}");
    assert!((0.5..0.85).contains(&(far / near)), "the far view keeps {:.3} of the contrast", far / near);
}

/// An overlay line is hidden by what lies before it and shows before what
/// lies behind it.
#[test]
fn a_line_behind_the_paper_is_hidden() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let sheet = flat_sheet();
    let red = [0xB2, 0x3A, 0x27];
    let mut reds = |height: f64| {
        let at = SPOT + DVec3::Y * height;
        let line = OverlayLine {
            from: at - DVec3::Z * 0.05,
            to: at + DVec3::Z * 0.05,
            colour: Colour::from_srgb8(red[0], red[1], red[2]),
            width: 6.0,
        };
        let scene = Scene { camera: above(SPOT, 0.5, 40.0), plane: placed(&sheet, Pose::at(SPOT)), overlay: &[line] };
        let image = renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works");
        all_pixels().filter(|&at| rgb(&image, at) == red).count()
    };
    let (before, behind) = (reds(0.02), reds(-0.02));
    assert!(before > 300 && behind == 0, "{before} red pixels before the sheet, {behind} behind it");
}

/// The floor shows each distance as its own number: the 5 at 5 m is not the
/// 0 of the 10 at 10 m.
#[test]
fn the_numbers_on_the_floor_differ() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    // The last digit of the number at `metres`, from above (`hall.wesl`
    // places it): dark paint where true.
    let mut digit = |metres: f64, name: &str| {
        let image = draw(&mut renderer, &gpu, above(DVec3::new(metres + 1.15, 0.0, -0.625), 4.0, 30.0), None);
        keep(&image, name);
        // The picture shows 1.7 m of floor along the hall and 3.8 m across;
        // the last digit's cell is the 0.75 m in its middle.
        let lights: Vec<f64> = pixels_in([180, 0], [300, SIZE[1]]).map(|at| light(&image, at)).collect();
        let mut sorted = lights.clone();
        sorted.sort_by(f64::total_cmp);
        let floor = sorted[sorted.len() / 2];
        lights.into_iter().map(|l| l < 0.6 * floor).collect::<Vec<bool>>()
    };
    let (five, zero) = (digit(5.0, "look-test-number-5.png"), digit(10.0, "look-test-number-10.png"));
    let paint = five.iter().filter(|&&dark| dark).count();
    let differ = five.iter().zip(&zero).filter(|(a, b)| a != b).count();
    assert!(paint > 1500 && differ > paint / 4, "{paint} pixels of paint, {differ} differ between 5 and 0");
}

/// The renderer draws the plane it is given, not the one it drew before.
#[test]
fn a_new_plane_replaces_the_one_drawn_before() {
    let Some(gpu) = headless_gpu() else { return };
    let (first, second) = (dart(), flat_sheet());
    let camera = Camera { eye: SPOT + DVec3::new(-0.3, 0.3, -0.3), target: SPOT, fov_y: Angle::from_degrees(40.0) };
    let mut used = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    draw(&mut used, &gpu, camera, placed(&first, Pose::at(SPOT)));
    let after = draw(&mut used, &gpu, camera, placed(&second, Pose::at(SPOT)));
    let fresh = draw(&mut Renderer::new(&gpu, Renderer::IMAGE_FORMAT), &gpu, camera, placed(&second, Pose::at(SPOT)));
    let off = all_pixels().filter(|&at| (0..3).any(|c| rgb(&after, at)[c].abs_diff(rgb(&fresh, at)[c]) > 4)).count();
    assert!(off < 10, "{off} pixels differ from the second plane drawn alone");
}

/// Low draws the same look for less work: fewer pixels and fewer
/// comparisons per shadow, and a picture whose parts have the light of
/// High's.
#[test]
fn low_is_a_cheaper_picture_of_the_same_look() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    let camera =
        Camera { eye: DVec3::new(-2.0, 1.6, 0.0), target: DVec3::new(6.0, 1.2, 0.0), fov_y: Angle::from_degrees(40.0) };
    let pose = Pose::at(DVec3::new(1.0, 1.2, 0.2));
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let high = draw(&mut renderer, &gpu, camera, placed(&geometry, pose));
    renderer.set_quality(&gpu, Quality::Low);
    let low = draw(&mut renderer, &gpu, camera, placed(&geometry, pose));
    keep(&low, "look-test-low.png");
    let [width, height] = renderer.kept_targets()[0].0;
    assert!(width == SIZE[0] * 3 / 4 && height.abs_diff(SIZE[1] * 3 / 4) <= 1, "Low draws {width} by {height} pixels");
    let ([high_plane, high_hall], [low_plane, low_hall]) = (Quality::High.uniform(), Quality::Low.uniform());
    assert!(low_plane < high_plane && low_hall < high_hall, "Low filters its shadows like High");
    // Blocks of 30 pixels: the far end with its haze, the walls, the floor.
    let mut worst: f64 = 0.0;
    for y in (15..SIZE[1]).step_by(30) {
        for x in (15..SIZE[0]).step_by(30) {
            let (a, b) = (mean_light(&high, [x, y], 14), mean_light(&low, [x, y], 14));
            worst = worst.max((a - b).abs() / a.max(0.05));
        }
    }
    assert!(worst < 0.06, "a part of the picture differs by {worst:.3} of its light between High and Low");
}

/// A scene target of 8 bits shows the picture a target of half floats
/// shows, its highlights included.
#[test]
fn an_8_bit_scene_target_shows_the_same_picture() {
    let Some(gpu) = headless_gpu() else { return };
    let geometry = dart();
    // The plane from close by, and from below it against the skylights,
    // the brightest part of the hall.
    let close = Camera { eye: SPOT + DVec3::new(-0.3, 0.3, -0.3), target: SPOT, fov_y: Angle::from_degrees(40.0) };
    let up = Camera { eye: SPOT - DVec3::new(0.2, 0.6, 0.0), target: DVec3::new(SPOT.x + 3.0, 15.0, 0.0), ..close };
    let red = Colour::from_srgb8(0xB2, 0x3A, 0x27);
    let line =
        OverlayLine { from: SPOT + DVec3::Y * 0.1, to: SPOT + DVec3::new(0.1, 0.1, 0.1), colour: red, width: 6.0 };
    let picture = |colour: SceneColour, camera: Camera| {
        let mut renderer = Renderer::with_scene_colour(&gpu, Renderer::IMAGE_FORMAT, colour);
        let scene = Scene { camera, plane: placed(&geometry, Pose::at(SPOT)), overlay: &[line] };
        renderer.render_to_image(&gpu, &scene, SIZE).expect("readback works")
    };
    for (camera, name) in [(close, "look-test-8-bit.png"), (up, "look-test-8-bit-skylights.png")] {
        let (light_target, display) = (picture(SceneColour::Light, camera), picture(SceneColour::Display, camera));
        keep(&display, name);
        let off = all_pixels()
            .filter(|&at| (0..3).any(|c| rgb(&light_target, at)[c].abs_diff(rgb(&display, at)[c]) > 6))
            .count();
        // Edges differ, most where glass meets a bar: samples are mixed as
        // light in one target and as display colours in the other.
        assert!(off < 2000, "{name}: {off} pixels differ between the two kinds of scene target");
    }
    let skylights = picture(SceneColour::Display, up);
    let brightest = all_pixels().map(|at| rgb(&skylights, at)[1]).max();
    assert!(brightest > Some(245), "the skylights have {brightest:?} of 255 in an 8 bit target");
}
