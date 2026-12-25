//! `openrsc.bot.render.EntitySprites`: the players, NPCs and ground items of one frame, painted as the client paints
//! its scene sprites (mudclient.java:6632, 6381, 6116 and MudClientGraphics.java:18-45): a player's or NPC's worn
//! layers in the order its facing asks for, recoloured, in the walk-cycle frame its step frame picks, a fighter in the
//! frame of its combat stance the client's frame counter picks, an item's picture; and what the client draws over
//! them ([`Overhead`]): a hit splat with the sprite and a player's skull, then, once the scene is drawn
//! ([`EntitySprites::draw_overlay`]), the lines over heads, the action bubbles and the hits bars (mudclient.java:2750);
//! and the projectiles in flight, each its sprite, and the teleport bubbles, each a disc (mudclient.java:7086). Ids
//! follow the client's: projectiles from 3160 plus the sprite, players from 5000, NPCs from 20000, items from 40000
//! plus the item id, teleport bubbles from 50000.

use std::rc::Rc;

use crate::defs::{AnimationDef, EntityHandler, ItemDef};
use crate::model::SpriteRef;
use crate::render::overhead::Overhead;
use crate::render::world_renderer::SENTINEL;
use crate::two::fonts;
use crate::two::graphics_controller::{EntityPainter, GraphicsController};

pub(crate) const PROJECTILE: i32 = 3160;
pub(crate) const PROJECTILES: i32 = 7;
pub(crate) const PLAYER: i32 = 5000;
pub(crate) const NPC: i32 = 20000;
pub(crate) const ITEM: i32 = 40000;
pub(crate) const TELEPORT: i32 = 50000;
/// The client's frames of a walk's four steps and of the two combat stances' eight (mudclient.java:98-99, 398).
const WALK: [i32; 4] = [0, 1, 2, 1];
const COMBAT_A: [i32; 8] = [0, 1, 2, 1, 0, 0, 0, 0];
const COMBAT_B: [i32; 8] = [0, 0, 0, 0, 0, 1, 2, 1];
const SPRITE_MEDIA: i32 = 2000;
const CLIPPING: i32 = SPRITE_MEDIA + 9;
const DAMAGE_GIVEN: i32 = SPRITE_MEDIA + 11;
const DAMAGE_TAKEN: i32 = SPRITE_MEDIA + 12;
const SKULL: i32 = SPRITE_MEDIA + 13;
const SPRITE_ITEM: i32 = 2150;

