//! `orsc.graphics.two.GraphicsController`: the client's 2D surface, its pixels, its sprites and what draws them.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use fastrsc_world::io::zip::ZipFile;

use crate::defs::{AnimationDef, Config, ItemDef};
use crate::model::{Sprite, SpriteRef};
use crate::two::fonts;
use crate::two::sprite_archive::{self, Entry};

/// Paints a scene's sprite in place of the surface's own table: `HeadlessSurface.EntityPainter`, the arguments of
/// `GraphicsController.drawEntity`.
pub trait EntityPainter {
    fn draw_entity(
        &mut self,
        surface: &mut GraphicsController,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        overlay_movement: i32,
        skew: i32,
    );
}

/// `GraphicsController`, with `HeadlessSurface`'s painter.
pub struct GraphicsController {
    pub config: Config,
    pub interlace: bool,
    pub height2: i32,
    pub pixel_data: Vec<i32>,
    pub width2: i32,
    pub(crate) clip_top: i32,
    pub(crate) clip_left: i32,
    pub(crate) clip_right: i32,
    pub(crate) clip_bottom: i32,
    /// The authentic sprite table, by id: only without the custom pack.
    pub sprites: Vec<Option<SpriteRef>>,
    /// The custom pack's entries, by subspace and id, once `fill_sprite_tree` has read it.
    pub sprite_tree: HashMap<String, HashMap<String, Rc<Entry>>>,
    sprite_archive: Option<ZipFile>,
    painter: Option<Box<dyn EntityPainter>>,
}

