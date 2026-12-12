package openrsc.maprender.bake;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.ItemDef;
import com.openrsc.client.model.Sprite;
import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;
import openrsc.bot.api.stats.Skill;
import openrsc.bot.render.WorldRenderer;
import orsc.graphics.two.HeadlessSurface;

/**
 * Bakes every item's ground sprite into {@code item-atlas.png} and {@code .json}: drawn as the client
 * draws an item on the ground, then cropped to its visible pixels. Each frame's {@code ax, ay} is
 * where the bottom centre of the client's draw box falls in the crop. Also packs the client's two
 * damage bubbles ({@code splat-red}, {@code splat-blue}), its PK skull ({@code skull}), projectiles 0
 * to 5 ({@code projectile-N}), each skill's icon ({@code skill-<name>}, the {@link Skill} in lower
 * case; Harvesting, which the cache has none for, gets the cabbage), and the panels' tab icons: the
 * client's inventory and stats tabs ({@code tab-inventory}, {@code tab-stats}) and the custom client's
 * equipment one ({@code tab-equipment}), side by side into {@code sprites.png}, each one's box in it
 * by name in {@code sprites.json}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6116">mudclient.drawItemAt</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/com/openrsc/client/entityhandling/EntityHandler.java#L432">EntityHandler.loadGUIParts</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/com/openrsc/client/entityhandling/EntityHandler.java#L431">EntityHandler.loadGUIParts: the skull, GUI:10</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/com/openrsc/client/entityhandling/EntityHandler.java#L346">EntityHandler.loadProjectiles</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/com/openrsc/client/entityhandling/EntityHandler.java#L438-L439">EntityHandler.loadGUIParts: the skills and bag tab bars, GUI:3 and GUI:1</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/com/openrsc/client/entityhandling/EntityHandler.java#L478">EntityHandler.loadGUIParts: the bank's equipment toggle, GUI:41</a>
 */
public final class ItemSpriteAtlasBaker {

    private record ItemFrame(int id, int x, int y, int w, int h, int ax, int ay) {}

    private record Atlas(long baked, int width, int height, List<ItemFrame> frames) {}

    private record Composed(BufferedImage img, int ax, int ay) {}

    private static final int ATLAS_WIDTH = 2048;
    private static final int PADDING = 1;
    private static final int ORIGIN_X = 160;
    private static final int ORIGIN_Y = 32;
    // The size the client draws a ground item at.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L5152
    private static final int ITEM_W = 96;

    private static final int ITEM_H = 64;

    /**
     * A tab of the client's tab bar: the 32-pixel square a click on it lands in, from the bar's left edge. The bar is
     * drawn at the screen's right edge less 248, a pixel row down from where the clicks are read, the inventory tab's
     * square 35 from the right edge and the stats tab's 101.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L8017">mudclient.drawUiTab1: the bag tab bar at width - 248</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L10923">mudclient: the skills tab bar at width - 248</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L13891-L13907">mudclient.handleTabUIClick: the tabs' squares</a>
     */
    private static final int TAB = 32;

    private static final int INVENTORY_TAB_X = 248 - 35;
    private static final int STATS_TAB_X = 248 - 101;
    /** The tab bar's label band. */
    private static final int BAND = 0x000081;

    // The cache has no Harvesting icon: the cabbage's item sprite stands in for it.
    private static final Map<Skill, String> SKILL_ICON_STAND_INS = Map.of(Skill.HARVESTING, "items:18");

    /** Rebakes only this atlas: {@code ItemSpriteAtlasBaker [outDir] [clientCacheDir]}. */
    public static void main(String[] args) throws Exception {
        export(
                WorldRenderer.defs(args.length > 1 ? args[1] : "../../openrsc/Client_Base/Cache"),
                new File(args.length > 0 ? args[0] : "/tmp/item-atlas"),
                System.out::println);
    }

    /**
     * Bakes {@code defs}' items.
     *
     * @throws IllegalStateException when the cache has no custom sprite archive
     */
    public static void export(EntityHandler defs, File outDir, Consumer<String> log) throws Exception {
        export(defs, List.of(Sheet.all(outDir.toPath())), log);
    }

