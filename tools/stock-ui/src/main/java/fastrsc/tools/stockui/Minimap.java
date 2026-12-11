package fastrsc.tools.stockui;

import com.openrsc.client.model.Sprite;
import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.ZipFile;
import javax.imageio.ImageIO;

/**
 * The client's own minimap (docs/2026-12-09-map-client.md §13.3), from Client_Base's {@code World} in a class loader of
 * its own, set up as mudclient sets up its world (mudclient.java:17788-17799): for each region the client can load,
 * {@code World.loadSections} draws the region's minimap sprite (World.java:509-891), which is kept pixel for pixel.
 *
 * <p>Each floor of each landscape is one image, {@code minimap-<landscape>-<plane>.png}, in the sprite's own layout: an
 * image row is along a tile's x, three rows a tile, a column along its z ({@code copyPixelDataToSurface},
 * GraphicsController.java:1131-1139, reads the surface column by column). A region's tiles at x 0 are drawn without
 * their neighbours at x − 1, and those at z 0 without theirs at z − 1, so they can differ from the same tiles drawn
 * further into another region; every other pixel is the same in every region that draws it. So the image holds:
 *
 * <pre>
 *   the interior: every region's pixels but those    | 3 columns a region: its z-0 tiles
 *   3 rows a region: its x-0 tiles                   | 3 × 3 a region: its corner tile
 * </pre>
 *
 * and a region's sprite is its 285 × 285 square of the interior with its x-0 rows, z-0 columns and corner put back
 * (web/frontend's {@code stock/minimapTerrain.ts}). The bake fails if any region's pixel is not the one the image gives
 * back.
 *
 * <p>{@code minimap.json} has each landscape's regions, and the tests' captures: the client's own {@code
 * drawUiTabMinimap} for each of {@link #TABS} ({@code minimap-tab-<n>.png}), and a few regions' sprites as the client
 * holds them ({@code minimap-region-<n>.png}).
 */
final class Minimap {

    /** The sprite's side: the region's 95 drawn tiles at 3 px (World.java:891). */
    static final int SIDE = 285;
    /** The world's offsets and floor height the server sends (PacketHandler.java:1974-1978). */
    static final int OFFSET_X = 2304;
    static final int OFFSET_Z = 1776;
    static final int FLOOR_HEIGHT = 944;
    static final int PLANES = 4;
    /** The client's game surface: its width and height, which mudclient makes 12 taller (mudclient.java:17585). */
    static final int WIDTH = 512;
    static final int HEIGHT = 346;
    private static final Pattern SECTION = Pattern.compile("h(\\d+)x(\\d+)y(\\d+)");

    /** The landscapes, as {@code S_WANT_CUSTOM_LANDSCAPE} picks their archive (World.java:80-85). */
    enum Landscape {
        AUTHENTIC("Authentic_Landscape.orsc"),
        CUSTOM("Custom_Landscape.orsc");

        final String archive;

        Landscape(String archive) {
            this.archive = archive;
        }

        String key() {
            return name().toLowerCase(Locale.ROOT);
        }
    }

    /**
     * A minimap tab the client draws for the tests: its region loaded at {@code loadAt}, the character at {@code self}
     * (in the region, which the client keeps while the character is in its bounds), the camera at {@code rotation}, and
     * the dots. Tiles, absolute, z with its plane's 944s.
     */
    record Tab(Landscape landscape, int[] loadAt, int[] self, int rotation, int[][] npcs, int[][] players,
            int[][] items, int[][] objects) {}

