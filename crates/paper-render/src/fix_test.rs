//! Image tests for faults the renderer once had: each draws the case that
//! went wrong and measures what must show. They skip when the machine has no
//! GPU adapter.

use glam::DQuat;
use paper_fold::fixtures::{dart, flat_sheet};
use paper_fold::{Panel, PlaneGeometry, Preset};
use paper_geom::{Angle, DVec3};

use crate::frame_time_test::{flat, packets, turning_fold};
use crate::image_test::{centre_of, headless_gpu, keep, largest_difference, luminance, mean_colour, rgb};
use crate::renderer::{Encoding, Output, Purpose};
use crate::{
    Camera, Colour, DrawnPile, Exaggeration, Gpu, ImageError, OverlayLine, PaperWork, PlacedPlane, Pose, RenderError,
    Renderer, RgbaImage, Scene, Setting, ViewRect,
};

const SIZE: [u32; 2] = [480, 270];

fn app_exaggeration() -> Exaggeration {
    Exaggeration::new(4.0).expect("a valid factor")
}

/// True where `image` differs from `empty`, the same view without the paper.
fn differs(image: &RgbaImage, empty: &RgbaImage, [x, y]: [u32; 2]) -> bool {
    let (a, b) = (image.pixel(x, y), empty.pixel(x, y));
    (0..3).any(|c| a[c].abs_diff(b[c]) > 12)
}

/// A packet of many layers lies on the mat at true and at exaggerated
/// thickness: seen from the side, level with the mat, the paper starts at
/// the mat and is as high as [`DrawnPile`] says, with nothing below the mat;
/// seen from above it covers the same part of the mat at both thicknesses.
#[test]
fn a_packet_on_the_mat_stands_on_it_at_every_exaggeration() {
    let Some(gpu) = headless_gpu() else { return };
    let mat = Setting::Workbench.work_surface().expect("the workbench has a mat");
    let geometry = flat(&packets(&Preset::TheChamp.program())[6]);
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    renderer.set_setting(Setting::Workbench);
    let mut covered = Vec::new();
    for factor in [1.0, 4.0] {
        let exaggeration = Exaggeration::new(factor).expect("a valid factor");
        let pile = DrawnPile::of(&geometry, exaggeration).expect("the packet lies flat");
        assert!(pile.height() > 3.5 * factor * geometry.paper().thickness.metres(), "fewer than four layers");
        let pose = Pose::at(mat - DVec3::Y * pile.bottom);
        let mut render = |camera: Camera, with_paper: bool| {
            let plane = with_paper.then_some(PlacedPlane { geometry: &geometry, pose, exaggeration });
            renderer.render_to_image(&gpu, &Scene { camera, plane, overlay: &[] }, SIZE).expect("readback works")
        };

        // From 3 m away, so that near and far parts of the packet have
        // nearly the same scale: the pile takes a quarter of the picture.
        // The view is a few millimetres wide; it aims at the highest layer.
        const AWAY: f64 = 3.0;
        let fov_y = Angle::from_radians(2.0 * (2.0 * pile.height() / AWAY).atan());
        let highest = geometry
            .panels()
            .iter()
            .max_by(|a, b| a.outline()[0].y.total_cmp(&b.outline()[0].y))
            .expect("the packet has panels");
        let aim = mat + DVec3::X * highest.centroid().x;
        let side = Camera { eye: aim - DVec3::Z * AWAY, target: aim, fov_y };
        let (picture, empty) = (render(side, true), render(side, false));
        keep(&picture, &format!("fix-test-pile-side-{factor}.png"));
        let (column, level) = (SIZE[0] / 2, SIZE[1] / 2);
        let rows: Vec<u32> = (0..SIZE[1]).filter(|&y| differs(&picture, &empty, [column, y])).collect();
        let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else { panic!("no paper at {factor}") };
        let expected = f64::from(SIZE[1]) / 4.0;
        let shown = f64::from(level.saturating_sub(top));
        assert!((0.85 * expected..1.15 * expected).contains(&shown), "at {factor}: {shown} rows, not {expected}");
        assert!(bottom.abs_diff(level) <= 2, "at {factor}: the paper ends at row {bottom}, the mat lies at {level}");
        assert!(rows.len() as f64 > 0.9 * shown, "at {factor}: gaps in the pile");

        let above = Camera { eye: mat + DVec3::Y * 0.6, target: mat, fov_y: Angle::from_degrees(40.0) };
        let (picture, empty) = (render(above, true), render(above, false));
        keep(&picture, &format!("fix-test-pile-above-{factor}.png"));
        let paper = (0..SIZE[1])
            .flat_map(|y| (0..SIZE[0]).map(move |x| [x, y]))
            .filter(|&at| differs(&picture, &empty, at) && luminance(mean_colour(&picture, at, 0)) > 0.5)
            .count();
        covered.push(paper as f64);
    }
    let [real, thick] = covered[..] else { unreachable!("two factors") };
    assert!(real > 2000.0 && (thick / real - 1.0).abs() < 0.04, "paper covers {real} pixels, then {thick}");
}

