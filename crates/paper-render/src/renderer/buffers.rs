//! Vertex buffers that grow when what they hold does not fit, and the
//! overlay lines as the line shader reads them.

use bytemuck::{Pod, Zeroable};

use crate::{Gpu, OverlayLine};

/// One overlay line as the line shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct LineInstance {
    from_width: [f32; 4],
    to: [f32; 4],
    colour: [f32; 4],
}

impl LineInstance {
    pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

    pub(super) fn new(line: &OverlayLine, width_scale: f32) -> Self {
        LineInstance {
            from_width: line.from.as_vec3().extend(line.width as f32 * width_scale).to_array(),
            to: line.to.as_vec3().extend(0.0).to_array(),
            colour: [line.colour.r as f32, line.colour.g as f32, line.colour.b as f32, 1.0],
        }
    }
}

/// A vertex buffer and how many vertices or instances it holds.
#[derive(Debug)]
pub(super) struct VertexBuffer {
    pub(super) buffer: wgpu::Buffer,
    pub(super) count: u32,
}

impl VertexBuffer {
    pub(super) fn new<T: Pod>(gpu: &Gpu, label: &str, items: &[T]) -> Self {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let mut buffer = VertexBuffer { buffer: Self::with_room(gpu, label, bytes.len() as u64), count: 0 };
        buffer.set(gpu, label, items);
        buffer
    }

    /// An empty buffer that holds `bytes` bytes.
    fn with_room(gpu: &Gpu, label: &str, bytes: u64) -> wgpu::Buffer {
        // Written through the queue, not mapped at creation: Chromium refuses
        // mapped buffers of more than a few kilobytes on its CPU adapter.
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            // wgpu rejects empty slices of a buffer, so an empty list still
            // gets a few bytes; `count` stays 0 and nothing is drawn.
            size: bytes.max(wgpu::COPY_BUFFER_ALIGNMENT),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Puts `items` into the buffer. If they do not fit, a larger buffer
    /// takes its place, with room to grow; returns true then.
    pub(super) fn set<T: Pod>(&mut self, gpu: &Gpu, label: &str, items: &[T]) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let grown = bytes.len() as u64 > self.buffer.size();
        if grown {
            self.buffer = Self::with_room(gpu, label, (bytes.len() as u64).next_power_of_two());
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytes);
        }
        self.count = items.len() as u32;
        grown
    }

    /// Writes `items` over the ones from index `first` on; returns the bytes
    /// written.
    pub(super) fn patch<T: Pod>(&self, gpu: &Gpu, first: usize, items: &[T]) -> u64 {
        let offset = (first * std::mem::size_of::<T>()) as u64;
        let bytes: &[u8] = bytemuck::cast_slice(items);
        gpu.queue.write_buffer(&self.buffer, offset, bytes);
        bytes.len() as u64
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass, vertices_per_instance: Option<u32>) {
        if self.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        match vertices_per_instance {
            None => pass.draw(0..self.count, 0..1),
            Some(vertices) => pass.draw(0..vertices, 0..self.count),
        }
    }
}
