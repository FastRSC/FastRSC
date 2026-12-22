package openrsc.bot.render;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.GameObjectDef;
import com.openrsc.client.model.Sprite;
import com.openrsc.data.DataFileDecrypter;
import com.openrsc.data.DataOperations;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;
import orsc.Config;
import orsc.graphics.three.RSModel;
import orsc.graphics.three.Scene;
import orsc.graphics.three.SectorProvider;
import orsc.graphics.three.World;
import orsc.graphics.two.Fonts;
import orsc.graphics.two.HeadlessSurface;

/**
 * Headless driver for the ported OpenRSC software renderer.
 *
 * <p>Builds a {@code GraphicsController} pixel buffer (no AWT/applet), a
 * {@link Scene}, and a {@link World}, loads a 96×96 landscape region from the
 * {@code Authentic_Landscape.orsc} cache, points a camera at it, rasterizes,
 * and exposes the result as a {@link BufferedImage}.
 *
 * <p>This is the Tier-1 proof: it reproduces the stock client's login-screen
 * world render (an oblique fly-over of the Lumbridge sector) to validate the
 * offscreen render path end-to-end before we retarget the camera to a
 * top-down map projection and add scenery models.
 */
public final class WorldRenderer {

    /** RSC world units per tile. */
    public static final int TILE = 128;

    /** Sprite-archive base index of the ground/wall texture sprites. */
    private static final int SPRITE_TEXTURE = 3225;

    private final EntityHandler defs;
    private final HeadlessSurface surface;
    private final EntitySprites sprites;
    private final Scene scene;
    private final World world;
    /** The image's size, and the surface row its first row is. */
    private final int width;

    private final int height;
    private final int top;
    /** What a pixel nothing drew is filled with; {@link #SENTINEL} keeps it. */
    private int background = SENTINEL;
    /** The {@code groundItemVar} of the scenery placed on each tile, by {@link #tileKey}: what items there stand on. */
    private final Map<Integer, Integer> itemHeights = new HashMap<>();

    /** When true, fill sentinel hairlines left by the ortho texturer (see render). */
    private boolean inpaint = true;
    /** When true, draw floor-plan wall lines over the render (walls are edge-on otherwise). */
    private boolean drawWalls = false;
    /** When true, fill transparent (foliage) texels with the texture's dominant colour. */
    private boolean fillTransparentTexels = System.getenv("FILL_GAPS") != null;
    /** RSC minimap wall colour (0x606078 grey). */
    private static final Color WALL_COLOR = new Color(6316128);
    /** Perspective focal divisor (right-shift on depth). */
    private int projShift = 8;
    /** Projection scale (focal numerator, {@code m_A}); larger = region fills more pixels. */
    private int projScale;

    /**
     * The client's view of a world drawn from the cache at {@code cacheDir}: its custom sprites from the cache.
     *
     * <p>{@code S_WANT_CUSTOM_SPRITES} is derived from whether {@code video/Custom_Sprites.osar} is
     * present, NOT from the world's {@code custom_sprites} setting, and it must be set before the
     * definitions are made from it. Two reasons, and the second is a correctness trap:
     *
     * <ol>
     *   <li><b>HD art is wanted on every world</b>, authentic included — the custom pack replaces all
     *       55 shared textures with higher-resolution versions (128x128 / 64x64 vs 16x18) and adds 12
     *       more. This is a deliberate departure from what a stock Uranium client shows.</li>
     *   <li><b>The flag also gates the animation table.</b> Ids 229..565 of
     *       {@code EntityHandler.loadAnimationDefinitions()} sit behind it, but the server loads
     *       {@code NpcDefsCustom.json} unconditionally on EVERY world
     *       ({@code external/EntityHandler.load}), so every world has npc defs referencing ids up to
     *       538. Worse, {@code EntityHandler.getAnimationDef} answers an out-of-range id with
     *       {@code animations.get(0)} — {@code head1} — instead of null, so a truncated table renders
     *       silently WRONG rather than absent: every body/armour layer of an affected npc draws a
     *       HEAD. That is how Ultimate Ironman became a stack of tiny heads, and how authentic Bob
     *       silently lost his {@code woodcuttingcape} (anim 518). 15 npc defs are affected, 4 of them
     *       in every slot.</li>
     * </ol>
     *
     * <p>So a per-world flag would not make an authentic bake authentic — it would only re-break it.
     * Selecting authentic ART is a separate, currently-unimplementable concern: there is no authentic
     * sprite path for the npc/item/player atlases at all (those bakers throw without the {@code
     * .osar}). See {@code WorldProfile.customSprites()}.
     *
     * @param cacheDir directory containing {@code video/Authentic_Landscape.orsc},
     *     {@code video/Authentic_Sprites.orsc} and {@code video/Custom_Sprites.osar}
     */
    public static Config cacheConfig(String cacheDir) {
        Config config = new Config(cacheDir);
        boolean customPack = new File(cacheDir, "video" + File.separator + "Custom_Sprites.osar").exists();
        if (!customPack) {
            // Not fatal here (a terrain-only bake still works), but never let it be silent: the atlas
            // bakers will fail outright later, and anything that does run uses the truncated animation
            // table described above.
            System.err.println("[WorldRenderer] WARNING: no video/Custom_Sprites.osar under " + cacheDir
                    + " — falling back to authentic sprites. The animation table truncates to 229 entries, so"
                    + " npcs referencing higher ids (Ironman, Bunny, Duck, Gaia, ...) will render as heads,"
                    + " and the npc/item/player atlas bakes will fail.");
        }
        config.S_WANT_CUSTOM_SPRITES = customPack;
        return config;
    }