/// A fold that turns costs the renderer no analysis of the layers, no mesh
/// built anew and no buffer after its first frame, and the picture is the
/// one a renderer draws that sees only the last frame. Each frame uploads
/// at most an eighth of the mesh's bytes: the joints around the fold and the
/// shading of the faces beside it (The Champ: 9 %; 30 % when every vertex of
/// those faces was written whole).
#[test]
fn a_turning_fold_costs_no_analysis_and_no_buffer_after_its_first_frame() {
    let Some(gpu) = headless_gpu() else { return };
    let program = Preset::TheChamp.program();
    let frames = turning_fold(&program, program.steps.len(), 10);
    let at = DVec3::new(0.6, 0.7, 0.0);
    let camera = Camera { eye: at + DVec3::new(-0.25, 0.3, -0.2), target: at, fov_y: Angle::from_degrees(40.0) };
    let draw = |renderer: &mut Renderer, geometry| {
        let plane = PlacedPlane { geometry, pose: Pose::at(at), exaggeration: app_exaggeration() };
        renderer.render_to_image(&gpu, &Scene { camera, plane: Some(plane), overlay: &[] }, SIZE).expect("readback")
    };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    draw(&mut renderer, &frames[0]);
    let first = renderer.paper_work();
    assert_eq!((first.analyses, first.meshes), (1, 1));
    // The first frame wrote the whole mesh.
    let mesh_bytes = first.vertex_bytes;
    let mut last = None;
    let mut before = first;
    for frame in &frames[1..] {
        last = Some(draw(&mut renderer, frame));
        let work = renderer.paper_work();
        let built = |work: PaperWork| (work.analyses, work.meshes, work.allocations);
        assert_eq!(built(work), built(first), "a frame of the turning fold cost more than motions");
        let uploaded = work.vertex_bytes - before.vertex_bytes;
        assert!(uploaded * 8 <= mesh_bytes, "a frame uploads {uploaded} of the mesh's {mesh_bytes} bytes");
        before = work;
    }
    let last = last.expect("several frames");
    keep(&last, "fix-test-turning-fold.png");
    let fresh = draw(&mut Renderer::new(&gpu, Renderer::IMAGE_FORMAT), &frames[frames.len() - 1]);
    let pixels = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| [x, y]));
    let off = pixels.filter(|&at| differs(&last, &fresh, at)).count();
    assert!(off < 60, "{off} pixels differ from a mesh built for the last frame");
}

/// `geometry` bent as a flexible plane bends in flight: each panel moved
/// as a flat piece, the parts on either side of the keel turned about the
/// plane's long axis by up to `turn`, and the layers of one stack by angles
/// that differ by up to a milliradian, so loose layers move apart by about
/// a tenth of a millimetre, as `paper_flight::flex::FlexModel::bent` moves
/// those of The Champ in a throw at 15 to 28 m/s.
fn bent(geometry: &PlaneGeometry, turn: Angle) -> PlaneGeometry {
    let panels = geometry.panels().iter().enumerate().map(|(index, panel)| {
        let centre = panel.outline().iter().sum::<DVec3>() / panel.outline().len() as f64;
        let side = if centre.z.abs() < 0.01 { 0.0 } else { centre.z.signum() };
        let loose = 1e-3 * (index % 3) as f64 * turn.radians() / Angle::from_degrees(20.0).radians();
        let rotation = DQuat::from_rotation_x(side * turn.radians() + loose);
        let outline = panel.outline().iter().map(|&corner| rotation * corner).collect();
        Panel::new(outline, panel.paper_points().to_vec(), panel.stack_rank()).expect("a rigid motion keeps a panel")
    });
    PlaneGeometry::new(*geometry.paper(), panels.collect())
}

