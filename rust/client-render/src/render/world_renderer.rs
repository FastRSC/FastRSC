//! `openrsc.bot.render.WorldRenderer`: the client's scene of a window of the world, drawn headless.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::data;
use crate::defs::{Config, EntityHandler};
use crate::image::IntImage;
use crate::model::Sprite;
use crate::render::entity_sprites::{self, EntitySprites, Npc, Painter, Player};
use crate::render::overhead::Overhead;
use crate::three::rs_model::RsModel;
use crate::three::scene::{ModelRef, Scene};
use crate::three::world::{SectorProvider, World};
use crate::two::graphics_controller::GraphicsController;

pub const TILE: i32 = 128;
const SPRITE_TEXTURE: i32 = 3225;
/// The players, NPCs and ground items a frame holds at most.
const SPRITES: i32 = 4000;
/// What a pixel nothing drew holds: never produced by the texturer (it skips this key).
pub const SENTINEL: i32 = 0x00FF00FF;
/// The frames a projectile flies, `mudclient.projectileMaxRange` (mudclient.java:203).
pub const PROJECTILE_FRAMES: i32 = 40;

pub struct WorldRenderer {
    defs: Rc<EntityHandler>,
    sprites: Rc<RefCell<EntitySprites>>,
    world: World,
    width: i32,
    height: i32,
    top: i32,
    background: i32,
    item_heights: HashMap<i32, i32>,
    inpaint: bool,
    fill_transparent_texels: bool,
    proj_shift: i32,
    proj_scale: i32,
}

impl WorldRenderer {
    /// `cacheConfig` (WorldRenderer.java:111): the custom sprites iff the cache has their pack.
    pub fn cache_config(cache_dir: &str) -> Config {
        let mut config = Config::new(cache_dir);
        let custom_pack = Path::new(cache_dir).join("video").join("Custom_Sprites.osar").exists();
        if !custom_pack {
            eprintln!(
                "[WorldRenderer] WARNING: no video/Custom_Sprites.osar under {cache_dir} — falling back to authentic sprites. The animation table truncates to 229 entries, so npcs referencing higher ids (Ironman, Bunny, Duck, Gaia, ...) will render as heads, and the npc/item/player atlas bakes will fail."
            );
        }
        config.s_want_custom_sprites = custom_pack;
        config
    }

    /// `defs(cacheDir)`: the client's definitions as `cache_config` has them.
    pub fn defs_for(cache_dir: &str) -> EntityHandler {
        EntityHandler::new(Self::cache_config(cache_dir), false)
    }

    /// `WorldRenderer(cacheDir, width, height)`: the client's 2 by 2 sector window.
    pub fn new(cache_dir: &str, width: i32, height: i32) -> WorldRenderer {
        Self::with_defs(Rc::new(Self::defs_for(cache_dir)), width, height, 2)
    }

    /// `WorldRenderer(defs, width, height, span)` (WorldRenderer.java:146).
    pub fn with_defs(defs: Rc<EntityHandler>, width: i32, height: i32, span: i32) -> WorldRenderer {
        // The rasteriser fills the rows from the centre's less half the surface's height up to the one before the
        // centre's plus half, leaving the last unfilled: the surface is a row or two taller than the image.
        let top = if height % 2 == 0 { 1 } else { 2 };
        let mut surface = GraphicsController::new(defs.config.clone(), width, 2 * (height / 2 + top), 4501);
        let sprites = Rc::new(RefCell::new(EntitySprites::new(defs.clone())));
        surface.set_entity_painter(Some(Box::new(Painter(sprites.clone()))));
        let scene = Scene::new(surface, 25000 * span * span / 4, 50000 * span * span / 4, SPRITES);
        let world = World::new(scene, defs.clone(), span);
        let mut r = WorldRenderer {
            defs: defs.clone(),
            sprites,
            world,
            width,
            height,
            top,
            background: SENTINEL,
            item_heights: HashMap::new(),
            inpaint: true,
            fill_transparent_texels: std::env::var_os("FILL_GAPS").is_some(),
            proj_shift: 8,
            proj_scale: width / 2,
        };
        r.apply_projection();
        r.load_textures();
        // The client's fonts, for the lines over heads and the damage on a hit splat.
        let library = Path::new(&defs.config.cache_dir).join("video").join("library.orsc");
        if library.is_file() {
            crate::two::fonts::load(&data::unpack_archive(&library));
        }
        if !defs.config.s_want_custom_sprites {
            let surface = &mut r.world.scene.graphics;
            r.sprites.borrow_mut().load_authentic(surface);
        }
        r
    }