    /**
     * Bakes {@code defs}' items into each of {@code sheets}, each item drawn once; every sheet gets the GUI sprites.
     *
     * @throws IllegalStateException when the cache has no custom sprite archive
     */
    public static void export(EntityHandler defs, List<Sheet> sheets, Consumer<String> log) throws Exception {
        HeadlessSurface surface = new HeadlessSurface(defs.config, 512, 512, 4501);
        if (!surface.fillSpriteTree()) {
            throw new IllegalStateException("Custom_Sprites.osar missing — item frames unavailable");
        }

        List<Frame> frames = new ArrayList<>();
        List<Integer> skipped = new ArrayList<>();
        for (int id = 0; id < defs.itemCount(); id++) {
            if (!Sheet.anyTakes(sheets, id)) {
                continue;
            }
            ItemDef def = defs.getItemDef(id);
            Composed c = def == null ? null : compose(surface, def);
            if (c == null) {
                skipped.add(id);
                continue;
            }
            frames.add(new Frame(id, c.img(), c.ax(), c.ay()));
        }
        Map<String, BufferedImage> sprites = sprites(surface, log);
        for (Sheet sheet : sheets) {
            Files.createDirectories(sheet.dir());
            File outDir = sheet.dir().toFile();
            writeAtlas(
                    frames.stream().filter(f -> sheet.only().test(f.id())).toList(),
                    (int) skipped.stream().filter(sheet.only()::test).count(),
                    outDir,
                    log);
            writeSprites(sprites, outDir);
        }
    }

    private record Frame(int id, BufferedImage img, int ax, int ay) {}

    private static void writeAtlas(List<Frame> sheetFrames, int skipped, File outDir, Consumer<String> log)
            throws Exception {
        List<Frame> frames = new ArrayList<>(sheetFrames);
        frames.sort((a, b) -> b.img().getHeight() - a.img().getHeight());
        int penX = PADDING;
        int penY = PADDING;
        int shelfH = 0;
        List<int[]> rects = new ArrayList<>(frames.size());
        for (Frame f : frames) {
            int w = f.img().getWidth();
            int h = f.img().getHeight();
            if (penX + w + PADDING > ATLAS_WIDTH) {
                penX = PADDING;
                penY += shelfH + PADDING;
                shelfH = 0;
            }
            rects.add(new int[] {penX, penY});
            penX += w + PADDING;
            shelfH = Math.max(shelfH, h);
        }
        int atlasH = penY + shelfH + PADDING;
        BufferedImage atlas = new BufferedImage(ATLAS_WIDTH, atlasH, BufferedImage.TYPE_INT_ARGB);
        List<ItemFrame> meta = new ArrayList<>(frames.size());
        for (int i = 0; i < frames.size(); i++) {
            Frame f = frames.get(i);
            int[] r = rects.get(i);
            atlas.getGraphics().drawImage(f.img(), r[0], r[1], null);
            meta.add(new ItemFrame(
                    f.id(), r[0], r[1], f.img().getWidth(), f.img().getHeight(), f.ax(), f.ay()));
        }
        BakePng.write(atlas, new File(outDir, "item-atlas.png"));
        BakeJson.MAPPER.writeValue(
                new File(outDir, "item-atlas.json"), new Atlas(System.currentTimeMillis(), ATLAS_WIDTH, atlasH, meta));
        log.accept("item sprite atlas: " + frames.size() + " items, " + ATLAS_WIDTH + "x" + atlasH
                + (skipped > 0 ? ", skipped " + skipped : "") + " -> " + outDir);
    }

