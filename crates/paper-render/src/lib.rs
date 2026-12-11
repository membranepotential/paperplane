#![doc = include_str!("../README.md")]

mod camera;
#[cfg(test)]
mod fix_test;
#[cfg(test)]
mod frame_time_test;
mod gpu;
mod hall;
mod image;
#[cfg(test)]
mod image_test;
#[cfg(test)]
mod look_test;
mod mesh;
#[cfg(test)]
mod module_test;
mod renderer;
mod scene;
mod shader;
#[cfg(test)]
mod shadow_reference_test;

pub use camera::{Camera, OrbitCamera, ViewRect};
pub use gpu::{BackendChoice, FrameOutcome, Gpu, GpuError, RenderError, SkipReason, WindowSurface};
pub use hall::hall_triangles;
pub use image::{ImageError, RgbaImage};
pub use mesh::DrawnPile;
pub use renderer::{PaperWork, Renderer, SceneTexture, UiFrame, sun_direction};
pub use scene::{Colour, Exaggeration, Ghost, LinePattern, OverlayLine, PlacedPlane, Pose, Quality, Scene, Setting};
pub use shader::Shader;