impl GraphicsController {
    /// `new HeadlessSurface(config, width, height, spriteCount)`.
    pub fn new(config: Config, var1: i32, var2: i32, var3: i32) -> GraphicsController {
        let (sprite_archive, sprites) = if config.s_want_custom_sprites {
            (None, Vec::new())
        } else {
            let path = Path::new(&config.cache_dir).join("video").join("Authentic_Sprites.orsc");
            let archive = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|b| ZipFile::open(b).map_err(|e| e.to_string()))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (Some(archive), vec![None; var3 as usize])
        };
        GraphicsController {
            sprites,
            sprite_tree: HashMap::new(),
            sprite_archive,
            config,
            interlace: false,
            height2: var2,
            pixel_data: vec![0; (var1 * var2) as usize],
            width2: var1,
            clip_top: 0,
            clip_left: 0,
            clip_right: var1,
            clip_bottom: var2,
            painter: None,
        }
    }

    /// `HeadlessSurface.setEntityPainter`.
    pub fn set_entity_painter(&mut self, painter: Option<Box<dyn EntityPainter>>) {
        self.painter = painter;
    }

    /// `HeadlessSurface.drawEntity`: the painter's, as every renderer here sets one.
    pub fn draw_entity(&mut self, index: i32, x: i32, y: i32, width: i32, height: i32, var1: i32, var8: i32) {
        let mut painter = self.painter.take().expect("a renderer's surface has an entity painter");
        painter.draw_entity(self, index, x, y, width, height, var1, var8);
        self.painter = Some(painter);
    }

    /// `GraphicsController.a` (GraphicsController.java:64): a scanline of a gradient blended half and half over the
    /// pixels, reading the next pixel as it writes the current one, as the client's `dest[i++] = f(dest[i])` does.
    pub(crate) fn a(
        mut var0: i32,
        var1: &[i32],
        var2: i32,
        var3: &mut [i32],
        mut var4: i32,
        mut var5: i32,
        mut var6: i32,
        var7: i32,
    ) {
        if var2 < 0 {
            var4 = var1[((65447 & var0) >> 8) as usize];
            var5 <<= 2;
            var0 += var5;
            let mut var8: i32 = var2 / 16;
            let mut var9: i32;
            var9 = var8;
            while var9 < 0 {
                let t1 = var6 as usize;
                var6 += 1;
                var3[t1] = var4 + (0x7F7F7F & (var3[var6 as usize] >> 1));
                let t2 = var6 as usize;
                var6 += 1;
                var3[t2] = var4 + (0x7F7F7F & (var3[var6 as usize] >> 1));
                let t3 = var6 as usize;
                var6 += 1;
                var3[t3] = var4 + ((var3[var6 as usize] & 0xFEFEFF) >> 1);
                let t4 = var6 as usize;
                var6 += 1;
                var3[t4] = var4 + ((0xFEFEFF & var3[var6 as usize]) >> 1);
                var4 = var1[(255 & (var0 >> 8)) as usize];
                var0 += var5;
                let t5 = var6 as usize;
                var6 += 1;
                var3[t5] = ((var3[var6 as usize] >> 1) & 0x7F7F7F) + var4;
                let t6 = var6 as usize;
                var6 += 1;
                var3[t6] = ((var3[var6 as usize] >> 1) & 0x7F7F7F) + var4;
                let t7 = var6 as usize;
                var6 += 1;
                var3[t7] = ((0xFEFEFF & var3[var6 as usize]) >> 1) + var4;
                let t8 = var6 as usize;
                var6 += 1;
                var3[t8] = ((var3[var6 as usize] >> 1) & 0x7F7F7F) + var4;
                var4 = var1[((var0 >> 8) & 255) as usize];
                let t9 = var6 as usize;
                var6 += 1;
                var3[t9] = ((var3[var6 as usize] & 0xFEFEFE) >> 1) + var4;
                var0 += var5;
                let t10 = var6 as usize;
                var6 += 1;
                var3[t10] = ((0xFEFEFF & var3[var6 as usize]) >> 1) + var4;
                let t11 = var6 as usize;
                var6 += 1;
                var3[t11] = var4 + ((var3[var6 as usize] >> 1) & 0x7F7F7F);
                let t12 = var6 as usize;
                var6 += 1;
                var3[t12] = var4 + (0x7F7F7F & (var3[var6 as usize] >> 1));
                var4 = var1[((65302 & var0) >> 8) as usize];
                var0 += var5;
                let t13 = var6 as usize;
                var6 += 1;
                var3[t13] = ((var3[var6 as usize] & 0xFEFEFF) >> 1) + var4;
                let t14 = var6 as usize;
                var6 += 1;
                var3[t14] = var4 + ((var3[var6 as usize] >> 1) & 0x7F7F7F);
                let t15 = var6 as usize;
                var6 += 1;
                var3[t15] = var4 + ((var3[var6 as usize] & 0xFEFEFF) >> 1);
                let t16 = var6 as usize;
                var6 += 1;
                var3[t16] = var4 + ((0xFEFEFF & var3[var6 as usize]) >> 1);
                var4 = var1[((var0 >> 8) & 255) as usize];
                var0 += var5;
                var9 += 1;
            }
            var8 = -(var2 % 16);
            var9 = var7;
            while var8 > var9 {
                let t17 = var6 as usize;
                var6 += 1;
                var3[t17] = ((var3[var6 as usize] >> 1) & 0x7F7F7F) + var4;
                if (3 & var9) == 3 {
                    var4 = var1[((var0 & 65336) >> 8) as usize];
                    var0 += var5;
                    var0 += var5;
                }
                var9 += 1;
            }
        }
    }

    /// `blackScreen`: every pixel black, or every other row's when interlaced.
    pub fn black_screen(&mut self, var1: bool) {
        let var2 = self.height2 * self.width2;
        if var1 == !self.interlace {
            for i in 0..var2 {
                self.pixel_data[i as usize] = 0;
            }
        } else {
            let mut head = 0usize;
            let mut i = -self.height2;
            while i < 0 {
                for _ in -self.width2..0 {
                    self.pixel_data[head] = 0;
                    head += 1;
                }
                head += self.width2 as usize;
                i += 2;
            }
        }
    }

    pub fn draw_line_horiz(&mut self, mut x: i32, y: i32, mut width: i32, color: i32) {
        if self.clip_top <= y && y < self.clip_bottom {
            if self.clip_left > x {
                width -= self.clip_left - x;
                x = self.clip_left;
            }
            if x + width > self.clip_right {
                width = self.clip_right - x;
            }
            if width > 0 {
                let offset = x + self.width2 * y;
                for xi in 0..width {
                    self.pixel_data[(offset + xi) as usize] = color;
                }
            }
        }
    }

    pub fn draw_line_vert(&mut self, x: i32, mut y: i32, color: i32, mut height: i32) {
        if self.clip_left <= x && x < self.clip_right {
            if y < self.clip_top {
                height -= self.clip_top - y;
                y = self.clip_top;
            }
            if y + height > self.clip_bottom {
                height = self.clip_bottom - y;
            }
            if height > 0 {
                let px_offset = x + self.width2 * y;
                for i in 0..height {
                    self.pixel_data[(px_offset + self.width2 * i) as usize] = color;
                }
            }
        }
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, val: i32) {
        if self.clip_left <= x && self.clip_top <= y && self.clip_right > x && self.clip_bottom > y {
            self.pixel_data[(x + self.width2 * y) as usize] = val;
        }
    }

    /// `spriteSelectCustomLoc`: the custom pack's `category:name` sprite, its first frame.
    pub fn sprite_select_custom_loc(&self, sprite_location: &str) -> Option<SpriteRef> {
        let location: Vec<&str> = sprite_location.split(':').collect();
        if location.len() < 2 {
            return None;
        }
        let frames = &self.sprite_tree.get(location[0])?.get(location[1])?.frames;
        frames.first()?.clone()
    }

    /// `spriteSelectCustomItem`: an item's custom sprite.
    pub fn sprite_select_custom_item(&self, item: &ItemDef) -> Option<SpriteRef> {
        self.sprite_select_custom_loc(item.sprite_location.as_deref()?)
    }

    /// `spriteSelectCustom`: frame `offset` of an animation's custom sprites.
    pub fn sprite_select_custom(&self, animation: &AnimationDef, offset: i32) -> Option<SpriteRef> {
        let frames = &self.sprite_tree.get(animation.category.as_deref()?)?.get(animation.name.as_deref()?)?.frames;
        if offset < 0 || offset >= frames.len() as i32 {
            return None;
        }
        frames[offset as usize].clone()
    }

    /// `fillSpriteTree`: reads the custom pack into the tree; false without one.
    pub fn fill_sprite_tree(&mut self) -> bool {
        let path = Path::new(&self.config.cache_dir).join("video").join("Custom_Sprites.osar");
        let Ok(bytes) = std::fs::read(&path) else { return false };
        let subspaces = sprite_archive::unpack_archive(&bytes).expect("a readable Custom_Sprites.osar");
        for subspace in subspaces {
            let mut entries = HashMap::new();
            for entry in subspace.entries {
                entries.insert(entry.id.clone(), entry);
            }
            self.sprite_tree.insert(subspace.name, entries);
        }
        true
    }

    /// `loadSprite`: sprite `id` from the authentic archive, the checkerboard for one it lacks.
    pub fn load_sprite(&mut self, id: i32, _package_name: &str) -> bool {
        let archive = self.sprite_archive.as_ref().expect("the authentic sprite archive");
        let sprite = match archive.read(&id.to_string(), usize::MAX) {
            Ok(None) => Sprite::unknown(48, 32),
            Ok(Some(data)) => match Sprite::unpack(&data) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    return false;
                }
            },
            Err(e) => {
                eprintln!("{e}");
                return false;
            }
        };
        self.sprites[id as usize] = Some(Rc::new(std::cell::RefCell::new(sprite)));
        true
    }

    fn plot_scale_black_mask(
        &mut self,
        src: &[i32],
        height_step: i32,
        scale_x: i32,
        _dummy1: i32,
        mut src_start_y: i32,
        _dummy2: i32,
        scale_y: i32,
        dest_height: i32,
        mut src_start_x: i32,
        dest_row_stride: i32,
        dest_width: i32,
        src_width: i32,
        mut dest_head: i32,
    ) {
        let first_column: i32 = src_start_x;
        let mut i: i32 = -dest_height;
        while i < 0 {
            let src_row_head: i32 = (src_start_y >> 16) * src_width;
            src_start_y += scale_y;
            let mut j: i32 = -dest_width;
            while j < 0 {
                let color: i32 = src[((src_start_x >> 16) + src_row_head) as usize];
                src_start_x += scale_x;
                if color != 0 {
                    let t1 = dest_head as usize;
                    dest_head += 1;
                    self.pixel_data[t1] = color;
                } else {
                    dest_head += 1;
                }
                j += 1;
            }
            dest_head += dest_row_stride;
            src_start_x = first_column;
            i += height_step;
        }
    }

    fn plot_trans_scale_with_2_masks(
        &mut self,
        src: &[i32],
        dest_column_count: i32,
        dest_column_skew_per_row: i32,
        mut dest_first_column: i32,
        dummy1: i32,
        mut sprite_pixel: i32,
        mask2: i32,
        scale_y: i32,
        scale_x: i32,
        mut src_start_x: i32,
        mut skip_every_other: i32,
        mut src_start_y: i32,
        src_width: i32,
        mask1: i32,
        dest_height: i32,
        mut dest_row_head: i32,
        colour_transform: i32,
        mut blue_mask: i32,
    ) {
        let mask1_r: i32 = (mask1 >> 16) & 0xFF;
        let mask1_g: i32 = (mask1 >> 8) & 0xFF;
        let mask1_b: i32 = mask1 & 0xFF;
        let mask2_r: i32 = (mask2 >> 16) & 0xFF;
        let mask2_g: i32 = (mask2 >> 8) & 0xFF;
        let mask2_b: i32 = mask2 & 0xFF;
        if dummy1 != 1603920392 {
            self.clip_bottom = 29;
        }
        if blue_mask == 0 {
            blue_mask = 0xFFFFFF;
        }
        let var27: i32 = src_start_x;
        let mut var28: i32 = -dest_height;
        while var28 < 0 {
            let var29: i32 = (src_start_y >> 16) * src_width;
            let mut var30: i32 = dest_first_column >> 16;
            let mut var31: i32 = dest_column_count;
            let mut var32: i32;
            if self.clip_left > var30 {
                var32 = self.clip_left - var30;
                var31 = dest_column_count - var32;
                src_start_x += var32 * scale_x;
                var30 = self.clip_left;
            }
            if self.clip_right <= (var30 + var31) {
                var32 = (var30 - self.clip_right) + var31;
                var31 -= var32;
            }
            skip_every_other = 1 - skip_every_other;
            if skip_every_other != 0 {
                var32 = var30;
                while (var30 + var31) > var32 {
                    sprite_pixel = src[(var29 + (src_start_x >> 16)) as usize];
                    if sprite_pixel != 0 {
                        let mut sprite_pixel_r: i32 = (sprite_pixel >> 16) & 0xFF;
                        let mut sprite_pixel_g: i32 = (sprite_pixel >> 8) & 0xFF;
                        let mut sprite_pixel_b: i32 = sprite_pixel & 0xFF;
                        if (sprite_pixel_r == sprite_pixel_g) && (sprite_pixel_g == sprite_pixel_b) {
                            sprite_pixel_r = (sprite_pixel_r * mask1_r) >> 8;
                            sprite_pixel_g = (sprite_pixel_g * mask1_g) >> 8;
                            sprite_pixel_b = (sprite_pixel_b * mask1_b) >> 8;
                        } else if (sprite_pixel_r == 255) && (sprite_pixel_g == sprite_pixel_b) {
                            sprite_pixel_r = (sprite_pixel_r * mask2_r) >> 8;
                            sprite_pixel_g = (sprite_pixel_g * mask2_g) >> 8;
                            sprite_pixel_b = (sprite_pixel_b * mask2_b) >> 8;
                        } else if (blue_mask != 0xFFFFFF)
                            && (sprite_pixel_r == sprite_pixel_g)
                            && (sprite_pixel_b != sprite_pixel_g)
                        {
                            let blue_mask_r: i32 = (blue_mask >> 16) & 0xFF;
                            let blue_mask_g: i32 = (blue_mask >> 8) & 0xFF;
                            let blue_mask_b: i32 = blue_mask & 0xFF;
                            let shifter: i32 = sprite_pixel_r * sprite_pixel_b;
                            sprite_pixel_r = (blue_mask_r * shifter) >> 16;
                            sprite_pixel_g = (blue_mask_g * shifter) >> 16;
                            sprite_pixel_b = (blue_mask_b * shifter) >> 16;
                        }
                        let opacity: i32 = (colour_transform >> 24) & 0xFF;
                        let inverse_opacity: i32 = 0xFF - opacity;
                        let transform_r: i32 = (colour_transform >> 16) & 0xFF;
                        let transform_g: i32 = (colour_transform >> 8) & 0xFF;
                        let transform_b: i32 = colour_transform & 0xFF;
                        let sprite_r: i32 = ((sprite_pixel_r * transform_r) >> 8) * opacity;
                        let sprite_g: i32 = ((sprite_pixel_g * transform_g) >> 8) * opacity;
                        let sprite_b: i32 = ((sprite_pixel_b * transform_b) >> 8) * opacity;
                        let canvas_r: i32 =
                            ((self.pixel_data[(var32 + dest_row_head) as usize] >> 16) & 0xff) * inverse_opacity;
                        let canvas_g: i32 =
                            ((self.pixel_data[(var32 + dest_row_head) as usize] >> 8) & 0xff) * inverse_opacity;
                        let canvas_b: i32 =
                            (self.pixel_data[(var32 + dest_row_head) as usize] & 0xff) * inverse_opacity;
                        let final_colour: i32 = (((sprite_r + canvas_r) >> 8) << 16)
                            + (((sprite_g + canvas_g) >> 8) << 8)
                            + ((sprite_b + canvas_b) >> 8);
                        self.pixel_data[(var32 + dest_row_head) as usize] = final_colour;
                    }
                    src_start_x += scale_x;
                    var32 += 1;
                }
            }
            src_start_y += scale_y;
            src_start_x = var27;
            dest_row_head += self.width2;
            dest_first_column += dest_column_skew_per_row;
            var28 += 1;
        }
    }

    pub fn draw_sprite_scaled(
        &mut self,
        sprite: &Sprite,
        mut x: i32,
        mut y: i32,
        mut dest_width: i32,
        mut dest_height: i32,
        _var5: i32,
    ) {
        let sprite_width: i32 = sprite.width;
        let sprite_height: i32 = sprite.height;
        let mut src_start_x: i32 = 0;
        let mut src_start_y: i32 = 0;
        let mut scale_x: i32 = (sprite_width << 16) / dest_width;
        let mut scale_y: i32 = (sprite_height << 16) / dest_height;
        let mut dest_head: i32;
        let mut dest_row_stride: i32;
        if sprite.requires_shift {
            dest_head = sprite.something1;
            dest_row_stride = sprite.something2;
            if (dest_head == 0) || (dest_row_stride == 0) {
                return;
            }
            if ((sprite.y_shift * dest_height) % dest_row_stride) != 0 {
                src_start_y =
                    ((dest_row_stride - (dest_height * sprite.y_shift) % dest_row_stride) << 16) / dest_height;
            }
            scale_x = (dest_head << 16) / dest_width;
            if ((sprite.x_shift * dest_width) % dest_head) != 0 {
                src_start_x = ((dest_head - (sprite.x_shift * dest_width) % dest_head) << 16) / dest_width;
            }
            x += ((dest_width * sprite.x_shift + dest_head) - 1) / dest_head;
            scale_y = (dest_row_stride << 16) / dest_height;
            y += ((dest_row_stride + dest_height * sprite.y_shift) - 1) / dest_row_stride;
            dest_height = ((sprite.height - (src_start_y >> 16)) * dest_height) / dest_row_stride;
            dest_width = (dest_width * (sprite.width - (src_start_x >> 16))) / dest_head;
        }
        dest_head = x + self.width2 * y;
        if y < self.clip_top {
            let lost: i32 = self.clip_top - y;
            src_start_y += scale_y * lost;
            dest_height -= lost;
            dest_head += self.width2 * lost;
            y = 0;
        }
        dest_row_stride = self.width2 - dest_width;
        if (y + dest_height) >= self.clip_bottom {
            dest_height -= (y - self.clip_bottom) + dest_height + 1;
        }
        if x < self.clip_left {
            let lost: i32 = self.clip_left - x;
            dest_width -= lost;
            dest_row_stride += lost;
            dest_head += lost;
            x = 0;
            src_start_x += scale_x * lost;
        }
        if self.clip_right <= (x + dest_width) {
            let lost: i32 = 1 + x + (dest_width - self.clip_right);
            dest_row_stride += lost;
            dest_width -= lost;
        }
        let mut height_step: i32 = 1;
        if self.interlace {
            if (y & 1) != 0 {
                dest_height -= 1;
                dest_head += self.width2;
            }
            dest_row_stride += self.width2;
            height_step = 2;
            scale_y += scale_y;
        }
        self.plot_scale_black_mask(
            &sprite.pixels,
            height_step,
            scale_x,
            0,
            src_start_y,
            78,
            scale_y,
            dest_height,
            src_start_x,
            dest_row_stride,
            dest_width,
            sprite_width,
            dest_head,
        );
    }

    pub fn draw_sprite_clipping(
        &mut self,
        sprite: Option<&Sprite>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color_mask: i32,
        color_mask2: i32,
        blue_mask: i32,
        mirror_x: bool,
        top_pixel_skew: i32,
        dummy: i32,
    ) {
        self.draw_sprite_clipping_transformed(
            sprite,
            x,
            y,
            width,
            height,
            color_mask,
            color_mask2,
            blue_mask,
            mirror_x,
            top_pixel_skew,
            dummy,
            0xFFFFFFFFu32 as i32,
        );
    }

    pub fn draw_sprite_clipping_transformed(
        &mut self,
        e: Option<&Sprite>,
        mut x: i32,
        mut y: i32,
        mut width: i32,
        mut height: i32,
        mut color_mask: i32,
        mut color_mask2: i32,
        blue_mask: i32,
        mirror_x: bool,
        top_pixel_skew: i32,
        dummy: i32,
        colour_transform: i32,
    ) {
        if color_mask2 == 0 {
            color_mask2 = 0xFFFFFF;
        }
        if color_mask == 0 {
            color_mask = 0xFFFFFF;
        }
        let unknown;
        let e = match e {
            Some(e) => e,
            None => {
                unknown = Sprite::unknown(width, height);
                &unknown
            }
        };
        let sprite_width: i32 = e.width;
        let sprite_height: i32 = e.height;
        let mut src_start_x: i32 = 0;
        let mut src_start_y: i32 = 0;
        let mut dest_first_column: i32 = top_pixel_skew << 16;
        let mut scale_x: i32 = (sprite_width << 16) / width;
        let mut scale_y: i32 = (sprite_height << 16) / height;
        let dest_column_skew_per_row: i32 = -(top_pixel_skew << 16) / height;
        let mut dest_row_head: i32;
        let mut skip_every_other: i32;
        if e.requires_shift {
            dest_row_head = e.something1;
            skip_every_other = e.something2;
            if (dest_row_head == 0) || (skip_every_other == 0) {
                return;
            }
            scale_x = (dest_row_head << 16) / width;
            scale_y = (skip_every_other << 16) / height;
            let mut var21: i32 = e.x_shift;
            if mirror_x {
                var21 = (dest_row_head - e.width) - var21;
            }
            let var22: i32 = e.y_shift;
            x += ((dest_row_head + var21 * width) - 1) / dest_row_head;
            let var23: i32 = ((var22 * height + skip_every_other) - 1) / skip_every_other;
            if ((var21 * width) % dest_row_head) != 0 {
                src_start_x = ((dest_row_head - (width * var21) % dest_row_head) << 16) / width;
            }
            y += var23;
            dest_first_column += var23 * dest_column_skew_per_row;
            if ((var22 * height) % skip_every_other) != 0 {
                src_start_y = ((skip_every_other - (height * var22) % skip_every_other) << 16) / height;
            }
            width = (scale_x + ((e.width << 16) - (src_start_x + 1))) / scale_x;
            height = (((e.height << 16) - src_start_y) - (1 - scale_y)) / scale_y;
        }
        dest_row_head = self.width2 * y;
        dest_first_column += x << 16;
        if y < self.clip_top {
            skip_every_other = self.clip_top - y;
            dest_first_column += dest_column_skew_per_row * skip_every_other;
            height -= skip_every_other;
            src_start_y += skip_every_other * scale_y;
            dest_row_head += self.width2 * skip_every_other;
            y = self.clip_top;
        }
        if (y + height) >= self.clip_bottom {
            height -= (1 + y + height) - self.clip_bottom;
        }
        skip_every_other = (dest_row_head / self.width2) & dummy;
        if !self.interlace {
            skip_every_other = 2;
        }
        if color_mask2 == 0xFFFFFF {
            {
                if mirror_x {
                    self.plot_tran_scale_with_mask(
                        dummy ^ 74,
                        &e.pixels,
                        scale_y,
                        0,
                        src_start_y,
                        (e.width << 16) - (src_start_x + 1),
                        width,
                        height,
                        dest_column_skew_per_row,
                        dest_row_head,
                        -scale_x,
                        dest_first_column,
                        sprite_width,
                        skip_every_other,
                        color_mask,
                        colour_transform,
                        blue_mask,
                    );
                } else {
                    self.plot_tran_scale_with_mask(
                        dummy + 89,
                        &e.pixels,
                        scale_y,
                        0,
                        src_start_y,
                        src_start_x,
                        width,
                        height,
                        dest_column_skew_per_row,
                        dest_row_head,
                        scale_x,
                        dest_first_column,
                        sprite_width,
                        skip_every_other,
                        color_mask,
                        colour_transform,
                        blue_mask,
                    );
                }
            }
        } else if mirror_x {
            self.plot_trans_scale_with_2_masks(
                &e.pixels,
                width,
                dest_column_skew_per_row,
                dest_first_column,
                dummy + 1603920391,
                0,
                color_mask2,
                scale_y,
                -scale_x,
                ((e.width << 16) - src_start_x) - 1,
                skip_every_other,
                src_start_y,
                sprite_width,
                color_mask,
                height,
                dest_row_head,
                colour_transform,
                blue_mask,
            );
        } else {
            self.plot_trans_scale_with_2_masks(
                &e.pixels,
                width,
                dest_column_skew_per_row,
                dest_first_column,
                1603920392,
                0,
                color_mask2,
                scale_y,
                scale_x,
                src_start_x,
                skip_every_other,
                src_start_y,
                sprite_width,
                color_mask,
                height,
                dest_row_head,
                colour_transform,
                blue_mask,
            );
        }
    }

    fn plot_tran_scale_with_mask(
        &mut self,
        _dummy2: i32,
        src: &[i32],
        scale_y: i32,
        _dummy1: i32,
        mut src_start_y: i32,
        mut src_start_x: i32,
        dest_column_count: i32,
        dest_height: i32,
        dest_column_skew_per_row: i32,
        mut dest_row_head: i32,
        scale_x: i32,
        mut dest_first_column: i32,
        src_width: i32,
        mut skip_every_other: i32,
        sprite_pixel: i32,
        colour_transform: i32,
        mut blue_mask: i32,
    ) {
        let sprite_pixel_r: i32 = (sprite_pixel >> 16) & 0xFF;
        let sprite_pixel_g: i32 = (sprite_pixel >> 8) & 0xFF;
        let sprite_pixel_b: i32 = sprite_pixel & 0xFF;
        if blue_mask == 0 {
            blue_mask = 0xFFFFFF;
        }
        let first_column: i32 = src_start_x;
        let mut i: i32 = -dest_height;
        while i < 0 {
            let src_row_head: i32 = (src_start_y >> 16) * src_width;
            let mut du_first_column: i32 = dest_first_column >> 16;
            let mut du_column_count: i32 = dest_column_count;
            if du_first_column < self.clip_left {
                let lost: i32 = self.clip_left - du_first_column;
                du_first_column = self.clip_left;
                du_column_count = dest_column_count - lost;
                src_start_x += scale_x * lost;
            }
            skip_every_other = 1 - skip_every_other;
            if (du_first_column + du_column_count) >= self.clip_right {
                let lost: i32 = (du_column_count + du_first_column) - self.clip_right;
                du_column_count -= lost;
            }
            if skip_every_other != 0 {
                let mut j: i32 = du_first_column;
                while j < (du_column_count + du_first_column) {
                    let new_color: i32 = src[(src_row_head + (src_start_x >> 16)) as usize];
                    if new_color != 0 {
                        let opacity: i32 = (colour_transform >> 24) & 0xFF;
                        let inverse_opacity: i32 = 256 - opacity;
                        let transform_r: i32 = (colour_transform >> 16) & 0xFF;
                        let transform_g: i32 = (colour_transform >> 8) & 0xFF;
                        let transform_b: i32 = colour_transform & 0xFF;
                        let mut new_r: i32 = (new_color >> 16) & 0xFF;
                        let mut new_g: i32 = (new_color >> 8) & 0xFF;
                        let mut new_b: i32 = new_color & 0xFF;
                        if (new_r == new_g) && (new_g == new_b) {
                            new_r = (sprite_pixel_r * new_r) >> 8;
                            new_g = (sprite_pixel_g * new_g) >> 8;
                            new_b = (sprite_pixel_b * new_b) >> 8;
                        } else if (blue_mask != 0xFFFFFF) && (new_r == new_g) && (new_b != new_r) {
                            let blue_mask_r: i32 = (blue_mask >> 16) & 0xFF;
                            let blue_mask_g: i32 = (blue_mask >> 8) & 0xFF;
                            let blue_mask_b: i32 = blue_mask & 0xFF;
                            let shifter: i32 = new_r * new_b;
                            new_r = (blue_mask_r * shifter) >> 16;
                            new_g = (blue_mask_g * shifter) >> 16;
                            new_b = (blue_mask_b * shifter) >> 16;
                        }
                        let sprite_r: i32 = ((new_r * transform_r) >> 8) * opacity;
                        let sprite_g: i32 = ((new_g * transform_g) >> 8) * opacity;
                        let sprite_b: i32 = ((new_b * transform_b) >> 8) * opacity;
                        let canvas_r: i32 =
                            ((self.pixel_data[(dest_row_head + j) as usize] >> 16) & 0xff) * inverse_opacity;
                        let canvas_g: i32 =
                            ((self.pixel_data[(dest_row_head + j) as usize] >> 8) & 0xff) * inverse_opacity;
                        let canvas_b: i32 = (self.pixel_data[(dest_row_head + j) as usize] & 0xff) * inverse_opacity;
                        let final_colour: i32 = (((sprite_r + canvas_r) >> 8) << 16)
                            + (((sprite_g + canvas_g) >> 8) << 8)
                            + ((sprite_b + canvas_b) >> 8);
                        self.pixel_data[(dest_row_head + j) as usize] = final_colour;
                    }
                    src_start_x += scale_x;
                    j += 1;
                }
            }
            src_start_y += scale_y;
            src_start_x = first_column;
            dest_first_column += dest_column_skew_per_row;
            dest_row_head += self.width2;
            i += 1;
        }
    }
}