const LAYER_ORDER: [[i32; 12]; 8] = [
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 3, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [4, 3, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [11, 4, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4, 3],
];
const CLOTHING: [i32; 15] = [
    0xFF0000, 0xFF8000, 0xFFE000, 0xA0E000, 0x00E000, 0x008000, 0x00A080, 0x00B0FF, 0x0080FF, 0x0030F0, 0xE000E0,
    0x303030, 0x604000, 0x805000, 0xFFFFFF,
];
const HAIR: [i32; 10] =
    [0xFFC030, 0xFFA040, 0x805030, 0x604020, 0x303030, 0xFF6020, 0xFF4000, 0xFFFFFF, 0x00FF00, 0x00FFFF];
const SKIN: [i32; 43] = [
    0xECDED0, 0xCCB366, 0xB38C40, 0x997326, 0x906020, 0x000000, 0x000004, 0x0066FF, 0x009000, 0x3CB371, 0x55BFEE,
    0x55CFFF, 0x604020, 0x663300, 0x6F5737, 0x705010, 0x804000, 0x996633, 0x999999, 0xAC9E90, 0xDCC399, 0xDCCEA0,
    0xDCFFD0, 0xDD3040, 0xEADED2, 0xECEED0, 0xECFED0, 0xECFFD0, 0xFCEEE0, 0xFF3333, 0xFF9F55, 0xFFDED2, 0xFFFEF0,
    0xFFFFFF, 0x00A0A0, 0xFFFF00, 0xFF69B4, 0x0180A2, 0x86668E, 0x663399, 0xB5FF1D, 0xA0C0C0, 0x608080,
];

/// `EntitySprites.Player`: the 12 worn layers' animation ids plus one (0 for none), its colours' indices, its facing,
/// its step frame and what goes over it.
#[derive(Clone, Debug)]
pub struct Player {
    pub layers: [i32; 12],
    pub hair: i32,
    pub top: i32,
    pub bottom: i32,
    pub skin: i32,
    pub dir: i32,
    pub step_frame: i32,
    pub over: Overhead,
}

#[derive(Clone, Debug)]
pub struct Npc {
    pub id: i32,
    pub dir: i32,
    pub step_frame: i32,
    pub over: Overhead,
}

struct Dialog {
    text: String,
    x: i32,
    y: i32,
    half_width: i32,
    height: i32,
}

pub struct EntitySprites {
    defs: Rc<EntityHandler>,
    pub(crate) players: Vec<Player>,
    pub(crate) npcs: Vec<Npc>,
    /// The teleport bubbles: each one's kind (0 a teleport, 1 a telegrab) and its frames shown so far, 0 to 50.
    pub(crate) teleports: Vec<[i32; 2]>,
    pub(crate) camera_rotation: i32,
    pub(crate) frame_counter: i32,
    /// The lines over heads, the bubbles and the bars the frame's sprites asked for, in the order they were drawn.
    dialogs: Vec<Dialog>,
    bubbles: Vec<[i32; 4]>,
    bars: Vec<[i32; 3]>,
    /// Where each animation's frames start in the surface's sprite table, drawing from the authentic archive.
    first_frame: Option<Vec<i32>>,
}

impl EntitySprites {
    pub fn new(defs: Rc<EntityHandler>) -> EntitySprites {
        EntitySprites {
            defs,
            players: Vec::new(),
            npcs: Vec::new(),
            teleports: Vec::new(),
            camera_rotation: 0,
            frame_counter: 0,
            dialogs: Vec::new(),
            bubbles: Vec::new(),
            bars: Vec::new(),
            first_frame: None,
        }
    }

    /// `loadAuthentic` (EntitySprites.java:120): the animations' frames and the items' pictures from the authentic
    /// sprite archive into the surface's table.
    pub fn load_authentic(&mut self, surface: &mut GraphicsController) {
        let count = self.defs.animation_count();
        let mut first = vec![0; count as usize];
        let mut next = 0;
        'next: for a in 0..count {
            let name = self.defs.animation_def(a).name.clone();
            for b in 0..a {
                let other = &self.defs.animation_def(b).name;
                if eq_ignore_case(other.as_deref(), name.as_deref()) {
                    first[a as usize] = first[b as usize];
                    continue 'next;
                }
            }
            load(surface, next, 15);
            let anim = self.defs.animation_def(a);
            if anim.has_a {
                load(surface, next + 15, 3);
            }
            if anim.has_f {
                load(surface, next + 18, 9);
            }
            first[a as usize] = next;
            next += 27;
            if next == 1998 {
                next = 3300;
            }
        }
        let mut pictures = 0;
        for i in 0..self.defs.item_count() {
            pictures = pictures.max(self.defs.item_def(i).expect("an item").sprite_id + 1);
        }
        load(surface, SPRITE_ITEM, pictures);
        load(surface, CLIPPING, 1);
        load(surface, DAMAGE_GIVEN, 3);
        load(surface, PROJECTILE, PROJECTILES);
        self.first_frame = Some(first);
    }

    /// `frame` (EntitySprites.java:162): frame `offset` of animation `anim_id`, as the client selects it.
    fn frame(&self, surface: &GraphicsController, anim_id: i32, anim: &AnimationDef, offset: i32) -> Option<SpriteRef> {
        let Some(first) = &self.first_frame else { return surface.sprite_select_custom(anim, offset) };
        // The client's definitions answer an animation they do not have with their first.
        let index = first[if (anim_id as usize) < first.len() { anim_id as usize } else { 0 }] + offset;
        if (index as usize) < surface.sprites.len() { surface.sprites[index as usize].clone() } else { None }
    }

    /// `picture` (EntitySprites.java:172): item `def`'s picture, as the client selects it.
    fn picture(&self, surface: &GraphicsController, def: &ItemDef) -> Option<SpriteRef> {
        if self.first_frame.is_none() {
            return surface.sprite_select_custom_item(def);
        }
        let index = SPRITE_ITEM + def.sprite_id;
        if def.sprite_id >= 0 && (index as usize) < surface.sprites.len() {
            surface.sprites[index as usize].clone()
        } else {
            None
        }
    }

    pub fn clear(&mut self) {
        self.players.clear();
        self.npcs.clear();
        self.teleports.clear();
        self.begin_frame();
    }

    /// `beginFrame`: forgets what the last frame drew over its sprites.
    pub fn begin_frame(&mut self) {
        self.dialogs.clear();
        self.bubbles.clear();
        self.bars.clear();
    }

    /// `gui` (EntitySprites.java:196): the media sprite `media` from the authentic archive, else the custom one at
    /// `location`.
    fn gui(&self, surface: &GraphicsController, media: i32, location: &str) -> Option<SpriteRef> {
        if self.first_frame.is_none() {
            return surface.sprite_select_custom_loc(location);
        }
        if (media as usize) < surface.sprites.len() { surface.sprites[media as usize].clone() } else { None }
    }

    /// `drawEntity` (EntitySprites.java:204).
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
    ) {
        if id >= TELEPORT {
            teleport(surface, self.teleports[(id - TELEPORT) as usize], x, y, width, height);
        } else if id >= ITEM {
            self.item(surface, id - ITEM, x, y, width, height);
        } else if id >= NPC {
            let npc = self.npcs[(id - NPC) as usize].clone();
            self.npc(surface, &npc, x, y, width, height, overlay_movement, skew);
        } else if id >= PLAYER {
            let p = self.players[(id - PLAYER) as usize].clone();
            self.player(surface, &p, x, y, width, height, overlay_movement, skew);
        } else if (PROJECTILE..PROJECTILE + PROJECTILES).contains(&id) {
            let sprite = self.gui(surface, id, &format!("projectiles:{}", id - PROJECTILE));
            if let Some(sprite) = sprite
                && width > 0
                && height > 0
            {
                surface.draw_sprite_scaled(&sprite.borrow(), x, y, width, height, 5924);
            }
        }
    }

    fn item(&mut self, surface: &mut GraphicsController, id: i32, x: i32, y: i32, width: i32, height: i32) {
        let Some(def) = self.defs.item_def(id) else { return };
        if let Some(sprite) = self.picture(surface, &def) {
            surface.draw_sprite_clipping(
                Some(&sprite.borrow()),
                x,
                y,
                width,
                height,
                def.picture_mask,
                0,
                def.blue_mask,
                false,
                0,
                1,
            );
        }
    }

    fn npc(
        &mut self,
        surface: &mut GraphicsController,
        npc: &Npc,
        mut x: i32,
        y: i32,
        width: i32,
        height: i32,
        overlay_movement: i32,
        skew: i32,
    ) {
        let defs = self.defs.clone();
        let def = defs.npc_def(npc.id);
        let wanted = ((npc.dir & 7) + (self.camera_rotation + 16) / 32) & 7;
        let mut mirror = wanted >= 5;
        let mut actual = if mirror { 8 - wanted } else { wanted };
        let mut order = wanted;
        let mut frame = WALK[(npc.step_frame / def.walk_model.max(1) % 4) as usize] + actual * 3;
        if npc.dir == 8 {
            mirror = false;
            actual = 5;
            order = 2;
            x -= overlay_movement * def.combat_sprite / 100;
            frame = actual * 3 + COMBAT_A[(self.frame_counter / (def.combat_model - 1).max(1) % 8) as usize];
        } else if npc.dir == 9 {
            mirror = true;
            actual = 5;
            order = 2;
            x += def.combat_sprite * overlay_movement / 100;
            frame = COMBAT_B[(self.frame_counter / def.combat_model.max(1) % 8) as usize] + actual * 3;
        }
        for &layer in &LAYER_ORDER[order as usize] {
            let anim_id = def.sprite(layer as usize);
            if anim_id < 0 {
                continue;
            }
            let anim = defs.animation_def(anim_id);
            if actual == 5 && !anim.has_a {
                continue;
            }
            let variant = if mirror && (1..=3).contains(&actual) && anim.has_f { frame + 15 } else { frame };
            let Some(size) = self.size(surface, anim_id, anim, variant, width) else { continue };
            let mut colour = anim.char_colour;
            let mut base = 0;
            if colour == 1 {
                base = def.skin_colour;
                colour = def.hair_colour;
            } else if anim_id >= 230 && defs.config.s_want_custom_sprites {
                base = def.skin_colour;
            } else if colour == 2 {
                colour = def.top_colour;
                base = def.skin_colour;
            } else if colour == 3 {
                base = def.skin_colour;
                colour = def.bottom_colour;
            }
            let sprite = self.frame(surface, anim_id, anim, variant);
            surface.draw_sprite_clipping(
                sprite.as_ref().map(|s| s.borrow()).as_deref(),
                x - (size - width) / 2,
                y,
                size,
                height,
                colour,
                base,
                0,
                mirror,
                skew,
                1,
            );
        }
        let over = &npc.over;
        self.dialog(surface, over, x + width / 2, y);
        let fighting = if npc.dir == 9 {
            1
        } else if npc.dir == 8 {
            -1
        } else {
            0
        };
        if over.health_step >= 0 {
            self.bars.push([width / 2 + x + fighting * overlay_movement * 20 / 100, y, over.health_step]);
        }
        if over.damage >= 0 {
            let at = x + fighting * overlay_movement * 10 / 100;
            let sprite = self.gui(surface, DAMAGE_TAKEN, "GUI:9");
            splat(
                surface,
                sprite,
                at - (12 - width / 2),
                y + height / 2 - 12,
                over.damage,
                width / 2 - 1 + at,
                5 + y + height / 2,
            );
        }
    }

    fn player(
        &mut self,
        surface: &mut GraphicsController,
        p: &Player,
        mut x: i32,
        y: i32,
        width: i32,
        height: i32,
        overlay_movement: i32,
        skew: i32,
    ) {
        let defs = self.defs.clone();
        let mut wanted = ((p.dir & 7) + (self.camera_rotation + 16) / 32) & 7;
        let mut mirror = wanted >= 5;
        let mut actual = if mirror { 8 - wanted } else { wanted };
        let mut frame = WALK[(p.step_frame / 6 % 4) as usize] + actual * 3;
        if p.dir == 9 {
            wanted = 2;
            actual = 5;
            x += overlay_movement * 5 / 100;
            mirror = true;
            frame = COMBAT_B[(self.frame_counter / 6 % 8) as usize] + actual * 3;
        } else if p.dir == 8 {
            x -= overlay_movement * 5 / 100;
            actual = 5;
            mirror = false;
            wanted = 2;
            frame = COMBAT_A[(self.frame_counter / 5 % 8) as usize] + actual * 3;
        }
        for &slot in &LAYER_ORDER[wanted as usize] {
            let anim_id = p.layers[slot as usize] - 1;
            if anim_id < 0 {
                continue;
            }
            let anim = defs.animation_def(anim_id);
            if actual == 5 && !anim.has_a {
                continue;
            }
            let mut off_x = 0;
            let mut off_y = 0;
            let mut variant = frame;
            // A mirrored side view without a flipped frame shows the weapon and shield from the other side.
            if mirror && (1..=3).contains(&actual) {
                if anim.has_f {
                    variant = frame + 15;
                } else if slot == 4 || slot == 3 {
                    variant = actual * 3 + WALK[((p.step_frame / 6 + 2) % 4) as usize];
                    let offsets: [[i32; 2]; 3] =
                        if slot == 4 { [[-22, -3], [0, -8], [26, -5]] } else { [[22, 3], [0, 8], [-26, 5]] };
                    off_x = offsets[(actual - 1) as usize][0];
                    off_y = offsets[(actual - 1) as usize][1];
                }
            }
            let sprite = self.frame(surface, anim_id, anim, variant);
            let Some(size) = self.size(surface, anim_id, anim, variant, width) else { continue };
            let sprite = sprite.expect("a frame size found");
            let mut colour = anim.char_colour;
            if colour == 1 {
                colour = pick(&HAIR, p.hair);
            } else if colour == 2 {
                colour = pick(&CLOTHING, p.top);
            } else if colour == 3 {
                colour = pick(&CLOTHING, p.bottom);
            }
            let s = sprite.borrow();
            surface.draw_sprite_clipping(
                Some(&s),
                x + off_x * width / s.something1 - (size - width) / 2,
                y + off_y * height / s.something2,
                size,
                height,
                colour,
                pick(&SKIN, p.skin),
                anim.blue_mask,
                mirror,
                skew,
                1,
            );
        }
        let over = &p.over;
        self.dialog(surface, over, width / 2 + x, y);
        if over.bubble_item >= 0 {
            self.bubbles.push([x + width / 2, y, overlay_movement, over.bubble_item]);
        }
        let fighting = if p.dir == 9 {
            1
        } else if p.dir == 8 {
            -1
        } else {
            0
        };
        if over.health_step >= 0 {
            self.bars.push([width / 2 + x + fighting * overlay_movement * 20 / 100, y, over.health_step]);
        }
        if over.damage >= 0 {
            let at = x + fighting * overlay_movement * 10 / 100;
            let sprite = self.gui(surface, DAMAGE_GIVEN, "GUI:8");
            splat(
                surface,
                sprite,
                width / 2 + at - 12,
                height / 2 + (y - 12),
                over.damage,
                width / 2 + (at - 1),
                height / 2 + y + 5,
            );
        }
        if over.skull != 0 && over.bubble_item < 0 {
            self.skull(
                surface,
                over.skull,
                skew + x + width / 2 + fighting * overlay_movement * 20 / 100,
                y,
                overlay_movement,
            );
        }
    }

    /// `skull` (EntitySprites.java:432): a player's skull over its head, sized to the player and moved with it in a
    /// fight; a skull of 2 in red (mudclient.java:6822-6853).
    fn skull(&self, surface: &mut GraphicsController, skull: i32, skull_x: i32, y: i32, overlay_movement: i32) {
        let sprite = self.gui(surface, SKULL, "GUI:10");
        let dest_width = overlay_movement * 16 / 100;
        let dest_height = overlay_movement * 16 / 100;
        let Some(sprite) = sprite else { return };
        if dest_width <= 0 || dest_height <= 0 {
            return;
        }
        let at = y - dest_height / 2 - overlay_movement * 10 / 100;
        if skull == 1 {
            surface.draw_sprite_scaled(&sprite.borrow(), skull_x - dest_width / 2, at, dest_width, dest_height, 5924);
        } else if skull == 2 {
            surface.draw_sprite_clipping(
                Some(&sprite.borrow()),
                skull_x - dest_width / 2,
                at,
                dest_width,
                dest_height,
                0xFF0000,
                0,
                0,
                false,
                0,
                0,
            );
        }
    }

    /// `dialog` (EntitySprites.java:450): the line over a head, kept for the overlay at `x, y`, as wide as the client
    /// lays it out (mudclient.java:6762-6773).
    fn dialog(&mut self, surface: &GraphicsController, over: &Overhead, x: i32, y: i32) {
        let Some(message) = &over.message else { return };
        if !fonts::loaded() {
            return;
        }
        let wide = surface.string_width(1, message);
        self.dialogs.push(Dialog {
            text: message.clone(),
            x,
            y,
            half_width: 150.min(wide / 2),
            height: wide / 300 * surface.font_height(1),
        });
    }

    /// `drawOverlay` (EntitySprites.java:476): each line over a head, moved up above any it would overlap that was
    /// laid out before it, in yellow and wrapped at 300 px; each action bubble, its item on the clipping sprite; each
    /// hits bar, green for its steps and red for the rest of its 30 (mudclient.java:2750-2812).
    pub fn draw_overlay(&mut self, surface: &mut GraphicsController) {
        let min_line_height = surface.font_height(1);
        let mut laid_y = vec![0; self.dialogs.len()];
        for i in 0..self.dialogs.len() {
            let d = &self.dialogs[i];
            let mut y = d.y;
            let mut collided = true;
            while collided {
                collided = false;
                for (j, o) in self.dialogs.iter().enumerate().take(i) {
                    if laid_y[j] - min_line_height < y + d.height
                        && y - min_line_height < laid_y[j] + o.height
                        && o.x + o.half_width > d.x - d.half_width
                        && d.half_width + d.x > o.x - o.half_width
                        && laid_y[j] - d.height - min_line_height < y
                    {
                        y = laid_y[j] - (min_line_height + d.height);
                        collided = true;
                    }
                }
            }
            laid_y[i] = y;
            let fixed = self.defs.config.has("S_WANT_FIXED_OVERHEAD_CHAT");
            surface.draw_wrapped_centered_string(&d.text, d.x, y, 300, 1, 0xFFFF00, fixed);
        }
        let clipping = self.gui(surface, CLIPPING, "clipping:0");
        for b in self.bubbles.clone() {
            let center_x = b[0];
            let scale = b[2];
            let def = self.defs.item_def(b[3]);
            let width = scale * 39 / 100;
            let offset_y = scale * 27 / 100;
            let center_y = b[1] - offset_y;
            if let Some(clipping) = &clipping
                && width > 0
                && offset_y > 0
            {
                surface.sprite_clipping(&clipping.borrow(), offset_y, center_x - width / 2, width, center_y, 85);
            }
            let picture = def.as_ref().and_then(|d| self.picture(surface, d));
            let w = scale * 36 / 100;
            let h = scale * 24 / 100;
            if let (Some(picture), Some(def)) = (picture, &def)
                && w > 0
                && h > 0
            {
                surface.draw_sprite_clipping(
                    Some(&picture.borrow()),
                    center_x - w / 2,
                    center_y - h / 2 + offset_y / 2,
                    w,
                    h,
                    def.picture_mask,
                    0,
                    def.blue_mask,
                    false,
                    0,
                    1,
                );
            }
        }
        for bar in &self.bars {
            let (x, y, step) = (bar[0], bar[1], bar[2]);
            surface.draw_box_alpha(x - 15, y - 3, step, 5, 0x00FF00, 192);
            surface.draw_box_alpha(step - 15 + x, y - 3, 30 - step, 5, 0xFF0000, 192);
        }
    }

    /// `size` (EntitySprites.java:563): a layer frame's drawn width, scaled as its first frame is to `width`; none
    /// without the frames.
    fn size(
        &self,
        surface: &GraphicsController,
        anim_id: i32,
        anim: &AnimationDef,
        variant: i32,
        width: i32,
    ) -> Option<i32> {
        let sprite = self.frame(surface, anim_id, anim, variant)?;
        let first = self.frame(surface, anim_id, anim, 0)?;
        let (s, f) = (sprite.borrow(), first.borrow());
        if s.something1 == 0 || s.something2 == 0 || f.something1 == 0 {
            return None;
        }
        Some(s.something1 * width / f.something1)
    }
}