/// A plane that bends in flight, its panels moved as flat pieces and the
/// layers of its stacks a little against each other, costs no analysis of
/// the layers, no mesh built anew and no buffer after its first frame, as
/// a turning fold does. Before, any layer that moved by more than 1 nm
/// against the others had the layers analysed anew in every frame: The
/// Champ took 22 ms a frame instead of 4.
#[test]
fn a_plane_that_bends_in_flight_costs_no_analysis_after_its_first_frame() {
    let Some(gpu) = headless_gpu() else { return };
    let program = Preset::TheChamp.program();
    let rest = paper_fold::shape(packets(&program).last().expect("the folded packet"), &program.shape)
        .expect("The Champ takes its shape");
    let at = DVec3::new(0.6, 0.7, 0.0);
    let camera = Camera { eye: at + DVec3::new(-0.25, 0.3, -0.35), target: at, fov_y: Angle::from_degrees(40.0) };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let built = |work: PaperWork| (work.analyses, work.meshes, work.allocations);
    let (mut first, mut last) = (None, None);
    for step in 0..=10 {
        let geometry = bent(&rest, Angle::from_degrees(2.0 * f64::from(step)));
        let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(at), exaggeration: app_exaggeration() };
        let scene = Scene { camera, plane: Some(plane), overlay: &[] };
        last = Some(renderer.render_to_image(&gpu, &scene, SIZE).expect("readback"));
        let work = built(renderer.paper_work());
        let first = *first.get_or_insert(work);
        assert_eq!(first.0, 1, "one analysis for the first frame");
        assert_eq!(work, first, "frame {step} cost more than motions");
    }
    keep(&last.expect("frames"), "fix-test-bent-plane.png");
}

/// A line from a point in view to a point behind the camera shows as far as
/// it is in view.
#[test]
fn a_line_that_ends_behind_the_camera_is_drawn() {
    let Some(gpu) = headless_gpu() else { return };
    let eye = DVec3::new(-2.0, 1.5, 0.0);
    let camera = Camera { eye, target: eye + DVec3::X, fov_y: Angle::from_degrees(50.0) };
    let red = (0xB2, 0x3A, 0x27);
    // From the middle of the picture to a point behind and below the eye.
    let line = OverlayLine {
        from: eye + DVec3::X * 2.0,
        to: eye - DVec3::X * 1.0 - DVec3::Y * 0.6,
        colour: Colour::from_srgb8(red.0, red.1, red.2),
        width: 8.0,
    };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let image =
        renderer.render_to_image(&gpu, &Scene { camera, plane: None, overlay: &[line] }, SIZE).expect("readback works");
    keep(&image, "fix-test-line-behind-camera.png");
    let is_red = |at: [u32; 2]| rgb(&image, at) == [red.0, red.1, red.2];
    let [x, y] = centre_of(&image, [red.0, red.1, red.2]).expect("the line shows");
    assert!((x - f64::from(SIZE[0]) / 2.0).abs() < 3.0 && y > f64::from(SIZE[1]) / 2.0 + 20.0, "line at {x}, {y}");
    // It runs down the middle column to the lower edge of the picture.
    assert!(is_red([SIZE[0] / 2, SIZE[1] / 2 + 10]) && is_red([SIZE[0] / 2, SIZE[1] - 2]));
}

/// A camera straight above its target sees the scene: the sheet on the mat.
#[test]
fn a_camera_straight_above_its_target_sees_the_scene() {
    let Some(gpu) = headless_gpu() else { return };
    let mat = Setting::Workbench.work_surface().expect("the workbench has a mat");
    let sheet = flat_sheet();
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    renderer.set_setting(Setting::Workbench);
    let camera = Camera { eye: mat + DVec3::Y * 0.6, target: mat, fov_y: Angle::from_degrees(50.0) };
    let plane = PlacedPlane { geometry: &sheet, pose: Pose::at(mat), exaggeration: Exaggeration::NONE };
    let image =
        renderer.render_to_image(&gpu, &Scene { camera, plane: Some(plane), overlay: &[] }, SIZE).expect("readback");
    keep(&image, "fix-test-camera-straight-above.png");
    let middle = [SIZE[0] / 2, SIZE[1] / 2];
    assert!(luminance(mean_colour(&image, middle, 3)) > 0.6, "no sheet under the camera");
    // `+X`, the sheet's long side, runs up the picture: 30 cm of 56 cm in
    // view. Left and right of the sheet's 21 cm lies the green mat.
    let [r, g, b] = mean_colour(&image, [middle[0] + 100, middle[1]], 3);
    assert!(g > r && luminance([r, g, b]) < 0.35, "no mat beside the sheet: {:?}", [r, g, b]);
    assert!(luminance(mean_colour(&image, [middle[0], middle[1] - 60], 3)) > 0.6, "the sheet is not upright");
}