    /** The client's definitions as {@link #cacheConfig} has them, for code that reads them without a renderer. */
    public static EntityHandler defs(String cacheDir) {
        return new EntityHandler(cacheConfig(cacheDir), false);
    }

    /**
     * A renderer of the client's 2 by 2 sector window, with {@link #defs(String)}.
     *
     * @param cacheDir directory containing {@code video/Authentic_Landscape.orsc}
     *     and {@code video/Authentic_Sprites.orsc}
     */
    public WorldRenderer(String cacheDir, int width, int height) {
        this(defs(cacheDir), width, height, 2);
    }

    /**
     * A renderer of {@code width} by {@code height} pixels drawing {@code defs}' world, which loads {@code span} by
     * {@code span} sectors at a time (the client's own loads 2 by 2). Renderers may share {@code defs}.
     */
    public WorldRenderer(EntityHandler defs, int width, int height, int span) {
        this.defs = defs;
        this.width = width;
        this.height = height;
        // The rasteriser fills the rows from the centre's less half the surface's height up to the one before the
        // centre's plus half, leaving the last unfilled: the surface is a row or two taller than the image, which is
        // the rows between its first and its last, its centre the surface's.
        this.top = height % 2 == 0 ? 1 : 2;
        // spriteCount 4501 mirrors the stock client's sprite-archive sizing.
        this.surface = new HeadlessSurface(defs.config, width, 2 * (height / 2 + this.top), 4501);
        this.sprites = new EntitySprites(defs);
        this.surface.setEntityPainter(this.sprites);
        // The client's capacities for its 2 by 2 sectors, in proportion to the sectors held.
        this.scene = new Scene(this.surface, 25000 * span * span / 4, 50000 * span * span / 4, SPRITES);
        this.world = new World(this.scene, this.surface, defs, span);

        // Viewport / projection setup (mirrors mudclient.setMidpoints with the
        // in-game projection scale m_qd = 64). Allocates the scanline buffer and
        // sets the screen-space midpoint, so it must precede any render.
        this.projScale = width / 2;
        applyProjection();

        loadTextures();
        // The client's fonts, for the lines over heads and the damage on a hit splat; a cache without its library
        // draws neither.
        File library = new File(defs.config.cacheDir, "video" + File.separator + "library.orsc");
        if (library.isFile()) {
            Fonts.load(unpackArchive(library.getPath()));
        }
        if (!defs.config.S_WANT_CUSTOM_SPRITES) {
            sprites.loadAuthentic(surface);
        }
    }

    /**
     * Load the scene's texture table. With {@code S_WANT_CUSTOM_SPRITES}, from the custom spritepack in
     * {@code video/Custom_Sprites.osar} — that's what a live OpenRSC
     * client (e.g. Uranium) runs, and its "textures" pack is LARGER than the
     * stock 55-entry table: custom scenery models (fruit trees, berry bushes,
     * xmas tree, …) reference texture indices ≥ 55 and crash the rasterizer on
     * the smaller authentic table. Without it, or without the osar, from the authentic archive
     * (mirroring {@code mudclient.loadTexturesAuthentic()}), as the client does (mudclient.java:17210 at 273e630b6).
     */
    private void loadTextures() {
        if (defs.config.S_WANT_CUSTOM_SPRITES
                && surface.fillSpriteTree()
                && surface.spriteTree.get("textures") != null) {
            loadTexturesCustom();
        } else {
            loadTexturesAuthentic();
        }
    }

    /** Mirrors {@code mudclient.loadTextures()} (the custom-spritepack variant). */
    private void loadTexturesCustom() {
        var textures = surface.spriteTree.get("textures");
        int count = textures.size();
        scene.setFrustum(0, 11, 7, count);
        for (int i = 0; i < count; i++) {
            var entry = textures.get(String.valueOf(i));
            if (entry == null || entry.getFrames().length < 1) {
                throw new IllegalStateException("Missing custom texture " + i + " in Custom_Sprites.osar");
            }
            quantizeAndLoadTexture(i, entry.getFrames()[0].getSprite());
        }
        System.out.println("[WorldRenderer] custom textures loaded: " + count);
    }

