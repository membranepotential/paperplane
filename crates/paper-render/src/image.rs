//! A rendered picture in memory, and saving it as PNG.

use std::path::Path;

/// 8-bit sRGB pixels with alpha, row by row from the top left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("cannot read pixels back from a {0:?} target; only 8-bit RGBA and BGRA work")]
    UnreadableFormat(wgpu::TextureFormat),
    #[error("reading the picture back from the GPU failed: {0}")]
    Readback(String),
    /// The GPU reported an error while the picture was drawn.
    #[error(transparent)]
    Gpu(#[from] crate::RenderError),
    #[error("cannot write the PNG file: {0}")]
    Png(#[from] png::EncodingError),
    #[error("cannot create the PNG file: {0}")]
    File(#[from] std::io::Error),
}

impl RgbaImage {
    /// `None` unless there are exactly four bytes per pixel.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == width as usize * height as usize * 4).then_some(RgbaImage { width, height, pixels })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The pixel in column `x` and row `y`, counted from the top left.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let start = (y as usize * self.width as usize + x as usize) * 4;
        [self.pixels[start], self.pixels[start + 1], self.pixels[start + 2], self.pixels[start + 3]]
    }

    pub fn save_png(&self, path: &Path) -> Result<(), ImageError> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.pixels)?;
        writer.finish()?;
        Ok(())
    }
}
