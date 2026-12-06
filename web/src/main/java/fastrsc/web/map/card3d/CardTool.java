package fastrsc.web.map.card3d;

import com.openrsc.client.entityhandling.EntityHandler;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;

/**
 * The realm cards by hand: a bench to profile, one card to look at, and the golden images CardGoldenTest checks. ROOT
 * is a realm's data root, CONF its conf there, CACHE the client's {@code Cache} folder ({@link CardRender.Inputs}), SCENE
 * a {@link CardScene}.
 *
 * <pre>
 *   bench ROOT CONF CACHE SCENE [FRAMES [WxH]]
 *       FRAMES frames (default 48) of the scene at the card size (default 1200x630), the angles in turn as the website
 *       takes them, after a first round of them; prints the load's and each stage's time per frame. Under JFR:
 *       ./gradlew :web:cardTool -PcardTool.jfr=cards.jfr --args="bench …"
 *   areas ROOT CONF CACHE SCENE [ROUNDS]
 *       a new crowd in each of {@link #PLACES} in turn, ROUNDS times (default 3) after a first round: the scene's crowd
 *       moved there, its area loaded, its first frame drawn and encoded; prints each stage's time per place
 *   frame ROOT CONF CACHE SCENE ANGLE WxH OUT.png
 *       one card, and the 3D map's URL camera that shows the same view
 *   cards ROOT CONF CACHE SCENE OUT
 *       the scene's cards, each into OUT named as the golden images are
 * </pre>
 *
 * From a checkout: {@code ./gradlew :web:cardTool --args="bench …"} (web/build.gradle.kts).
 */
public final class CardTool {

    private CardTool() {}

    public static void main(String[] args) throws Exception {
        CardRender.Inputs in = Objects.requireNonNull(
                CardRender.Inputs.of(Path.of(args[1]), Path.of(args[2]), Path.of(args[3])),
                "ROOT, CONF and CACHE: a data root, a conf in it and a client cache");
        CardScene scene = CardScene.read(Path.of(args[4]));
        switch (args[0]) {
            case "bench" -> bench(in, scene, args.length > 5 ? Integer.parseInt(args[5]) : 48,
                    args.length > 6 ? args[6] : "1200x630");
            case "areas" -> areas(in, scene, args.length > 5 ? Integer.parseInt(args[5]) : 3);
            case "frame" -> frame(in, scene, args[5], args[6], Path.of(args[7]));
            case "cards" -> {
                Path out = Files.createDirectories(Path.of(args[5]));
                for (Map.Entry<String, BufferedImage> c : cards(in, in.defs(), scene).entrySet()) {
                    Files.write(out.resolve(c.getKey()), CardEncoder.png(c.getValue()));
                }
            }
            default -> throw new IllegalArgumentException("bench, areas, frame or cards, not " + args[0]);
        }
    }

    /** {@code scene}'s cards drawn with {@code defs}, by their golden images' names, in the scene's order. */
    public static Map<String, BufferedImage> cards(CardRender.Inputs in, EntityHandler defs, CardScene scene)
            throws IOException {
        Map<String, CardRender> renders = new LinkedHashMap<>();
        Map<String, BufferedImage> out = new LinkedHashMap<>();
        try {
            for (CardScene.Card c : scene.cards()) {
                String size = c.w() + "x" + c.h();
                CardRender r = renders.get(size);
                if (r == null) {
                    r = new CardRender(in, defs, c.w(), c.h());
                    renders.put(size, r);
                }
                CardCamera cam = scene.camera(r, CardAngle.ALL, c.zoom());
                out.put(name(c), r.draw(cam, CardAngle.named(c.angle()), scene.mobs(), scene.scenery(), scene.shots(), scene.bubbles(), scene.frameCounter()));
            }
        } finally {
            renders.values().forEach(CardRender::close);
        }
        return out;
    }