/// The hall without a plane has no shade of a plane on its floor: two
/// cameras that see the same picture, but aim at different points along
/// their line of sight, draw the same picture.
#[test]
fn a_scene_without_a_plane_has_no_blob_on_the_floor() {
    let Some(gpu) = headless_gpu() else { return };
    let eye = DVec3::new(0.5, 1.6, -0.5);
    let aim = (DVec3::new(2.0, 1.0, 0.0) - eye).normalize();
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let mut render = |distance: f64| {
        let camera = Camera { eye, target: eye + aim * distance, fov_y: Angle::from_degrees(50.0) };
        renderer.render_to_image(&gpu, &Scene { camera, plane: None, overlay: &[] }, SIZE).expect("readback works")
    };
    let (near, far) = (render(1.0), render(3.0));
    keep(&near, "fix-test-no-plane.png");
    let off = largest_difference(&near, &far, |_, _| true);
    assert!(off <= 1, "the picture depends on the camera's target by up to {off} steps");
}

/// A scene texture that is dropped is freed: egui forgets its id when the
/// renderer is next used.
#[test]
fn a_dropped_scene_texture_is_freed() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let scene = Scene { camera: crate::image_test::camera(), plane: None, overlay: &[] };
    let ids: Vec<egui::TextureId> = (0..3)
        .map(|_| {
            let texture = renderer.create_scene_texture(&gpu, [64, 64]);
            renderer.render_to_texture(&gpu, &scene, &texture).expect("the GPU draws");
            texture.id()
        })
        .collect();
    renderer.render_to_image(&gpu, &scene, [16, 16]).expect("readback works");
    assert!(ids.iter().all(|&id| !renderer.knows_texture(id)), "a dropped texture is still known to egui");
}

/// Sizes are fitted by one rule, and an error of the GPU comes back as a
/// value from the call that draws next, once.
#[test]
fn sizes_are_fitted_and_gpu_errors_come_back_as_values() {
    let Some(gpu) = headless_gpu() else { return };
    let limit = gpu.max_texture_side();
    assert_eq!(gpu.fit([limit + 1, 0]), [limit, 1]);
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    assert_eq!(gpu.take_error(), None, "building the renderer reported an error");
    let scene = Scene { camera: crate::image_test::camera(), plane: None, overlay: &[] };
    let wide = renderer.render_to_image(&gpu, &scene, [limit + 1, 4]).expect("a size too large is fitted");
    assert_eq!([wide.width(), wide.height()], [limit, 4]);
    let none = renderer.render_to_image(&gpu, &scene, [0, 0]).expect("a size without pixels is fitted");
    assert_eq!([none.width(), none.height()], [1, 1]);
    let texture = renderer.create_scene_texture(&gpu, [limit + 1, 0]);
    assert_eq!(texture.size(), [limit, 1]);
    renderer.render_to_texture(&gpu, &scene, &texture).expect("the GPU draws");

    // What the device refuses: a texture larger than its limit.
    let refused = |gpu: &Gpu| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("too large"),
            size: wgpu::Extent3d { width: limit + 1, height: 4, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Renderer::IMAGE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    let _texture = refused(&gpu);
    assert!(matches!(gpu.take_error(), Some(RenderError::Rejected(_))), "the device's error is no value");
    assert_eq!(gpu.take_error(), None, "an error is returned once");
    let _texture = refused(&gpu);
    let result = renderer.render_to_image(&gpu, &scene, [16, 16]);
    assert!(matches!(result, Err(ImageError::Gpu(RenderError::Rejected(_)))), "{result:?}");
    renderer.render_to_image(&gpu, &scene, [16, 16]).expect("the next picture is drawn");
}

/// A lost device is an error from every call that draws, not a panic.
#[test]
fn a_lost_device_is_an_error_and_stays_one() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let geometry = dart();
    let plane = PlacedPlane {
        geometry: &geometry,
        pose: Pose::at(DVec3::new(0.6, 0.7, 0.0)),
        exaggeration: Exaggeration::NONE,
    };
    let scene = Scene { camera: crate::image_test::camera(), plane: Some(plane), overlay: &[] };
    renderer.render_to_image(&gpu, &scene, [32, 32]).expect("readback works");
    let ctx = egui::Context::default();
    let ui = || {
        let output = ctx.run_pass(egui::RawInput::default(), |ctx| {
            egui::Area::new(egui::Id::unique("text")).show(ctx, |ui| ui.label("A lost device draws no text."));
        });
        Some(crate::UiFrame {
            primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        })
    };
    renderer.render_frame_to_image(&gpu, &scene, ViewRect::FULL, [48, 48], ui()).expect("the interface draws");
    gpu.destroy();
    // At once, with an interface: egui-wgpu panicked when it could not
    // write its buffers on the lost device, which natively says that it is
    // lost only when it is polled.
    let result = renderer.render_frame_to_image(&gpu, &scene, ViewRect::FULL, [48, 48], ui());
    assert!(matches!(result, Err(ImageError::Gpu(RenderError::DeviceLost { .. }))), "{result:?}");
    for _ in 0..2 {
        let result = renderer.render_to_image(&gpu, &scene, [48, 48]);
        assert!(matches!(result, Err(ImageError::Gpu(RenderError::DeviceLost { .. }))), "{result:?}");
    }
    let texture = renderer.create_scene_texture(&gpu, [32, 32]);
    let result = renderer.render_to_texture(&gpu, &scene, &texture);
    assert!(matches!(result, Err(RenderError::DeviceLost { .. })), "{result:?}");
    renderer.set_quality(&gpu, crate::Quality::Low);
    assert!(matches!(gpu.take_error(), Some(RenderError::DeviceLost { .. })));
}

