//! `DrawnRect`: a rectangle of a surface's pixels, `x0` to `x1` and `y0` to `y1`, ends exclusive, that holds every pixel
//! of the draws [`DrawnRect::add`] is given: the bakers that draw on a cleared surface clear and read only this much.

use fastrsc_client_render::model::Sprite;

pub struct DrawnRect {
    pub surface_width: i32,
    pub surface_height: i32,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl DrawnRect {
    pub fn new(surface_width: i32, surface_height: i32) -> DrawnRect {
        DrawnRect { surface_width, surface_height, x0: surface_width, y0: surface_height, x1: 0, y1: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    /// `add` (DrawnRect.java:33): the pixels `GraphicsController.drawSpriteClipping(e, x, y, width, height, …,
    /// mirrorX, 0, …)` writes, by its own sums, a pixel more on each side, within the surface.
    pub fn add(&mut self, e: &Sprite, mut x: i32, mut y: i32, mut width: i32, mut height: i32, mirror_x: bool) {
        if width <= 0 || height <= 0 {
            return;
        }
        if e.requires_shift {
            let frame_w = e.something1;
            let frame_h = e.something2;
            if frame_w == 0 || frame_h == 0 {
                return;
            }
            let scale_x = (frame_w << 16) / width;
            let scale_y = (frame_h << 16) / height;
            if scale_x == 0 || scale_y == 0 {
                // The draw's own division by a zero scale ends it before it writes a pixel.
                return;
            }
            let mut shift_x = e.x_shift;
            if mirror_x {
                shift_x = frame_w - e.width - shift_x;
            }
            let shift_y = e.y_shift;
            let mut src_start_x = 0;
            let mut src_start_y = 0;
            x += (frame_w + shift_x * width - 1) / frame_w;
            if shift_x * width % frame_w != 0 {
                src_start_x = ((frame_w - width * shift_x % frame_w) << 16) / width;
            }
            y += (shift_y * height + frame_h - 1) / frame_h;
            if shift_y * height % frame_h != 0 {
                src_start_y = ((frame_h - height * shift_y % frame_h) << 16) / height;
            }
            width = (scale_x + ((e.width << 16) - (src_start_x + 1))) / scale_x;
            height = ((e.height << 16) - src_start_y - (1 - scale_y)) / scale_y;
        }
        self.x0 = 0.max(self.x0.min(x - 1));
        self.y0 = 0.max(self.y0.min(y - 1));
        self.x1 = self.surface_width.min(self.x1.max(x + width + 1));
        self.y1 = self.surface_height.min(self.y1.max(y + height + 1));
    }

    /// `fill`: the rectangle's pixels of `px`, a surface's, set to `value`.
    pub fn fill(&self, px: &mut [i32], value: i32) {
        for y in self.y0..self.y1 {
            let row = (y * self.surface_width) as usize;
            px[row + self.x0 as usize..row + self.x1 as usize].fill(value);
        }
    }
}