    private static Map<String, BufferedImage> sprites(HeadlessSurface surface, Consumer<String> log) {
        Map<String, BufferedImage> sprites = new LinkedHashMap<>();
        sprites.put("splat-red", bakeGuiSprite(surface, "GUI:8"));
        sprites.put("splat-blue", bakeGuiSprite(surface, "GUI:9"));
        sprites.put("skull", bakeGuiSprite(surface, "GUI:10"));
        sprites.put("tab-inventory", tabOf(bakeGuiSprite(surface, "GUI:1"), INVENTORY_TAB_X));
        sprites.put("tab-stats", tabOf(bakeGuiSprite(surface, "GUI:3"), STATS_TAB_X));
        sprites.put("tab-equipment", crop(bakeGuiSprite(surface, "GUI:41")));
        for (int i = 0; i <= 5; i++) {
            try {
                sprites.put("projectile-" + i, bakeGuiSprite(surface, "projectiles:" + i));
            } catch (IllegalStateException e) {
                log.accept("projectile sprite " + i + " missing: " + e.getMessage());
            }
        }
        // The cache's skill_icons hold the overall icon at 0 and skill i's at i + 1, up to Runecraft.
        int iconSize = 0;
        for (Skill skill : Skill.values()) {
            Sprite icon = surface.spriteSelectCustomLoc("skill_icons:" + (skill.id + 1));
            if (icon != null) {
                BufferedImage img = bakeGuiSprite(surface, icon);
                iconSize = Math.max(iconSize, Math.max(img.getWidth(), img.getHeight()));
                sprites.put(skillSprite(skill), img);
            }
        }
        for (Map.Entry<Skill, String> standIn : SKILL_ICON_STAND_INS.entrySet()) {
            Sprite sprite = surface.spriteSelectCustomLoc(standIn.getValue());
            if (iconSize > 0 && sprite != null) {
                sprites.putIfAbsent(
                        skillSprite(standIn.getKey()), fitSquare(crop(bakeGuiSprite(surface, sprite)), iconSize));
            }
        }
        return sprites;
    }

    /**
     * The tab bar's tab at {@code x}: its {@link #TAB}-pixel square without the bar's own pixels, its label band's
     * navy and the shade behind the tabs (drawn translucent), cropped to the icon left.
     */
    private static BufferedImage tabOf(BufferedImage bar, int x) {
        BufferedImage tab = new BufferedImage(TAB, Math.min(TAB, bar.getHeight()), BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < tab.getHeight(); y++) {
            for (int i = 0; i < TAB; i++) {
                int argb = bar.getRGB(x + i, y);
                if ((argb >>> 24) == 0xFF && (argb & 0xFFFFFF) != BAND) {
                    tab.setRGB(i, y, argb);
                }
            }
        }
        return crop(tab);
    }

    private static String skillSprite(Skill skill) {
        return "skill-" + skill.name().toLowerCase(Locale.ROOT);
    }

    private static BufferedImage crop(BufferedImage img) {
        int minX = img.getWidth();
        int minY = img.getHeight();
        int maxX = -1;
        int maxY = -1;
        for (int y = 0; y < img.getHeight(); y++) {
            for (int x = 0; x < img.getWidth(); x++) {
                if ((img.getRGB(x, y) >>> 24) != 0) {
                    minX = Math.min(minX, x);
                    minY = Math.min(minY, y);
                    maxX = Math.max(maxX, x);
                    maxY = Math.max(maxY, y);
                }
            }
        }
        return maxX < 0 ? img : img.getSubimage(minX, minY, maxX - minX + 1, maxY - minY + 1);
    }