/// Render targets are kept by the memory they take, and a window keeps only
/// the targets of the size it has.
#[test]
fn targets_are_kept_by_bytes_and_a_window_keeps_one_size() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let scene = Scene { camera: crate::image_test::camera(), plane: None, overlay: &[] };
    let draw = |renderer: &mut Renderer, size: [u32; 2], purpose: Purpose| {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target of a test"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Renderer::IMAGE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        renderer.draw(
            &gpu,
            &scene,
            ViewRect::FULL,
            Output { view: &view, size, encoding: Encoding::Hardware, purpose },
            None,
        );
    };
    let sizes = |renderer: &Renderer| renderer.kept_targets().iter().map(|&(size, _)| size).collect::<Vec<_>>();
    draw(&mut renderer, [640, 360], Purpose::Window);
    draw(&mut renderer, [256, 256], Purpose::Picture);
    assert_eq!(sizes(&renderer), [[256, 256], [640, 360]]);
    // The window changes its size: the targets of the old size go at once.
    draw(&mut renderer, [800, 450], Purpose::Window);
    assert_eq!(sizes(&renderer), [[800, 450], [256, 256]]);
    // Many large pictures: only what the budget holds stays.
    for extra in 0..6 {
        draw(&mut renderer, [1024, 512 + extra], Purpose::Picture);
    }
    let kept = renderer.kept_targets();
    assert!(kept.iter().any(|&(size, _)| size == [800, 450]), "the window lost its targets: {kept:?}");
    let pictures: u64 = kept[1..].iter().filter(|&&(size, _)| size != [800, 450]).map(|&(_, bytes)| bytes).sum();
    assert!(pictures <= 64 << 20, "{} MiB of picture targets kept: {kept:?}", pictures >> 20);
    assert!(kept.len() >= 3 && kept.len() < 6, "{kept:?}");
    assert_eq!(gpu.take_error(), None);
}

/// The window in the far wall is cut out of the wall, so the two never
/// fight for depth: seen through a narrow lens from the other end, no
/// pixel inside the window shows the wall's green paint.
#[test]
fn the_far_window_shows_whole_through_a_narrow_lens() {
    let Some(gpu) = headless_gpu() else { return };
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    // As large as a desktop window: the fight shows in single pixels.
    const SIZE: [u32; 2] = [1280, 720];
    // From the near end of the hall, 120 m from the window.
    let eye = DVec3::new(-8.5, 1.7, 0.0);
    let camera = Camera { eye, target: DVec3::new(111.0, 7.2, 0.0), fov_y: Angle::from_degrees(12.0) };
    let image =
        renderer.render_to_image(&gpu, &Scene { camera, plane: None, overlay: &[] }, SIZE).expect("readback works");
    keep(&image, "fix-test-far-window.png");
    // Well inside the window, which fills the middle of the picture.
    let inside = (240..480).flat_map(|y| (420..860).map(move |x| [x, y]));
    let (mut panes, mut wall) = (0, 0);
    for at in inside {
        let [r, g, b] = rgb(&image, at).map(i32::from);
        // The panes are a little blue, the wall is a little green.
        panes += i32::from(b > g + 2 && g >= r);
        wall += i32::from(g > b + 6);
    }
    assert!(panes > 60_000, "the window is not where the test looks: {panes} pixels of glass");
    assert_eq!(wall, 0, "pixels inside the far window show the wall");
}