    /**
     * Quantize each ground/wall texture sprite to a 256-colour dictionary and
     * register it with the scene's texture cache. Mirrors the stock client's
     * {@code mudclient.loadTexturesAuthentic()} — required before terrain
     * generation, since overlay tiles (water, paths, bridges) resolve their
     * colour through {@code Scene.resourceToColor} against these textures.
     */
    private void loadTexturesAuthentic() {
        int count = defs.textureCount();
        // Sizes the scene's texture-cache arrays (resourceDatabase, m_ec, m_i, ...).
        scene.setFrustum(0, 11, 7, count);

        for (int i = 0; i < count; i++) {
            if (!surface.loadSprite(SPRITE_TEXTURE + i, "texture")) {
                throw new IllegalStateException("Missing texture sprite " + i + " in cache");
            }
            quantizeAndLoadTexture(i, surface.sprites[SPRITE_TEXTURE + i]);
        }
    }

    /** The client's shared texture quantization (identical in both loadTextures variants). */
    private void quantizeAndLoadTexture(int i, Sprite sprite) {
        {
            int length = sprite.getWidth() * sprite.getHeight();
            int[] pixels = sprite.getPixels();

            int[] histogram = new int[32768];
            for (int k = 0; k < length; k++) {
                histogram[((pixels[k] & 0xf80000) >> 9) + ((pixels[k] & 0xf800) >> 6) + ((pixels[k] & 0xf8) >> 3)]++;
            }
            for (int p = 0; p < pixels.length; ++p) {
                if (pixels[p] == 0x000000) {
                    pixels[p] = 16711935; // magenta = transparent key
                }
            }

            int[] dictionary = new int[256];
            dictionary[0] = 0xff00ff;
            int[] temp = new int[256];
            for (int i1 = 0; i1 < histogram.length; i1++) {
                int j1 = histogram[i1];
                if (j1 > temp[255]) {
                    for (int k1 = 1; k1 < 256; k1++) {
                        if (j1 <= temp[k1]) {
                            continue;
                        }
                        for (int i2 = 255; i2 > k1; i2--) {
                            dictionary[i2] = dictionary[i2 - 1];
                            temp[i2] = temp[i2 - 1];
                        }
                        dictionary[k1] = ((i1 & 0x7c00) << 9) + ((i1 & 0x3e0) << 6) + ((i1 & 0x1f) << 3) + 0x40404;
                        temp[k1] = j1;
                        break;
                    }
                }
                histogram[i1] = -1;
            }

            byte[] indices = new byte[length];
            for (int l1 = 0; l1 < length; l1++) {
                int j2 = pixels[l1];
                int k2 = ((j2 & 0xf80000) >> 9) + ((j2 & 0xf800) >> 6) + ((j2 & 0xf8) >> 3);
                int l2 = histogram[k2];
                if (l2 == -1) {
                    int best = 0x3b9ac9ff;
                    int r = j2 >> 16 & 0xff;
                    int g = j2 >> 8 & 0xff;
                    int b = j2 & 0xff;
                    for (int c = 0; c < 256; c++) {
                        int d = dictionary[c];
                        int dr = r - (d >> 16 & 0xff);
                        int dg = g - (d >> 8 & 0xff);
                        int db = b - (d & 0xff);
                        int dist = dr * dr + dg * dg + db * db;
                        if (dist < best) {
                            best = dist;
                            l2 = c;
                        }
                    }
                    histogram[k2] = l2;
                }
                indices[l1] = (byte) l2;
            }
            if (fillTransparentTexels && temp[1] > 0) {
                // Fill transparent texels (palette index 0, the magenta key) with the
                // texture's dominant opaque colour (index 1, the most-common bucket).
                // Kills canopy/foliage see-through without altering texture detail; the
                // model geometry already fully covers the silhouette (proven solid).
                for (int l1 = 0; l1 < length; l1++) {
                    if (indices[l1] == 0) {
                        indices[l1] = (byte) 1;
                    }
                }
            }
            scene.loadTexture(i, dictionary, sprite.getSomething1() / 64 - 1, indices);
        }
    }

    /**
     * Inject a terrain source (e.g. the bot's JAG decode). Must be called before
     * {@link #loadRegion}. When set, the renderer ignores the {@code .orsc}
     * landscape entirely.
     */
    public void setSectorProvider(SectorProvider provider) {
        world.setSectorProvider(provider);
    }

