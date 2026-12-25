//! The renderer's frames of the client's cache, held to Java `WorldRenderer`'s: the frames below, drawn by the Java
//! from the same cache, give the same pixels, which the fingerprint holds.

use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::world_renderer::WorldRenderer;

fn cache() -> String {
    format!("{}/../../clients/openrsc/Client_Base/Cache", env!("CARGO_MANIFEST_DIR"))
}

fn push(out: &mut Vec<u8>, img: &IntImage) {
    for y in 0..img.height {
        for x in 0..img.width {
            out.extend_from_slice(&img.get_rgb(x, y).to_be_bytes());
        }
    }
}

/// Lumbridge from three perspective cameras, then top-down orthographic, then with a tree placed: each frame's
/// pixels as `getRGB` reads them, big-endian.
#[test]
fn frames_are_the_javas() {
    let mut r = WorldRenderer::new(&cache(), 512, 512);
    r.load_models();
    r.load_region(51 * 48 + 23, 50 * 48 + 23, 0);
    let mut out = Vec::new();
    let cams =
        [[6144, 6144, 180, 768, 0, 0, 4000], [5000, 7000, 300, 640, 128, 0, 2500], [6500, 5500, 0, 512, 900, 0, 1800]];
    for c in cams {
        push(&mut out, &r.render(c[0], c[1], c[2], c[3], c[4], c[5], c[6]));
    }
    r.set_orthographic(512);
    push(&mut out, &r.render_argb(6144, 6144, 0, 768, 0, 0, 4000));
    r.place_object_client(1, 40, 40, 0).expect("a tree");
    push(&mut out, &r.render_argb(40 * 128, 40 * 128, 0, 768, 0, 0, 4000));
    assert_eq!(out.len(), 5 * 512 * 512 * 4);
    assert_eq!(fastrsc_world::io::gzip::crc32(&out), 0x011b_398c);
}
