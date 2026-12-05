package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferByte;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.zip.DataFormatException;
import java.util.zip.Deflater;
import java.util.zip.Inflater;
import javax.imageio.ImageIO;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * The 3D map's sprites, from the realm's bake ({@code api/world3d}): the player layer atlas (each pixel's alpha byte a
 * recolour tag, its red the shade), the NPC atlas and the item atlas, with what the viewer reads of each
 * (World3DPlayerSprites, World3DNpcSprites, World3DGroundItems). Every frame is kept deflated and decoded when drawn,
 * the decoded ones kept up to {@link #KEPT_PIXELS}: the atlases decoded whole are over 200 MB.
 */
public final class CardSprites {

    static final int KEPT_PIXELS = 2 << 20;

    /** A frame of an atlas: its box there and its anchor, in its own pixels. */
    record Frame(int x, int y, int w, int h, int ax, int ay) {}

    /** An NPC's quad: its combat width (the client's sideways nudge in a fight). */
    record NpcMeta(int cw) {}

    // Players (World3DPlayerSprites, playerLayerAtlas.ts).
    final double playerScale;
    final int playerAnchorX;
    final int playerAnchorY;
    final int[][] layerOrder;
    final int[] hairPal;
    final int[] clothPal;
    final int[] skinPal;
    /** By animation, slot class ("0", "3", "4"), "order,walk": the atlas tile and its dx, dy. */
    private final Map<Integer, Map<String, Map<String, int[]>>> crops = new HashMap<>();
    private final int[][] playerTiles;

    // NPCs.
    final double npcScale;
    final Map<Integer, NpcMeta> npcMeta = new HashMap<>();
    /** By NPC id, [order][frame]. */
    final Map<Integer, Frame[][]> npcFrames = new HashMap<>();

    // Ground items: atlas pixels are engine units.
    final Map<Integer, Frame> items = new HashMap<>();

    private final Map<String, byte[]> packed = new HashMap<>();
    private final Map<String, int[]> decoded = new LinkedHashMap<>(64, 0.75f, true);
    private long decodedPixels;
    long frameDecodes;
    long packedBytes;

    public CardSprites(Path world3d) throws IOException {
        JsonMapper json = JsonMapper.builder().build();
        JsonNode p = read(json, world3d.resolve("player-layers/index.json"));
        playerScale = p.get("scale").asDouble();
        playerAnchorX = p.get("originX").asInt() + (p.get("width1").asInt() >> 1);
        playerAnchorY = p.get("originY").asInt() + p.get("height").asInt();
        layerOrder = new int[p.get("layerOrder").size()][];
        for (int i = 0; i < layerOrder.length; i++) {
            JsonNode o = p.get("layerOrder").get(i);
            layerOrder[i] = new int[o.size()];
            for (int k = 0; k < o.size(); k++) {
                layerOrder[i][k] = o.get(k).asInt();
            }
        }
        hairPal = ints(p.get("palettes").get("hair"));
        clothPal = ints(p.get("palettes").get("clothing"));
        skinPal = ints(p.get("palettes").get("skin"));
        JsonNode atlas = p.get("atlas");
        playerTiles = new int[atlas.size()][];
        for (int i = 0; i < atlas.size(); i++) {
            JsonNode t = atlas.get(i);
            playerTiles[i] = t == null || t.isNull() ? null : ints(t);
        }
        for (Map.Entry<String, JsonNode> anim : p.get("crops").properties()) {
            Map<String, Map<String, int[]>> byClass = new HashMap<>();
            for (Map.Entry<String, JsonNode> cls : anim.getValue().properties()) {
                Map<String, int[]> byFrame = new HashMap<>();
                for (Map.Entry<String, JsonNode> f : cls.getValue().properties()) {
                    byFrame.put(f.getKey(), ints(f.getValue()));
                }
                byClass.put(cls.getKey(), byFrame);
            }
            crops.put(Integer.parseInt(anim.getKey()), byClass);
        }
        BufferedImage playerAtlas = ImageIO.read(world3d.resolve("player-layers/atlas.png").toFile());
        for (int[] t : playerTiles) {
            if (t != null) {
                pack("p", playerAtlas, t[0], t[1], t[2], t[3]);
            }
        }

        JsonNode n = read(json, world3d.resolve("npc-atlas.json"));
        npcScale = n.get("scale").asDouble();
        for (JsonNode m : n.get("npcs")) {
            npcMeta.put(m.get("id").asInt(), new NpcMeta(m.path("cw").asInt(0)));
        }
        BufferedImage npcAtlas = ImageIO.read(world3d.resolve("npc-atlas.png").toFile());
        for (JsonNode f : n.get("frames")) {
            Frame fr = frame(f);
            Frame[][] byOrder = npcFrames.computeIfAbsent(f.get("id").asInt(), k -> new Frame[10][]);
            int o = f.get("o").asInt();
            int i = f.get("f").asInt();
            Frame[] row = byOrder[o];
            if (row == null || row.length <= i) {
                Frame[] grown = new Frame[i + 1];
                if (row != null) {
                    System.arraycopy(row, 0, grown, 0, row.length);
                }
                byOrder[o] = row = grown;
            }
            row[i] = fr;
            pack("n", npcAtlas, fr.x(), fr.y(), fr.w(), fr.h());
        }
        npcAtlas = null;

        JsonNode it = read(json, world3d.resolve("item-atlas.json"));
        BufferedImage itemAtlas = ImageIO.read(world3d.resolve("item-atlas.png").toFile());
        for (JsonNode f : it.get("frames")) {
            Frame fr = frame(f);
            items.put(f.get("id").asInt(), fr);
            pack("i", itemAtlas, fr.x(), fr.y(), fr.w(), fr.h());
        }
    }

    private static JsonNode read(JsonMapper json, Path p) throws IOException {
        try (InputStream in = Files.newInputStream(p)) {
            return json.readTree(in);
        }
    }

    private static int[] ints(JsonNode a) {
        int[] out = new int[a.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = a.get(i).asInt();
        }
        return out;
    }

    private static Frame frame(JsonNode f) {
        return new Frame(f.get("x").asInt(), f.get("y").asInt(), f.get("w").asInt(), f.get("h").asInt(),
                f.get("ax").asInt(), f.get("ay").asInt());
    }

    private static String key(String atlas, int x, int y, int w, int h) {
        return atlas + x + "," + y + "," + w + "," + h;
    }

    /** Keeps the box of {@code atlas} deflated, as straight ARGB, its alpha untouched (a player pixel's tag). */
    private void pack(String atlas, BufferedImage im, int x, int y, int w, int h) {
        String k = key(atlas, x, y, w, h);
        if (packed.containsKey(k) || w <= 0 || h <= 0) {
            return;
        }
        int[] argb = argb(im, x, y, w, h);
        ByteBuffer raw = ByteBuffer.allocate(argb.length * 4);
        raw.asIntBuffer().put(argb);
        Deflater d = new Deflater(Deflater.BEST_SPEED);
        d.setInput(raw.array());
        d.finish();
        ByteArrayOutputStream out = new ByteArrayOutputStream(argb.length);
        byte[] buf = new byte[8192];
        while (!d.finished()) {
            out.write(buf, 0, d.deflate(buf));
        }
        d.end();
        byte[] z = out.toByteArray();
        packed.put(k, z);
        packedBytes += z.length;
    }

    /** The straight (not premultiplied) ARGB of a box of an 8-bit RGBA image, as its file holds it. */
    private static int[] argb(BufferedImage im, int x, int y, int w, int h) {
        int[] out = new int[w * h];
        if (im.getType() == BufferedImage.TYPE_4BYTE_ABGR) {
            byte[] b = ((DataBufferByte) im.getRaster().getDataBuffer()).getData();
            int stride = im.getWidth() * 4;
            for (int r = 0; r < h; r++) {
                int o = (y + r) * stride + x * 4;
                for (int c = 0; c < w; c++, o += 4) {
                    out[r * w + c] = (b[o] & 255) << 24 | (b[o + 3] & 255) << 16 | (b[o + 2] & 255) << 8 | (b[o + 1] & 255);
                }
            }
            return out;
        }
        return im.getRGB(x, y, w, h, out, 0, w);
    }

    /** The pixels of a frame of atlas {@code atlas} ("p", "n" or "i"), straight ARGB, rows top first. */
    synchronized int[] pixels(String atlas, int x, int y, int w, int h) {
        String k = key(atlas, x, y, w, h);
        int[] px = decoded.get(k);
        if (px != null) {
            return px;
        }
        byte[] z = packed.get(k);
        if (z == null) {
            return null;
        }
        frameDecodes++;
        byte[] raw = new byte[w * h * 4];
        Inflater inf = new Inflater();
        inf.setInput(z);
        try {
            inf.inflate(raw);
        } catch (DataFormatException e) {
            throw new IllegalStateException("a frame deflated here", e);
        } finally {
            inf.end();
        }
        px = new int[w * h];
        ByteBuffer.wrap(raw).asIntBuffer().get(px);
        decoded.put(k, px);
        decodedPixels += px.length;
        while (decodedPixels > KEPT_PIXELS && decoded.size() > 1) {
            var oldest = decoded.entrySet().iterator().next();
            decodedPixels -= oldest.getValue().length;
            decoded.remove(oldest.getKey());
        }
        return px;
    }

    /** The atlas tile and its dx, dy for one layer of a player: null for none. */
    int[] playerCrop(int animId, int slot, int order, int walk) {
        Map<String, Map<String, int[]>> byClass = crops.get(animId);
        if (byClass == null) {
            return null;
        }
        String cls = slot == 3 ? "3" : slot == 4 ? "4" : "0";
        String fk = order + "," + walk;
        Map<String, int[]> table = byClass.getOrDefault(cls, byClass.get("0"));
        int[] c = table == null ? null : table.get(fk);
        if (c == null && byClass.get("0") != null) {
            c = byClass.get("0").get(fk);
        }
        if (c == null || c[0] < 0 || c[0] >= playerTiles.length || playerTiles[c[0]] == null) {
            return null;
        }
        int[] t = playerTiles[c[0]];
        return new int[] {t[0], t[1], t[2], t[3], c[1], c[2]};
    }
}
