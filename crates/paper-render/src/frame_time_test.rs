//! Frame time without a window: draws the same frame many times into an
//! offscreen target and reports the mean time per frame. Ignored by default,
//! because it measures and does not check anything:
//!
//! ```sh
//! cargo test --release -p paper-render frame_time -- --ignored --nocapture
//! WGPU_BACKEND=gl cargo test --release -p paper-render frame_time -- --ignored --nocapture
//! ```

use std::time::Instant;

use paper_fold::fixtures::dart;
use paper_fold::{
    FoldProgram, HingeAngle, LineSpec, Orientation, Packet, PlaneGeometry, Preset, Shape, Up, fold_step, shape,
};
use paper_geom::{Angle, DVec2, DVec3};

use crate::renderer::{Encoding, Output, Purpose};
use crate::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Quality, Renderer, Scene, Setting, UiFrame, ViewRect};

const FRAMES: u32 = 300;

/// Mean milliseconds per frame. `pixels_per_point` is that of the interface,
/// which the resolution cap depends on.
fn measure(gpu: &Gpu, renderer: &mut Renderer, scene: &Scene, size: [u32; 2], pixels_per_point: f32) -> f64 {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame time target"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: Renderer::IMAGE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let wait = || gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
    let ui = UiFrame { primitives: Vec::new(), textures_delta: Default::default(), pixels_per_point };
    // Warm up: pipelines, targets and the paper mesh.
    for _ in 0..10 {
        renderer.draw(
            gpu,
            scene,
            ViewRect::FULL,
            Output { view: &view, size, encoding: Encoding::Hardware, purpose: Purpose::Picture },
            Some(&ui),
        );
    }
    wait();
    let start = Instant::now();
    for _ in 0..FRAMES {
        renderer.draw(
            gpu,
            scene,
            ViewRect::FULL,
            Output { view: &view, size, encoding: Encoding::Hardware, purpose: Purpose::Picture },
            Some(&ui),
        );
    }
    wait();
    start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES)
}

#[test]
#[ignore = "measures; run by hand"]
fn frame_time() {
    let gpu = pollster::block_on(Gpu::headless()).expect("a GPU adapter");
    let info = gpu.adapter_info();
    println!("adapter: {} ({:?}, {})", info.name, info.backend, info.driver_info);
    let geometry = dart();
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let exaggeration = Exaggeration::new(4.0).expect("valid factor");
    let close = Scene {
        camera: Camera {
            eye: DVec3::new(0.75, 0.95, -0.35),
            target: DVec3::new(1.2, 0.68, 0.0),
            fov_y: Angle::from_degrees(40.0),
        },
        plane: Some(PlacedPlane { geometry: &geometry, pose: Pose::at(DVec3::new(1.2, 0.7, 0.0)), exaggeration }),
        overlay: &[],
    };
    let hall = Scene {
        camera: Camera {
            eye: DVec3::new(-1.0, 1.9, -0.3),
            target: DVec3::new(6.0, 1.2, 0.3),
            fov_y: Angle::from_degrees(40.0),
        },
        plane: Some(PlacedPlane { geometry: &geometry, pose: Pose::at(DVec3::new(0.0, 1.5, 0.25)), exaggeration }),
        overlay: &[],
    };
    // The Fold step: the dart's packet on the mat, its last fold half open,
    // seen from above at the side as the app's fold camera sees it.
    let program = Preset::ClassicDart.program();
    let turning = turning_fold(&program, program.steps.len(), 2);
    let mat = Setting::Workbench.work_surface().expect("the workbench has a mat");
    let fold = Scene {
        camera: Camera { eye: mat + DVec3::new(-0.25, 0.3, 0.0), target: mat, fov_y: Angle::from_degrees(40.0) },
        plane: Some(PlacedPlane { geometry: &turning[0], pose: Pose::at(mat + DVec3::Y * 0.001), exaggeration }),
        overlay: &[],
    };
    for quality in [Quality::High, Quality::Low] {
        renderer.set_quality(&gpu, quality);
        for (name, scene, setting) in
            [("close", &close, Setting::Hall), ("hall", &hall, Setting::Hall), ("fold", &fold, Setting::Workbench)]
        {
            renderer.set_setting(setting);
            // A desktop window, and a phone with 3 pixels per point.
            for (size, pixels_per_point) in [([1280, 800], 1.0), ([1170, 2532], 3.0)] {
                let ms = measure(&gpu, &mut renderer, scene, size, pixels_per_point);
                let [width, height] = size;
                println!("{quality:?} {name:>5} {width}x{height} at {pixels_per_point} px/pt: {ms:.2} ms per frame");
            }
        }
    }
}

/// The packets of `program`: the sheet, then the packet after each step.
pub(crate) fn packets(program: &FoldProgram) -> Vec<Packet> {
    let mut packets = vec![Packet::unfolded(program.paper).expect("a valid sheet")];
    for step in &program.steps {
        packets.push(fold_step(packets.last().expect("the sheet"), step).expect("the preset folds"));
    }
    packets
}

/// The middle of the box around a packet, in packet coordinates.
fn middle(packet: &Packet) -> DVec2 {
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    let (min, max) = corners.fold((DVec2::MAX, DVec2::MIN), |(min, max), p| (min.min(p), max.max(p)));
    (min + max) / 2.0
}

/// A packet shaped as the app's Fold step shows it: its `middle` at the
/// origin of the plane frame, the front of the sheet up.
pub(crate) fn on_the_bench(packet: &Packet, middle: DVec2, hinges: Vec<HingeAngle>) -> Option<PlaneGeometry> {
    let axis = LineSpec::Free { point: middle, direction: Angle::from_degrees(90.0) };
    shape(packet, &Shape { hinges, bends: Vec::new(), orientation: Orientation { axis, up: Up::TowardViewer } }).ok()
}

