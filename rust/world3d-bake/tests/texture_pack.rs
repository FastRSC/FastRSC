//! The texture array's image as the 3D viewer reads it: texture i the square at row i, the largest one's size.

use fastrsc_client_render::image::IntImage;
use fastrsc_world3d_bake::texture_pack;

fn checker(side: usize, a: u32, b: u32) -> IntImage {
    let mut img = IntImage::new(side, side, true);
    for y in 0..side {
        for x in 0..side {
            img.set_rgb(x, y, if (x + y) & 1 == 0 { a } else { b });
        }
    }
    img
}

#[test]
fn stacks_textures_as_layers_and_scales_the_small_ones_by_repeating_texels() {
    let textures = [checker(4, 0xFFFF0000, 0x00000000), checker(8, 0xFF00FF00, 0xFF0000FF)];
    let (sheet, side) = texture_pack::sheet(&textures);
    assert_eq!(8, side);
    assert_eq!(8, sheet.width);
    assert_eq!(16, sheet.height);
    // Layer 0, texel (1, 0) of the 4px texture, covers pixels 2-3 of row 0-1.
    assert_eq!(0x00000000, sheet.get_rgb(2, 1) & 0xFF000000);
    assert_eq!(0xFFFF0000, sheet.get_rgb(0, 1));
    // Layer 1 as it was.
    assert_eq!(0xFF00FF00, sheet.get_rgb(0, 8));
    assert_eq!(0xFF0000FF, sheet.get_rgb(1, 8));
}
