//! `javax.imageio`'s PNG and JPEG writers as JDK 27 writes a `BufferedImage`, byte for byte: the PNG writer as
//! `ImageIO.write(img, "png", out)` runs it and with an explicit compression quality, and the JPEG writer with an
//! explicit quality. `tests/java/ImageVectors.java` writes the vectors `tests/images.rs` holds the two to.

#![forbid(unsafe_code)]

mod jpeg;
mod png;

pub use jpeg::jpeg;
pub use png::{png, png_with_quality};

/// A `BufferedImage` of one of the types the bakes and the website write: its pixels as its raster's one bank holds
/// them, row by row, `width` pixels a row and no padding.
#[derive(Clone, Copy, Debug)]
pub struct Image<'a> {
    pub width: usize,
    pub height: usize,
    pub raster: Raster<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum Raster<'a> {
    /// `TYPE_INT_ARGB`: `0xAARRGGBB` a pixel, not premultiplied.
    IntArgb(&'a [u32]),
    /// `TYPE_INT_RGB`: `0x__RRGGBB` a pixel, its top byte ignored.
    IntRgb(&'a [u32]),
    /// `TYPE_3BYTE_BGR`: blue, green, red a pixel.
    ThreeByteBgr(&'a [u8]),
    /// `TYPE_4BYTE_ABGR`: alpha, blue, green, red a pixel, not premultiplied.
    FourByteAbgr(&'a [u8]),
}

impl Image<'_> {
    /// Pixel `i`'s red, green, blue and alpha samples, the raster's bands in order (an opaque type's alpha is 255).
    fn rgba(&self, i: usize) -> [u8; 4] {
        match self.raster {
            Raster::IntArgb(p) => {
                let [a, r, g, b] = p[i].to_be_bytes();
                [r, g, b, a]
            }
            Raster::IntRgb(p) => {
                let [_, r, g, b] = p[i].to_be_bytes();
                [r, g, b, 255]
            }
            Raster::ThreeByteBgr(p) => [p[3 * i + 2], p[3 * i + 1], p[3 * i], 255],
            Raster::FourByteAbgr(p) => [p[4 * i + 3], p[4 * i + 2], p[4 * i + 1], p[4 * i]],
        }
    }

    fn has_alpha(&self) -> bool {
        matches!(self.raster, Raster::IntArgb(_) | Raster::FourByteAbgr(_))
    }

    fn check(&self) {
        assert!(self.width > 0 && self.height > 0, "an image of {}x{}", self.width, self.height);
        let (len, per) = match self.raster {
            Raster::IntArgb(p) | Raster::IntRgb(p) => (p.len(), 1),
            Raster::ThreeByteBgr(p) => (p.len(), 3),
            Raster::FourByteAbgr(p) => (p.len(), 4),
        };
        assert_eq!(len, self.width * self.height * per, "the raster of a {}x{} image", self.width, self.height);
    }
}