/// The UTF-16 code unit `units[i]`, as Java's `str.charAt(i)`.
fn ch(units: &[u16], i: usize) -> u16 {
    units[i]
}

/// `Fonts.fontData[font]`: the fonts are read when a renderer is made.
fn font_bytes(font: i32) -> &'static [u8] {
    fonts::font_data(font as usize).expect("the client's fonts are read")
}

/// `fontData[at]` as Java's signed byte.
fn fb(data: &[u8], at: i32) -> i32 {
    i32::from(data[at as usize] as i8)
}

/// `Fonts.inputFilterCharFontAddr[c]`, a code unit past the table taken as a space.
fn addr(c: u16) -> i32 {
    let c = if c as usize >= 256 { b' ' as u16 } else { c };
    fonts::char_font_addr(u32::from(c))
}

impl GraphicsController {
    /// `fontHeight` (GraphicsController.java:1089).
    pub fn font_height(&self, font: i32) -> i32 {
        match font {
            0 => 12,
            1 | 2 => 14,
            3 | 4 => 15,
            5 => 19,
            6 => 24,
            7 => 29,
            _ => fb(font_bytes(font), 8) - 1,
        }
    }

    /// `stringWidth` (GraphicsController.java:1103): colour and position codes left out.
    pub fn string_width(&self, font: i32, str: &str) -> i32 {
        let s: Vec<u16> = str.encode_utf16().collect();
        self.string_width_units(font, &s)
    }

