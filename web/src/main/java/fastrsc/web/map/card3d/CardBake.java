package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferByte;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.zip.DataFormatException;
import java.util.zip.GZIPInputStream;
import java.util.zip.Inflater;
import javax.imageio.ImageIO;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * A realm's static 3D world as tools/realm3d/bake.mjs bakes it: per {@link CardAngle}, floor and zoom level, square
 * tiles of the angle's image plane, each a colour image and the height of the surface every pixel shows; and per floor
 * the height a sprite stands at on each tile. A point at U, V ({@link CardAngle}) lands on a level's pixels at {@code px
 * = U * s, py = -V * s}, {@code s} its pixels a unit; tile i, j holds px {@code i * tilePx} on. Decoded tiles are kept,
 * the least used dropped past {@link #keptTiles}.
 */
public final class CardBake {

    /** The scene's backdrop where the bake drew nothing (viewer World3DView, scene.background). */
    static final int BACKDROP = 0x10101a;
    /** A stored height is Y + this, 0 for nothing there. */
    static final int HEIGHT_BIAS = 8192;

    public record Level(int pxPerTile, double s, Set<Long> tiles) {}

    /** A decoded tile: its colours, 0xRRGGBB, and its heights, Y + {@link #HEIGHT_BIAS} a pixel, 0 for nothing. */
    record Tile(int[] rgb, short[] q) {}

    final Path dir;
    final String mapHash;
    final int tilePx;
    final int botXTiles;
    final int floorHeight;
    final List<CardAngle> angles;
    /** By floor, then angle id, the levels coarsest first. */
    private final Map<Integer, Map<String, List<Level>>> levels;
    private final Map<Integer, String> standFiles;
    private final Map<Integer, float[]> stand = new HashMap<>();
    private final int keptTiles;
    private final Map<String, Tile> kept = new LinkedHashMap<>(16, 0.75f, true);
    long tileDecodes;
    /** Where set, every tile and stand height read is named in it ({@link CardTool}'s fixture). */
    @Nullable Set<String> touched;

    public CardBake(Path dir, int keptTiles) throws IOException {
        this.dir = dir;
        this.keptTiles = keptTiles;
        JsonNode m;
        try (InputStream in = Files.newInputStream(dir.resolve("card3d.json"))) {
            m = JsonMapper.builder().build().readTree(in);
        }
        if (m.path("format").asInt() != 1) {
            throw new IOException(dir + " is not a card bake of format 1");
        }
        mapHash = m.path("mapHash").asString("");
        tilePx = m.get("tilePx").asInt();
        botXTiles = m.get("botXTiles").asInt();
        floorHeight = m.get("floorHeight").asInt();
        List<CardAngle> as = new ArrayList<>();
        for (JsonNode a : m.get("angles")) {
            as.add(new CardAngle(a.get("id").asString(), a.get("yaw").asDouble(), a.get("pitch").asDouble()));
        }
        angles = List.copyOf(as);
        levels = new HashMap<>();
        standFiles = new HashMap<>();
        for (Map.Entry<String, JsonNode> f : m.get("floors").properties()) {
            int floor = Integer.parseInt(f.getKey());
            Map<String, List<Level>> byAngle = new HashMap<>();
            for (Map.Entry<String, JsonNode> a : f.getValue().properties()) {
                List<Level> ls = new ArrayList<>();
                for (Map.Entry<String, JsonNode> l : a.getValue().properties()) {
                    Set<Long> tiles = new HashSet<>();
                    for (JsonNode t : l.getValue()) {
                        tiles.add(key(t.get(0).asInt(), t.get(1).asInt()));
                    }
                    int px = Integer.parseInt(l.getKey());
                    ls.add(new Level(px, px / 128.0, tiles));
                }
                ls.sort((x, y) -> Double.compare(x.s(), y.s()));
                byAngle.put(a.getKey(), List.copyOf(ls));
            }
            levels.put(floor, byAngle);
            standFiles.put(floor, "stand-" + floor + ".f32.gz");
        }
    }

    public String mapHash() {
        return mapHash;
    }

    public List<CardAngle> angles() {
        return angles;
    }

    static long key(int i, int j) {
        return ((long) i << 32) | (j & 0xffffffffL);
    }

    /** Whether the bake has {@code floor} at {@code angle}. */
    public boolean has(int floor, CardAngle angle) {
        Map<String, List<Level>> byAngle = levels.get(floor);
        return byAngle != null && byAngle.containsKey(angle.id());
    }

    /**
     * The height a sprite on tile {@code x, z} (floor-local) of {@code floor} stands at, as the 3D view places it; 0
     * where the bake has none (no land near).
     */
    public synchronized double standAt(int floor, int x, int z) throws IOException {
        float[] s = stand.get(floor);
        if (s == null) {
            String file = standFiles.get(floor);
            if (file == null) {
                return 0;
            }
            byte[] raw;
            try (InputStream in = new GZIPInputStream(Files.newInputStream(dir.resolve(file)))) {
                raw = in.readAllBytes();
            }
            ByteBuffer b = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
            s = new float[botXTiles * floorHeight];
            b.asFloatBuffer().get(s);
            stand.put(floor, s);
        }
        if (x < 0 || z < 0 || x >= botXTiles || z >= floorHeight) {
            return 0;
        }
        if (touched != null) {
            touched.add("stand/" + floor + "/" + (z * botXTiles + x));
        }
        float h = s[z * botXTiles + x];
        return Float.isNaN(h) ? 0 : h;
    }

    /** The finest level of {@code floor} at {@code angle} no coarser than {@code s} pixels a unit asks for, else the finest. */
    Level levelFor(int floor, CardAngle angle, double s) {
        List<Level> ls = levels.get(floor).get(angle.id());
        for (Level l : ls) {
            if (l.s() >= s - 1e-9) {
                return l;
            }
        }
        return ls.getLast();
    }

    /** Tile {@code i, j} of {@code level} of {@code floor} at {@code angle}, decoded; null where the bake has none. */
    synchronized @Nullable Tile tile(int floor, CardAngle angle, Level level, int i, int j) throws IOException {
        if (!level.tiles().contains(key(i, j))) {
            return null;
        }
        String name = angle.id() + "/" + floor + "/" + level.pxPerTile() + "/" + i + "_" + j;
        if (touched != null) {
            touched.add(name);
        }
        Tile t = kept.get(name);
        if (t != null) {
            return t;
        }
        tileDecodes++;
        t = new Tile(colour(dir.resolve(name + ".jpg"), tilePx), heights(dir.resolve(name + ".q"), tilePx));
        kept.put(name, t);
        while (kept.size() > keptTiles) {
            kept.remove(kept.keySet().iterator().next());
        }
        return t;
    }

    private static int[] colour(Path file, int n) throws IOException {
        BufferedImage im = ImageIO.read(file.toFile());
        if (im == null || im.getWidth() != n || im.getHeight() != n) {
            throw new IOException(file + " is not a " + n + " px bake tile");
        }
        int[] rgb = new int[n * n];
        if (im.getType() == BufferedImage.TYPE_3BYTE_BGR) {
            byte[] b = ((DataBufferByte) im.getRaster().getDataBuffer()).getData();
            for (int i = 0, o = 0; i < rgb.length; i++, o += 3) {
                rgb[i] = (b[o + 2] & 255) << 16 | (b[o + 1] & 255) << 8 | (b[o] & 255);
            }
            return rgb;
        }
        im.getRGB(0, 0, n, n, rgb, 0, n);
        for (int i = 0; i < rgb.length; i++) {
            rgb[i] &= 0xffffff;
        }
        return rgb;
    }

    /** A .q file: per row the first height raw and the rest less the one before it, 16-bit little-endian, deflated. */
    static short[] heights(Path file, int n) throws IOException {
        byte[] z = Files.readAllBytes(file);
        byte[] raw = new byte[n * n * 2];
        Inflater inf = new Inflater();
        try {
            inf.setInput(z);
            int got = inf.inflate(raw);
            if (got != raw.length || !inf.finished()) {
                throw new IOException(file + " holds " + got + " bytes of heights, not " + raw.length);
            }
        } catch (DataFormatException e) {
            throw new IOException(file + " is not deflated", e);
        } finally {
            inf.end();
        }
        short[] q = new short[n * n];
        for (int y = 0; y < n; y++) {
            int last = 0;
            for (int x = 0; x < n; x++) {
                int o = (y * n + x) * 2;
                last = (last + ((raw[o] & 255) | (raw[o + 1] & 255) << 8)) & 0xffff;
                q[y * n + x] = (short) last;
            }
        }
        return q;
    }

    synchronized int keptCount() {
        return kept.size();
    }

    /** Drops every decoded tile. */
    public synchronized void forget() {
        kept.clear();
    }
}
