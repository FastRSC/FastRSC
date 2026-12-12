package openrsc.maprender.bake;

import com.fasterxml.jackson.annotation.JsonInclude;
import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.NPCDef;
import com.openrsc.client.entityhandling.defs.extras.AnimationDef;
import com.openrsc.client.model.Sprite;
import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import openrsc.bot.render.WorldRenderer;
import orsc.graphics.two.HeadlessSurface;

/**
 * Bakes every NPC def's sprites into {@code npc-atlas.png} and {@code .json}, composed layer by layer
 * as the client draws an NPC. Each def gets orders 0 to 7, the eight facings relative to the camera,
 * and 8 and 9, the two combat stances; each order has 3 frames. Facings 5 to 7 are baked rather than
 * mirrored at draw time, since their layer order differs too.
 *
 * <p>A frame is drawn at {@code SCALE} of the def's sprite size and cropped to its visible pixels;
 * {@code ax, ay} is where the bottom centre of the draw box falls in the crop. Frames with the same pixels share one
 * place in the atlas.
 *
 * <p>{@code npc-atlas-low.png} is the same atlas at {@code 1 / lowFactor} the size, each pixel the middle of a
 * block: every frame starts on a block and is a block clear of the next, so a frame's coordinates in the full atlas,
 * divided by the atlas size, address the same frame in it.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6381">mudclient.drawNPC</a>
 */
public final class NpcSpriteAtlasBaker {

    /**
     * {@code w, h} are the def's sprite size, unscaled. {@code cs} and {@code ws} are its combat and
     * walk animation periods, {@code cw} the sideways shift of a fighter; {@code lvl} is the combat
     * level the client's menu shows, and {@code atk, lvl} are present only for attackable NPCs.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6404">mudclient.drawNPC</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L7845">mudclient.drawUiTab0</a>
     */
    @JsonInclude(JsonInclude.Include.NON_NULL)
    private record NpcMeta(
            int id,
            int w,
            int h,
            int cs,
            int ws,
            int cw,
            Integer atk,
            Integer lvl,
            String cmd1,
            String cmd2,
            String name) {}

    private record NpcFrame(int id, int o, int f, int x, int y, int w, int h, int ax, int ay) {}

    private record Atlas(
            long baked,
            double scale,
            int width,
            int height,
            int lowFactor,
            List<NpcMeta> npcs,
            List<NpcFrame> frames) {}

    record Composed(BufferedImage img, int ax, int ay) {}

