//! `CardEncoder`: a card's image as the files a browser is sent.

use fastrsc_client_render::image::IntImage;
use fastrsc_imageio::{Image, Raster};

/// `im` as a baseline JPEG of `quality` (0 to 1), as ImageIO's JPEG writer writes it with an explicit quality.
pub fn jpeg(im: &IntImage, quality: f32) -> Vec<u8> {
    match bgr(im) {
        Some(bytes) => fastrsc_imageio::jpeg(
            &Image { width: im.width, height: im.height, raster: Raster::ThreeByteBgr(&bytes) },
            quality,
        ),
        None => fastrsc_imageio::jpeg(&im.as_image(), quality),
    }
}

/// `im` in bytes as the JPEG writer holds its pixels, which it then copies a row at a time; from ints it would unpack
/// every pixel's samples one by one. The same image: the JPEG is the same, byte for byte. None for an image that is not
/// `TYPE_INT_RGB`, which is written as it is.
pub fn bgr(im: &IntImage) -> Option<Vec<u8>> {
    if im.argb {
        return None;
    }
    let mut dst = Vec::with_capacity(im.pixels.len() * 3);
    for &c in &im.pixels {
        dst.push(c as u8);
        dst.push((c >> 8) as u8);
        dst.push((c >> 16) as u8);
    }
    Some(dst)
}

/// `im` as a PNG, as `ImageIO.write(im, "png", out)` writes it.
pub fn png(im: &IntImage) -> Vec<u8> {
    fastrsc_imageio::png(&im.as_image())
}

/// `ImageIO.read(file)`'s pixels as `getRGB` gives them, `0xAARRGGBB` row by row, with the width and height; none for a
/// file that is not a PNG that reads. A grey image's levels are taken as they are and 16-bit samples by their high byte,
/// where Java's colour models convert them: the files read here (the bakes' terrain, the golden cards) are 8-bit RGB.
pub fn read_png_argb(file: &std::path::Path) -> Option<(usize, usize, Vec<u32>)> {
    let f = std::fs::File::open(file).ok()?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(f));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let per = info.color_type.samples();
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * info.line_size..y * info.line_size + w * per];
        for p in row.chunks_exact(per) {
            let [r, g, b, a] = match p {
                [v] => [*v, *v, *v, 255],
                [v, a] => [*v, *v, *v, *a],
                [r, g, b] => [*r, *g, *b, 255],
                [r, g, b, a] => [*r, *g, *b, *a],
                _ => return None,
            };
            out.push(u32::from_be_bytes([a, r, g, b]));
        }
    }
    Some((w, h, out))
}
