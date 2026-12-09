//! The wgpu renderer. See `docs/rendering/README.md`.
//!
//! The caller describes a frame as a [`Scene`]: a camera, an optional plane
//! with its pose, and overlay lines. A [`Renderer`] holds the GPU state and
//! draws scenes into a [`WindowSurface`] or into an [`RgbaImage`]. This crate
//! knows nothing about windows: the application creates the window and hands
//! it to [`Gpu::with_window`].
//!
//! ```no_run
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! use paper_render::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Renderer, Scene};
//! use paper_geom::{Angle, DVec3};
//!
//! let geometry = paper_fold::fixtures::dart();
//! let gpu = Gpu::headless().await?;
//! let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
//! let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(DVec3::Y), exaggeration: Exaggeration::NONE };
//! let camera = Camera { eye: DVec3::new(-0.5, 1.3, 0.0), target: DVec3::Y, fov_y: Angle::from_degrees(50.0) };
//! let image = renderer.render_to_image(&gpu, &Scene { camera, plane: Some(plane), overlay: &[] }, [640, 480])?;
//! image.save_png(std::path::Path::new("plane.png"))?;
//! # Ok(())
//! # }
//! ```

mod camera;
mod gpu;
mod hall;
mod image;
#[cfg(test)]
mod image_test;
mod mesh;
mod renderer;
mod scene;
mod shader;

pub use camera::{Camera, OrbitCamera};
pub use gpu::{Gpu, GpuError, WindowSurface};
pub use image::{ImageError, RgbaImage};
pub use renderer::{Renderer, UiFrame};
pub use scene::{Colour, Exaggeration, OverlayLine, PlacedPlane, Pose, Scene};
pub use shader::Shader;