    fn string_width_units(&self, font: i32, s: &[u16]) -> i32 {
        let data = font_bytes(font);
        let mut width = 0;
        let mut i = 0;
        while i < s.len() {
            if ch(s, i) == u16::from(b'@') && 4 + i < s.len() && ch(s, i + 4) == u16::from(b'@') {
                i += 4;
            } else if ch(s, i) == u16::from(b'~') && i + 4 < s.len() && ch(s, i + 4) == u16::from(b'~') {
                i += 4;
            } else {
                width += fb(data, addr(ch(s, i)) + 7);
            }
            i += 1;
        }
        width
    }

    /// `drawWrappedCenteredString` (GraphicsController.java:1127): centred on `x`, broken at a space into lines no
    /// wider than `wrap_width`, each a line lower; `fixed_colours` carries a colour code across a break.
    pub fn draw_wrapped_centered_string(
        &mut self,
        str: &str,
        x: i32,
        mut y: i32,
        wrap_width: i32,
        font: i32,
        color: i32,
        fixed_colours: bool,
    ) {
        let s: Vec<u16> = str.encode_utf16().collect();
        let data = font_bytes(font);
        let mut width = 0;
        let mut last_line_term = 0usize;
        let mut last_break = 0usize;
        let mut i = 0usize;
        while s.len() > i {
            if ch(&s, i) == u16::from(b'@') && 4 + i < s.len() && ch(&s, i + 4) == u16::from(b'@') {
                i += 4;
            } else if ch(&s, i) == u16::from(b'~') && s.len() > 4 + i && ch(&s, 4 + i) == u16::from(b'~') {
                i += 4;
            } else {
                width += fb(data, 7 + addr(ch(&s, i)));
            }
            if ch(&s, i) == u16::from(b' ') {
                last_break = i;
            }
            if width > wrap_width {
                let mut line_ends_at = last_break;
                if last_break <= last_line_term {
                    last_break = i;
                    line_ends_at = i;
                }
                let mut line = carried(&s, last_line_term, fixed_colours);
                line.extend_from_slice(&s[last_line_term..line_ends_at]);
                self.draw_colored_string_centered_units(x, &line, color, font, y);
                last_line_term = 1 + last_break;
                i = last_line_term;
                y += self.font_height(font);
                width = 0;
            }
            i += 1;
        }
        if width > 0 {
            let mut line = carried(&s, last_line_term, fixed_colours);
            line.extend_from_slice(&s[last_line_term..]);
            self.draw_colored_string_centered_units(x, &line, color, font, y);
        }
    }