    fn surface(&mut self) -> &mut GraphicsController {
        &mut self.world.scene.graphics
    }

    fn scene(&mut self) -> &mut Scene {
        &mut self.world.scene
    }

    /// `loadTextures` (WorldRenderer.java:189): from the custom pack's `textures` when there is one, else the
    /// authentic archive's.
    fn load_textures(&mut self) {
        if self.defs.config.s_want_custom_sprites
            && self.surface().fill_sprite_tree()
            && self.surface().sprite_tree.contains_key("textures")
        {
            self.load_textures_custom();
        } else {
            self.load_textures_authentic();
        }
    }

    fn load_textures_custom(&mut self) {
        let textures = self.surface().sprite_tree["textures"].clone();
        let count = textures.len() as i32;
        self.scene().texture_slots(0, 11, 7, count);
        for i in 0..count {
            let sprite = textures
                .get(&i.to_string())
                .and_then(|e| e.frames.first().cloned().flatten())
                .unwrap_or_else(|| panic!("Missing custom texture {i} in Custom_Sprites.osar"));
            self.quantize_and_load_texture(i, &mut sprite.borrow_mut());
        }
        println!("[WorldRenderer] custom textures loaded: {count}");
    }

    fn load_textures_authentic(&mut self) {
        let count = self.defs.texture_count();
        self.scene().texture_slots(0, 11, 7, count);
        for i in 0..count {
            assert!(self.surface().load_sprite(SPRITE_TEXTURE + i, "texture"), "Missing texture sprite {i} in cache");
            let sprite = self.surface().sprites[(SPRITE_TEXTURE + i) as usize].clone().expect("a loaded sprite");
            self.quantize_and_load_texture(i, &mut sprite.borrow_mut());
        }
    }

    /// `quantizeAndLoadTexture` (WorldRenderer.java:235): the texture's 256 commonest colours, and each texel's nearest
    /// of them. Black texels turn magenta, the transparent key, in the sprite itself.
    fn quantize_and_load_texture(&mut self, i: i32, sprite: &mut Sprite) {
        let length = (sprite.width * sprite.height) as usize;
        let pixels = &mut sprite.pixels;
        let mut histogram = vec![0i32; 32768];
        for &p in &pixels[..length] {
            histogram[(((p & 0xf80000) >> 9) + ((p & 0xf800) >> 6) + ((p & 0xf8) >> 3)) as usize] += 1;
        }
        for p in pixels.iter_mut() {
            if *p == 0 {
                *p = 16711935;
            }
        }
        let mut dictionary = vec![0i32; 256];
        dictionary[0] = 0xff00ff;
        let mut temp = [0i32; 256];
        for (i1, h) in histogram.iter_mut().enumerate() {
            let j1 = *h;
            if j1 > temp[255] {
                for k1 in 1..256 {
                    if j1 <= temp[k1] {
                        continue;
                    }
                    for i2 in (k1 + 1..=255).rev() {
                        dictionary[i2] = dictionary[i2 - 1];
                        temp[i2] = temp[i2 - 1];
                    }
                    let i1 = i1 as i32;
                    dictionary[k1] = ((i1 & 0x7c00) << 9) + ((i1 & 0x3e0) << 6) + ((i1 & 0x1f) << 3) + 0x40404;
                    temp[k1] = j1;
                    break;
                }
            }
            *h = -1;
        }
        let mut indices = vec![0i8; length];
        for l1 in 0..length {
            let j2 = pixels[l1];
            let k2 = (((j2 & 0xf80000) >> 9) + ((j2 & 0xf800) >> 6) + ((j2 & 0xf8) >> 3)) as usize;
            let mut l2 = histogram[k2];
            if l2 == -1 {
                let mut best = 0x3b9ac9ff;
                let r = j2 >> 16 & 0xff;
                let g = j2 >> 8 & 0xff;
                let b = j2 & 0xff;
                for (c, &d) in dictionary.iter().enumerate() {
                    let dr = r - (d >> 16 & 0xff);
                    let dg = g - (d >> 8 & 0xff);
                    let db = b - (d & 0xff);
                    let dist = dr * dr + dg * dg + db * db;
                    if dist < best {
                        best = dist;
                        l2 = c as i32;
                    }
                }
                histogram[k2] = l2;
            }
            indices[l1] = l2 as i8;
        }
        if self.fill_transparent_texels && temp[1] > 0 {
            for t in indices.iter_mut() {
                if *t == 0 {
                    *t = 1;
                }
            }
        }
        let something1 = sprite.something1;
        self.scene().load_texture(i, dictionary, something1 / 64 - 1, indices);
    }