    // Shrunk to fit and centred in a size-pixel square: each pixel the average of the opaque pixels it covers, and
    // opaque only where they cover at least half of it, so the edges stay hard as the cache's own icons' are.
    private static BufferedImage fitSquare(BufferedImage img, int size) {
        double scale = Math.min(1, Math.min((double) size / img.getWidth(), (double) size / img.getHeight()));
        int w = Math.max(1, (int) Math.round(img.getWidth() * scale));
        int h = Math.max(1, (int) Math.round(img.getHeight() * scale));
        int samples = 8;
        BufferedImage out = new BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB);
        for (int ty = 0; ty < h; ty++) {
            for (int tx = 0; tx < w; tx++) {
                int opaque = 0;
                long r = 0;
                long g = 0;
                long b = 0;
                for (int sy = 0; sy < samples; sy++) {
                    for (int sx = 0; sx < samples; sx++) {
                        int x = Math.min(img.getWidth() - 1, (int) ((tx + (sx + 0.5) / samples) / scale));
                        int y = Math.min(img.getHeight() - 1, (int) ((ty + (sy + 0.5) / samples) / scale));
                        int argb = img.getRGB(x, y);
                        if ((argb >>> 24) >= 128) {
                            opaque++;
                            r += (argb >> 16) & 255;
                            g += (argb >> 8) & 255;
                            b += argb & 255;
                        }
                    }
                }
                if (opaque * 2 >= samples * samples) {
                    int rgb = (int) (r / opaque) << 16 | (int) (g / opaque) << 8 | (int) (b / opaque);
                    out.setRGB((size - w) / 2 + tx, (size - h) / 2 + ty, 0xFF000000 | rgb);
                }
            }
        }
        return out;
    }

    /** A sprite's box in {@code sprites.png}, in pixels. */
    private record SpriteBox(int x, int y, int w, int h) {}

    private record Sprites(int width, int height, Map<String, SpriteBox> sprites) {}

    // Side by side, a pixel apart, top-aligned.
    private static void writeSprites(Map<String, BufferedImage> sprites, File outDir) throws Exception {
        int width = 0;
        int height = 1;
        for (BufferedImage img : sprites.values()) {
            width += img.getWidth() + PADDING;
            height = Math.max(height, img.getHeight());
        }
        BufferedImage sheet = new BufferedImage(Math.max(1, width), height, BufferedImage.TYPE_INT_ARGB);
        Map<String, SpriteBox> boxes = new LinkedHashMap<>();
        int x = 0;
        for (Map.Entry<String, BufferedImage> e : sprites.entrySet()) {
            BufferedImage img = e.getValue();
            sheet.getGraphics().drawImage(img, x, 0, null);
            boxes.put(e.getKey(), new SpriteBox(x, 0, img.getWidth(), img.getHeight()));
            x += img.getWidth() + PADDING;
        }
        BakePng.write(sheet, new File(outDir, "sprites.png"));
        BakeJson.MAPPER.writeValue(new File(outDir, "sprites.json"), new Sprites(sheet.getWidth(), height, boxes));
    }

    private static BufferedImage bakeGuiSprite(HeadlessSurface surface, String loc) {
        Sprite sprite = surface.spriteSelectCustomLoc(loc);
        if (sprite == null) {
            throw new IllegalStateException("GUI sprite missing: " + loc);
        }
        return bakeGuiSprite(surface, sprite);
    }

    private static BufferedImage bakeGuiSprite(HeadlessSurface surface, Sprite sprite) {
        int w = sprite.getSomething1();
        int h = sprite.getSomething2();
        int[] passA = null;
        Arrays.fill(surface.pixelData, 0x000000);
        for (int pass = 0; pass < 2; pass++) {
            if (pass == 1) {
                passA = surface.pixelData.clone();
                Arrays.fill(surface.pixelData, 0xFFFFFF);
            }
            surface.drawSpriteClipping(sprite, ORIGIN_X, ORIGIN_Y, w, h, 0, 0, 0, false, 0, 1);
        }
        int[] passB = surface.pixelData;
        BufferedImage img = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int i = (ORIGIN_Y + y) * 512 + ORIGIN_X + x;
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
                img.setRGB(x, y, (a255 << 24) | (r << 16) | (g << 8) | bb);
            }
        }
        return img;
    }

    private static Composed compose(HeadlessSurface surface, ItemDef def) {
        Sprite sprite = surface.spriteSelectCustomItem(def);
        if (sprite == null) {
            return null;
        }
        int[] passA = null;
        Arrays.fill(surface.pixelData, 0x000000);
        for (int pass = 0; pass < 2; pass++) {
            if (pass == 1) {
                passA = surface.pixelData.clone();
                Arrays.fill(surface.pixelData, 0xFFFFFF);
            }
            surface.drawSpriteClipping(
                    sprite,
                    ORIGIN_X,
                    ORIGIN_Y,
                    ITEM_W,
                    ITEM_H,
                    def.getPictureMask(),
                    0,
                    def.getBlueMask(),
                    false,
                    0,
                    1);
        }
        // Drawn over black, then over white: a pixel's alpha is 1 - (white - black) / 255 and its
        // colour the black pass divided by that, so black and translucent pixels both survive.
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
        return new Composed(img, ORIGIN_X + ITEM_W / 2 - minX, ORIGIN_Y + ITEM_H - minY);
    }

    private ItemSpriteAtlasBaker() {}
}