    /**
     * Lumbridge with every kind of dot; its bridge over the river; Varrock turned, in both landscapes; upstairs;
     * underground; a region's x-0 and z-0 edge, walked to.
     */
    static final List<Tab> TABS = List.of(
            new Tab(Landscape.CUSTOM, new int[] {122, 650}, new int[] {122, 650}, 128,
                    new int[][] {{125, 652}, {118, 641}, {131, 660}},
                    new int[][] {{119, 646, 0}, {124, 645, 1}, {122, 650, 1}},
                    new int[][] {{122, 654}, {127, 647}},
                    new int[][] {{117, 650}, {120, 657}}),
            new Tab(Landscape.CUSTOM, new int[] {107, 656}, new int[] {107, 656}, 200,
                    new int[0][], new int[0][], new int[0][], new int[0][]),
            new Tab(Landscape.CUSTOM, new int[] {132, 507}, new int[] {132, 507}, 37,
                    new int[][] {{129, 510}}, new int[][] {{135, 503, 0}}, new int[0][], new int[][] {{133, 505}}),
            new Tab(Landscape.AUTHENTIC, new int[] {132, 507}, new int[] {132, 507}, 90,
                    new int[0][], new int[0][], new int[][] {{130, 509}}, new int[0][]),
            new Tab(Landscape.CUSTOM, new int[] {134, 1600}, new int[] {134, 1600}, 160,
                    new int[0][], new int[0][], new int[0][], new int[0][]),
            new Tab(Landscape.CUSTOM, new int[] {370, 3343}, new int[] {370, 3343}, 64,
                    new int[0][], new int[0][], new int[0][], new int[0][]),
            new Tab(Landscape.AUTHENTIC, new int[] {120, 640}, new int[] {113, 594}, 224,
                    new int[][] {{110, 622}}, new int[0][], new int[0][], new int[0][]));

    /** Regions whose sprites the tests check the images' assembly against: landscape, plane, middle x and z. */
    private static final int[][] REGION_SAMPLES = {{1, 0, 50, 50}, {0, 0, 51, 46}, {1, 3, 55, 47}};

    private Minimap() {}

    /** The regions of a landscape: the {@code (want + 24) / 48} the client loads, from the archive's sections. */
    record Regions(int midX0, int nx, int midZ0, int nz) {
        /** The interior's rows (along x) and columns (along z). */
        int rows() {
            return ((nx - 1) * 48 + 95) * 3;
        }

        int cols() {
            return ((nz - 1) * 48 + 95) * 3;
        }

        int width() {
            return cols() + 3 * nz;
        }

        int height() {
            return rows() + 3 * nx;
        }

        /** Region {@code i}'s base x, a tile as the server's. */
        int baseX(int i) {
            return (midX0 + i - 1) * 48 - OFFSET_X;
        }

        /** Region {@code j}'s base z, a tile within its plane. */
        int baseZ(int j) {
            return (midZ0 + j - 1) * 48 - OFFSET_Z;
        }

        String json() {
            return "{\"baseX\":" + baseX(0) + ",\"baseZ\":" + baseZ(0) + ",\"nx\":" + nx + ",\"nz\":" + nz + "}";
        }

        /** Where region {@code i}, {@code j}'s sprite pixel {@code row}, {@code col} is in the image: y × width + x. */
        int at(int i, int j, int row, int col) {
            int y = row < 3 ? rows() + 3 * i + row : i * 144 + row;
            int x = col < 3 ? cols() + 3 * j + col : j * 144 + col;
            return y * width() + x;
        }
    }

    /** Every region one of whose four sections is in the archive ({@code h<plane>x<x>y<y>}), on any plane. */
    static Regions regions(Path archive) throws IOException {
        int minX = Integer.MAX_VALUE;
        int maxX = Integer.MIN_VALUE;
        int minY = Integer.MAX_VALUE;
        int maxY = Integer.MIN_VALUE;
        try (ZipFile zip = new ZipFile(archive.toFile())) {
            for (var entries = zip.entries(); entries.hasMoreElements();) {
                Matcher m = SECTION.matcher(entries.nextElement().getName());
                if (!m.matches()) {
                    continue;
                }
                int x = Integer.parseInt(m.group(2));
                int y = Integer.parseInt(m.group(3));
                minX = Math.min(minX, x);
                maxX = Math.max(maxX, x);
                minY = Math.min(minY, y);
                maxY = Math.max(maxY, y);
            }
        }
        if (minX > maxX) {
            throw new IllegalStateException(archive + " has no sections");
        }
        // A region of middle m holds sections m - 1 and m (World.java:512-518).
        return new Regions(minX, maxX - minX + 2, minY, maxY - minY + 2);
    }