/// `teleport` (EntitySprites.java:225): a teleport bubble, a disc fading as it grows: a teleport's blue to white, 20 px
/// and 2 more a frame, a telegrab's red to white, 10 px and 1 more a frame (mudclient.java:7086-7111). A pixel no
/// polygon drew ([`SENTINEL`]) stays undrawn.
fn teleport(surface: &mut GraphicsController, bubble: [i32; 2], x: i32, y: i32, width: i32, height: i32) {
    let (kind, time) = (bubble[0], bubble[1]);
    let alpha = 255 - time * 5;
    let cx = x + width / 2;
    let cy = y + height / 2;
    let radius = if kind == 0 { 20 + time * 2 } else { time + 10 };
    let w = surface.width2;
    let x0 = 0.max(cx - radius);
    let x1 = (w - 1).min(cx + radius);
    let y0 = 0.max(cy - radius);
    let y1 = (surface.pixel_data.len() as i32 / w - 1).min(cy + radius);
    let mut undrawn = Vec::new();
    for py in y0..=y1 {
        for col in x0..=x1 {
            if surface.pixel_data[(py * w + col) as usize] == SENTINEL {
                undrawn.push((py * w + col) as usize);
            }
        }
    }
    if kind == 0 {
        surface.draw_circle(x + width / 2, height / 2 + y, 20 + time * 2, 255 + time * 1280, alpha);
    }
    if kind == 1 {
        surface.draw_circle(x + width / 2, y + height / 2, time + 10, 0xFF0000 + time * 1280, alpha);
    }
    for i in undrawn {
        surface.pixel_data[i] = SENTINEL;
    }
}

