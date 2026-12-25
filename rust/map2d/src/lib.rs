//! rsc-map-renderer's `map2d` (`openrsc.map.render`): a floor's 2D map, its terrain and walls as images
//! ([`terrain`], [`walls`]), written as PNG ([`map_preview`]), and its doors and NPC spawns as GeoJSON
//! ([`geojson`], [`wilderness_blank`]).

#![forbid(unsafe_code)]

pub mod geojson;
pub mod map_preview;
pub mod terrain;
pub mod walls;
pub mod wilderness_blank;

/// An image of `BufferedImage.TYPE_INT_ARGB`: non-premultiplied ARGB pixels, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argb {
    pub width: usize,
    pub height: usize,
    pub px: Vec<u32>,
}

impl Argb {
    /// A clear image: every pixel 0.
    pub fn new(width: usize, height: usize) -> Argb {
        Argb { width, height, px: vec![0; width * height] }
    }

    /// `Graphics2D.fillRect` in an opaque colour: the rectangle clipped to the image, each pixel set.
    pub fn fill_rect(&mut self, x: i64, y: i64, w: i64, h: i64, argb: u32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).clamp(0, self.width as i64) as usize;
        let y1 = (y + h).clamp(0, self.height as i64) as usize;
        if x0 >= x1 {
            return;
        }
        for row in y0..y1 {
            self.px[row * self.width + x0..row * self.width + x1].fill(argb);
        }
    }
}