    /**
     * Every landscape's floors, the tests' captures and {@code minimap.json} into {@code out}, a landscape a thread, each
     * in a client of its own; with each floor its static collision ({@link Collision}, {@code collision-<landscape>-<plane>.bin}
     * and {@code collision.json}, with the scenery's and boundaries' definitions), and the golden walks ({@link Walks},
     * {@code walks.json}).
     */
    static void bake(List<URL> classpath, String cache, Path out) throws Exception {
        sameTextures(classpath, cache);
        StringBuilder landscapes = new StringBuilder();
        StringBuilder collisions = new StringBuilder();
        String[] tabs = new String[TABS.size()];
        String[] samples = new String[REGION_SAMPLES.length];
        List<Walks.Scene> scenes = Walks.scenes();
        String[] walks = new String[scenes.size()];
        String[] defs = new String[1];
        ExecutorService pool = Executors.newFixedThreadPool(Landscape.values().length);
        try {
            List<Future<String[]>> done = new ArrayList<>();
            for (Landscape l : Landscape.values()) {
                done.add(pool.submit(() -> {
                    Regions r = regions(Path.of(cache, "video", l.archive));
                    String collision = null;
                    try (Client c = new Client(classpath, cache, l == Landscape.CUSTOM, true)) {
                        for (int plane = 0; plane < PLANES; plane++) {
                            Collision.Floor col = new Collision.Floor(r);
                            writePng(floor(c, r, l, plane, col), r.width(), r.height(), out.resolve(file(l, plane)));
                            col.check(l.key() + " floor " + plane);
                            col.write(out.resolve(Collision.file(l, plane)));
                            collision = col.json();
                        }
                        for (int n = 0; n < TABS.size(); n++) {
                            Tab t = TABS.get(n);
                            if (t.landscape() == l) {
                                writePng(c.tab(t), WIDTH, HEIGHT, out.resolve("minimap-tab-" + n + ".png"));
                                tabs[n] = tabJson(t, "minimap-tab-" + n + ".png");
                            }
                        }
                        for (int n = 0; n < REGION_SAMPLES.length; n++) {
                            int[] s = REGION_SAMPLES[n];
                            if (s[0] == l.ordinal()) {
                                writePng(c.region(s[1], s[2], s[3]), SIDE, SIDE, out.resolve("minimap-region-" + n + ".png"));
                                samples[n] = "{\"file\":\"minimap-region-" + n + ".png\",\"landscape\":\"" + l.key()
                                        + "\",\"plane\":" + s[1] + ",\"baseX\":" + ((s[2] - 1) * 48 - OFFSET_X)
                                        + ",\"baseZ\":" + ((s[3] - 1) * 48 - OFFSET_Z + s[1] * FLOOR_HEIGHT) + "}";
                            }
                        }
                        for (int n = 0; n < scenes.size(); n++) {
                            if (scenes.get(n).landscape() == l) {
                                walks[n] = Walks.play(() -> new Client(classpath, cache, l == Landscape.CUSTOM, true),
                                        scenes.get(n));
                            }
                        }
                        if (l == Landscape.CUSTOM) {
                            defs[0] = c.collisionDefs();
                        }
                    }
                    return new String[] {"\"" + l.key() + "\":" + r.json(), "\"" + l.key() + "\":" + collision};
                }));
            }
            for (Future<String[]> f : done) {
                String[] got = f.get();
                landscapes.append(landscapes.isEmpty() ? "" : ",").append(got[0]);
                collisions.append(collisions.isEmpty() ? "" : ",").append(got[1]);
            }
        } finally {
            pool.shutdownNow();
        }
        Files.writeString(out.resolve("minimap.json"), "{\"landscapes\":{" + landscapes + "},\"tabs\":["
                + String.join(",", tabs) + "],\"regions\":[" + String.join(",", samples) + "]}\n");
        Files.writeString(out.resolve("collision.json"), "{\"landscapes\":{" + collisions + "}," + defs[0] + "}\n");
        Files.writeString(out.resolve("walks.json"), "{\"scenes\":[\n" + String.join(",\n", walks) + "\n]}\n");
    }

    static String file(Landscape l, int plane) {
        return "minimap-" + l.key() + "-" + plane + ".png";
    }