    /// `drawColoredStringCentered` (GraphicsController.java:1180).
    pub fn draw_colored_string_centered(&mut self, x: i32, str: &str, color: i32, font: i32, y: i32) {
        let s: Vec<u16> = str.encode_utf16().collect();
        self.draw_colored_string_centered_units(x, &s, color, font, y);
    }

    fn draw_colored_string_centered_units(&mut self, x: i32, s: &[u16], color: i32, font: i32, y: i32) {
        let width = self.string_width_units(font, s);
        self.draw_colored_string_units(x - width / 2, y, s, font, color);
    }

    /// `drawColoredString` (GraphicsController.java:1185): from `x`, its baseline `y`, read for colour and position
    /// codes.
    pub fn draw_colored_string(&mut self, x: i32, y: i32, str: &str, font: i32, color: i32) {
        let s: Vec<u16> = str.encode_utf16().collect();
        self.draw_colored_string_units(x, y, &s, font, color);
    }

    fn draw_colored_string_units(&mut self, mut x: i32, y: i32, s: &[u16], font: i32, mut color: i32) {
        let data = font_bytes(font);
        let digit = |c: u16| (u16::from(b'0')..=u16::from(b'9')).contains(&c);
        let number = |units: &[u16]| -> i32 { String::from_utf16_lossy(units).parse().expect("digits") };
        let mut i = 0usize;
        while s.len() > i {
            if ch(s, i) == u16::from(b'@') && i + 4 < s.len() && ch(s, i + 4) == u16::from(b'@') {
                color = code_colour(&String::from_utf16_lossy(&s[i + 1..i + 4]), color);
                i += 4;
            } else if ch(s, i) == u16::from(b'~') && 4 + i < s.len() && ch(s, 4 + i) == u16::from(b'~') {
                if digit(s[i + 1]) && digit(s[i + 2]) && digit(s[i + 3]) {
                    x = number(&s[i + 1..i + 4]);
                }
                i += 4;
            } else if ch(s, i) == u16::from(b'~') && i + 5 < s.len() && ch(s, i + 5) == u16::from(b'~') {
                let digits = &s[i + 1..i + 5];
                if digits.iter().all(|&c| digit(c)) {
                    x = number(digits);
                }
                i += 5;
            } else {
                let mut here = ch(s, i);
                if here == 160 {
                    here = u16::from(b' ');
                }
                let a = addr(here);
                // Every font is plain, not anti-aliased (Fonts.java:7).
                if color != 0 {
                    self.plot_character(data, 1 + x, 0, a, y);
                    self.plot_character(data, x, 0, a, y + 1);
                }
                self.plot_character(data, x, color, a, y);
                x += fb(data, a + 7);
            }
            i += 1;
        }
    }