    /**
     * The layer draw order for each facing row.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L93">mudclient.animDirLayer_To_CharLayer</a>
     */
    private static final int[][] LAYER_ORDER = {
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4},
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4},
        {11, 3, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4},
        {3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {4, 3, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {11, 4, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3},
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4, 3},
    };

    // Wide enough that the atlas stays within 8192 px on both sides, a common WebGL texture limit.
    private static final int ATLAS_WIDTH = 6144;

    /** How many times smaller the low atlas is on each side; frames sit on blocks of this many pixels. */
    private static final int LOW_FACTOR = 4;

    private static final int ORIGIN_X = 160;
    private static final int ORIGIN_Y = 32;
    /** Atlas pixels per engine unit of a def's sprite size; full size would exceed GPU texture limits. */
    private static final double SCALE = 0.3;

    /** Rebakes only this atlas: {@code NpcSpriteAtlasBaker [outDir] [clientCacheDir]}. */
    public static void main(String[] args) throws Exception {
        export(
                WorldRenderer.defs(args.length > 1 ? args[1] : "../../openrsc/Client_Base/Cache"),
                new File(args.length > 0 ? args[0] : "/tmp/npc-atlas"),
                System.out::println);
    }

    /**
     * Bakes {@code defs}' NPCs.
     *
     * @throws IllegalStateException when the cache has no custom sprite archive
     */
    public static void export(EntityHandler defs, File outDir, Consumer<String> log) throws Exception {
        export(defs, List.of(Sheet.all(outDir.toPath())), log);
    }

    /**
     * Bakes {@code defs}' NPCs into each of {@code sheets}, each frame drawn once; a sheet holds its NPCs' frames and
     * descriptions alone.
     *
     * @throws IllegalStateException when the cache has no custom sprite archive
     */
    public static void export(EntityHandler defs, List<Sheet> sheets, Consumer<String> log) throws Exception {
        HeadlessSurface surface = surface(defs);

        List<Frame> frames = new ArrayList<>();
        List<NpcMeta> meta = new ArrayList<>();
        List<Integer> skipped = new ArrayList<>();

        for (int id = 0; id < defs.npcCount(); id++) {
            if (!Sheet.anyTakes(sheets, id)) {
                continue;
            }
            NPCDef def = defs.getNpcDef(id);
            if (def == null) {
                skipped.add(id);
                continue;
            }
            boolean any = false;
            for (int order = 0; order < 10; order++) {
                for (int walk = 0; walk < 3; walk++) {
                    Composed c = compose(surface, defs, def, order, walk);
                    if (c == null) {
                        continue;
                    }
                    frames.add(new Frame(id, order, walk, c.img(), c.ax(), c.ay()));
                    any = true;
                }
            }
            if (any) {
                String cmd1 = def.getCommand1();
                String cmd2 = def.getCommand2();
                int lvl = (def.getStr() + def.getAtt() + def.getDef() + def.getHits()) / 4;
                meta.add(new NpcMeta(
                        id,
                        def.getCamera1(),
                        def.getCamera2(),
                        def.getCombatModel(),
                        def.getWalkModel(),
                        def.getCombatSprite(),
                        def.isAttackable() ? 1 : null,
                        def.isAttackable() ? lvl : null,
                        cmd1 == null || cmd1.isBlank() ? null : cmd1,
                        cmd2 == null || cmd2.isBlank() ? null : cmd2,
                        def.getName()));
            } else {
                skipped.add(id);
            }
        }

        for (Sheet sheet : sheets) {
            Files.createDirectories(sheet.dir());
            writeAtlas(
                    frames.stream().filter(f -> sheet.only().test(f.id())).toList(),
                    meta.stream().filter(m -> sheet.only().test(m.id())).toList(),
                    (int) skipped.stream().filter(sheet.only()::test).count(),
                    sheet.dir().toFile(),
                    log);
        }
    }

    private record Frame(int id, int order, int frame, BufferedImage img, int ax, int ay) {}

    private static void writeAtlas(
            List<Frame> frames, List<NpcMeta> meta, int skipped, File outDir, Consumer<String> log) throws Exception {
        // One place per distinct image: many defs share their sprites and colours.
        Map<PixelKey, Integer> uniqueByPixels = new HashMap<>();
        List<BufferedImage> unique = new ArrayList<>();
        int[] uniqueOf = new int[frames.size()];
        for (int i = 0; i < frames.size(); i++) {
            BufferedImage img = frames.get(i).img();
            uniqueOf[i] = uniqueByPixels.computeIfAbsent(new PixelKey(img), k -> {
                unique.add(img);
                return unique.size() - 1;
            });
        }
        Integer[] order = new Integer[unique.size()];
        for (int i = 0; i < order.length; i++) {
            order[i] = i;
        }
        Arrays.sort(order, (x, y) -> unique.get(y).getHeight() - unique.get(x).getHeight());
        int penX = LOW_FACTOR;
        int penY = LOW_FACTOR;
        int shelfH = 0;
        int[][] rects = new int[unique.size()][];
        for (int u : order) {
            int w = unique.get(u).getWidth();
            int h = unique.get(u).getHeight();
            if (penX + w + LOW_FACTOR > ATLAS_WIDTH) {
                penX = LOW_FACTOR;
                penY = alignUp(penY + shelfH + LOW_FACTOR);
                shelfH = 0;
            }
            rects[u] = new int[] {penX, penY};
            penX = alignUp(penX + w + LOW_FACTOR);
            shelfH = Math.max(shelfH, h);
        }
        int atlasH = alignUp(penY + shelfH + LOW_FACTOR);
        BufferedImage atlas = new BufferedImage(ATLAS_WIDTH, atlasH, BufferedImage.TYPE_INT_ARGB);
        for (int u = 0; u < unique.size(); u++) {
            atlas.getGraphics().drawImage(unique.get(u), rects[u][0], rects[u][1], null);
        }
        List<NpcFrame> frameMeta = new ArrayList<>(frames.size());
        for (int i = 0; i < frames.size(); i++) {
            Frame f = frames.get(i);
            int[] r = rects[uniqueOf[i]];
            frameMeta.add(new NpcFrame(
                    f.id(),
                    f.order(),
                    f.frame(),
                    r[0],
                    r[1],
                    f.img().getWidth(),
                    f.img().getHeight(),
                    f.ax(),
                    f.ay()));
        }
        BakePng.write(atlas, new File(outDir, "npc-atlas.png"));
        BakePng.write(shrink(atlas, LOW_FACTOR), new File(outDir, "npc-atlas-low.png"));
        BakeJson.MAPPER.writeValue(
                new File(outDir, "npc-atlas.json"),
                new Atlas(System.currentTimeMillis(), SCALE, ATLAS_WIDTH, atlasH, LOW_FACTOR, meta, frameMeta));
        log.accept("npc sprite atlas: " + meta.size() + " npcs, " + frames.size() + " frames (" + unique.size()
                + " distinct), " + ATLAS_WIDTH + "x" + atlasH + (skipped > 0 ? ", skipped " + skipped : "") + " -> "
                + outDir);
    }

    private static int alignUp(int v) {
        return (v + LOW_FACTOR - 1) / LOW_FACTOR * LOW_FACTOR;
    }

    /**
     * {@code img} a {@code factor} smaller on each side, each pixel its block's middle one: what nearest sampling of
     * the full atlas shows at that size.
     */
    static BufferedImage shrink(BufferedImage img, int factor) {
        int w = img.getWidth() / factor;
        int h = img.getHeight() / factor;
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                out.setRGB(x, y, img.getRGB(x * factor + factor / 2, y * factor + factor / 2));
            }
        }
        return out;
    }

    /** An image keyed by its size and pixels. */
    private static final class PixelKey {
        private final int w;
        private final int h;
        private final int[] px;
        private final int hash;

        PixelKey(BufferedImage img) {
            w = img.getWidth();
            h = img.getHeight();
            px = img.getRGB(0, 0, w, h, null, 0, w);
            hash = 31 * (31 * w + h) + Arrays.hashCode(px);
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof PixelKey k && k.w == w && k.h == h && Arrays.equals(k.px, px);
        }

        @Override
        public int hashCode() {
            return hash;
        }
    }

    /**
     * The surface {@link #compose} draws on, with the client's sprites loaded.
     *
     * @throws IllegalStateException when the cache has no custom sprite archive
     */
    static HeadlessSurface surface(EntityHandler defs) {
        HeadlessSurface surface = new HeadlessSurface(defs.config, 512, 512, 4501);
        if (!surface.fillSpriteTree()) {
            throw new IllegalStateException("Custom_Sprites.osar missing — npc frames unavailable");
        }
        return surface;
    }

    /** {@code def}'s frame {@code walk} of order {@code order}, as the atlas holds it; null when it draws nothing. */
    static Composed compose(HeadlessSurface surface, EntityHandler defs, NPCDef def, int order, int walk) {
        int set = order;
        int layerRow = order;
        boolean flip = false;
        if (set == 5) {
            set = 3;
            flip = true;
        } else if (set == 6) {
            set = 2;
            flip = true;
        } else if (set == 7) {
            set = 1;
            flip = true;
        } else if (order == 8 || order == 9) {
            // The client draws both combat stances with layer row 2 and mirrors stance B.
            set = 5;
            flip = order == 9;
            layerRow = 2;
        }
        int width1 = Math.max(1, (int) Math.round(def.getCamera1() * SCALE));
        int height = Math.max(1, (int) Math.round(def.getCamera2() * SCALE));
        int variantBase = set * 3 + walk;

        int[] passA = null;
        Arrays.fill(surface.pixelData, 0x000000);
        boolean drewAny = false;
        for (int pass = 0; pass < 2; pass++) {
            if (pass == 1) {
                passA = surface.pixelData.clone();
                Arrays.fill(surface.pixelData, 0xFFFFFF);
            }
            drewAny = false;
            for (int i = 0; i < 12; i++) {
                int layer = LAYER_ORDER[layerRow][i];
                int animId = def.getSprite(layer);
                if (animId < 0) {
                    continue;
                }
                AnimationDef anim = defs.getAnimationDef(animId);
                if (anim == null) {
                    continue;
                }
                if (set == 5 && !anim.hasA()) {
                    continue;
                }
                int variant = variantBase;
                if (flip && set >= 1 && set <= 3 && anim.hasF()) {
                    variant += 15;
                }
                Sprite sprite = surface.spriteSelectCustom(anim, variant);
                Sprite base = surface.spriteSelectCustom(anim, 0);
                if (sprite == null || base == null) {
                    continue;
                }
                int s1 = sprite.getSomething1();
                int s2 = sprite.getSomething2();
                int s3 = base.getSomething1();
                if (s1 == 0 || s2 == 0 || s3 == 0) {
                    continue;
                }
                int spriteWidth = (s1 * width1) / s3;
                int xOffset = -(spriteWidth - width1) / 2;
                int colorVariant = anim.getCharColour();
                int baseColor = 0;
                if (colorVariant == 1) {
                    baseColor = def.getSkinColour();
                    colorVariant = def.getHairColour();
                } else if (animId >= 230) {
                    baseColor = def.getSkinColour();
                } else if (colorVariant == 2) {
                    colorVariant = def.getTopColour();
                    baseColor = def.getSkinColour();
                } else if (colorVariant == 3) {
                    baseColor = def.getSkinColour();
                    colorVariant = def.getBottomColour();
                }
                surface.drawSpriteClipping(
                        sprite,
                        ORIGIN_X + xOffset,
                        ORIGIN_Y,
                        spriteWidth,
                        height,
                        colorVariant,
                        baseColor,
                        0,
                        flip,
                        0,
                        1);
                drewAny = true;
            }
        }
        if (!drewAny || passA == null) {
            return null;
        }

        // The same two-background alpha recovery as ItemSpriteAtlasBaker.compose.
        int[] passB = surface.pixelData;
        int[] argb = new int[512 * 512];
        int minX = 512;
        int minY = 512;
        int maxX = -1;
        int maxY = -1;
        for (int y = 0; y < 512; y++) {
            for (int x = 0; x < 512; x++) {
                int i = y * 512 + x;
                int b = passA[i];
                int w2 = passB[i];
                int dr = ((w2 >> 16) & 255) - ((b >> 16) & 255);
                int dg = ((w2 >> 8) & 255) - ((b >> 8) & 255);
                int db = (w2 & 255) - (b & 255);
                int a255 = 255 - (Math.max(0, dr) + Math.max(0, dg) + Math.max(0, db)) / 3;
                if (a255 < 10) {
                    continue;
                }
                int r = Math.min(255, ((b >> 16) & 255) * 255 / a255);
                int g = Math.min(255, ((b >> 8) & 255) * 255 / a255);
                int bb = Math.min(255, (b & 255) * 255 / a255);
                argb[i] = (a255 << 24) | (r << 16) | (g << 8) | bb;
                if (x < minX) {
                    minX = x;
                }
                if (x > maxX) {
                    maxX = x;
                }
                if (y < minY) {
                    minY = y;
                }
                if (y > maxY) {
                    maxY = y;
                }
            }
        }
        if (maxX < 0) {
            return null;
        }
        int w = maxX - minX + 1;
        int h = maxY - minY + 1;
        BufferedImage img = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int p = argb[(minY + y) * 512 + (minX + x)];
                if (p != 0) {
                    img.setRGB(x, y, p);
                }
            }
        }
        return new Composed(img, ORIGIN_X + width1 / 2 - minX, ORIGIN_Y + height - minY);
    }

    private NpcSpriteAtlasBaker() {}
}
