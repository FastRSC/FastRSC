package fastrsc.tools.stockui;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.ItemDef;
import com.openrsc.client.model.Sprite;
import com.openrsc.data.DataFileDecrypter;
import com.openrsc.data.DataOperations;
import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import javax.imageio.ImageIO;
import openrsc.bot.render.WorldRenderer;

/**
 * Bakes the stock game GUI's assets (docs/2026-12-09-map-client.md §13.3) from the client's cache:
 *
 * <ul>
 *   <li>{@code ui.png}, {@code ui.json}: every sprite of the cache's {@code GUI}, {@code GUIutil} and {@code crowns}
 *       sets, its pixels as the client holds them once its {@code loadSprites} has laid the sprite packs its {@code
 *       config.txt} turns on over them (mudclient.java:14816-14856; a pixel of 0 is transparent), its shifts and its
 *       draw box;
 *   <li>{@code items.png}, {@code items.json}: each item's sprite the same way, and each item's sprite, picture mask and
 *       blue mask by id, with the bank note's and the certificate's;
 *   <li>{@code fonts.json}: the eight fonts the client loads, in its order ({@code mudclient.java:911-918}), each the
 *       {@code .jf} file's bytes;
 *   <li>{@code defs.json}: the client's spells (with and without {@code S_WANT_EQUIPMENT_TAB}, which renames the
 *       enchantments), prayers and item descriptions (which its trade and duel screens show), as its {@code
 *       EntityHandler} defines them;
 *   <li>{@code entities.json}: the client's NPCs, scenery and boundaries for the world menus ({@link ClientDefs});
 *   <li>{@code minimap-<landscape>-<plane>.png}, {@code minimap.json}: the client's own minimap of each landscape's
 *       floors, region by region, and the tests' captures of its minimap tab ({@link Minimap});
 *   <li>{@code collision-<landscape>-<plane>.bin}, {@code collision.json}: the collision flags the client's world
 *       computes from each floor's landscape alone, and the scenery's and boundaries' definitions its collision reads
 *       ({@link Collision}), which the page's walking reads (docs/2026-11-24-world-map.md §7.8); {@code walks.json},
 *       the client's own walks for its tests ({@link Walks}).
 * </ul>
 *
 * <pre>StockUiBake --cache &lt;Client_Base/Cache&gt; --client &lt;the client's classpath&gt; --out &lt;dir&gt;</pre>
 */
public final class StockUiBake {

    private static final int ATLAS_WIDTH = 1024;
    private static final List<String> FONTS =
            List.of("h11p", "h12b", "h12p", "h13b", "h14b", "h16b", "h20b", "h24b");
    private static final List<String> GUI_SETS = List.of("GUI", "GUIutil", "crowns");
    private static final String NOTE = "items:438";
    private static final String CERTIFICATE = "items:180";

    private StockUiBake() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> o = new LinkedHashMap<>();
        for (int i = 0; i + 1 < args.length; i += 2) {
            o.put(args[i], args[i + 1]);
        }
        String cache = required(o, "--cache");
        Path out = Files.createDirectories(Path.of(required(o, "--out")));
        List<URL> client = new ArrayList<>();
        for (String p : required(o, "--client").split(File.pathSeparator)) {
            client.add(Path.of(p).toUri().toURL());
        }

        EntityHandler defs = WorldRenderer.defs(cache);
        Map<String, Sprite> gui = new TreeMap<>(StockUiBake::byLocation);
        Map<String, Sprite> itemSprites = new TreeMap<>(StockUiBake::byLocation);
        StringBuilder items = new StringBuilder();
        // The client's own sprite tree, with the sprite packs its config.txt turns on, as players' clients load it.
        try (Minimap.Client sprites = new Minimap.Client(client, cache, false, true)) {
            for (String set : GUI_SETS) {
                var ids = sprites.spriteIds(set);
                if (ids == null) {
                    throw new IllegalStateException("the sprite archive has no " + set + " set");
                }
                for (String id : ids) {
                    Sprite s = sprites.sprite(set + ":" + id);
                    if (s != null) {
                        gui.put(set + ":" + id, s);
                    }
                }
            }
            for (int id = 0; id < defs.itemCount(); id++) {
                ItemDef def = defs.getItemDef(id);
                if (id > 0) {
                    items.append(',');
                }
                Sprite s = def == null ? null : sprites.sprite(def.getSpriteLocation());
                if (s == null) {
                    items.append("null");
                    continue;
                }
                itemSprites.put(def.getSpriteLocation(), s);
                items.append('[').append(quote(def.getSpriteLocation())).append(',').append(def.getPictureMask())
                        .append(',').append(def.getBlueMask()).append(']');
            }
            for (String loc : List.of(NOTE, CERTIFICATE)) {
                Sprite s = sprites.sprite(loc);
                if (s == null) {
                    throw new IllegalStateException("the sprite archive has no " + loc);
                }
                itemSprites.put(loc, s);
            }
        }
        writeAtlas(gui, out, "ui", "");
        writeAtlas(itemSprites, out, "items", ",\"note\":" + quote(NOTE) + ",\"certificate\":" + quote(CERTIFICATE)
                + ",\"items\":[" + items + "]");

