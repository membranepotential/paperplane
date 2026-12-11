//! Where frames are drawn: the render targets kept per size within a
//! budget, the outputs a frame can go to, scene textures that egui shows,
//! and reading an image back.

use crate::Gpu;

use super::pipelines::{DEPTH_FORMAT, SceneColour};

/// Bytes of render targets kept for pictures (images and scene textures)
/// besides the targets in use, so that drawing the pictures of a gallery or
/// a magnified view between the frames of a window does not create targets
/// anew each time. 64 MiB hold four sizes of 512 pixels square at
/// [`Quality::High`](crate::Quality::High). A window's targets do not count: it keeps the one
/// size it has.
pub(super) const PICTURE_TARGET_BUDGET: u64 = 64 << 20;

/// A picture of a scene that stays on the GPU, where egui shows it without
/// reading it back: hand [`SceneTexture::id`] to an `egui::Image`. This is
/// how the browser, where reading pixels back is asynchronous, gets pictures
/// for a gallery, and how a magnified view of the scene is drawn in a panel.
///
/// [`Renderer::create_scene_texture`] makes one and [`Renderer::render_to_texture`]
/// draws into it as often as needed. Dropping it frees its memory on the
/// GPU, and egui forgets its id when the renderer is next used. The renderer
/// that made it draws it; egui shows it only through that renderer.
///
/// [`Renderer::create_scene_texture`]: super::Renderer::create_scene_texture
/// [`Renderer::render_to_texture`]: super::Renderer::render_to_texture
#[derive(Debug)]
pub struct SceneTexture {
    pub(super) id: egui::TextureId,
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    /// Tells the renderer that made this texture that its id is free.
    pub(super) released: std::sync::mpsc::Sender<egui::TextureId>,
}

impl Drop for SceneTexture {
    fn drop(&mut self) {
        self.texture.destroy();
        // A renderer that is gone has freed the id with everything else.
        let _ = self.released.send(self.id);
    }
}

impl SceneTexture {
    /// The id under which egui knows the picture.
    pub fn id(&self) -> egui::TextureId {
        self.id
    }

    /// Width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

/// How the present pass writes the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    /// The output is an sRGB view, which applies the sRGB curve on write.
    Hardware,
    /// The output is a [`SceneTexture`]; the shader applies the curve.
    Shader,
}

/// Whose frame is drawn, which decides how long its render targets are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A frame of the window: the targets of the size it had before are
    /// freed at once.
    Window,
    /// An image or a scene texture: kept within [`PICTURE_TARGET_BUDGET`].
    Picture,
}

/// Where a frame is drawn to.
pub(crate) struct Output<'a> {
    pub view: &'a wgpu::TextureView,
    pub size: [u32; 2],
    pub encoding: Encoding,
    pub purpose: Purpose,
}

/// Render targets that depend on the output size.
#[derive(Debug)]
pub(super) struct Targets {
    size: [u32; 2],
    /// The memory the targets take on the GPU.
    bytes: u64,
    /// True once a frame of the window has used them.
    window: bool,
    /// The multisampled scene, if the GPU can multisample the HDR format.
    pub(super) multisampled: Option<wgpu::TextureView>,
    pub(super) depth: wgpu::TextureView,
    /// The resolved HDR scene that the present pass tone maps.
    pub(super) hdr: wgpu::TextureView,
    pub(super) present_group: wgpu::BindGroup,
}

/// The pixels of a texture with four bytes per pixel, row by row. Waits for
/// the GPU, which the browser does not allow.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn read_back(gpu: &Gpu, texture: &wgpu::Texture) -> Result<Vec<u8>, crate::ImageError> {
    let (width, height) = (texture.width(), texture.height());
    let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    // Rows in a copy must start at multiples of 256 bytes.
    let row_bytes = width * 4;
    let padded_row = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("image readback"),
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_row), rows_per_image: None },
        },
        extent,
    );
    gpu.queue.submit([encoder.finish()]);

    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        // The receiver waits below, so a failed send cannot happen.
        let _ = sender.send(result);
    });
    let readback = |message: String| crate::ImageError::Readback(message);
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| readback(e.to_string()))?;
    receiver.recv().map_err(|e| readback(e.to_string()))?.map_err(|e| readback(e.to_string()))?;

    let mapped = buffer.slice(..).get_mapped_range().map_err(|e| readback(e.to_string()))?;
    let pixels: Vec<u8> =
        mapped.chunks_exact(padded_row as usize).flat_map(|row| &row[..row_bytes as usize]).copied().collect();
    drop(mapped);
    buffer.unmap();
    Ok(pixels)
}

impl Targets {
    /// The targets for `size` pixels: the scene in `colour` with `samples`
    /// per pixel and its depth, and the present pass's bind group of
    /// `layout`, which reads the scene through `sampler`.
    pub(super) fn new(
        gpu: &Gpu,
        size: [u32; 2],
        colour: SceneColour,
        samples: u32,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let device = &gpu.device;
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let target = |label: &str, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let hdr = target("hdr", colour.format(), 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let multisampled =
            (samples > 1).then(|| target("hdr multisampled", colour.format(), samples, wgpu::TextureUsages::empty()));
        let depth = target("depth", DEPTH_FORMAT, samples, wgpu::TextureUsages::empty());
        let present_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hdr) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        let pixel = |format: wgpu::TextureFormat| u64::from(format.block_copy_size(None).unwrap_or(4));
        let colour_samples = if samples > 1 { u64::from(samples) + 1 } else { 1 };
        let bytes = u64::from(size[0])
            * u64::from(size[1])
            * (pixel(colour.format()) * colour_samples + pixel(DEPTH_FORMAT) * u64::from(samples));
        Targets { size, bytes, window: false, multisampled, depth, hdr, present_group }
    }
}

/// The render targets of the last sizes drawn, the ones in use first.
#[derive(Debug, Default)]
pub(super) struct KeptTargets(Vec<Targets>);

impl KeptTargets {
    /// Puts the targets for `size` first, made by `create` if none are kept,
    /// and frees the targets that are no longer worth their memory.
    pub(super) fn select(&mut self, size: [u32; 2], purpose: Purpose, create: impl FnOnce() -> Targets) {
        let kept = &mut self.0;
        let window = purpose == Purpose::Window;
        if window {
            // A window has one size: what it had before is of no use.
            kept.retain(|targets| !targets.window || targets.size == size);
        }
        let mut targets = match kept.iter().position(|targets| targets.size == size) {
            Some(index) => kept.remove(index),
            None => create(),
        };
        targets.window |= window;
        kept.insert(0, targets);
        // The pictures' targets beyond the budget go, the ones longest
        // unused first.
        let mut pictures = 0;
        let mut index = 0;
        kept.retain(|targets| {
            index += 1;
            if index == 1 || targets.window {
                return true;
            }
            pictures += targets.bytes;
            pictures <= PICTURE_TARGET_BUDGET
        });
    }

    /// The targets in use.
    pub(super) fn current(&self) -> &Targets {
        self.0.first().expect("KeptTargets::select runs before every pass")
    }

    /// Frees every target, as when their sample count changes.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// The sizes kept, the one in use first, each with the bytes it takes.
    #[cfg(test)]
    pub(super) fn sizes(&self) -> Vec<([u32; 2], u64)> {
        self.0.iter().map(|targets| (targets.size, targets.bytes)).collect()
    }
}
