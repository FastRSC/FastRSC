//! `CardEncoderTest`, translated: a card's JPEG is the one the JPEG writer makes of the card as drawn, in ints, byte for
//! byte. ImageIO's JPEGs of the image are held here by their SHA-256 and length.

use fastrsc_client_render::image::IntImage;
use fastrsc_java::{Lcg, Random};
use fastrsc_realm_http::card3d::card_encoder;
use sha2::{Digest, Sha256};

fn sha(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex} {}", bytes.len())
}

#[test]
fn the_jpeg_is_the_writers_of_the_image_as_drawn() {
    let mut random = Lcg::new(7);
    let mut im = IntImage::new(301, 157, false);
    for y in 0..im.height {
        for x in 0..im.width {
            let v = if x < 150 {
                random.next_int() as u32
            } else {
                ((x as i32).wrapping_mul(0x010203).wrapping_add((y as i32).wrapping_mul(0x030201))) as u32
            };
            im.set_rgb(x, y, v & 0x00FF_FFFF);
        }
    }
    let writers = [
        (0.85f32, "9b0bb645bbab4a426b87ee0c2396655f90a0f3266051fe7c1597410969f659b2 24315"),
        (0.5, "1c722d2c1863c06a0d256bc71987da44b2c008c70908bab979c19f70f562c92e 13097"),
    ];
    for (q, expected) in writers {
        assert_eq!(expected, sha(&card_encoder::jpeg(&im, q)), "quality {q}");
    }
    let mut part = IntImage::new(200, 100, false);
    for y in 0..100 {
        for x in 0..200 {
            part.set_rgb(x, y, im.pixels[(y + 20) * im.width + x + 10]);
        }
    }
    assert_eq!(
        "2e826cc7a4e40d6a1aa8ac99b60fe5b3970533fa40447b835f39ab79339d0097 13643",
        sha(&card_encoder::jpeg(&part, 0.85)),
        "a part of an image"
    );
}