        byte[] library = unpack(Path.of(cache, "video", "library.orsc"));
        StringBuilder fonts = new StringBuilder("{\"fonts\":[");
        for (int i = 0; i < FONTS.size(); i++) {
            byte[] font = DataOperations.loadData(FONTS.get(i) + ".jf", 0, library);
            if (font == null) {
                throw new IllegalStateException(FONTS.get(i) + ".jf missing from library.orsc");
            }
            fonts.append(i > 0 ? "," : "").append('{').append("\"name\":").append(quote(FONTS.get(i)))
                    .append(",\"data\":").append(quote(Base64.getEncoder().encodeToString(font))).append('}');
        }
        Files.writeString(out.resolve("fonts.json"), fonts.append("]}\n").toString());

        Files.writeString(out.resolve("defs.json"), clientDefs(client));
        ClientDefs.bake(client, out);

        Map<String, Sprite> all = new LinkedHashMap<>(gui);
        all.putAll(itemSprites);
        List<byte[]> fontBytes = new ArrayList<>();
        for (String f : FONTS) {
            fontBytes.add(DataOperations.loadData(f + ".jf", 0, library));
        }
        capture(client, all, defs, fontBytes, false, out.resolve("capture.png"));
        capture(client, all, defs, fontBytes, true, out.resolve("capture-interlace.png"));