    /**
     * Configure the projection: viewport scanlines, screen centre, focal divisor
     * ({@code rot1024_vp_src} = {@link #projShift}) and focal scale ({@code m_A} =
     * {@link #projScale}). Screen centre stays at the true frame midpoint while
     * the scale is independent, so the region can fill the frame at full
     * resolution. {@code shift} must be &lt;32 (Java masks shift counts to 5 bits;
     * a value like 64 silently becomes {@code >>0} = no perspective division).
     */
    private void applyProjection() {
        int halfW = width / 2;
        int halfH = surface.height2 / 2;
        scene.setMidpoints(halfH, true, surface.width2, projScale, halfH, projShift, halfW);
    }

    /** Set the perspective focal divisor. Larger zoom needs larger shift to keep framing. */
    public void setProjectionShift(int shift) {
        this.projShift = shift;
        applyProjection();
    }

    /**
     * Switch to orthographic projection (zero parallax — a true top-down view) at
     * the given world→screen scale (8.8 fixed point: screen px per world unit
     * &times; 256). One tile is 128 units, so px/tile = scale/2; the 96-tile
     * region spans {@code 48 * scale} px. Pass 0 to return to perspective.
     */
    public void setOrthographic(int scale) {
        scene.orthoScale = scale;
    }

    /**
     * Load the 3D scenery models from {@code models.orsc} into the world's model
     * cache (indexed by {@code GameObjectDef.modelID}). Required before
     * {@link #placeObjectClient}. Mirrors {@code mudclient.loadModels()}.
     */
    public void loadModels() {
        loadModels(false);
    }

    /**
     * Load the 3D scenery models, as {@link #loadModels()}, optionally double-sided.
     *
     * @param doubleSided duplicate every face reversed so geometry is visible from
     *     both sides. The live client does NOT do this — its scenery renders fine
     *     from straight down without it (proven in-game at pitch 768), and
     *     double-siding is what produced the black-disc trees in the earlier
     *     overhead-map attempt. Keep off for live-fidelity sprites.
     */
    public void loadModels(boolean doubleSided) {
        byte[] archive =
                unpackArchive(defs.config.cacheDir + File.separator + "video" + File.separator + "models.orsc");
        int count = defs.getModelCount();
        RSModel[] cache = new RSModel[count];
        int loaded = 0;
        for (int j = 0; j < count; j++) {
            int offset = DataOperations.getDataFileOffset(defs.getModelName(j) + ".ob3", archive);
            if (offset == 0) {
                cache[j] = new RSModel(1, 1);
            } else {
                cache[j] = new RSModel(archive, offset, true);
                if (doubleSided) {
                    cache[j].makeDoubleSided();
                }
                loaded++;
            }
        }
        world.setModelCache(cache);
        System.out.println("[WorldRenderer] models.orsc archive=" + archive.length + " bytes; modelCount=" + count
                + "; loaded=" + loaded);
    }

    /**
     * Place a scenery object with the live client's exact spawn recipe (see
     * {@link World#placeObjectClient}); pair with
     * {@link #removeLandscape} for isolated transparent-background sprites.
     */
    public RSModel placeObjectClient(int id, int localX, int localZ, int direction) {
        GameObjectDef def = defs.getObjectDef(id);
        if (def != null) {
            // An item lies on the first object placed at its tile, as the client finds it (PacketHandler.java:2848 at
            // 273e630b6).
            itemHeights.putIfAbsent(tileKey(localX, localZ), def.getGroundItemVar());
        }
        return world.placeObjectClient(id, localX, localZ, direction);
    }

    /** The {@code groundItemVar} items on local tile {@code localX, localZ} stand on; null for none. */
    public Integer itemLift(int localX, int localZ) {
        return itemHeights.get(tileKey(localX, localZ));
    }

    /** Sets what items on local tile {@code localX, localZ} stand on, as {@link #itemLift} reads it; null for none. */
    public void itemLift(int localX, int localZ, Integer lift) {
        if (lift == null) {
            itemHeights.remove(tileKey(localX, localZ));
        } else {
            itemHeights.put(tileKey(localX, localZ), lift);
        }
    }

    /** Model-override placement (scenery animation frames — firea2, torcha3…). */
    public RSModel placeObjectClient(int id, int localX, int localZ, int direction, int modelId) {
        return world.placeObjectClient(id, localX, localZ, direction, modelId);
    }

    /** Remove a model previously placed via {@link #placeObjectClient}. */
    public void removeModel(RSModel m) {
        world.removeModel(m);
    }

    /** Puts back a model {@link #removeModel} took out. */
    public void addModel(RSModel m) {
        world.addModel(m);
    }

    /** Places a boundary as the client does ({@link World#placeBoundaryClient}); null for an unknown id. */
    public RSModel placeBoundaryClient(int id, int localX, int localZ, int direction) {
        return world.placeBoundaryClient(id, localX, localZ, direction);
    }

    /** The definitions this draws with. */
    public EntityHandler defs() {
        return defs;
    }