    pub fn set_sector_provider(&mut self, provider: Box<dyn SectorProvider>) {
        self.world.set_sector_provider(provider);
    }

    /// `applyProjection` (WorldRenderer.java:329).
    fn apply_projection(&mut self) {
        let half_w = self.width / 2;
        let half_h = self.world.scene.graphics.height2 / 2;
        let width2 = self.world.scene.graphics.width2;
        let (proj_scale, proj_shift) = (self.proj_scale, self.proj_shift);
        self.scene().set_midpoints(half_h, true, width2, proj_scale, half_h, proj_shift, half_w);
    }

    pub fn set_projection_shift(&mut self, shift: i32) {
        self.proj_shift = shift;
        self.apply_projection();
    }

    /// `setOrthographic`: a top-down view at `scale` (8.8 fixed point screen pixels a world unit); 0 for perspective.
    pub fn set_orthographic(&mut self, scale: i32) {
        self.scene().ortho_scale = scale;
    }

    pub fn load_models(&mut self) {
        self.load_models_sided(false);
    }

    /// `loadModels(doubleSided)` (WorldRenderer.java:369): the scenery models of `models.orsc`, by definition index.
    pub fn load_models_sided(&mut self, double_sided: bool) {
        let path = Path::new(&self.defs.config.cache_dir).join("video").join("models.orsc");
        let archive = data::unpack_archive(&path);
        let count = self.defs.model_count();
        let mut cache = Vec::with_capacity(count as usize);
        let mut loaded = 0;
        for j in 0..count {
            let name = format!("{}.ob3", self.defs.model_name(j).as_deref().unwrap_or("null"));
            let offset = data::get_data_file_offset(&name, &archive);
            let model = if offset == 0 {
                RsModel::new(1, 1)
            } else {
                let mut m = RsModel::from_ob3(&archive, offset as usize);
                if double_sided {
                    m.make_double_sided();
                }
                loaded += 1;
                m
            };
            cache.push(Some(Rc::new(RefCell::new(model))));
        }
        self.world.set_model_cache(cache);
        println!("[WorldRenderer] models.orsc archive={} bytes; modelCount={count}; loaded={loaded}", archive.len());
    }

    /// `placeObjectClient(id, localX, localZ, direction)` (WorldRenderer.java:397).
    pub fn place_object_client(&mut self, id: i32, local_x: i32, local_z: i32, direction: i32) -> Option<ModelRef> {
        // An item lies on the first object placed at its tile, as the client finds it (PacketHandler.java:2848).
        let lift = self.defs.object_def(id).ground_item_var;
        self.item_heights.entry(tile_key(local_x, local_z)).or_insert(lift);
        self.world.place_object_client(id, local_x, local_z, direction)
    }