/// A packet pressed flat, as the app's Fold step shows it.
pub(crate) fn flat(packet: &Packet) -> PlaneGeometry {
    on_the_bench(packet, middle(packet), Vec::new()).expect("a packet lies flat")
}

/// The paper while fold `step` (counted from 1) turns, as the app's Fold
/// step shows it: the packet after the fold with that fold opened to each
/// angle in turn, its middle moving from where it was to where it will be.
pub(crate) fn turning_fold(program: &FoldProgram, step: usize, frames: u32) -> Vec<PlaneGeometry> {
    let packets = packets(program);
    let (from, to) = (middle(&packets[step - 1]), middle(&packets[step]));
    (1..frames)
        .filter_map(|i| {
            let share = f64::from(i) / f64::from(frames);
            let hinges = vec![HingeAngle { step: step - 1, angle: Angle::from_degrees(share * 180.0) }];
            on_the_bench(&packets[step], from.lerp(to, share), hinges)
        })
        .collect()
}

/// Milliseconds the renderer takes for each of `geometries` in turn, drawn
/// into a small target so that the paper's share of the frame shows.
fn frame_times(gpu: &Gpu, renderer: &mut Renderer, geometries: &[PlaneGeometry]) -> Vec<f64> {
    let size = [64, 64];
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("paper change target"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: Renderer::IMAGE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let at = DVec3::new(1.2, 0.7, 0.0);
    let camera = Camera { eye: DVec3::new(0.8, 1.0, -0.4), target: at, fov_y: Angle::from_degrees(40.0) };
    let exaggeration = Exaggeration::new(4.0).expect("valid factor");
    geometries
        .iter()
        .map(|geometry| {
            let plane = PlacedPlane { geometry, pose: Pose::at(at), exaggeration };
            let scene = Scene { camera, plane: Some(plane), overlay: &[] };
            let start = Instant::now();
            renderer.draw(
                gpu,
                &scene,
                ViewRect::FULL,
                Output { view: &view, size, encoding: Encoding::Hardware, purpose: Purpose::Picture },
                None,
            );
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
            ms
        })
        .collect()
}

/// What [`PaperMesh::follow`](crate::mesh::PaperMesh::follow) alone costs
/// per frame of `turning`, and what it writes: the part of the CPU's work
/// that grows with the mesh.
fn follow_time(turning: &[PlaneGeometry]) {
    use crate::mesh::{Followed, PaperMesh, Stacking};
    let exaggeration = Exaggeration::new(4.0).expect("valid factor");
    let start = Instant::now();
    let stacking = Stacking::analyse(&turning[0], exaggeration);
    let analysis = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let mut mesh = PaperMesh::with_stacking(&turning[0], exaggeration, &stacking);
    let build = start.elapsed().as_secs_f64() * 1000.0;
    println!("  analysis, mesh   : {analysis:.1} ms, {build:.1} ms");
    let (mut vertices, mut shading) = (0, 0);
    let start = Instant::now();
    for geometry in &turning[1..] {
        if let Followed::Patched { vertices: fixed, shading: shaded } = mesh.follow(geometry, exaggeration, &stacking) {
            vertices += fixed.iter().map(|range| range.len()).sum::<usize>();
            shading += shaded.iter().map(|range| range.len()).sum::<usize>();
        }
    }
    let frames = turning.len() - 1;
    let ms = start.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    let bytes = (vertices * std::mem::size_of::<crate::mesh::PaperVertex>()
        + shading * std::mem::size_of::<crate::mesh::FoldShading>())
        / frames;
    println!(
        "  follow alone     : {ms:.2} ms per frame; of {} vertices it writes {} whole and {} shadings, {:.0} kB",
        mesh.vertices.len(),
        vertices / frames,
        shading / frames,
        bytes as f64 / 1000.0
    );
}

/// What the CPU spends per frame while the paper changes: a fold that
/// turns, a hinge that a slider moves, and the first frame after a step
/// change, which analyses the packet anew.
#[test]
#[ignore = "measures; run by hand"]
fn paper_change_time() {
    let gpu = pollster::block_on(Gpu::headless()).expect("a GPU adapter");
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let report = |what: &str, times: &[f64]| {
        let rest = &times[1..];
        let mean = rest.iter().sum::<f64>() / rest.len() as f64;
        let worst = rest.iter().copied().fold(0.0, f64::max);
        let frames = rest.len();
        println!(
            "{what}: first frame {:.1} ms, then mean {mean:.2} ms, worst {worst:.2} ms over {frames} frames",
            times[0]
        );
    };
    for preset in [Preset::ClassicDart, Preset::TheChamp] {
        let program = preset.program();
        let turning = turning_fold(&program, program.steps.len(), 40);
        println!("{}: {} panels", preset.id(), turning[0].panels().len());
        follow_time(&turning);
        // The same paper again and again: what a frame costs without a change.
        let still = vec![turning[0].clone(); 20];
        report("  unchanged paper  ", &frame_times(&gpu, &mut renderer, &still));
        report("  last fold turning", &frame_times(&gpu, &mut renderer, &turning));
        let packets = packets(&program);
        let packet = packets.last().expect("the sheet");
        let slider: Vec<PlaneGeometry> = (0..40)
            .filter_map(|i| {
                let mut shaped = program.shape.clone();
                let hinge = shaped.hinges.first_mut()?;
                hinge.angle = Angle::from_degrees(hinge.angle.degrees() - 10.0 + f64::from(i) * 0.5);
                shape(packet, &shaped).ok()
            })
            .collect();
        if slider.len() > 1 {
            report("  hinge slider     ", &frame_times(&gpu, &mut renderer, &slider));
        }
    }
}