    /** A card's golden image's name. */
    public static String name(CardScene.Card c) {
        return c.angle() + "-" + c.w() + "x" + c.h() + "-" + String.format(Locale.ROOT, "%.2f", c.zoom()) + ".png";
    }

    private static void bench(CardRender.Inputs in, CardScene scene, int frames, String size) throws IOException {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        long tid = Thread.currentThread().threadId();
        int w = Integer.parseInt(size.split("x")[0]);
        int h = Integer.parseInt(size.split("x")[1]);
        long c0 = threads.getCurrentThreadCpuTime();
        EntityHandler defs = in.defs();
        long defsCpu = threads.getCurrentThreadCpuTime() - c0;
        c0 = threads.getCurrentThreadCpuTime();
        try (CardRender r = new CardRender(in, defs, w, h)) {
            long sceneCpu = threads.getCurrentThreadCpuTime() - c0;
            List<CardAngle> angles = CardAngle.ALL;
            c0 = threads.getCurrentThreadCpuTime();
            CardCamera cam = scene.camera(r, angles, 0);
            long windowCpu = threads.getCurrentThreadCpuTime() - c0;
            // A first round of the angles, untimed: the JIT's, as a website that has drawn a few frames has it.
            c0 = threads.getCurrentThreadCpuTime();
            for (CardAngle a : angles) {
                CardEncoder.jpeg(r.draw(cam, a, scene.mobs(), scene.scenery(), scene.shots(), scene.bubbles(), scene.frameCounter()), 0.85f);
            }
            long firstRoundCpu = threads.getCurrentThreadCpuTime() - c0;
            long drawNs = 0;
            long drawCpu = 0;
            long jpegNs = 0;
            long jpegCpu = 0;
            long jpegBytes = 0;
            long alloc = 0;
            for (int i = 0; i < frames; i++) {
                CardAngle a = angles.get(i % angles.size());
                long a0 = threads.getThreadAllocatedBytes(tid);
                long cc = threads.getCurrentThreadCpuTime();
                long d0 = System.nanoTime();
                BufferedImage im = r.draw(cam, a, scene.mobs(), scene.scenery(), scene.shots(), scene.bubbles(), scene.frameCounter());
                long e0 = System.nanoTime();
                long ec = threads.getCurrentThreadCpuTime();
                byte[] jpg = CardEncoder.jpeg(im, 0.85f);
                jpegNs += System.nanoTime() - e0;
                jpegCpu += threads.getCurrentThreadCpuTime() - ec;
                drawNs += e0 - d0;
                drawCpu += ec - cc;
                alloc += threads.getThreadAllocatedBytes(tid) - a0;
                jpegBytes += jpg.length;
            }
            System.out.printf("%dx%d, %d angles, zoom %.2f (%.1f px a tile), %d mobs%n", w, h, angles.size(),
                    cam.zoom(), h / cam.zoom(), scene.mobs().size());
            System.out.printf("load, CPU: definitions %.0f ms, land, scenery and models %.0f ms, the camera's sectors"
                    + " %.0f ms; the first round of angles %.0f ms a frame%n", defsCpu / 1e6, sceneCpu / 1e6,
                    windowCpu / 1e6, firstRoundCpu / 1e6 / angles.size());
            System.out.printf("per frame after it, CPU (wall): draw %.1f ms (%.1f), JPEG 0.85 %.1f ms (%.1f), %d KiB;"
                            + " %.1f MiB allocated%n", drawCpu / 1e6 / frames, drawNs / 1e6 / frames,
                    jpegCpu / 1e6 / frames, jpegNs / 1e6 / frames, jpegBytes / frames >> 10,
                    alloc / 1048576.0 / frames);
        }
        Runtime rt = Runtime.getRuntime();
        System.gc();
        System.out.printf("heap after: %.0f MiB%n", (rt.totalMemory() - rt.freeMemory()) / 1048576.0);
    }

