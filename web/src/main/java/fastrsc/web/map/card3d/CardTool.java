package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.awt.image.WritableRaster;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import javax.imageio.ImageIO;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.JsonNodeFactory;
import tools.jackson.databind.node.ObjectNode;

/**
 * The realm cards' compositor by hand: a bench to profile, one frame to look at, and the golden fixture
 * CardGoldenTest checks. BAKE is a card bake (tools/realm3d), WORLD3D its map bake's {@code api/world3d}, SCENE a
 * {@link CardScene}.
 *
 * <pre>
 *   bench BAKE WORLD3D SCENE [FRAMES [WxH]]
 *       FRAMES frames (default 48) of the scene at the card size (default 1200x630), the bake's angles in turn as the
 *       website takes them, each from a cold tile cache as a frame of a new angle is; prints each stage's time per
 *       frame. Under JFR: ./gradlew :web:cardTool -PcardTool.jfr=cards.jfr --args="bench …"
 *   frame BAKE WORLD3D SCENE ANGLE WxH OUT.png
 *       one card, and the 3D map's URL camera that shows the same view
 *   fixture BAKE WORLD3D SCENE OUT
 *       the scene's cards drawn into OUT/golden, with the parts of the bake and the sprites they read, and nothing else,
 *       as OUT/bake and OUT/world3d
 * </pre>
 *
 * From a checkout: {@code ./gradlew :web:cardTool --args="bench …"} (web/build.gradle.kts), or with the website's jar,
 * {@code java -cp fastrsc-web.jar -Dloader.main=fastrsc.web.map.card3d.CardTool org.springframework.boot.loader.launch.PropertiesLauncher bench …}.
 */
public final class CardTool {

