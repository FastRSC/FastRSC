//! `BakePng`: the bake's PNGs at the strongest compression (quality 0, deflate's level 9).

use std::io;
use std::path::Path;

use fastrsc_client_render::image::IntImage;

pub fn bytes(img: &IntImage) -> Vec<u8> {
    fastrsc_imageio::png_with_quality(&img.as_image(), 0.0)
}

pub fn write(img: &IntImage, file: &Path) -> io::Result<()> {
    std::fs::write(file, bytes(img))
}
