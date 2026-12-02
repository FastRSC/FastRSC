package fastrsc.web.map;

import java.awt.AlphaComposite;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;
import java.awt.geom.Ellipse2D;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Path;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.Function;
import javax.imageio.ImageIO;
import javax.imageio.ImageReadParam;
import javax.imageio.ImageReader;
import javax.imageio.stream.ImageInputStream;
import openrsc.gamedata.world.CollisionMap;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.FloorTiles;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.CacheControl;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;

/**
 * {@code GET /api/realms/{key}/card.png}: a realm's link-preview image, {@value #WIDTH} by {@value #HEIGHT} px, its home
 * card's shot as {@code /api/realms/players} gives it ({@link WorldsEndpoint#realmPlayers}): the box's floor in the
 * bake's public images, terrain, wall fills and wall lines, scaled to fill the image around the box's centre, and the
 * players' dots as the cards draw them. Made at most once every {@link #KEEP_MS} per realm for every caller, and may
 * be kept as long by anyone ({@code public, max-age=60}). A realm whose floor images cannot be read is drawn on the
 * cards' backdrop alone; a key that is no realm's is 404.
 *
 * <p>Only the part of each floor image the card shows is decoded: from the image's level-0 tiles ({@link FloorTiles})
 * where the bake has them, else as a region of the whole image.
 */
@RestController
public class RealmCard {

    private static final Logger LOG = LoggerFactory.getLogger(RealmCard.class);

    public static final int WIDTH = 1200;
    public static final int HEIGHT = 630;
    static final long KEEP_MS = 60_000;
    /** The cards' map backdrop (web/frontend home.css, .rv). */
    static final Color BACKDROP = new Color(0x0d1420);
    /** The 2D map's player dot (web/frontend RealmView.tsx, PLAYER_DOT and PLAYER_RADIUS_PX). */
    static final Color DOT_FILL = new Color(0xff, 0x9e, 0x64, Math.round(0.9f * 255));
    static final Color DOT_STROKE = new Color(0x0d1117);
    static final double DOT_RADIUS = 5;
    /** The floor images the cards stack, bottom first (RealmView.tsx, its panes' z-order). */
    static final List<String> LAYERS = List.of(".png", ".walls-fill.png", ".walls-lines.png");

    private final MapSettings settings;
    private final WorldsEndpoint worlds;
    private final RealmAddresses addresses;
    private final Map<String, Made> made = new ConcurrentHashMap<>();

    private record Made(long atMs, byte[] png) {}

    RealmCard(MapSettings settings, WorldsEndpoint worlds, RealmAddresses addresses) {
        this.settings = settings;
        this.worlds = worlds;
        this.addresses = addresses;
    }

    @GetMapping("/api/realms/{key}/card.png")
    ResponseEntity<byte[]> card(@PathVariable String key) {
        if (settings.realms().stream().noneMatch(r -> r.key().equals(key))) {
            return ResponseEntity.notFound().build();
        }
        long now = System.currentTimeMillis();
        byte[] png = made.compute(key, (k, was) -> was != null && now - was.atMs() < KEEP_MS ? was : new Made(now, make(k)))
                .png();
        return ResponseEntity.ok()
                .contentType(MediaType.IMAGE_PNG)
                .cacheControl(CacheControl.maxAge(KEEP_MS, TimeUnit.MILLISECONDS).cachePublic())
                .body(png);
    }

    private byte[] make(String key) {
        Map<String, Object> shot = worlds.realmPlayers().get(key);
        long[] box = shot == null ? new long[0] : longs(shot.get("box"));
        if (box.length != 4) {
            box = RealmShot.fallback(key);
        }
        long[] players = shot == null ? new long[0] : longs(shot.get("players"));
        BakedTree tree = null;
        for (RealmAddress a : addresses.all()) {
            if (a.key().equals(key)) {
                tree = a.tree();
            }
        }
        Function<String, @Nullable Path> files = tree == null ? p -> null : tree::file;
        return png(draw(files, box, players, key));
    }