    private CardTool() {}

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "bench" -> bench(Path.of(args[1]), Path.of(args[2]), CardScene.read(Path.of(args[3])),
                    args.length > 4 ? Integer.parseInt(args[4]) : 48, args.length > 5 ? args[5] : "1200x630");
            case "frame" -> frame(Path.of(args[1]), Path.of(args[2]), CardScene.read(Path.of(args[3])), args[4], args[5],
                    Path.of(args[6]));
            case "fixture" -> fixture(Path.of(args[1]), Path.of(args[2]), Path.of(args[3]), Path.of(args[4]));
            default -> throw new IllegalArgumentException("bench, frame or fixture, not " + args[0]);
        }
    }

    private static List<CardAngle> angles(CardBake bake, int floor) {
        return bake.angles().stream().filter(a -> bake.has(floor, a)).toList();
    }

    private static void bench(Path bakeDir, Path world3d, CardScene scene, int frames, String size) throws IOException {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        int w = Integer.parseInt(size.split("x")[0]);
        int h = Integer.parseInt(size.split("x")[1]);
        long c0 = threads.getCurrentThreadCpuTime();
        CardBake bake = new CardBake(bakeDir, 16);
        CardSprites sprites = new CardSprites(world3d);
        long loadCpu = threads.getCurrentThreadCpuTime() - c0;
        List<CardAngle> angles = angles(bake, scene.floor());
        CardCamera cam = scene.camera(bake, angles, w, h);
        CardComposer composer = new CardComposer(bake, sprites);
        // A first round of the angles decodes the sprites the frames draw, kept from then on as they are on the site.
        for (CardAngle a : angles) {
            composer.compose(cam, a, scene.mobs(), w, h, null);
        }
        long tid = Thread.currentThread().threadId();
        CardComposer.Times t = new CardComposer.Times();
        long cpu = 0;
        long jpegNs = 0;
        long jpegBytes = 0;
        long alloc = 0;
        long pngNs = 0;
        long pngBytes = 0;
        int pngs = 0;
        for (int i = 0; i < frames; i++) {
            CardAngle a = angles.get(i % angles.size());
            bake.forget();
            long a0 = threads.getThreadAllocatedBytes(tid);
            long cc = threads.getCurrentThreadCpuTime();
            BufferedImage im = composer.compose(cam, a, scene.mobs(), w, h, t);
            long e0 = System.nanoTime();
            byte[] jpg = CardEncoder.jpeg(im, 0.85f);
            jpegNs += System.nanoTime() - e0;
            cpu += threads.getCurrentThreadCpuTime() - cc;
            alloc += threads.getThreadAllocatedBytes(tid) - a0;
            jpegBytes += jpg.length;
            if (i < angles.size()) {
                long p0 = System.nanoTime();
                pngBytes += CardEncoder.png(im).length;
                pngNs += System.nanoTime() - p0;
                pngs++;
            }
        }
        System.out.printf("%dx%d, %d angles, zoom %.2f (%.1f px a tile), %d mobs in view a frame%n", w, h, angles.size(),
                cam.zoom(), h / cam.zoom(), t.drawn / frames);
        System.out.printf("load: bake and sprites %.0f ms CPU%n", loadCpu / 1e6);
        System.out.printf("per frame, wall: tiles %.1f ms (%.1f decoded), background %.1f, sprites %.1f, JPEG 0.85 %.1f"
                        + " (%d KiB); total CPU %.1f ms; %.1f MiB allocated%n",
                t.tiles / 1e6 / frames, (double) bake.tileDecodes / frames, t.background / 1e6 / frames,
                t.sprites / 1e6 / frames, jpegNs / 1e6 / frames, jpegBytes / frames >> 10, cpu / 1e6 / frames,
                alloc / 1048576.0 / frames);
        System.out.printf("PNG instead of JPEG: %.1f ms (%d KiB)%n", pngNs / 1e6 / pngs, pngBytes / pngs >> 10);
        Runtime r = Runtime.getRuntime();
        System.gc();
        System.out.printf("heap after: %.0f MiB%n", (r.totalMemory() - r.freeMemory()) / 1048576.0);
    }

    private static void frame(Path bakeDir, Path world3d, CardScene scene, String angleId, String size, Path out)
            throws IOException {
        int w = Integer.parseInt(size.split("x")[0]);
        int h = Integer.parseInt(size.split("x")[1]);
        CardBake bake = new CardBake(bakeDir, 32);
        CardAngle angle = bake.angles().stream().filter(a -> a.id().equals(angleId)).findFirst().orElseThrow();
        CardCamera cam = scene.camera(bake, angles(bake, scene.floor()), w, h);
        BufferedImage im = new CardComposer(bake, new CardSprites(world3d)).compose(cam, angle, scene.mobs(), w, h, null);
        Files.write(out, CardEncoder.png(im));
        double[] v = cam.mapView(angle, h, h);
        System.out.printf("x=%.1f&z=%.1f&zoom=%.2f&yaw=%.1f&pitch=%.1f%n", v[0], v[1], v[2], angle.yaw(), angle.pitch());
    }

    private static void fixture(Path bakeDir, Path world3d, Path sceneFile, Path out) throws IOException {
        CardScene scene = CardScene.read(sceneFile);
        if (scene.camera() == null) {
            throw new IllegalArgumentException("a fixture's scene names its camera");
        }
        CardBake bake = new CardBake(bakeDir, 64);
        bake.touched = new TreeSet<>();
        CardSprites sprites = new CardSprites(world3d);
        CardComposer composer = new CardComposer(bake, sprites);
        Path golden = Files.createDirectories(out.resolve("golden"));
        for (CardScene.Card c : scene.cards()) {
            CardAngle angle = bake.angles().stream().filter(a -> a.id().equals(c.angle())).findFirst().orElseThrow();
            CardCamera cam = new CardCamera(scene.camera().x(), scene.camera().z(), scene.floor(), scene.camera().y(),
                    c.zoom() > 0 ? c.zoom() : scene.camera().zoom());
            BufferedImage im = composer.compose(cam, angle, scene.mobs(), c.w(), c.h(), null);
            Files.write(golden.resolve(name(c)), CardEncoder.png(im));
        }
        Files.copy(sceneFile, out.resolve("scene.json"), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        bakeSubset(bakeDir, bake, out.resolve("bake"));
        world3dSubset(world3d, scene, out.resolve("world3d"));
    }

    /** A card's golden image's name. */
    public static String name(CardScene.Card c) {
        return c.angle() + "-" + c.w() + "x" + c.h() + "-" + String.format(java.util.Locale.ROOT, "%.2f", c.zoom()) + ".png";
    }

    private static void bakeSubset(Path from, CardBake bake, Path to) throws IOException {
        JsonMapper json = JsonMapper.builder().build();
        ObjectNode meta = (ObjectNode) json.readTree(from.resolve("card3d.json").toFile());
        Set<String> touched = bake.touched;
        ObjectNode floors = JsonNodeFactory.instance.objectNode();
        Map<Integer, Set<Integer>> stands = new LinkedHashMap<>();
        for (String t : touched) {
            String[] p = t.split("/");
            if (p[0].equals("stand")) {
                stands.computeIfAbsent(Integer.parseInt(p[1]), k -> new HashSet<>()).add(Integer.parseInt(p[2]));
                continue;
            }
            String[] ij = p[3].split("_");
            ObjectNode f = floors.has(p[1]) ? (ObjectNode) floors.get(p[1]) : floors.putObject(p[1]);
            ObjectNode a = f.has(p[0]) ? (ObjectNode) f.get(p[0]) : f.putObject(p[0]);
            ArrayNode l = a.has(p[2]) ? (ArrayNode) a.get(p[2]) : a.putArray(p[2]);
            l.addArray().add(Integer.parseInt(ij[0])).add(Integer.parseInt(ij[1]));
            Path dir = Files.createDirectories(to.resolve(p[0]).resolve(p[1]).resolve(p[2]));
            for (String ext : List.of(".jpg", ".q")) {
                Files.copy(from.resolve(t + ext), dir.resolve(p[3] + ext), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            }
        }
        meta.set("floors", floors);
        meta.remove("ms");
        meta.remove("bytes");
        Files.createDirectories(to);
        json.writerWithDefaultPrettyPrinter().writeValue(to.resolve("card3d.json").toFile(), meta);
        for (Map.Entry<Integer, Set<Integer>> e : stands.entrySet()) {
            String file = "stand-" + e.getKey() + ".f32.gz";
            byte[] raw;
            try (InputStream in = new GZIPInputStream(Files.newInputStream(from.resolve(file)))) {
                raw = in.readAllBytes();
            }
            ByteBuffer src = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
            ByteBuffer dst = ByteBuffer.allocate(raw.length).order(ByteOrder.LITTLE_ENDIAN);
            for (int i = 0; i < raw.length / 4; i++) {
                dst.putFloat(i * 4, e.getValue().contains(i) ? src.getFloat(i * 4) : Float.NaN);
            }
            try (OutputStream o = new GZIPOutputStream(Files.newOutputStream(to.resolve(file)))) {
                o.write(dst.array());
            }
        }
    }

    /** The scene's sprites alone: the atlases' JSON cut to its looks, NPCs and items, the rest of each atlas blank. */
    private static void world3dSubset(Path from, CardScene scene, Path to) throws IOException {
        JsonMapper json = JsonMapper.builder().build();
        Set<Integer> anims = new HashSet<>();
        Set<Integer> npcs = new HashSet<>();
        Set<Integer> items = new HashSet<>();
        for (CardComposer.Mob m : scene.mobs()) {
            switch (m.kind()) {
                case PLAYER -> {
                    String[] ls = m.look() == null ? new String[0] : m.look().split("\\|", -1)[0].split(",");
                    for (String l : ls) {
                        anims.add(Integer.parseInt(l.trim()) - 1);
                    }
                }
                case NPC -> npcs.add(m.id());
                case ITEM -> items.add(m.id());
            }
        }
        Files.createDirectories(to.resolve("player-layers"));
        ObjectNode p = (ObjectNode) json.readTree(from.resolve("player-layers/index.json").toFile());
        ObjectNode crops = (ObjectNode) p.get("crops");
        Set<Integer> usedTiles = new HashSet<>();
        for (String k : new ArrayList<>(crops.propertyNames())) {
            if (!anims.contains(Integer.parseInt(k))) {
                crops.remove(k);
                continue;
            }
            for (JsonNode cls : crops.get(k)) {
                for (JsonNode c : cls) {
                    usedTiles.add(c.get(0).asInt());
                }
            }
        }
        ArrayNode atlas = (ArrayNode) p.get("atlas");
        List<int[]> rects = new ArrayList<>();
        for (int i = 0; i < atlas.size(); i++) {
            if (!usedTiles.contains(i) || atlas.get(i).isNull()) {
                atlas.set(i, JsonNodeFactory.instance.nullNode());
            } else {
                JsonNode t = atlas.get(i);
                rects.add(new int[] {t.get(0).asInt(), t.get(1).asInt(), t.get(2).asInt(), t.get(3).asInt()});
            }
        }
        json.writeValue(to.resolve("player-layers/index.json").toFile(), p);
        blankBut(from.resolve("player-layers/atlas.png"), rects, to.resolve("player-layers/atlas.png"));

        ObjectNode n = (ObjectNode) json.readTree(from.resolve("npc-atlas.json").toFile());
        ArrayNode keptNpcs = JsonNodeFactory.instance.arrayNode();
        for (JsonNode m : n.get("npcs")) {
            if (npcs.contains(m.get("id").asInt())) {
                keptNpcs.add(m);
            }
        }
        n.set("npcs", keptNpcs);
        rects.clear();
        n.set("frames", framesOf(n.get("frames"), npcs, rects));
        json.writeValue(to.resolve("npc-atlas.json").toFile(), n);
        blankBut(from.resolve("npc-atlas.png"), rects, to.resolve("npc-atlas.png"));

        ObjectNode it = (ObjectNode) json.readTree(from.resolve("item-atlas.json").toFile());
        rects.clear();
        it.set("frames", framesOf(it.get("frames"), items, rects));
        json.writeValue(to.resolve("item-atlas.json").toFile(), it);
        blankBut(from.resolve("item-atlas.png"), rects, to.resolve("item-atlas.png"));
    }

    private static ArrayNode framesOf(JsonNode frames, Set<Integer> ids, List<int[]> rects) {
        ArrayNode out = JsonNodeFactory.instance.arrayNode();
        for (JsonNode f : frames) {
            if (ids.contains(f.get("id").asInt())) {
                out.add(f);
                rects.add(new int[] {f.get("x").asInt(), f.get("y").asInt(), f.get("w").asInt(), f.get("h").asInt()});
            }
        }
        return out;
    }

    /** The image at {@code from} with only {@code rects} ({@code x, y, w, h}) kept, the rest clear, written as a PNG. */
    private static void blankBut(Path from, List<int[]> rects, Path to) throws IOException {
        BufferedImage src = ImageIO.read(from.toFile());
        // Raster to raster: a player layer's alpha byte is a recolour tag, which no compositing may touch.
        WritableRaster out = src.getRaster().createCompatibleWritableRaster();
        for (int[] r : rects) {
            out.setRect(src.getRaster().createChild(r[0], r[1], r[2], r[3], r[0], r[1], null));
        }
        ImageIO.write(new BufferedImage(src.getColorModel(), out, src.isAlphaPremultiplied(), null), "png", to.toFile());
    }
}