    pub fn item_lift(&self, local_x: i32, local_z: i32) -> Option<i32> {
        self.item_heights.get(&tile_key(local_x, local_z)).copied()
    }

    pub fn set_item_lift(&mut self, local_x: i32, local_z: i32, lift: Option<i32>) {
        match lift {
            None => self.item_heights.remove(&tile_key(local_x, local_z)),
            Some(l) => self.item_heights.insert(tile_key(local_x, local_z), l),
        };
    }

    pub fn place_object_client_with(
        &mut self,
        id: i32,
        local_x: i32,
        local_z: i32,
        direction: i32,
        model_id: i32,
    ) -> Option<ModelRef> {
        self.world.place_object_client_with(id, local_x, local_z, direction, model_id)
    }

    pub fn remove_model(&mut self, m: &ModelRef) {
        self.world.remove_model(m);
    }

    pub fn add_model(&mut self, m: &ModelRef) {
        self.world.add_model(m);
    }

    pub fn place_boundary_client(&mut self, id: i32, local_x: i32, local_z: i32, direction: i32) -> Option<ModelRef> {
        self.world.place_boundary_client(id, local_x, local_z, direction)
    }

    pub fn defs(&self) -> &Rc<EntityHandler> {
        &self.defs
    }

    pub fn world(&mut self) -> &mut World {
        &mut self.world
    }