    /**
     * The textures' minimap colours with the custom sprites and with the authentic ones: the same in this cache, so the
     * floors are baked once a landscape, with the custom sprites the stock GUI's assets are.
     */
    private static void sameTextures(List<URL> classpath, String cache) throws Exception {
        int[][] colours = new int[2][];
        for (int k = 0; k < 2; k++) {
            try (Client c = new Client(classpath, cache, false, k == 0)) {
                colours[k] = c.textureColours();
            }
        }
        if (!Arrays.equals(colours[0], colours[1])) {
            throw new IllegalStateException("the textures' minimap colours differ between the custom and the authentic"
                    + " sprites: " + Arrays.toString(colours[0]) + " and " + Arrays.toString(colours[1]));
        }
    }

    /**
     * A floor's image, laid out as the class comment says, each region's sprite the client's own; each region's
     * collision flags, as the same load leaves them, handed to {@code collision}.
     */
    private static int[] floor(Client c, Regions r, Landscape l, int plane, Collision.Floor collision) throws Exception {
        int[] image = new int[r.width() * r.height()];
        boolean[] set = new boolean[image.length];
        for (int i = 0; i < r.nx(); i++) {
            for (int j = 0; j < r.nz(); j++) {
                int[] sprite = c.region(plane, r.midX0() + i, r.midZ0() + j);
                collision.region(i, j, (int[][]) get(c.world, "collisionFlags"), l.key() + " floor " + plane);
                for (int row = 0; row < SIDE; row++) {
                    for (int col = 0; col < SIDE; col++) {
                        int v = sprite[row * SIDE + col];
                        int o = r.at(i, j, row, col);
                        if ((v & 0xFF000000) != 0 || set[o] && image[o] != v) {
                            throw new IllegalStateException(l.key() + " floor " + plane + ", region " + i + "," + j
                                    + ": pixel " + row + "," + col + " is " + Integer.toHexString(v)
                                    + (set[o] ? ", another region's " + Integer.toHexString(image[o]) : ""));
                        }
                        image[o] = v;
                        set[o] = true;
                    }
                }
            }
        }
        return image;
    }

    private static String tabJson(Tab t, String file) {
        return "{\"file\":\"" + file + "\",\"landscape\":\"" + t.landscape().key() + "\",\"loadAt\":"
                + Arrays.toString(t.loadAt()).replace(" ", "") + ",\"self\":" + Arrays.toString(t.self()).replace(" ", "")
                + ",\"rotation\":" + t.rotation() + ",\"npcs\":" + json(t.npcs()) + ",\"players\":" + json(t.players())
                + ",\"items\":" + json(t.items()) + ",\"objects\":" + json(t.objects()) + "}";
    }

    private static String json(int[][] a) {
        return Arrays.deepToString(a).replace(" ", "");
    }

    private static void writePng(int[] rgb, int width, int height, Path file) throws IOException {
        BufferedImage png = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
        png.setRGB(0, 0, width, height, rgb, 0, width);
        if (!ImageIO.write(png, "png", file.toFile())) {
            throw new IOException("no PNG writer");
        }
    }

    /**
     * The OpenRSC client in a class loader of its own, set up as its load sets it up (mudclient.java:17788-17799): its
     * configuration, its definitions, a surface of the game's size, the scene with the textures (custom sprites: the
     * sprite tree and {@code loadTextures}, mudclient.java:14816, :15124; else {@code loadTexturesAuthentic}, :15195),
     * and the world over the landscape archive the flags pick.
     */
    static final class Client implements AutoCloseable {
        final URLClassLoader loader;
        final Object mudclient;
        final Object surface;
        final Object scene;
        final Object world;