        Minimap.bake(client, cache, out);
    }

    /**
     * The client's own 2D surface ({@code orsc.graphics.two.GraphicsController}, in its class loader) drawing {@link
     * Capture}'s scene with these sprites and fonts, into {@code file}, {@code interlace}d as F1 leaves it or not: what
     * the page's port must draw pixel for pixel (web/frontend's stock/surface.test.ts).
     */
    private static void capture(List<URL> client, Map<String, Sprite> sprites, EntityHandler defs, List<byte[]> fonts,
            boolean interlace, Path file) throws Exception {
        try (URLClassLoader loader = new URLClassLoader(client.toArray(URL[]::new), ClassLoader.getPlatformClassLoader())) {
            loader.loadClass("orsc.Config").getField("S_WANT_CUSTOM_SPRITES").setBoolean(null, true);
            Class<?> fontsClass = loader.loadClass("orsc.graphics.two.Fonts");
            for (byte[] f : fonts) {
                fontsClass.getMethod("addFont", byte[].class).invoke(null, (Object) f);
            }
            Class<?> spriteClass = loader.loadClass("com.openrsc.client.model.Sprite");
            Class<?> gc = loader.loadClass("orsc.graphics.two.GraphicsController");
            var make = gc.getDeclaredConstructor(int.class, int.class, int.class);
            make.setAccessible(true);
            Object surface = make.newInstance(Capture.WIDTH, Capture.HEIGHT, 1);
            gc.getField("loggedIn").setBoolean(surface, true);
            gc.getField("interlace").setBoolean(surface, interlace);
            Capture.Client target = new Capture.Client() {
                private Object sprite(String location) throws Exception {
                    Sprite s = sprites.get(location);
                    if (s == null) {
                        throw new IllegalStateException("no sprite " + location);
                    }
                    Object c = spriteClass.getConstructor(int[].class, int.class, int.class)
                            .newInstance(s.getPixels().clone(), s.getWidth(), s.getHeight());
                    spriteClass.getMethod("setRequiresShift", boolean.class).invoke(c, s.requiresShift());
                    spriteClass.getMethod("setShift", int.class, int.class).invoke(c, s.getXShift(), s.getYShift());
                    spriteClass.getMethod("setSomething", int.class, int.class)
                            .invoke(c, s.getSomething1(), s.getSomething2());
                    return c;
                }

                private void call(String name, Class<?>[] types, Object... args) throws Exception {
                    gc.getMethod(name, types).invoke(surface, args);
                }

                @Override
                public void box(int x, int y, int w, int h, int colour) throws Exception {
                    call("drawBox", new Class<?>[] {int.class, int.class, int.class, int.class, int.class}, x, y, w, h,
                            colour);
                }

                @Override
                public void boxAlpha(int x, int y, int w, int h, int colour, int alpha) throws Exception {
                    call("drawBoxAlpha", new Class<?>[] {int.class, int.class, int.class, int.class, int.class, int.class},
                            x, y, w, h, colour, alpha);
                }

                @Override
                public void border(int x, int w, int y, int h, int colour) throws Exception {
                    call("drawBoxBorder", new Class<?>[] {int.class, int.class, int.class, int.class, int.class}, x, w, y,
                            h, colour);
                }

                @Override
                public void gradient(int x, int y, int w, int h, int top, int bottom) throws Exception {
                    call("drawVerticalGradient",
                            new Class<?>[] {int.class, int.class, int.class, int.class, int.class, int.class}, x, y, w, h,
                            top, bottom);
                }

                @Override
                public void sprite(String location, int x, int y) throws Exception {
                    call("drawSprite", new Class<?>[] {spriteClass, int.class, int.class}, sprite(location), x, y);
                }

                @Override
                public void spriteAlpha(String location, int x, int y, int alpha) throws Exception {
                    call("a", new Class<?>[] {spriteClass, int.class, int.class, int.class, int.class},
                            sprite(location), 0, x, alpha, y);
                }

                @Override
                public void item(int id, int x, int y, int w, int h) throws Exception {
                    ItemDef def = defs.getItemDef(id);
                    call("drawSpriteClipping", new Class<?>[] {spriteClass, int.class, int.class, int.class, int.class,
                        int.class, int.class, int.class, boolean.class, int.class, int.class},
                            sprite(def.getSpriteLocation()), x, y, w, h, def.getPictureMask(), 0, def.getBlueMask(),
                            false, 0, 1);
                }

                @Override
                public void string(String s, int x, int y, int colour, int font) throws Exception {
                    call("drawString", new Class<?>[] {String.class, int.class, int.class, int.class, int.class}, s, x,
                            y, colour, font);
                }

                @Override
                public void clip(int left, int right, int bottom, int top) throws Exception {
                    call("setClip", new Class<?>[] {int.class, int.class, int.class, int.class}, left, right, bottom,
                            top);
                }

                @Override
                public void minimapSprite(String location, int y, int x, int scale, int rotation) throws Exception {
                    call("drawMinimapSprite", new Class<?>[] {spriteClass, int.class, int.class, int.class, int.class,
                        int.class}, sprite(location), y, x, 842218000, scale, rotation);
                }

                @Override
                public void minimapPixels(int[] pixels, int w, int h, int y, int x, int scale, int rotation)
                        throws Exception {
                    // As copyPixelDataToSurface makes the terrain's sprite (GraphicsController.java:1137-1146).
                    Object c = spriteClass.getConstructor(int[].class, int.class, int.class)
                            .newInstance(pixels.clone(), w, h);
                    spriteClass.getMethod("setShift", int.class, int.class).invoke(c, 0, 0);
                    spriteClass.getMethod("setRequiresShift", boolean.class).invoke(c, false);
                    spriteClass.getMethod("setSomething", int.class, int.class).invoke(c, w, h);
                    call("drawMinimapSprite", new Class<?>[] {spriteClass, int.class, int.class, int.class, int.class,
                        int.class}, c, y, x, 842218000, scale, rotation);
                }

                @Override
                public void circle(int x, int y, int radius, int colour, int alpha) throws Exception {
                    call("drawCircle", new Class<?>[] {int.class, int.class, int.class, int.class, int.class, int.class},
                            x, y, radius, colour, alpha, 0);
                }

                @Override
                public void pixel(int x, int y, int colour) throws Exception {
                    call("setPixel", new Class<?>[] {int.class, int.class, int.class}, x, y, colour);
                }
            };
            Capture.draw(target);
            int[] pixels = (int[]) gc.getField("pixelData").get(surface);
            BufferedImage image = new BufferedImage(Capture.WIDTH, Capture.HEIGHT, BufferedImage.TYPE_INT_RGB);
            image.setRGB(0, 0, Capture.WIDTH, Capture.HEIGHT, pixels, 0, Capture.WIDTH);
            if (!ImageIO.write(image, "png", file.toFile())) {
                throw new IOException("no PNG writer");
            }
        }
    }

    /**
     * The client's spells and prayers, from its own {@code EntityHandler} in a class loader of its own: client-render
     * has classes of the same names, without them.
     */
    private static String clientDefs(List<URL> client) throws Exception {
        StringBuilder json = new StringBuilder("{");
        for (boolean equipmentTab : new boolean[] {false, true}) {
            try (URLClassLoader loader = new URLClassLoader(client.toArray(URL[]::new), ClassLoader.getPlatformClassLoader())) {
                Class<?> config = loader.loadClass("orsc.Config");
                config.getField("S_WANT_EQUIPMENT_TAB").setBoolean(null, equipmentTab);
                Class<?> handler = loader.loadClass("com.openrsc.client.entityhandling.EntityHandler");
                invoke(handler, "loadSpellDefinitions");
                invoke(handler, "loadPrayerDefinitions");
                json.append(equipmentTab ? ",\"spellsEquipmentTab\":[" : "\"spells\":[");
                List<?> spells = (List<?>) field(handler, "spells");
                for (int i = 0; i < spells.size(); i++) {
                    Object s = spells.get(i);
                    json.append(i > 0 ? "," : "").append("{\"name\":").append(quote(string(s, "getName")))
                            .append(",\"description\":").append(quote(string(s, "getDescription")))
                            .append(",\"level\":").append(call(s, "getReqLevel"))
                            .append(",\"type\":").append(call(s, "getSpellType"))
                            .append(",\"runes\":[");
                    int r = 0;
                    for (Object e : (Iterable<?>) call(s, "getRunesRequired")) {
                        Map.Entry<?, ?> rune = (Map.Entry<?, ?>) e;
                        json.append(r++ > 0 ? "," : "").append('[').append(rune.getKey()).append(',')
                                .append(rune.getValue()).append(']');
                    }
                    json.append("]}");
                }
                json.append(']');
                if (!equipmentTab) {
                    json.append(",\"prayers\":[");
                    List<?> prayers = (List<?>) field(handler, "prayers");
                    for (int i = 0; i < prayers.size(); i++) {
                        Object p = prayers.get(i);
                        json.append(i > 0 ? "," : "").append("{\"name\":").append(quote(string(p, "getName")))
                                .append(",\"description\":").append(quote(string(p, "getDescription")))
                                .append(",\"level\":").append(call(p, "getReqLevel"))
                                .append(",\"drain\":").append(call(p, "getDrainRate")).append('}');
                    }
                    json.append(']');
                    invoke(handler, "loadItemDefinitions");
                    json.append(",\"itemDescriptions\":[");
                    List<?> items = (List<?>) field(handler, "items");
                    for (int i = 0; i < items.size(); i++) {
                        String d = string(items.get(i), "getDescription");
                        json.append(i > 0 ? "," : "").append(quote(d == null ? "" : d));
                    }
                    json.append("],\"itemNoteTypes\":[");
                    for (int i = 0; i < items.size(); i++) {
                        Object item = items.get(i);
                        json.append(i > 0 ? "," : "").append(item.getClass().getField("hasNoteType").getBoolean(item));
                    }
                    json.append(']');
                }
            }
        }
        return json.append("}\n").toString();
    }

    private static void invoke(Class<?> c, String name) throws Exception {
        Method m = c.getDeclaredMethod(name);
        m.setAccessible(true);
        m.invoke(null);
    }

    private static Object field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(null);
    }

    private static Object call(Object o, String name) throws Exception {
        Method m = o.getClass().getMethod(name);
        m.setAccessible(true);
        return m.invoke(o);
    }

    private static String string(Object o, String name) throws Exception {
        return (String) call(o, name);
    }

    /**
     * {@code sprites} packed in rows into {@code <name>.png} (a pixel of 0 transparent, any other opaque in its RGB) and
     * their boxes in {@code <name>.json}: by location, {@code [x, y, width, height, requiresShift, xShift, yShift,
     * something1, something2]}, the last two the client's names for the size the shifts are within.
     */
    private static void writeAtlas(Map<String, Sprite> sprites, Path out, String name, String extra)
            throws IOException {
        int x = 0;
        int y = 0;
        int row = 0;
        Map<String, int[]> at = new LinkedHashMap<>();
        for (Map.Entry<String, Sprite> e : sprites.entrySet()) {
            Sprite s = e.getValue();
            if (x + s.getWidth() > ATLAS_WIDTH) {
                x = 0;
                y += row;
                row = 0;
            }
            at.put(e.getKey(), new int[] {x, y});
            x += s.getWidth();
            row = Math.max(row, s.getHeight());
        }
        BufferedImage atlas = new BufferedImage(ATLAS_WIDTH, Math.max(1, y + row), BufferedImage.TYPE_INT_ARGB);
        StringBuilder json = new StringBuilder("{\"width\":" + ATLAS_WIDTH + ",\"height\":" + atlas.getHeight()
                + ",\"sprites\":{");
        int n = 0;
        for (Map.Entry<String, Sprite> e : sprites.entrySet()) {
            Sprite s = e.getValue();
            int[] p = at.get(e.getKey());
            int[] pixels = s.getPixels();
            for (int py = 0; py < s.getHeight(); py++) {
                for (int px = 0; px < s.getWidth(); px++) {
                    int v = pixels[py * s.getWidth() + px];
                    atlas.setRGB(p[0] + px, p[1] + py, v == 0 ? 0 : 0xFF000000 | v);
                }
            }
            json.append(n++ > 0 ? "," : "").append(quote(e.getKey())).append(":[").append(p[0]).append(',')
                    .append(p[1]).append(',').append(s.getWidth()).append(',').append(s.getHeight()).append(',')
                    .append(s.requiresShift() ? 1 : 0).append(',').append(s.getXShift()).append(',')
                    .append(s.getYShift()).append(',').append(s.getSomething1()).append(',')
                    .append(s.getSomething2()).append(']');
        }
        json.append('}').append(extra).append("}\n");
        if (!ImageIO.write(atlas, "png", out.resolve(name + ".png").toFile())) {
            throw new IOException("no PNG writer");
        }
        Files.writeString(out.resolve(name + ".json"), json.toString());
    }

    /** Locations in their set's order, then by number: {@code GUI:2} before {@code GUI:10}. */
    private static int byLocation(String a, String b) {
        String[] x = a.split(":", 2);
        String[] y = b.split(":", 2);
        int c = x[0].compareTo(y[0]);
        if (c != 0) {
            return c;
        }
        try {
            return Integer.compare(Integer.parseInt(x[1]), Integer.parseInt(y[1]));
        } catch (NumberFormatException e) {
            return x[1].compareTo(y[1]);
        }
    }

    /** The client's archive: a 6-byte header of the unpacked and packed lengths, then the bzip2-less payload. */
    private static byte[] unpack(Path path) throws IOException {
        byte[] raw = Files.readAllBytes(path);
        int unpacked = ((raw[0] & 0xFF) << 16) | ((raw[1] & 0xFF) << 8) | (raw[2] & 0xFF);
        int packed = ((raw[3] & 0xFF) << 16) | ((raw[4] & 0xFF) << 8) | (raw[5] & 0xFF);
        byte[] payload = Arrays.copyOfRange(raw, 6, 6 + packed);
        if (packed == unpacked) {
            return payload;
        }
        byte[] data = new byte[unpacked];
        DataFileDecrypter.unpackData(data, unpacked, payload, packed, 0);
        return data;
    }

    static String quote(String s) {
        StringBuilder q = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            switch (c) {
                case '"' -> q.append("\\\"");
                case '\\' -> q.append("\\\\");
                default -> {
                    if (c < 0x20) {
                        q.append(String.format("\\u%04x", (int) c));
                    } else {
                        q.append(c);
                    }
                }
            }
        }
        return q.append('"').toString();
    }

    private static String required(Map<String, String> o, String key) {
        String v = o.get(key);
        if (v == null) {
            throw new IllegalArgumentException("missing " + key);
        }
        return v;
    }
}