    /** The engine World — for the mesh exporters (browser-viewer bake). */
    public World world() {
        return world;
    }

    /**
     * Dump the loaded texture set as t{i}.png (transparent key → alpha 0) for
     * the WebGL viewer. Uses the custom spritepack when present, mirroring
     * {@link #loadTextures()}'s source selection.
     */
    public int dumpTextures(File dir) throws IOException {
        dir.mkdirs();
        var textures = surface.spriteTree.get("textures");
        if (textures == null) {
            throw new IllegalStateException("texture dump currently requires the custom spritepack");
        }
        int count = textures.size();
        for (int i = 0; i < count; i++) {
            Sprite s = textures.get(String.valueOf(i)).getFrames()[0].getSprite();
            int w = s.getWidth();
            int h = s.getHeight();
            int[] px = s.getPixels();
            BufferedImage img = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
            for (int p = 0; p < w * h; p++) {
                int c = px[p];
                boolean transparent = c == 0 || (c & 0xFFFFFF) == 0xFF00FF;
                img.setRGB(p % w, p / w, transparent ? 0 : 0xFF000000 | c);
            }
            ImageIO.write(img, "png", new File(dir, "t" + i + ".png"));
        }
        return count;
    }

    /** Remove the ground/terrain geometry so only placed models rasterize. */
    public void removeLandscape() {
        world.removeLandscape();
    }

    /** Terrain elevation (world units) at local world-unit coords. */
    public int elevation(int worldX, int worldZ) {
        return world.getElevation(worldX, worldZ);
    }

    /**
     * Render with an explicit camera into an ARGB image: sentinel background →
     * fully transparent, everything else opaque. No inpainting (a transparent
     * pixel inside a canopy is legitimate — the map shows through, exactly like
     * the ground does in the live client).
     */
    public BufferedImage renderArgb(
            int camX, int camZ, int yElevationBias, int pitch1024, int yaw1024, int roll1024, int zoom) {
        boolean prevInpaint = this.inpaint;
        this.inpaint = false;
        try {
            draw(camX, -world.getElevation(camX, camZ) + yElevationBias, camZ, pitch1024, yaw1024, roll1024, zoom);
        } finally {
            this.inpaint = prevInpaint;
        }
        BufferedImage img = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
        // The image's own pixels, non-premultiplied ARGB, as setRGB would leave them.
        int[] out = ((DataBufferInt) img.getRaster().getDataBuffer()).getData();
        int[] px = surface.pixelData;
        int offset = top * width;
        for (int i = 0; i < out.length; i++) {
            int p = px[offset + i];
            out[i] = p == SENTINEL ? 0 : 0xFF000000 | p;
        }
        return img;
    }

    /**
     * Drop roofs and upper-storey walls so the overhead map of {@code floor} shows
     * building footprints (ground-floor walls) rather than rooftops or the walls
     * and chimneys of the storeys above it.
     */
    public void removeRoofs(int floor) {
        world.removeRoofs(floor);
    }

    /** Remove all wall geometry (edge-on shadows). */
    public void removeAllWalls() {
        world.removeAllWalls();
    }

    /** Read a stock-client {@code .orsc} blob: 6-byte (decmpLen, cmpLen) header + (bzip2) payload. */
    private static byte[] unpackArchive(String path) {
        try {
            byte[] raw = Files.readAllBytes(Path.of(path));
            int decmpLen = ((raw[0] & 0xFF) << 16) | ((raw[1] & 0xFF) << 8) | (raw[2] & 0xFF);
            int cmpLen = ((raw[3] & 0xFF) << 16) | ((raw[4] & 0xFF) << 8) | (raw[5] & 0xFF);
            byte[] payload = Arrays.copyOfRange(raw, 6, 6 + cmpLen);
            if (cmpLen != decmpLen) {
                byte[] out = new byte[decmpLen];
                DataFileDecrypter.unpackData(out, decmpLen, payload, cmpLen, 0);
                return out;
            }
            return payload;
        } catch (Exception e) {
            throw new IllegalStateException("Failed to read archive: " + path, e);
        }
    }

    /**
     * Load the landscape sectors around the given tile coordinate.
     *
     * @param tileX world tile X (sector = tileX/48)
     * @param tileZ world tile Z
     * @param plane floor (0..3)
     */
    public void loadRegion(int tileX, int tileZ, int plane) {
        world.loadSections(tileX, tileZ, plane);
        sprites.clear();
        itemHeights.clear();
    }

    /**
     * Drops the players, NPCs, ground items, projectiles and teleport bubbles {@link #addPlayer}, {@link #addNpc},
     * {@link #addItem}, {@link #addProjectile} and {@link #addTeleportBubble} added.
     */
    public void clearEntities() {
        scene.reduceSprites((byte) 67, scene.spriteCount());
        sprites.clear();
    }