        Client(List<URL> classpath, String cache, boolean customLandscape, boolean customSprites) throws Exception {
            loader = new URLClassLoader(classpath.toArray(URL[]::new), ClassLoader.getPlatformClassLoader());
            // The client's own settings file is neither read nor written (Config.java:161-180).
            loader.loadClass("orsc.osConfig").getField("F_ANDROID_BUILD").setBoolean(null, true);
            Class<?> config = loader.loadClass("orsc.Config");
            config.getField("S_WANT_CUSTOM_SPRITES").setBoolean(null, customSprites);
            config.getField("S_WANT_CUSTOM_LANDSCAPE").setBoolean(null, customLandscape);
            Class<?> portClass = loader.loadClass("orsc.multiclient.ClientPort");
            Object port = Proxy.newProxyInstance(loader, new Class<?>[] {portClass}, (proxy, m, args) -> {
                if (m.getDeclaringClass() == Object.class) {
                    return switch (m.getName()) {
                        case "hashCode" -> System.identityHashCode(proxy);
                        case "equals" -> proxy == args[0];
                        default -> "ClientPort";
                    };
                }
                if (m.getName().equals("getCacheLocation")) {
                    // A directory the client appends its file names to (mudclient.java:937), as the desktop port's.
                    return cache + File.separator;
                }
                if (m.isDefault()) {
                    return InvocationHandler.invokeDefault(proxy, m, args);
                }
                Class<?> t = m.getReturnType();
                return t == boolean.class ? false : t == int.class ? 0 : null;
            });
            Class<?> mc = loader.loadClass("orsc.mudclient");
            mudclient = mc.getConstructor(portClass).newInstance(port);
            config.getField("F_CACHE_DIR").set(null, cache);
            loader.loadClass("com.openrsc.client.entityhandling.EntityHandler").getMethod("load", boolean.class)
                    .invoke(null, true);
            Class<?> graphics = loader.loadClass("orsc.graphics.two.MudClientGraphics");
            surface = graphics.getConstructor(int.class, int.class, int.class).newInstance(WIDTH, HEIGHT + 12, 4501);
            mc.getMethod("setSurface", graphics).invoke(mudclient, surface);
            graphics.getField("mudClientRef").set(surface, mudclient);
            Class<?> gc = loader.loadClass("orsc.graphics.two.GraphicsController");
            Class<?> sceneClass = loader.loadClass("orsc.graphics.three.Scene");
            scene = sceneClass.getConstructor(gc, int.class, int.class, int.class).newInstance(surface, 25000, 50000, 1000);
            set(mudclient, "scene", scene);
            world = loader.loadClass("orsc.graphics.three.World").getConstructor(sceneClass, gc).newInstance(scene, surface);
            set(mudclient, "world", world);
            if (customSprites) {
                // The sprite tree with the packs the cache's config.txt turns on laid over it (mudclient.java:14816-14856).
                invoke(mudclient, "loadSprites");
                invoke(mudclient, "loadTextures");
            } else {
                invoke(mudclient, "loadTexturesAuthentic");
            }
        }

        /** The ids of the sprite tree's set {@code set}; null when it has none. */
        Set<String> spriteIds(String set) throws Exception {
            Map<?, ?> entries = (Map<?, ?>) ((Map<?, ?>) get(surface, "spriteTree")).get(set);
            if (entries == null) {
                return null;
            }
            Set<String> ids = new TreeSet<>();
            for (Object id : entries.keySet()) {
                ids.add((String) id);
            }
            return ids;
        }

        /**
         * The first frame at {@code location} ({@code GUI:3}) in the client's sprite tree, as the client selects it
         * (GraphicsController.java:311-323), copied into client-render's {@link Sprite}; null when it has none.
         */
        Sprite sprite(String location) throws Exception {
            String[] at = location.split(":", 2);
            Map<?, ?> entries = (Map<?, ?>) ((Map<?, ?>) get(surface, "spriteTree")).get(at[0]);
            Object entry = entries == null || at.length < 2 ? null : entries.get(at[1]);
            if (entry == null) {
                return null;
            }
            Object[] frames = (Object[]) entry.getClass().getMethod("getFrames").invoke(entry);
            if (frames.length < 1 || frames[0] == null) {
                return null;
            }
            Object s = frames[0].getClass().getMethod("getSprite").invoke(frames[0]);
            Class<?> c = s.getClass();
            Sprite copy = new Sprite(((int[]) c.getMethod("getPixels").invoke(s)).clone(),
                    (int) c.getMethod("getWidth").invoke(s), (int) c.getMethod("getHeight").invoke(s));
            copy.setRequiresShift((boolean) c.getMethod("requiresShift").invoke(s));
            copy.setShift((int) c.getMethod("getXShift").invoke(s), (int) c.getMethod("getYShift").invoke(s));
            copy.setSomething((int) c.getMethod("getSomething1").invoke(s), (int) c.getMethod("getSomething2").invoke(s));
            return copy;
        }