    /// `plotCharacter` (GraphicsController.java:1271): one glyph, clipped; the fonts' anti-aliased form is never
    /// taken.
    fn plot_character(&mut self, data: &[u8], x: i32, color: i32, index_addr: i32, y: i32) {
        let mut width = fb(data, index_addr + 3);
        let mut height = fb(data, index_addr + 4);
        let mut left = x + fb(data, index_addr + 5);
        let mut top = y - fb(data, index_addr + 6);
        let mut data_addr = (fb(data, index_addr) << 14) + (fb(data, index_addr + 1) << 7) + fb(data, index_addr + 2);
        let mut start_pixel = left + top * self.width2;
        let mut row_stride = self.width2 - width;
        if top < self.clip_top {
            let lost = self.clip_top - top;
            data_addr += lost * width;
            start_pixel += self.width2 * lost;
            height -= lost;
            top = self.clip_top;
        }
        if top + height >= self.clip_bottom {
            height -= 1 + top + height - self.clip_bottom;
        }
        let mut src_stride = 0;
        if self.clip_left > left {
            let lost = self.clip_left - left;
            src_stride += lost;
            width -= lost;
            data_addr += lost;
            left = self.clip_left;
            row_stride += lost;
            start_pixel += lost;
        }
        if self.clip_right <= width + left {
            let lost = width + left - self.clip_right + 1;
            row_stride += lost;
            src_stride += lost;
            width -= lost;
        }
        if width > 0 && height > 0 {
            self.plot_letter(color, start_pixel, row_stride, height, width, data_addr, data, src_stride);
        }
    }