    /**
     * Adds a player standing on local tile {@code tileX, tileZ}, facing {@code dir} (the client's 0 to 7, or 8 and 9
     * fighting on the left and the right): {@code layers} are the 12 worn layers' animation ids plus one, 0 for none;
     * {@code hair}, {@code top}, {@code bottom} and {@code skin} index the client's colour tables.
     */
    public void addPlayer(int tileX, int tileZ, int dir, int[] layers, int hair, int top, int bottom, int skin) {
        addPlayer(
                tileX * TILE + TILE / 2,
                tileZ * TILE + TILE / 2,
                dir,
                0,
                layers,
                hair,
                top,
                bottom,
                skin,
                Overhead.NONE);
    }

    /**
     * Adds a player at local world units {@code x, z} (a tile's centre is {@code tile * 128 + 64}), facing {@code dir}
     * as {@link #addPlayer(int, int, int, int[], int, int, int, int)}'s, in the walk-cycle frame its {@code stepFrame}
     * picks ({@link MobGait}), with {@code over} drawn over it.
     */
    public void addPlayer(
            int x,
            int z,
            int dir,
            int stepFrame,
            int[] layers,
            int hair,
            int top,
            int bottom,
            int skin,
            Overhead over) {
        sprites.players.add(new EntitySprites.Player(layers.clone(), hair, top, bottom, skin, dir, stepFrame, over));
        standing(EntitySprites.PLAYER + sprites.players.size() - 1, x, z, 0, 145, 220);
    }

    /** Adds NPC {@code id} standing on local tile {@code tileX, tileZ}, facing {@code dir} as a player's. */
    public void addNpc(int tileX, int tileZ, int dir, int id) {
        addNpc(tileX * TILE + TILE / 2, tileZ * TILE + TILE / 2, dir, 0, id, Overhead.NONE);
    }

    /** Adds NPC {@code id} at local world units {@code x, z}, as {@link #addPlayer(int, int, int, int, int[], int, int, int, int, Overhead)} a player. */
    public void addNpc(int x, int z, int dir, int stepFrame, int id, Overhead over) {
        sprites.npcs.add(new EntitySprites.Npc(id, dir, stepFrame, over));
        var def = defs.getNpcDef(id);
        standing(EntitySprites.NPC + sprites.npcs.size() - 1, x, z, 0, def.getCamera1(), def.getCamera2());
    }

    /** Sets the client's frame counter, a frame every 20 ms, which picks a fighter's frame of its stance. */
    public void setFrameCounter(int frameCounter) {
        sprites.frameCounter = frameCounter;
    }

    /** Adds ground item {@code id} lying on local tile {@code tileX, tileZ}: on the scenery there, as the client lifts it. */
    public void addItem(int tileX, int tileZ, int id) {
        if (id < 0) {
            return;
        }
        int lift = itemHeights.getOrDefault(tileKey(tileX, tileZ), 0);
        standing(EntitySprites.ITEM + id, tileX * TILE + TILE / 2, tileZ * TILE + TILE / 2, lift, 96, 64);
    }

    /** The frames a projectile flies, {@code mudclient.projectileMaxRange} (mudclient.java:203). */
    public static final int PROJECTILE_FRAMES = 40;

    /**
     * Adds projectile sprite {@code sprite} flying from local world units {@code fromX, fromZ} to {@code toX, toZ} with
     * {@code range} of its {@value #PROJECTILE_FRAMES} frames left, as the client places it: from 110 up at its caster to
     * half the height of NPC {@code casterNpcId} (0 for a player, as the client's players have) at its victim, along a
     * line (mudclient.java:5050-5116).
     */
    public void addProjectile(int fromX, int fromZ, int toX, int toZ, int casterNpcId, int sprite, int range) {
        var def = defs.getNpcDef(casterNpcId);
        if (sprite < 0
                || sprite >= EntitySprites.PROJECTILES
                || range <= 0
                || range > PROJECTILE_FRAMES
                || def == null
                || scene.spriteCount() >= SPRITES) {
            return;
        }
        int max = PROJECTILE_FRAMES;
        int fromY = -world.getElevation(fromX, fromZ) - 110;
        int toY = -world.getElevation(toX, toZ) - def.getCamera2() / 2;
        int x = (toX * (max - range) + fromX * range) / max;
        int y = (fromY * range + toY * (max - range)) / max;
        int z = ((max - range) * toZ + fromZ * range) / max;
        scene.drawSprite(EntitySprites.PROJECTILE + sprite, z, 0, x, y, 32, 32);
    }