        /** Each texture's colour on the minimap ({@code Scene.resourceToColor}, Scene.java:393-407). */
        int[] textureColours() throws Exception {
            int n = (int) loader.loadClass("com.openrsc.client.entityhandling.EntityHandler").getMethod("textureCount")
                    .invoke(null);
            Method colour = scene.getClass().getDeclaredMethod("resourceToColor", int.class, boolean.class);
            colour.setAccessible(true);
            int[] out = new int[n];
            for (int i = 0; i < n; i++) {
                out[i] = (int) colour.invoke(scene, i, true);
            }
            return out;
        }

        /**
         * The scenery's and boundaries' definitions as the client's collision reads them ({@code EntityHandler.getObjectDef}
         * and {@code getDoorDef}): {@code "objects"}, each id's {@code [type, width, height]} up to the highest id
         * defined, {@code "objectFallback"} what any id past it gets (EntityHandler.java:171-180), and {@code "doors"},
         * each boundary's {@code doorType}.
         */
        String collisionDefs() throws Exception {
            Class<?> handler = loader.loadClass("com.openrsc.client.entityhandling.EntityHandler");
            Method object = handler.getMethod("getObjectDef", int.class);
            int top = -1;
            for (Object def : (List<?>) staticField(handler, "objects")) {
                if (def != null) {
                    top = Math.max(top, field(def.getClass(), "id").getInt(def));
                }
            }
            StringBuilder json = new StringBuilder("\"objects\":[");
            for (int id = 0; id <= top + 1; id++) {
                Object def = object.invoke(null, id);
                Class<?> d = def == null ? null : def.getClass();
                String entry = d == null ? "null" : "[" + d.getMethod("getType").invoke(def) + ","
                        + d.getMethod("getWidth").invoke(def) + "," + d.getMethod("getHeight").invoke(def) + "]";
                json.append(id == top + 1 ? "],\"objectFallback\":" : id > 0 ? "," : "").append(entry);
            }
            json.append(",\"doors\":[");
            int doors = (int) handler.getMethod("doorCount").invoke(null);
            Method door = handler.getMethod("getDoorDef", int.class);
            for (int id = 0; id < doors; id++) {
                Object def = door.invoke(null, id);
                json.append(id > 0 ? "," : "").append(def.getClass().getMethod("getDoorType").invoke(def));
            }
            return json.append(']').toString();
        }

        private static Object staticField(Class<?> c, String name) throws ReflectiveOperationException {
            Field f = c.getDeclaredField(name);
            f.setAccessible(true);
            return f.get(null);
        }

        /** The minimap sprite the client draws for the region of middle {@code midX}, {@code midZ} on {@code plane}. */
        int[] region(int plane, int midX, int midZ) throws Exception {
            loadSections(midX * 48, midZ * 48, plane);
            Object sprite = surface.getClass().getField("minimapSprite").get(surface);
            return (int[]) sprite.getClass().getMethod("getPixels").invoke(sprite);
        }

        private void loadSections(int wantX, int wantZ, int plane) throws Exception {
            world.getClass().getMethod("loadSections", int.class, int.class, int.class).invoke(world, wantX, wantZ, plane);
        }