    private static long[] longs(@Nullable Object o) {
        if (o instanceof long[] a) {
            return a;
        }
        if (o instanceof List<?> l) {
            return l.stream().mapToLong(v -> ((Number) v).longValue()).toArray();
        }
        return new long[0];
    }

    static byte[] png(BufferedImage card) {
        ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 20);
        try {
            ImageIO.write(card, "png", out);
        } catch (IOException e) {
            throw new IllegalStateException("a PNG written to memory", e);
        }
        return out.toByteArray();
    }

    /**
     * The card of {@code box} ({@code x0, z0, x1, z1}, both corners in, z absolute) with dots at {@code players}
     * ({@code x, z} pairs, z absolute), its floor's images read through {@code files} (a bake's path to its file, null
     * for none); {@code realm} names it in a warning.
     */
    static BufferedImage draw(Function<String, @Nullable Path> files, long[] box, long[] players, String realm) {
        BufferedImage card = new BufferedImage(WIDTH, HEIGHT, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = card.createGraphics();
        try {
            g.setColor(BACKDROP);
            g.fillRect(0, 0, WIDTH, HEIGHT);
            int floor = (int) Math.floorDiv(box[1], CollisionMap.FLOOR_HEIGHT);
            long base = (long) floor * CollisionMap.FLOOR_HEIGHT;
            double scale = Math.max((double) WIDTH / (box[2] - box[0] + 1), (double) HEIGHT / (box[3] - box[1] + 1));
            // Kept inside the floor's edges, as the shot's box is: the card shows no more than the world.
            double halfW = WIDTH / 2.0 / scale;
            double halfH = HEIGHT / 2.0 / scale;
            double cx = Math.clamp((box[0] + box[2]) / 2.0, halfW - 0.5, CollisionMap.WIDTH - 0.5 - halfW);
            double cz = Math.clamp((box[1] + box[3]) / 2.0 - base, halfH - 0.5, CollisionMap.FLOOR_HEIGHT - 0.5 - halfH);
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            for (String part : LAYERS) {
                String name = BakedTree.floorFile(floor, part, BakedTree.PUBLIC_SET);
                try {
                    Piece p = piece(files, name, cx, cz, scale);
                    if (p != null) {
                        // A tile's centre is (width - x - 0.5, z + 0.5) tiles from the image's top left (live-map-web coords.ts,
                        // tileCenter, on NORTH_UP_SIMPLE_CRS: lat, which is z, grows down the screen).
                        double px = p.pxPerTile();
                        AffineTransform t = new AffineTransform();
                        t.translate(WIDTH / 2.0, HEIGHT / 2.0);
                        t.scale(scale / px, scale / px);
                        t.translate(p.x() - (CollisionMap.WIDTH - cx - 0.5) * px, p.y() - (cz + 0.5) * px);
                        g.drawImage(p.image(), t, null);
                    }
                } catch (IOException | RuntimeException e) {
                    LOG.warn("{}'s card drawn without {}: {}", realm, name, e.toString());
                }
            }
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);
            g.setStroke(new BasicStroke(1f));
            for (int i = 0; i + 1 < players.length; i += 2) {
                double u = WIDTH / 2.0 + (cx - players[i]) * scale;
                double v = HEIGHT / 2.0 + (players[i + 1] - base - cz) * scale;
                if (u < -DOT_RADIUS - 1 || v < -DOT_RADIUS - 1 || u > WIDTH + DOT_RADIUS + 1 || v > HEIGHT + DOT_RADIUS + 1) {
                    continue;
                }
                Ellipse2D dot = new Ellipse2D.Double(u - DOT_RADIUS, v - DOT_RADIUS, 2 * DOT_RADIUS, 2 * DOT_RADIUS);
                g.setColor(DOT_FILL);
                g.fill(dot);
                g.setColor(DOT_STROKE);
                g.draw(dot);
            }
        } finally {
            g.dispose();
        }
        return card;
    }

    /** A part of a floor image of {@code pxPerTile} pixels a tile: its pixels from {@code x, y} on. */
    record Piece(BufferedImage image, int x, int y, int pxPerTile) {}

    /**
     * The part of floor image {@code name} a card of {@code scale} px a tile centred on {@code cx, cz} (tiles, z on the
     * floor) shows, a pixel more on each side for the scaling; null without the image, or for none of it in view.
     */
    static @Nullable Piece piece(Function<String, @Nullable Path> files, String name, double cx, double cz, double scale)
            throws IOException {
        Path whole = files.apply(name);
        if (whole == null) {
            return null;
        }
        int w;
        int h;
        try (ImageInputStream in = ImageIO.createImageInputStream(whole.toFile())) {
            ImageReader r = reader(in);
            try {
                w = r.getWidth(0);
                h = r.getHeight(0);
            } finally {
                r.dispose();
            }
        }
        if (w % CollisionMap.WIDTH != 0 || w / CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT != h) {
            throw new IOException(w + " by " + h + " px is not a floor");
        }
        int px = w / CollisionMap.WIDTH;
        double midX = (CollisionMap.WIDTH - cx - 0.5) * px;
        double midY = (cz + 0.5) * px;
        double halfW = WIDTH / 2.0 * px / scale;
        double halfH = HEIGHT / 2.0 * px / scale;
        int x0 = Math.max(0, (int) Math.floor(midX - halfW) - 1);
        int y0 = Math.max(0, (int) Math.floor(midY - halfH) - 1);
        int x1 = Math.min(w, (int) Math.ceil(midX + halfW) + 1);
        int y1 = Math.min(h, (int) Math.ceil(midY + halfH) + 1);
        if (x1 <= x0 || y1 <= y0) {
            return null;
        }
        Rectangle region = new Rectangle(x0, y0, x1 - x0, y1 - y0);
        String tiles = FloorTiles.dir(name) + "/0/";
        BufferedImage image = files.apply(tiles + "0_0.png") != null ? fromTiles(files, tiles, region) : fromWhole(whole, region);
        return new Piece(image, x0, y0, px);
    }

    /** {@code region} of a floor image put together from its level-0 tiles under {@code tiles}; a tile missing is clear. */
    private static BufferedImage fromTiles(Function<String, @Nullable Path> files, String tiles, Rectangle region)
            throws IOException {
        BufferedImage out = new BufferedImage(region.width, region.height, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = out.createGraphics();
        try {
            g.setComposite(AlphaComposite.Src);
            int px = FloorTiles.PX;
            for (int row = region.y / px; row * px < region.y + region.height; row++) {
                for (int col = region.x / px; col * px < region.x + region.width; col++) {
                    Path f = files.apply(tiles + col + "_" + row + ".png");
                    if (f == null) {
                        continue;
                    }
                    BufferedImage tile = ImageIO.read(f.toFile());
                    if (tile == null) {
                        throw new IOException(f + " is no image");
                    }
                    g.drawImage(tile, col * px - region.x, row * px - region.y, null);
                }
            }
        } finally {
            g.dispose();
        }
        return out;
    }

    /** {@code region} of the image at {@code whole}, decoded alone (the rows above it are read through, not kept). */
    private static BufferedImage fromWhole(Path whole, Rectangle region) throws IOException {
        try (ImageInputStream in = ImageIO.createImageInputStream(whole.toFile())) {
            ImageReader r = reader(in);
            try {
                ImageReadParam p = r.getDefaultReadParam();
                p.setSourceRegion(region);
                return r.read(0, p);
            } finally {
                r.dispose();
            }
        }
    }

    private static ImageReader reader(@Nullable ImageInputStream in) throws IOException {
        if (in == null) {
            throw new IOException("unreadable");
        }
        Iterator<ImageReader> readers = ImageIO.getImageReaders(in);
        if (!readers.hasNext()) {
            throw new IOException("no image");
        }
        ImageReader r = readers.next();
        r.setInput(in, true, true);
        return r;
    }
}
