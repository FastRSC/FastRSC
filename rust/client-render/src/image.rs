//! A `BufferedImage` of `TYPE_INT_ARGB` or `TYPE_INT_RGB`, as the renderer hands its frames out.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntImage {
    pub width: usize,
    pub height: usize,
    /// Whether the top byte is alpha (`TYPE_INT_ARGB`) or ignored (`TYPE_INT_RGB`).
    pub argb: bool,
    pub pixels: Vec<u32>,
}

impl IntImage {
    pub fn new(width: usize, height: usize, argb: bool) -> IntImage {
        IntImage { width, height, argb, pixels: vec![0; width * height] }
    }

    /// `getRGB(x, y)`: the pixel as ARGB, opaque for an RGB image.
    pub fn get_rgb(&self, x: usize, y: usize) -> u32 {
        let p = self.pixels[y * self.width + x];
        if self.argb { p } else { 0xFF00_0000 | p }
    }

    /// `setRGB(x, y, argb)`.
    pub fn set_rgb(&mut self, x: usize, y: usize, argb: u32) {
        self.pixels[y * self.width + x] = argb;
    }

    pub fn as_image(&self) -> fastrsc_imageio::Image<'_> {
        let raster = if self.argb {
            fastrsc_imageio::Raster::IntArgb(&self.pixels)
        } else {
            fastrsc_imageio::Raster::IntRgb(&self.pixels)
        };
        fastrsc_imageio::Image { width: self.width, height: self.height, raster }
    }
}
