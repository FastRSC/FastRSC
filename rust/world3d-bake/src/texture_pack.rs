//! `TexturePack`: the dumped textures in one image for a texture array: texture `i` is layer `i`, a square the size of
//! the largest texture, stacked top to bottom; a smaller texture scaled up by repeating its texels.

use std::io;
use std::path::Path;

use fastrsc_client_render::image::IntImage;

use crate::bake_png;

/// `pack`: `textures` (`WorldRenderer.dumpTextures`'s, as `t<i>.png` reads back) into `out`. Returns the layers' side
/// in pixels.
pub fn pack(textures: &[IntImage], out: &Path) -> io::Result<i32> {
    let (sheet, side) = sheet(textures);
    bake_png::write(&sheet, out)?;
    Ok(side)
}

/// The image [`pack`] writes, and the layers' side.
pub fn sheet(textures: &[IntImage]) -> (IntImage, i32) {
    let mut side = 1;
    for img in textures {
        side = side.max(img.width.max(img.height));
    }
    let count = textures.len();
    let mut sheet = IntImage::new(side, side * count.max(1), true);
    for (i, img) in textures.iter().enumerate() {
        let (w, h) = (img.width, img.height);
        for y in 0..side {
            for x in 0..side {
                sheet.set_rgb(x, i * side + y, img.get_rgb(x * w / side, y * h / side));
            }
        }
    }
    (sheet, side as i32)
}