    /// `dumpTextures` (WorldRenderer.java:456): the custom pack's textures as images, the transparent key clear, by
    /// index (the Java writes them as `t<i>.png`).
    pub fn dump_textures(&mut self) -> Vec<IntImage> {
        let textures = self
            .surface()
            .sprite_tree
            .get("textures")
            .cloned()
            .expect("texture dump currently requires the custom spritepack");
        let count = textures.len();
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let entry = &textures[&i.to_string()];
            let s = entry.frames[0].as_ref().expect("a texture frame").borrow();
            let (w, h) = (s.width as usize, s.height as usize);
            let mut img = IntImage::new(w, h, true);
            for p in 0..w * h {
                let c = s.pixels[p];
                let transparent = c == 0 || (c & 0xFFFFFF) == 0xFF00FF;
                img.set_rgb(p % w, p / w, if transparent { 0 } else { 0xFF000000 | c as u32 });
            }
            out.push(img);
        }
        out
    }

    pub fn remove_landscape(&mut self) {
        self.world.remove_landscape();
    }

    /// Terrain elevation (world units) at local world-unit coords.
    pub fn elevation(&self, world_x: i32, world_z: i32) -> i32 {
        self.world.get_elevation(world_x, world_z)
    }

    /// `renderArgb` (WorldRenderer.java:495): the sentinel clear, everything else opaque, no inpainting.
    pub fn render_argb(
        &mut self,
        cam_x: i32,
        cam_z: i32,
        y_elevation_bias: i32,
        pitch1024: i32,
        yaw1024: i32,
        roll1024: i32,
        zoom: i32,
    ) -> IntImage {
        let prev_inpaint = self.inpaint;
        self.inpaint = false;
        let cam_y = -self.world.get_elevation(cam_x, cam_z) + y_elevation_bias;
        self.draw(cam_x, cam_y, cam_z, pitch1024, yaw1024, roll1024, zoom);
        self.inpaint = prev_inpaint;
        let mut img = IntImage::new(self.width as usize, self.height as usize, true);
        let px = &self.world.scene.graphics.pixel_data;
        let offset = (self.top * self.width) as usize;
        for (i, out) in img.pixels.iter_mut().enumerate() {
            let p = px[offset + i];
            *out = if p == SENTINEL { 0 } else { 0xFF000000 | p as u32 };
        }
        img
    }

    pub fn remove_roofs(&mut self, floor: i32) {
        self.world.remove_roofs(floor);
    }

    pub fn remove_all_walls(&mut self) {
        self.world.remove_all_walls();
    }

    /// `loadRegion`: the sectors round world tile `tile_x, tile_z` of `plane`.
    pub fn load_region(&mut self, tile_x: i32, tile_z: i32, plane: i32) {
        self.world.load_sections(tile_x, tile_z, plane);
        self.sprites.borrow_mut().clear();
        self.item_heights.clear();
    }

    /// `clearEntities`.
    pub fn clear_entities(&mut self) {
        let count = self.world.scene.sprite_count();
        self.scene().reduce_sprites(count);
        self.sprites.borrow_mut().clear();
    }

    /// `addPlayer(tileX, tileZ, dir, layers, hair, top, bottom, skin)` (WorldRenderer.java:575): a player standing on
    /// local tile `tile_x, tile_z`, facing `dir` (0 to 7, or 8 and 9 fighting on the left and the right); `layers` are
    /// the 12 worn layers' animation ids plus one, 0 for none.
    pub fn add_player_on_tile(
        &mut self,
        tile_x: i32,
        tile_z: i32,
        dir: i32,
        layers: [i32; 12],
        hair: i32,
        top: i32,
        bottom: i32,
        skin: i32,
    ) {
        self.add_player(
            tile_x * TILE + TILE / 2,
            tile_z * TILE + TILE / 2,
            dir,
            0,
            layers,
            hair,
            top,
            bottom,
            skin,
            Overhead::none(),
        );
    }

    /// `addPlayer(x, z, dir, stepFrame, layers, hair, top, bottom, skin, over)` (WorldRenderer.java:594): a player at
    /// local world units `x, z`, in the walk-cycle frame its `step_frame` picks, with `over` drawn over it.
    pub fn add_player(
        &mut self,
        x: i32,
        z: i32,
        dir: i32,
        step_frame: i32,
        layers: [i32; 12],
        hair: i32,
        top: i32,
        bottom: i32,
        skin: i32,
        over: Overhead,
    ) {
        let index = {
            let mut sprites = self.sprites.borrow_mut();
            sprites.players.push(Player { layers, hair, top, bottom, skin, dir, step_frame, over });
            sprites.players.len() as i32 - 1
        };
        self.standing(entity_sprites::PLAYER + index, x, z, 0, 145, 220);
    }

    /// `addNpc(tileX, tileZ, dir, id)` (WorldRenderer.java:610).
    pub fn add_npc_on_tile(&mut self, tile_x: i32, tile_z: i32, dir: i32, id: i32) {
        self.add_npc(tile_x * TILE + TILE / 2, tile_z * TILE + TILE / 2, dir, 0, id, Overhead::none());
    }

    /// `addNpc(x, z, dir, stepFrame, id, over)` (WorldRenderer.java:615).
    pub fn add_npc(&mut self, x: i32, z: i32, dir: i32, step_frame: i32, id: i32, over: Overhead) {
        let index = {
            let mut sprites = self.sprites.borrow_mut();
            sprites.npcs.push(Npc { id, dir, step_frame, over });
            sprites.npcs.len() as i32 - 1
        };
        let (w, h) = {
            let def = self.defs.npc_def(id);
            (def.camera1, def.camera2)
        };
        self.standing(entity_sprites::NPC + index, x, z, 0, w, h);
    }

    /// `addItem` (WorldRenderer.java:627): ground item `id` lying on local tile `tile_x, tile_z`, on the scenery there.
    pub fn add_item(&mut self, tile_x: i32, tile_z: i32, id: i32) {
        if id < 0 {
            return;
        }
        let lift = self.item_heights.get(&tile_key(tile_x, tile_z)).copied().unwrap_or(0);
        self.standing(entity_sprites::ITEM + id, tile_x * TILE + TILE / 2, tile_z * TILE + TILE / 2, lift, 96, 64);
    }

    /// `addProjectile` (WorldRenderer.java:644): projectile sprite `sprite` flying from local world units
    /// `from_x, from_z` to `to_x, to_z` with `range` of its [`PROJECTILE_FRAMES`] frames left, from 110 up at its
    /// caster to half the height of NPC `caster_npc_id` at its victim (mudclient.java:5050-5116).
    pub fn add_projectile(
        &mut self,
        from_x: i32,
        from_z: i32,
        to_x: i32,
        to_z: i32,
        caster_npc_id: i32,
        sprite: i32,
        range: i32,
    ) {
        let camera2 = self.defs.npc_def(caster_npc_id).camera2;
        if !(0..entity_sprites::PROJECTILES).contains(&sprite)
            || range <= 0
            || range > PROJECTILE_FRAMES
            || self.world.scene.sprite_count() >= SPRITES
        {
            return;
        }
        let max = PROJECTILE_FRAMES;
        let from_y = -self.world.get_elevation(from_x, from_z) - 110;
        let to_y = -self.world.get_elevation(to_x, to_z) - camera2 / 2;
        let x = (to_x * (max - range) + from_x * range) / max;
        let y = (from_y * range + to_y * (max - range)) / max;
        let z = ((max - range) * to_z + from_z * range) / max;
        self.scene().draw_sprite(entity_sprites::PROJECTILE + sprite, z, 0, x, y, 32, 32);
    }

    /// `addTeleportBubble` (WorldRenderer.java:667): a bubble of `kind` (0 a teleport, 1 a telegrab) on local tile
    /// `tile_x, tile_z`, `time` of its 51 frames in (mudclient.java:5160-5175, 12329-12341).
    pub fn add_teleport_bubble(&mut self, tile_x: i32, tile_z: i32, kind: i32, time: i32) {
        if (kind != 0 && kind != 1) || !(0..=50).contains(&time) || self.world.scene.sprite_count() >= SPRITES {
            return;
        }
        let x = 64 + TILE * tile_x;
        let z = tile_z * TILE + 64;
        let index = {
            let mut sprites = self.sprites.borrow_mut();
            sprites.teleports.push([kind, time]);
            sprites.teleports.len() as i32 - 1
        };
        let y = -self.world.get_elevation(x, z);
        self.scene().draw_sprite(entity_sprites::TELEPORT + index, z, 0, x, y, 128, if kind == 0 { 256 } else { 64 });
    }

    /// `standing` (WorldRenderer.java:685): a scene sprite standing at local world units `x, z`, on the ground there.
    fn standing(&mut self, id: i32, x: i32, z: i32, lift: i32, sprite_width: i32, sprite_height: i32) {
        if self.world.scene.sprite_count() >= SPRITES {
            return;
        }
        let y = -self.world.get_elevation(x, z) - lift;
        self.scene().draw_sprite(id, z, 0, x, y, sprite_width, sprite_height);
    }

    pub fn set_frame_counter(&mut self, frame_counter: i32) {
        self.sprites.borrow_mut().frame_counter = frame_counter;
    }

    pub fn set_background(&mut self, rgb: i32) {
        self.background = rgb;
    }

    /// `renderLookingAt`: looking at local point `x, z` at height `y`, from `distance` away along the view.
    pub fn render_looking_at(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        pitch1024: i32,
        yaw1024: i32,
        distance: i32,
    ) -> IntImage {
        self.draw(x, -y, z, pitch1024, yaw1024, 0, distance);
        self.to_image()
    }

    /// `render` (WorldRenderer.java:718); the wall overlay it draws on request is never requested.
    pub fn render(
        &mut self,
        cam_x: i32,
        cam_z: i32,
        y_elevation_bias: i32,
        pitch1024: i32,
        yaw1024: i32,
        roll1024: i32,
        zoom: i32,
    ) -> IntImage {
        let cam_y = -self.world.get_elevation(cam_x, cam_z) + y_elevation_bias;
        self.draw(cam_x, cam_y, cam_z, pitch1024, yaw1024, roll1024, zoom);
        self.to_image()
    }

    /// `draw` (WorldRenderer.java:732).
    fn draw(&mut self, cam_x: i32, cam_y: i32, cam_z: i32, pitch1024: i32, yaw1024: i32, roll1024: i32, zoom: i32) {
        // Fog past the region's far side, so no geometry is culled.
        let fog = zoom + 24000;
        let scene = self.scene();
        scene.fog_landscape_distance = fog;
        scene.fog_entity_distance = fog;
        scene.fog_z_falloff = 1;
        scene.fog_smoothing_start_distance = fog;
        self.surface().pixel_data.fill(SENTINEL);
        {
            let mut sprites = self.sprites.borrow_mut();
            sprites.camera_rotation = (yaw1024 >> 2) & 255;
            sprites.begin_frame();
        }
        let scene = self.scene();
        scene.set_camera(cam_x, cam_y, cam_z, pitch1024, yaw1024, roll1024, zoom);
        scene.end_scene(0);
        let offset = (self.top * self.width) as usize;
        let (width, height) = (self.width as usize, self.height as usize);
        if self.inpaint {
            inpaint_sentinel(&mut self.world.scene.graphics.pixel_data, offset, width, height);
        }
        if self.background != SENTINEL {
            let background = self.background;
            for p in &mut self.world.scene.graphics.pixel_data[offset..offset + width * height] {
                if *p == SENTINEL {
                    *p = background;
                }
            }
        }
        // Over the finished scene, as the client draws it (mudclient.java:2750-2812).
        let sprites = self.sprites.clone();
        sprites.borrow_mut().draw_overlay(self.surface());
    }

    fn to_image(&self) -> IntImage {
        let mut img = IntImage::new(self.width as usize, self.height as usize, false);
        let px = &self.world.scene.graphics.pixel_data;
        let offset = (self.top * self.width) as usize;
        for (i, out) in img.pixels.iter_mut().enumerate() {
            *out = (px[offset + i] & 0xFFFFFF) as u32;
        }
        img
    }

    pub fn projectile_count() -> i32 {
        entity_sprites::PROJECTILES
    }
}

