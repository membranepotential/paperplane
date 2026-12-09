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
use paper_geom::{Angle, DVec3};

use crate::renderer::{Encoding, Output};
use crate::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Quality, Renderer, Scene, UiFrame, ViewRect};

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
            Output { view: &view, size, encoding: Encoding::Hardware },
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
            Output { view: &view, size, encoding: Encoding::Hardware },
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
    for quality in [Quality::High, Quality::Low] {
        renderer.set_quality(&gpu, quality);
        for (name, scene) in [("close", &close), ("hall", &hall)] {
            // A desktop window, and a phone with 3 pixels per point.
            for (size, pixels_per_point) in [([1280, 800], 1.0), ([1170, 2532], 3.0)] {
                let ms = measure(&gpu, &mut renderer, scene, size, pixels_per_point);
                let [width, height] = size;
                println!("{quality:?} {name:>5} {width}x{height} at {pixels_per_point} px/pt: {ms:.2} ms per frame");
            }
        }
    }
}
