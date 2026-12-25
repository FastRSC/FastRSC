//! `MapPreview.png`: an image as `ImageIO`'s PNG writer writes it at quality 0, deflate's level 9.

use fastrsc_imageio::{Image, Raster};

use crate::Argb;

pub fn png(img: &Argb) -> Vec<u8> {
    fastrsc_imageio::png_with_quality(
        &Image { width: img.width, height: img.height, raster: Raster::IntArgb(&img.px) },
        0.0,
    )
}