fn tile_key(tile_x: i32, tile_z: i32) -> i32 {
    tile_x << 16 | (tile_z & 0xFFFF)
}

/// `inpaintSentinel` (WorldRenderer.java:805): fills the sentinel hairlines the texturer leaves at polygon edges, a
/// sentinel pixel with a drawn neighbour taking their average, over at most 8 passes, each reading the image as the
/// last left it.
pub fn inpaint_sentinel(px: &mut [i32], offset: usize, w: usize, h: usize) {
    let mut gaps: Vec<usize> = (0..w * h).filter(|&i| px[offset + i] == SENTINEL).collect();
    let mut count = gaps.len();
    let mut filled = vec![0usize; count];
    let mut fills = vec![0i32; count];
    let mut pass = 0;
    while pass < 8 && count > 0 {
        let mut n_filled = 0;
        let mut left = 0;
        for k in 0..count {
            let i = gaps[k];
            let y = (i / w) as i32;
            let x = (i % w) as i32;
            let (mut r, mut g, mut b, mut n) = (0, 0, 0, 0);
            for dy in -1..=1 {
                let ny = y + dy;
                if ny < 0 || ny >= h as i32 {
                    continue;
                }
                for dx in -1..=1 {
                    let nx = x + dx;
                    if (dx == 0 && dy == 0) || nx < 0 || nx >= w as i32 {
                        continue;
                    }
                    let c = px[offset + ny as usize * w + nx as usize];
                    if c == SENTINEL {
                        continue;
                    }
                    r += (c >> 16) & 0xFF;
                    g += (c >> 8) & 0xFF;
                    b += c & 0xFF;
                    n += 1;
                }
            }
            if n >= 1 {
                filled[n_filled] = i;
                fills[n_filled] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
                n_filled += 1;
            } else {
                gaps[left] = i;
                left += 1;
            }
        }
        if n_filled == 0 {
            break;
        }
        for k in 0..n_filled {
            px[offset + filled[k]] = fills[k];
        }
        count = left;
        pass += 1;
    }
}