    /** Places far enough apart that each is an area of its own, as the website's crowds move between them. */
    static final int[][] PLACES = {
        {120, 650}, {130, 510}, {300, 550}, {220, 630}, {80, 680}, {215, 445}, {440, 500}, {550, 600}, {590, 750},
        {370, 690}, {500, 460}, {220, 300}, {660, 500}, {280, 180}, {170, 130}, {460, 650}
    };

    private static void areas(CardRender.Inputs in, CardScene scene, int rounds) throws IOException {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        long tid = Thread.currentThread().threadId();
        CardScene.Camera at = Objects.requireNonNull(scene.camera(), "the scene's camera");
        try (CardRender r = new CardRender(in, in.defs(), 1200, 630)) {
            for (int round = 0; round <= rounds; round++) {
                long load = 0, loadCpu = 0, draw = 0, jpeg = 0, alloc = 0;
                for (int k = 0; k < PLACES.length; k++) {
                    int dx = PLACES[k][0] - (int) Math.floor(at.x());
                    int dz = PLACES[k][1] - (int) Math.floor(at.z());
                    List<CardRender.Mob> mobs = new ArrayList<>();
                    for (CardRender.Mob m : scene.mobs()) {
                        mobs.add(new CardRender.Mob(m.kind(), m.id(), m.x() + dx, m.z() + dz, m.dir(), m.look()));
                    }
                    long a0 = threads.getThreadAllocatedBytes(tid);
                    long c0 = threads.getCurrentThreadCpuTime();
                    long t0 = System.nanoTime();
                    double y = r.standAt(0, PLACES[k][0], PLACES[k][1]);
                    long t1 = System.nanoTime();
                    long c1 = threads.getCurrentThreadCpuTime();
                    BufferedImage im = r.draw(new CardCamera(PLACES[k][0] + 0.5, PLACES[k][1] + 0.5, 0, y, at.zoom()),
                            CardAngle.ALL.get(k % CardAngle.ALL.size()), mobs, List.of(), 0);
                    long t2 = System.nanoTime();
                    CardEncoder.jpeg(im, 0.85f);
                    long t3 = System.nanoTime();
                    alloc += threads.getThreadAllocatedBytes(tid) - a0;
                    load += t1 - t0;
                    loadCpu += c1 - c0;
                    draw += t2 - t1;
                    jpeg += t3 - t2;
                }
                int n = PLACES.length;
                System.out.printf("%s: a new area, wall ms: load %.1f (CPU %.1f), first frame %.1f, JPEG %.1f, all %.1f;"
                                + " %.1f MiB allocated%n", round == 0 ? "first round" : "round " + round, load / 1e6 / n,
                        loadCpu / 1e6 / n, draw / 1e6 / n, jpeg / 1e6 / n, (load + draw + jpeg) / 1e6 / n,
                        alloc / 1048576.0 / n);
            }
        }
        Runtime rt = Runtime.getRuntime();
        System.gc();
        System.out.printf("heap after: %.0f MiB%n", (rt.totalMemory() - rt.freeMemory()) / 1048576.0);
    }

    private static void frame(CardRender.Inputs in, CardScene scene, String angleId, String size, Path out)
            throws IOException {
        int w = Integer.parseInt(size.split("x")[0]);
        int h = Integer.parseInt(size.split("x")[1]);
        CardAngle angle = CardAngle.named(angleId);
        try (CardRender r = new CardRender(in, in.defs(), w, h)) {
            CardCamera cam = scene.camera(r, CardAngle.ALL, 0);
            Files.write(out, CardEncoder.png(r.draw(cam, angle, scene.mobs(), scene.scenery(), scene.shots(), scene.bubbles(), scene.frameCounter())));
            double[] v = cam.mapView(angle, h, h);
            System.out.printf("x=%.1f&z=%.1f&zoom=%.2f&yaw=%.1f&pitch=%.1f%n", v[0], v[1], v[2], angle.yaw(),
                    angle.pitch());
        }
    }
}