/// `splat` (EntitySprites.java:458): a hit splat's sprite, and the damage in white over it (mudclient.java:6816-6819).
fn splat(
    surface: &mut GraphicsController,
    sprite: Option<SpriteRef>,
    x: i32,
    y: i32,
    damage: i32,
    text_x: i32,
    text_y: i32,
) {
    if let Some(sprite) = sprite {
        surface.draw_sprite(&sprite.borrow(), x, y);
    }
    if fonts::loaded() {
        surface.draw_colored_string_centered(text_x, &damage.to_string(), 0xFFFFFF, 3, text_y);
    }
}

/// `pick`: the colour at `index`, the first for an index outside the table.
fn pick(colours: &[i32], index: i32) -> i32 {
    if index >= 0 && (index as usize) < colours.len() { colours[index as usize] } else { colours[0] }
}

/// `String.equalsIgnoreCase`, a null name equal to none (`name.equalsIgnoreCase(null)` is false, and a null receiver
/// throws, which the client's tables never hold).
fn eq_ignore_case(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.chars().zip(b.chars()).all(|(x, y)| {
                    x == y || x.to_uppercase().eq(y.to_uppercase()) || x.to_lowercase().eq(y.to_lowercase())
                })
        }
        (None, _) => panic!("an animation without a name"),
        (Some(_), None) => false,
    }
}

fn load(surface: &mut GraphicsController, id: i32, count: i32) {
    for i in id..id + count {
        assert!(surface.load_sprite(i, "entity"), "Cannot load sprite {i} from the authentic sprite archive");
    }
}

/// The painter the renderer's surface draws its scene sprites with.
pub(crate) struct Painter(pub(crate) Rc<std::cell::RefCell<EntitySprites>>);

impl EntityPainter for Painter {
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
    ) {
        self.0.borrow_mut().draw_entity(surface, id, x, y, width, height, overlay_movement, skew);
    }
}