    /**
     * Adds a teleport bubble of {@code kind} (0 a teleport, 1 a telegrab) on local tile {@code tileX, tileZ}, {@code
     * time} of its 51 frames in, as the client places it (mudclient.java:5160-5175, 12329-12341).
     */
    public void addTeleportBubble(int tileX, int tileZ, int kind, int time) {
        if ((kind != 0 && kind != 1) || time < 0 || time > 50 || scene.spriteCount() >= SPRITES) {
            return;
        }
        int x = 64 + TILE * tileX;
        int z = tileZ * TILE + 64;
        sprites.teleports.add(new int[] {kind, time});
        scene.drawSprite(
                EntitySprites.TELEPORT + sprites.teleports.size() - 1,
                z,
                0,
                x,
                -world.getElevation(x, z),
                128,
                kind == 0 ? 256 : 64);
    }

    /** A scene sprite standing at local world units {@code x, z}, on the ground there as the client stands it. */
    private void standing(int id, int x, int z, int lift, int spriteWidth, int spriteHeight) {
        if (scene.spriteCount() >= SPRITES) {
            return;
        }
        scene.drawSprite(id, z, 0, x, -world.getElevation(x, z) - lift, spriteWidth, spriteHeight);
    }

    private static int tileKey(int tileX, int tileZ) {
        return tileX << 16 | (tileZ & 0xFFFF);
    }

    /** Fills what nothing drew, after the inpainting, with {@code rgb}; {@link #SENTINEL} leaves it. */
    public void setBackground(int rgb) {
        this.background = rgb;
    }

    /**
     * Renders looking at local point {@code x, z} at height {@code y} (world units up), from {@code distance} away
     * along the view, into an image of the renderer's size.
     */
    public BufferedImage renderLookingAt(int x, int y, int z, int pitch1024, int yaw1024, int distance) {
        draw(x, -y, z, pitch1024, yaw1024, 0, distance);
        return toImage();
    }

    /**
     * Render with an explicit camera and return the pixel buffer as an image.
     *
     * @param camX,camZ camera target in LOCAL region units (0..96*128), as the
     *     stock login screen uses (independent of which sector was loaded)
     * @param pitch1024,yaw1024,roll1024 Euler angles in 1024ths of a turn
     * @param zoom camera pull-back distance
     */
    public BufferedImage render(
            int camX, int camZ, int yElevationBias, int pitch1024, int yaw1024, int roll1024, int zoom) {
        draw(camX, -world.getElevation(camX, camZ) + yElevationBias, camZ, pitch1024, yaw1024, roll1024, zoom);
        BufferedImage img = toImage();
        if (drawWalls) {
            // World→screen scale for ground-level points. Ortho: orthoScale/256.
            // Perspective straight-down: 2^shift/depth, with depth ≈ zoom for the
            // (uniform-depth) ground plane — so the overlay stays a linear map.
            double s = scene.orthoScale != 0 ? scene.orthoScale / 256.0 : (double) (1 << projShift) / zoom;
            drawWallOverlay(img, camX, camZ, s);
        }
        return img;
    }

    private void draw(int camX, int camY, int camZ, int pitch1024, int yaw1024, int roll1024, int zoom) {
        // Fog distance must exceed the camera-to-far-geometry distance (≈ zoom plus
        // the region's depth spread) so geometry isn't culled. A flat margin covers the region spread.
        int fog = zoom + 24000;
        scene.fogLandscapeDistance = fog;
        scene.fogEntityDistance = fog;
        scene.fogZFalloff = 1;
        scene.fogSmoothingStartDistance = fog;

        // Clear to a sentinel so the 3D scene's true coverage is unambiguous
        // (anything left as sentinel = not covered by a 3D polygon; e.g. the
        // minimap raster generateLandscapeModel draws into the top-left).
        Arrays.fill(surface.pixelData, SENTINEL);

        sprites.cameraRotation = (yaw1024 >> 2) & 255;
        sprites.beginFrame();
        scene.setCamera(camX, camY, camZ, pitch1024, yaw1024, roll1024, zoom);
        scene.endScene(0);

        int offset = top * width;
        if (inpaint) {
            inpaintSentinel(surface.pixelData, offset, width, height);
        }
        if (background != SENTINEL) {
            for (int i = offset; i < offset + width * height; i++) {
                if (surface.pixelData[i] == SENTINEL) {
                    surface.pixelData[i] = background;
                }
            }
        }
        // Over the finished scene, as the client draws it (mudclient.java:2750-2812).
        sprites.drawOverlay(surface);
    }