        /**
         * The client's minimap tab ({@code drawUiTabMinimap}, mudclient.java:9170-9308) for {@code t}, on a black game
         * surface: the region loaded as {@code loadNextRegion} loads it (mudclient.java:14973-15008), the character and
         * the dots placed in it as the packets place them (tile × 128 + 64, PacketHandler.java:1366-1371), the local
         * player first among the players as it is created first (PacketHandler.java:1380), and no anti-macro jitter.
         */
        int[] tab(Tab t) throws Exception {
            int plane = t.loadAt()[1] / FLOOR_HEIGHT;
            int offsetZ = OFFSET_Z - plane * FLOOR_HEIGHT;
            int wantX = t.loadAt()[0] + OFFSET_X;
            int wantZ = t.loadAt()[1] + offsetZ;
            loadSections(wantX, wantZ, plane);
            int baseX = (wantX + 24) / 48 * 48 - 48 - OFFSET_X;
            int baseZ = (wantZ + 24) / 48 * 48 - 48 - offsetZ;
            Class<?> character = loader.loadClass("orsc.ORSCharacter");
            Object self = character.getConstructor().newInstance();
            place(self, t.self(), baseX, baseZ);
            set(self, "accountName", "Self");
            set(mudclient, "localPlayer", self);
            Object[] players = (Object[]) get(mudclient, "players");
            players[0] = self;
            Class<?> social = loader.loadClass("orsc.graphics.gui.SocialLists");
            String[] friendList = (String[]) social.getField("friendList").get(null);
            int[] friendStatus = (int[]) social.getField("friendListOnlineStatus").get(null);
            int friends = 0;
            for (int i = 0; i < t.players().length; i++) {
                Object p = character.getConstructor().newInstance();
                place(p, t.players()[i], baseX, baseZ);
                set(p, "accountName", "Player" + i);
                if (t.players()[i][2] == 1) {
                    friendList[friends] = "Player" + i;
                    friendStatus[friends++] = 2;
                }
                players[i + 1] = p;
            }
            social.getField("friendListCount").setInt(null, friends);
            set(mudclient, "playerCount", t.players().length + 1);
            Object[] npcs = (Object[]) get(mudclient, "npcs");
            for (int i = 0; i < t.npcs().length; i++) {
                Object n = character.getConstructor().newInstance();
                place(n, t.npcs()[i], baseX, baseZ);
                npcs[i] = n;
            }
            set(mudclient, "npcCount", t.npcs().length);
            int[] objectX = (int[]) get(mudclient, "gameObjectInstanceX");
            int[] objectZ = (int[]) get(mudclient, "gameObjectInstanceZ");
            for (int i = 0; i < t.objects().length; i++) {
                objectX[i] = t.objects()[i][0] - baseX;
                objectZ[i] = t.objects()[i][1] - baseZ;
            }
            set(mudclient, "gameObjectInstanceCount", t.objects().length);
            int[] itemX = (int[]) get(mudclient, "groundItemX");
            int[] itemZ = (int[]) get(mudclient, "groundItemZ");
            for (int i = 0; i < t.items().length; i++) {
                itemX[i] = t.items()[i][0] - baseX;
                itemZ[i] = t.items()[i][1] - baseZ;
            }
            set(mudclient, "groundItemCount", t.items().length);
            set(mudclient, "cameraRotation", t.rotation());
            surface.getClass().getMethod("blackScreen", boolean.class).invoke(surface, true);
            Method draw = mudclient.getClass().getDeclaredMethod("drawUiTabMinimap", boolean.class, byte.class);
            draw.setAccessible(true);
            draw.invoke(mudclient, false, (byte) 125);
            return Arrays.copyOf((int[]) get(surface, "pixelData"), WIDTH * HEIGHT);
        }

        private static void place(Object character, int[] at, int baseX, int baseZ) throws Exception {
            set(character, "currentX", (at[0] - baseX) * 128 + 64);
            set(character, "currentZ", (at[1] - baseZ) * 128 + 64);
        }

        @Override
        public void close() throws IOException {
            // mudclient's timer thread (mudclient.java:724), which would keep the JVM up.
            try {
                ((java.util.Timer) get(mudclient, "tiktok")).cancel();
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
            loader.close();
        }
    }

    static void set(Object o, String name, Object value) throws ReflectiveOperationException {
        field(o.getClass(), name).set(o, value);
    }

    static Object get(Object o, String name) throws ReflectiveOperationException {
        return field(o.getClass(), name).get(o);
    }

    static Field field(Class<?> c, String name) throws NoSuchFieldException {
        for (Class<?> k = c; k != null; k = k.getSuperclass()) {
            for (Field f : k.getDeclaredFields()) {
                if (f.getName().equals(name)) {
                    f.setAccessible(true);
                    return f;
                }
            }
        }
        throw new NoSuchFieldException(c.getName() + "." + name);
    }

    private static void invoke(Object o, String name) throws Exception {
        Method m = o.getClass().getDeclaredMethod(name);
        m.setAccessible(true);
        m.invoke(o);
    }
}