    /// `plotLetter` (GraphicsController.java:1316).
    fn plot_letter(
        &mut self,
        color: i32,
        mut dest_head: i32,
        row_stride: i32,
        height: i32,
        width: i32,
        mut src_head: i32,
        src: &[u8],
        src_stride: i32,
    ) {
        for _ in -height..0 {
            for _ in -width..0 {
                let lit = src[src_head as usize] != 0;
                src_head += 1;
                if lit {
                    self.pixel_data[dest_head as usize] = color;
                }
                dest_head += 1;
            }
            src_head += src_stride;
            dest_head += row_stride;
        }
    }

    /// `drawCircle` (GraphicsController.java:1357): a disc of `radius` round `x, y`, `color` blended over what is
    /// there at `alpha` of 256.
    pub fn draw_circle(&mut self, x: i32, y: i32, radius: i32, color: i32, alpha: i32) {
        let dest_alpha = 256 - alpha;
        let src_r = alpha * (255 & color >> 16);
        let src_b = (255 & color >> 8) * alpha;
        let src_g = alpha * (color & 255);
        let mut start_y = y - radius;
        if start_y < 0 {
            start_y = 0;
        }
        let mut end_y = y + radius;
        if self.height2 <= end_y {
            end_y = self.height2 - 1;
        }
        let mut y_step = 1;
        if self.interlace {
            if (1 & start_y) != 0 {
                start_y += 1;
            }
            y_step = 2;
        }
        let mut py = start_y;
        while end_y >= py {
            let dy = py - y;
            let horiz_half = f64::from(radius * radius - dy * dy).sqrt() as i32;
            let mut start_x = x - horiz_half;
            if start_x < 0 {
                start_x = 0;
            }
            let mut end_x = x + horiz_half;
            if self.width2 <= end_x {
                end_x = self.width2 - 1;
            }
            let row_start = (start_x + self.width2 * py) as usize;
            for i in row_start..=row_start + (end_x - start_x) as usize {
                let p = self.pixel_data[i];
                let dest_g = (p & 255) * dest_alpha;
                let dest_b = dest_alpha * ((0xFF00 & p) >> 8);
                let dest_r = dest_alpha * ((p & 0xFF0000) >> 16);
                self.pixel_data[i] =
                    ((dest_g + src_g) >> 8) + (((src_b + dest_b) >> 8) << 8) + (((src_r + dest_r) >> 8) << 16);
            }
            py += y_step;
        }
    }

    /// `drawBoxAlpha` (GraphicsController.java:1404): a box of `color` at `alpha` of 256 over what is drawn, clipped.
    pub fn draw_box_alpha(&mut self, mut x: i32, mut y: i32, mut width: i32, mut height: i32, color: i32, alpha: i32) {
        if y < self.clip_top {
            height -= self.clip_top - y;
            y = self.clip_top;
        }
        if self.clip_left > x {
            width -= self.clip_left - x;
            x = self.clip_left;
        }
        if self.clip_right < x + width {
            width = self.clip_right - x;
        }
        if self.clip_bottom < height + y {
            height = self.clip_bottom - y;
        }
        let mix_old = 256 - alpha;
        let n3 = alpha * (color >> 16 & 255);
        // The client's mask is the character U+FFC4.
        let n2 = ((color & 0xFFC4) >> 8) * alpha;
        let n1 = alpha * (color & 255);
        let line_stride = self.width2 - width;
        let mut pxi = x + self.width2 * y;
        for _ in 0..height {
            for _ in -width..0 {
                let p = self.pixel_data[pxi as usize];
                let o1 = mix_old * (p & 255);
                let o3 = mix_old * ((0xFF0000 & p) >> 16);
                let o2 = mix_old * ((0xFF00 & p) >> 8);
                self.pixel_data[pxi as usize] = ((o1 + n1) >> 8) + (((o2 + n2) >> 8) << 8) + (((n3 + o3) >> 8) << 16);
                pxi += 1;
            }
            pxi += line_stride;
        }
    }

    /// `drawSprite(sprite, x, y)` (GraphicsController.java:1440): at its own size, its black see-through, clipped.
    pub fn draw_sprite(&mut self, sprite: &Sprite, mut x: i32, mut y: i32) {
        if sprite.requires_shift {
            x += sprite.x_shift;
            y += sprite.y_shift;
        }
        let mut dest_head = y * self.width2 + x;
        let mut src_head = 0;
        let mut height = sprite.height;
        let mut width = sprite.width;
        let mut dest_stride = self.width2 - width;
        let mut src_stride = 0;
        if self.clip_top > y {
            let lost = self.clip_top - y;
            height -= lost;
            y = self.clip_top;
            dest_head += self.width2 * lost;
            src_head += lost * width;
        }
        if y + height >= self.clip_bottom {
            height -= 1 + (height + y - self.clip_bottom);
        }
        if x < self.clip_left {
            let lost = self.clip_left - x;
            src_head += lost;
            dest_stride += lost;
            width -= lost;
            src_stride += lost;
            x = self.clip_left;
            dest_head += lost;
        }
        if x + width >= self.clip_right {
            let lost = x + width - self.clip_right + 1;
            width -= lost;
            src_stride += lost;
            dest_stride += lost;
        }
        if width > 0 && height > 0 {
            for _ in -height..0 {
                for _ in -width..0 {
                    let c = sprite.pixels[src_head as usize];
                    src_head += 1;
                    if c != 0 {
                        self.pixel_data[dest_head as usize] = c;
                    }
                    dest_head += 1;
                }
                src_head += src_stride;
                dest_head += dest_stride;
            }
        }
    }

