#![doc = include_str!("../README.md")]

mod camera;
#[cfg(test)]
mod frame_time_test;
mod gpu;
mod hall;
mod image;
#[cfg(test)]
mod image_test;
mod mesh;
mod renderer;
mod scene;
mod shader;

pub use camera::{Camera, OrbitCamera, ViewRect};
pub use gpu::{BackendChoice, Gpu, GpuError, WindowSurface};
pub use image::{ImageError, RgbaImage};
pub use renderer::{Renderer, SceneTexture, UiFrame};
pub use scene::{Colour, Exaggeration, Ghost, LinePattern, OverlayLine, PlacedPlane, Pose, Quality, Scene, Setting};
pub use shader::Shader;