    /**
     * Draw the region's walls as floor-plan lines, projected with the same
     * straight-down orthographic transform as the 3D pass so they sit exactly on
     * the building floors. World→screen (pitch 768, yaw 0): {@code px = cx +
     * (worldX-camX)*s}, {@code py = cy - (worldZ-camZ)*s}, with {@code s =
     * orthoScale/256} and {@code (cx,cy)} the frame centre. Z is screen-inverted.
     */
    private void drawWallOverlay(BufferedImage img, int camX, int camZ, double s) {
        List<int[]> segments = world.collectWallSegments();
        double cx = width / 2.0;
        double cy = height / 2.0;
        Graphics2D g = img.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        g.setColor(WALL_COLOR);
        g.setStroke(new BasicStroke(Math.max(1f, (float) (s * 128 * 0.18))));
        for (int[] seg : segments) {
            int x1 = (int) Math.round(cx + (seg[0] * (double) TILE - camX) * s);
            int y1 = (int) Math.round(cy - (seg[1] * (double) TILE - camZ) * s);
            int x2 = (int) Math.round(cx + (seg[2] * (double) TILE - camX) * s);
            int y2 = (int) Math.round(cy - (seg[3] * (double) TILE - camZ) * s);
            g.drawLine(x1, y1, x2, y2);
        }
        g.dispose();
    }

    /** The players, NPCs and ground items a frame holds at most; any more are left out. */
    private static final int SPRITES = 4000;

    /** What a pixel nothing drew holds: never produced by the texturer (it skips this key). */
    public static final int SENTINEL = 0x00FF00FF;

    /**
     * Fill the 1-px sentinel hairlines that the texturer leaves where ortho U/V
     * drift samples a transparent texel at a polygon edge. A sentinel pixel with
     * enough non-sentinel 8-neighbours is an interior gap → replace it with their
     * average. Pixels in the large exterior block keep the sentinel (too few real
     * neighbours), so they remain croppable for tiling. A couple of passes close
     * 1–2 px seams without materially eroding the exterior boundary.
     */
    static void inpaintSentinel(int[] px, int offset, int w, int h) {
        // Only the sentinel pixels are visited, and each pass reads the image as the pass before left it: what a pass
        // fills is written once it has read every pixel it needs.
        int[] gaps = new int[64];
        int count = 0;
        for (int i = 0; i < w * h; i++) {
            if (px[offset + i] == SENTINEL) {
                if (count == gaps.length) {
                    gaps = Arrays.copyOf(gaps, count * 2);
                }
                gaps[count++] = i;
            }
        }
        int[] filled = new int[count];
        int[] fills = new int[count];
        for (int pass = 0; pass < 8 && count > 0; pass++) {
            int nFilled = 0;
            int left = 0;
            for (int k = 0; k < count; k++) {
                int i = gaps[k];
                int y = i / w;
                int x = i - y * w;
                int r = 0, g = 0, b = 0, n = 0;
                for (int dy = -1; dy <= 1; dy++) {
                    int ny = y + dy;
                    if (ny < 0 || ny >= h) {
                        continue;
                    }
                    for (int dx = -1; dx <= 1; dx++) {
                        int nx = x + dx;
                        if ((dx == 0 && dy == 0) || nx < 0 || nx >= w) {
                            continue;
                        }
                        int c = px[offset + ny * w + nx];
                        if (c == SENTINEL) {
                            continue;
                        }
                        r += (c >> 16) & 0xFF;
                        g += (c >> 8) & 0xFF;
                        b += c & 0xFF;
                        n++;
                    }
                }
                if (n >= 1) {
                    filled[nFilled] = i;
                    fills[nFilled++] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
                } else {
                    gaps[left++] = i;
                }
            }
            if (nFilled == 0) {
                break;
            }
            for (int k = 0; k < nFilled; k++) {
                px[offset + filled[k]] = fills[k];
            }
            count = left;
        }
    }

    private BufferedImage toImage() {
        BufferedImage img = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
        // surface.pixelData is packed 0x00RRGGBB, row-major; the image's own pixels, as setRGB would leave them.
        int[] out = ((DataBufferInt) img.getRaster().getDataBuffer()).getData();
        int[] px = surface.pixelData;
        int offset = top * width;
        for (int i = 0; i < out.length; i++) {
            out[i] = px[offset + i] & 0xFFFFFF;
        }
        return img;
    }

    /** Proof entrypoint: sweep camera pitch over the Lumbridge region to find top-down. */
    public static void main(String[] args) throws Exception {
        String cache = args.length > 0 ? args[0] : "../../openrsc/Client_Base/Cache";

        WorldRenderer r = new WorldRenderer(cache, 512, 512);
        // Lumbridge sector (h0x50y50).
        r.loadRegion(50 * 48 + 23, 50 * 48 + 23, 0);

        // Centre of the loaded 96x96 region, in local model units (96*128/2).
        int cx = 6144, cz = 6144;
        int[] pitches = {256, 384, 512, 640, 768, 896};
        for (int p : pitches) {
            BufferedImage img = r.render(cx, cz, 180, p, 0, 0, 4000);
            File f = new File("/tmp/td_pitch_" + p + ".png");
            ImageIO.write(img, "png", f);
            System.out.println("Wrote " + f.getAbsolutePath());
        }
    }
}
