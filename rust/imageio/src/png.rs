//! `com.sun.imageio.plugins.png.PNGImageWriter`, cited at JDK 27, for an image with no metadata, no source region,
//! subsampling or band subset, and a direct (not indexed) colour model of 8-bit samples: 8-bit RGB or RGBA, not
//! interlaced, no chunk but IHDR, IDAT and IEND.

use crate::Image;
use fastrsc_java::zip;

/// `PNGImageWriter.java:351`: the level of a write with no param, which is `ImageIO.write`'s.
const DEFAULT_COMPRESSION_LEVEL: i32 = 4;

/// `PNGImageWriter.java:1033`: the data bytes of each IDAT chunk but the last.
const IDAT_CHUNK: usize = 32768;

/// `ImageIO.write(image, "png", out)`'s bytes.
pub fn png(image: &Image) -> Vec<u8> {
    write(image, DEFAULT_COMPRESSION_LEVEL)
}

/// The bytes of the PNG writer given a param of `MODE_EXPLICIT` and `quality` (0 to 1), as `BakePng` and
/// `MapPreview.png` ask for it. A quality that rounds `9 * quality` to 6 or more asks for a deflate level below 4,
/// which `zip` does not hold: it panics.
pub fn png_with_quality(image: &Image, quality: f32) -> Vec<u8> {
    assert!((0.0..=1.0).contains(&quality), "a compression quality of {quality}");
    // PNGImageWriter.java:1219-1222, with Math.round's half up.
    write(image, 9 - (9.0f32 * quality).round() as i32)
}

fn write(image: &Image, level: i32) -> Vec<u8> {
    image.check();
    let (width, height) = (image.width, image.height);
    let bands = if image.has_alpha() { 4 } else { 3 };
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];

    // PNGImageWriter.java:455-479, the colour type of PNGMetadata.java:449-460.
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&u32::try_from(width).expect("a width past an int").to_be_bytes());
    ihdr.extend_from_slice(&u32::try_from(height).expect("a height past an int").to_be_bytes());
    ihdr.extend_from_slice(&[8, if bands == 4 { 6 } else { 2 }, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);

    // PNGImageWriter.java:908-1011: each row its filter type and its samples. RowFilter.java:94-99 filters only a
    // palette's rows, so every row here is of type 0, its samples as they are.
    let mut rows = Vec::with_capacity(height * (1 + width * bands));
    for y in 0..height {
        rows.push(0);
        for x in 0..width {
            rows.extend_from_slice(&image.rgba(y * width + x)[..bands]);
        }
    }
    // PNGImageWriter.java:227-278 feeds the Deflater the rows a write at a time, with no flush between: zlib gives
    // that the bytes it gives the whole input at once (ImageVectors.java checks it for every vector).
    let deflated = zip::deflate(level, &rows);
    // PNGImageWriter.java:240-258: a chunk is started only for bytes to go in it.
    for data in deflated.chunks(IDAT_CHUNK) {
        chunk(&mut out, b"IDAT", data);
    }
    chunk(&mut out, b"IEND", &[]);
    out
}

/// `ChunkStream`, `PNGImageWriter.java:100-149`: the length, the type, the data, and the CRC-32 of type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).expect("a chunk past an int").to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&zip::crc32(zip::crc32(0, kind), data).to_be_bytes());
}