    /// `spriteClipping` (GraphicsController.java:1493): scaled to `width` by `height` at `x, y`, at `alpha` of 256
    /// over what is drawn, its black see-through, clipped. A row read past the sprite's pixels ends the draw, as the
    /// client's caught `ArrayIndexOutOfBoundsException` does; so does a write past the surface's.
    pub fn sprite_clipping(
        &mut self,
        sprite: &Sprite,
        mut height: i32,
        mut x: i32,
        mut width: i32,
        mut y: i32,
        alpha: i32,
    ) {
        let sprite_width = sprite.width;
        let sprite_height = sprite.height;
        let mut src_start_x = 0;
        let mut src_start_y = 0;
        let mut scale_x = (sprite_width << 16) / width;
        let mut scale_y = (sprite_height << 16) / height;
        if sprite.requires_shift {
            let full_width = sprite.something1;
            let full_height = sprite.something2;
            if full_width == 0 || full_height == 0 {
                return;
            }
            scale_y = (full_height << 16) / height;
            y += (full_height + height * sprite.y_shift - 1) / full_height;
            x += (full_width + sprite.x_shift * width - 1) / full_width;
            scale_x = (full_width << 16) / width;
            if width * sprite.x_shift % full_width != 0 {
                src_start_x = ((full_width - sprite.x_shift * width % full_width) << 16) / width;
            }
            if sprite.y_shift * height % full_height != 0 {
                src_start_y = ((full_height - sprite.y_shift * height % full_height) << 16) / height;
            }
            width = width * (sprite.width - (src_start_x >> 16)) / full_width;
            height = (sprite.height - (src_start_y >> 16)) * height / full_height;
        }
        let mut dest_head = y * self.width2 + x;
        if self.clip_top > y {
            let lost = self.clip_top - y;
            height -= lost;
            y = 0;
            dest_head += self.width2 * lost;
            src_start_y += scale_y * lost;
        }
        let mut dest_stride = self.width2 - width;
        if x < self.clip_left {
            let lost = self.clip_left - x;
            x = 0;
            src_start_x += lost * scale_x;
            dest_head += lost;
            width -= lost;
            dest_stride += lost;
        }
        if y + height >= self.clip_bottom {
            height -= 1 + height + (y - self.clip_bottom);
        }
        if x + width >= self.clip_right {
            let lost = 1 + x + (width - self.clip_right);
            dest_stride += lost;
            width -= lost;
        }
        let src = &sprite.pixels;
        let alpha_inverse = 256 - alpha;
        let first_column = src_start_x;
        for _ in -height..0 {
            let row_offset = sprite_width * (src_start_y >> 16);
            src_start_y += scale_y;
            for _ in -width..0 {
                let at = row_offset + (src_start_x >> 16);
                if at < 0 || at as usize >= src.len() {
                    return;
                }
                let new_color = src[at as usize];
                src_start_x += scale_x;
                if new_color != 0 {
                    if dest_head < 0 || dest_head as usize >= self.pixel_data.len() {
                        return;
                    }
                    let old_color = self.pixel_data[dest_head as usize];
                    self.pixel_data[dest_head as usize] =
                        ((((0xFF00 & old_color) * alpha_inverse + (0xFF00 & new_color) * alpha) & 0xFF0000)
                            + (((new_color & 0xFF00FF) * alpha + alpha_inverse * (0xFF00FF & old_color)) & -16711936))
                            >> 8;
                }
                dest_head += 1;
            }
            dest_head += dest_stride;
            src_start_x = first_column;
        }
    }
}

/// `carried` (GraphicsController.java:1173): the last colour code before `end` when colours carry across a break.
fn carried(s: &[u16], end: usize, fixed_colours: bool) -> Vec<u16> {
    if !fixed_colours {
        return Vec::new();
    }
    // `(@.{3}@)` found in the reversed text: `.` takes any unit but a line terminator.
    let reversed: Vec<u16> = s[..end].iter().rev().copied().collect();
    let terminator = |c: u16| matches!(c, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029);
    let at = u16::from(b'@');
    for i in 0..reversed.len().saturating_sub(4) {
        if reversed[i] == at && reversed[i + 4] == at && !reversed[i + 1..i + 4].iter().any(|&c| terminator(c)) {
            return reversed[i..i + 5].iter().rev().copied().collect();
        }
    }
    Vec::new()
}

/// `codeColour` (GraphicsController.java:1229): colour code `key`'s colour, `color` for none.
fn code_colour(key: &str, color: i32) -> i32 {
    match key.to_lowercase().as_str() {
        "red" => 0xFF0000,
        "lre" | "ora" => 0xFF9040,
        "yel" => 0xFFFF00,
        "gre" => 0x00FF00,
        "blu" => 0x0000FF,
        "cya" => 0x00FFFF,
        "mag" => 0xFF00FF,
        "whi" => 0xFFFFFF,
        "bla" => 0x000000,
        "dre" => 0xC00000,
        "ran" => (f64::from(0xFFFFFF) * random_unit()) as i32,
        "or1" => 0xFFB000,
        "or2" => 0xFF7000,
        "or3" => 0xFF3000,
        "gr1" => 0xC0FF00,
        "gr2" => 0x80FF00,
        "gr3" => 0x40FF00,
        "bl1" => 0x4040ff,
        "bl2" => 0x0040ff,
        "bl3" => 0x4000ff,
        "dgr" => 0x00c000,
        "dbl" => 0x0000c0,
        "dcy" => 0x00c0c0,
        "dor" => 0xc06020,
        "sub" => 0xEEDDDD,
        "eve" => 0x4D33BD,
        "sil" => 0xC0C0C0,
        "pre" => 0x44eadf,
        "cla" => 0x7CADDA,
        "pin" => 0xFF8ED9,
        _ => color,
    }
}

/// `Math.random()`'s place: a number in [0, 1) that differs from call to call.
fn random_unit() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(0);
    (h.finish() >> 11) as f64 / (1u64 << 53) as f64
}
