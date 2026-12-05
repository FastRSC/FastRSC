package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.io.IOException;
import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * A realm card's frame: the baked static world at a {@link CardCamera} and {@link CardAngle}, the nearest level scaled to the card, and over
 * it the players, NPCs and ground items as the 3D map draws them: camera-facing sprites of the viewer's atlases, each
 * at one depth, its anchor's (spriteDepth.ts), tested per pixel against the bake's depth and the sprites before it, and
 * shown faint where something hides it; the players' worn layers in the client's order, recoloured by their looks.
 * The passes and their order are the viewer's render orders: items 9, rings 10, their hidden parts 10 and 11, players
 * 12, NPCs 12.5, the hidden parts of players 13 (an NPC's hidden-part pass draws nothing: its alpha test, 0.4, is over
 * its opacity, 0.3).
 */
public final class CardComposer {

    /** One player, NPC or ground item of the world feed: z absolute; {@code dir} the server's facing, 8 and 9 the combat stances. */
    public record Mob(Kind kind, int id, int x, int z, int dir, String look, boolean inCombat) {}

    public enum Kind {
        PLAYER,
        NPC,
        ITEM
    }

    // World3DView: sprites lift 160 sin(pitch) units toward the camera, ground items 0.4 of it.
    static final double LIFT = 160;
    static final double ITEM_LIFT = 0.4;
    /** World3DEntities: the ring's band, its radius per kind, its colours and opacity, 6 units over the ground. */
    static final double RING_INNER = 46;
    static final double RING_OUTER = 62;
    static final double PLAYER_RING = 0.52;
    static final double NPC_RING = 0.45;
    static final int PLAYER_RING_RGB = 0xffb1e0;
    static final int NPC_RING_RGB = 0xff6a4d;
    static final int COMBAT_RING_RGB = 0xff2222;
    static final double RING_OPACITY = 0.95;
    static final double RING_HIDDEN = 0.33;
    static final double PLAYER_HIDDEN = 0.3;
    static final double ITEM_HIDDEN = 0.35;
    static final double ALPHA_TEST = 0.06;
    /** spriteFilter.ts: texels a sampled box is narrower than a pixel's footprint. */
    static final double SHARPEN = 0.5;
    /** spriteDepth.ts, combatShift: the client's sideways nudge of a fighter, units per width unit. */
    static final double COMBAT_SHIFT = 256 / 100.0;

    private final CardBake bake;
    private final CardSprites sprites;

    public CardComposer(CardBake bake, CardSprites sprites) {
        this.bake = bake;
        this.sprites = sprites;
    }

    /** What frames took by stage, ns summed over them: the bake's tiles decoded, the background, the sprites. */
    public static final class Times {
        public long tiles;
        public long background;
        public long sprites;
        public int drawn;
    }

    /** The card of {@code mobs} at {@code cam} from {@code angle}, {@code w} by {@code h} px. */
    public BufferedImage compose(CardCamera cam, CardAngle angle, List<Mob> mobs, int w, int h, @Nullable Times times)
            throws IOException {
        long t0 = System.nanoTime();
        Frame f = new Frame(cam, angle, w, h);
        long decoded = f.background();
        long t1 = System.nanoTime();
        int base = cam.floor() * CardCamera.FLOOR_HEIGHT;
        List<Mob> here = mobs.stream()
                .filter(m -> m.z() >= base && m.z() < base + CardCamera.FLOOR_HEIGHT && f.near(m.x(), m.z() - base))
                .toList();
        for (Mob m : here) {
            if (m.kind() == Kind.ITEM) {
                f.item(m, false);
            }
        }
        for (Mob m : here) {
            if (m.kind() != Kind.ITEM) {
                f.ring(m, false);
            }
        }
        for (Mob m : here) {
            if (m.kind() == Kind.ITEM) {
                f.item(m, true);
            }
        }
        for (Mob m : here) {
            if (m.kind() != Kind.ITEM) {
                f.ring(m, true);
            }
        }
        for (Mob m : here) {
            if (m.kind() == Kind.PLAYER) {
                f.player(m, false);
            }
        }
        for (Mob m : here) {
            if (m.kind() == Kind.NPC) {
                f.npc(m);
            }
        }
        for (Mob m : here) {
            if (m.kind() == Kind.PLAYER) {
                f.player(m, true);
            }
        }
        long t2 = System.nanoTime();
        if (times != null) {
            times.tiles += decoded;
            times.background += t1 - t0 - decoded;
            times.sprites += t2 - t1;
            times.drawn += here.size();
        }
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
        System.arraycopy(f.rgb, 0, ((DataBufferInt) out.getRaster().getDataBuffer()).getData(), 0, f.rgb.length);
        return out;
    }

    /** One frame being drawn: its pixels, and the depth of what each shows (D, larger nearer). */
    private final class Frame {
        final CardCamera cam;
        final CardAngle angle;
        final int w;
        final int h;
        final int[] rgb;
        final float[] depth;
        final double s;
        final double uc;
        final double vc;
        final double sin;
        final double cos;
        final double sinYaw;
        final double cosYaw;

        Frame(CardCamera cam, CardAngle angle, int w, int h) {
            this.cam = cam;
            this.angle = angle;
            this.w = w;
            this.h = h;
            rgb = new int[w * h];
            depth = new float[w * h];
            s = h / (cam.zoom() * 128);
            sin = angle.sinPitch();
            cos = angle.cosPitch();
            sinYaw = angle.sinYaw();
            cosYaw = angle.cosYaw();
            double[] c = cam.uv(angle, bake.botXTiles);
            uc = c[0];
            vc = c[1];
        }

        /** Whether tile {@code x, z} may draw on the card, a few tiles past its edge for the tallest sprites. */
        boolean near(int x, int z) {
            double x3 = bake.botXTiles * 128.0 - (x * 128 + 64);
            double z3 = z * 128 + 64;
            double u = w / 2.0 + (x3 * cosYaw - z3 * sinYaw - uc) * s;
            double v = h / 2.0 - (-x3 * sin * sinYaw - z3 * sin * cosYaw - vc) * s;
            double pad = 4 * 128 * s;
            return u > -pad && u < w + pad && v > -2 * pad && v < h + 2 * pad;
        }

        /**
         * The bake's level nearest the card's scale, finer where it can, resampled to the card ({@link Taps}). The
         * depth is the nearest level pixel's. Answers the time its tiles took to decode, ns.
         */
        long background() throws IOException {
            CardBake.Level lv = bake.levelFor(cam.floor(), angle, s);
            double r = lv.s() / s;
            // Level pixel coordinates of the card's pixel i, j's middle: p = r * i + p0, q = r * j + q0.
            double p0 = uc * lv.s() + (0.5 - w / 2.0) * r;
            double q0 = -vc * lv.s() + (0.5 - h / 2.0) * r;
            int px0 = (int) Math.floor(p0 - r) - 1;
            int py0 = (int) Math.floor(q0 - r) - 1;
            int px1 = (int) Math.ceil(p0 + r * w + r) + 1;
            int py1 = (int) Math.ceil(q0 + r * h + r) + 1;
            int cw = px1 - px0;
            int ch = py1 - py0;
            int[] crop = new int[cw * ch];
            short[] cq = new short[cw * ch];
            Arrays.fill(crop, CardBake.BACKDROP);
            int t = bake.tilePx;
            long decoding = 0;
            for (int j = Math.floorDiv(py0, t); j <= Math.floorDiv(py1 - 1, t); j++) {
                for (int i = Math.floorDiv(px0, t); i <= Math.floorDiv(px1 - 1, t); i++) {
                    long d0 = System.nanoTime();
                    CardBake.Tile tile = bake.tile(cam.floor(), angle, lv, i, j);
                    decoding += System.nanoTime() - d0;
                    if (tile == null) {
                        continue;
                    }
                    int x0 = Math.max(px0, i * t);
                    int x1 = Math.min(px1, (i + 1) * t);
                    for (int y = Math.max(py0, j * t); y < Math.min(py1, (j + 1) * t); y++) {
                        int src = (y - j * t) * t + (x0 - i * t);
                        int dst = (y - py0) * cw + (x0 - px0);
                        System.arraycopy(tile.rgb(), src, crop, dst, x1 - x0);
                        System.arraycopy(tile.q(), src, cq, dst, x1 - x0);
                    }
                }
            }
            Taps tx = Taps.of(p0 - px0, r, w, cw);
            Taps ty = Taps.of(q0 - py0, r, h, ch);
            // Across each crop row the card needs, then down.
            int rowsUsed = ty.last() + 1;
            float[] across = new float[rowsUsed * w * 3];
            for (int y = ty.first(); y < rowsUsed; y++) {
                int row = y * cw;
                int o = y * w * 3;
                for (int i = 0; i < w; i++, o += 3) {
                    float sr = 0;
                    float sg = 0;
                    float sb = 0;
                    for (int k = 0; k < tx.n[i]; k++) {
                        int c = crop[row + tx.start[i] + k];
                        float wt = tx.weight[i * Taps.MAX + k];
                        sr += (c >> 16 & 255) * wt;
                        sg += (c >> 8 & 255) * wt;
                        sb += (c & 255) * wt;
                    }
                    across[o] = sr;
                    across[o + 1] = sg;
                    across[o + 2] = sb;
                }
            }
            for (int j = 0; j < h; j++) {
                int qy = (int) Math.floor(q0 + r * j - py0);
                double vLevel = -(qy + py0 + 0.5) / lv.s();
                double dBase = -vLevel * cos / sin;
                for (int i = 0; i < w; i++) {
                    float sr = 0;
                    float sg = 0;
                    float sb = 0;
                    for (int k = 0; k < ty.n[j]; k++) {
                        int a = ((ty.start[j] + k) * w + i) * 3;
                        float wt = ty.weight[j * Taps.MAX + k];
                        sr += across[a] * wt;
                        sg += across[a + 1] * wt;
                        sb += across[a + 2] * wt;
                    }
                    int o = j * w + i;
                    rgb[o] = Math.round(sr) << 16 | Math.round(sg) << 8 | Math.round(sb);
                    int hq = cq[qy * cw + (int) Math.floor(p0 + r * i - px0)] & 0xffff;
                    // A surface's depth from its height on its own row: D = (Y - V cos) / sin.
                    depth[o] = hq == 0 ? Float.NEGATIVE_INFINITY : (float) ((hq - CardBake.HEIGHT_BIAS) / sin + dBase);
                }
            }
            return decoding;
        }

        /** Where a mob on tile {@code x, z} (floor-local) stands: its screen anchor u, v, and its depth before any lift. */
        double[] anchor(int x, int z) throws IOException {
            double y = bake.standAt(cam.floor(), x, z);
            double x3 = bake.botXTiles * 128.0 - (x * 128 + 64);
            double z3 = z * 128 + 64;
            double u = x3 * cosYaw - z3 * sinYaw;
            double v = -x3 * sin * sinYaw + y * cos - z3 * sin * cosYaw;
            double d = x3 * cos * sinYaw + y * sin + z3 * cos * cosYaw;
            return new double[] {w / 2.0 + (u - uc) * s, h / 2.0 - (v - vc) * s, d, y};
        }

        void item(Mob m, boolean hidden) throws IOException {
            CardSprites.Frame fr = sprites.items.get(m.id());
            if (fr == null) {
                return;
            }
            int[] px = sprites.pixels("i", fr.x(), fr.y(), fr.w(), fr.h());
            double[] a = anchor(m.x(), m.z() - m.z() / CardCamera.FLOOR_HEIGHT * CardCamera.FLOOR_HEIGHT);
            float d = (float) (a[2] + LIFT * sin * ITEM_LIFT);
            sprite(px, fr.w(), fr.h(), fr.ax(), fr.ay(), 1.0, a[0], a[1], d, hidden ? ITEM_HIDDEN : 1, hidden, true);
        }

        void npc(Mob m) throws IOException {
            CardSprites.Frame[][] byOrder = sprites.npcFrames.get(m.id());
            if (byOrder == null) {
                return;
            }
            int order = angle.order(m.dir() >= 0 && m.dir() <= 7 ? m.dir() : 0);
            double shift = 0;
            if (m.dir() == 8 || m.dir() == 9) {
                CardSprites.NpcMeta meta = sprites.npcMeta.get(m.id());
                shift = (m.dir() == 8 ? -1 : 1) * COMBAT_SHIFT * (meta == null ? 0 : meta.cw());
                if (byOrder[m.dir()] != null && byOrder[m.dir()].length > 0) {
                    order = m.dir();
                }
            }
            CardSprites.Frame[] frames = byOrder[order];
            if (frames == null || frames.length == 0 || frames[0] == null) {
                return;
            }
            CardSprites.Frame fr = frames[0];
            int[] px = sprites.pixels("n", fr.x(), fr.y(), fr.w(), fr.h());
            double[] a = anchor(m.x(), m.z() % CardCamera.FLOOR_HEIGHT);
            float d = (float) (a[2] + LIFT * sin);
            sprite(px, fr.w(), fr.h(), fr.ax(), fr.ay(), sprites.npcScale, a[0] + shift * s, a[1], d, 1, false, false);
        }

        void player(Mob m, boolean hidden) throws IOException {
            if (m.look() == null || m.look().isEmpty()) {
                return;
            }
            String[] halves = m.look().split("\\|", -1);
            String[] ls = halves[0].split(",");
            int[] layers = new int[12];
            for (int i = 0; i < 12 && i < ls.length; i++) {
                layers[i] = parse(ls[i]);
            }
            String[] cs = halves.length > 1 ? halves[1].split(",") : new String[0];
            int hair = sprites.hairPal[clamp(cs.length > 0 ? parse(cs[0]) : 0, sprites.hairPal.length)];
            int top = sprites.clothPal[clamp(cs.length > 1 ? parse(cs[1]) : 0, sprites.clothPal.length)];
            int bottom = sprites.clothPal[clamp(cs.length > 2 ? parse(cs[2]) : 0, sprites.clothPal.length)];
            int skin = sprites.skinPal[clamp(cs.length > 3 ? parse(cs[3]) : 0, sprites.skinPal.length)];
            int dir = m.dir() >= 0 && m.dir() <= 9 ? m.dir() : 0;
            int order = dir <= 7 ? angle.order(dir) : dir;
            double shift = dir == 8 ? -COMBAT_SHIFT * 5 : dir == 9 ? COMBAT_SHIFT * 5 : 0;
            double[] a = anchor(m.x(), m.z() % CardCamera.FLOOR_HEIGHT);
            float d = (float) (a[2] + LIFT * sin);
            int[] drawOrder = sprites.layerOrder[order <= 7 ? order : 2];
            for (int slot : drawOrder) {
                int animId = layers[slot] - 1;
                if (animId < 0) {
                    continue;
                }
                int[] c = sprites.playerCrop(animId, slot, order, 0);
                if (c == null) {
                    continue;
                }
                int[] raw = sprites.pixels("p", c[0], c[1], c[2], c[3]);
                if (raw == null) {
                    continue;
                }
                int[] px = recolour(raw, hair, top, bottom, skin);
                int lax = sprites.playerAnchorX - c[4];
                int lay = sprites.playerAnchorY - c[5];
                sprite(px, c[2], c[3], lax, lay, sprites.playerScale, a[0] + shift * s, a[1], d,
                        hidden ? PLAYER_HIDDEN : 1, hidden, true);
            }
        }

        /** The ground ring under a player or NPC, a band on the ground, faint where something hides it. */
        void ring(Mob m, boolean hidden) throws IOException {
            double radius = m.kind() == Kind.PLAYER ? PLAYER_RING : NPC_RING;
            int colour = m.inCombat() ? COMBAT_RING_RGB : m.kind() == Kind.PLAYER ? PLAYER_RING_RGB : NPC_RING_RGB;
            double[] a = anchor(m.x(), m.z() % CardCamera.FLOOR_HEIGHT);
            double lift = 6;
            double cu = a[0];
            double cv = a[1] - lift * cos * s;
            double cd = a[2] + lift * sin;
            double outer = RING_OUTER * radius;
            int i0 = (int) Math.floor(cu - outer * s) - 1;
            int i1 = (int) Math.ceil(cu + outer * s) + 1;
            int j0 = (int) Math.floor(cv - outer * s * sin) - 1;
            int j1 = (int) Math.ceil(cv + outer * s * sin) + 1;
            double alpha = hidden ? RING_HIDDEN : RING_OPACITY;
            for (int j = Math.max(0, j0); j < Math.min(h, j1); j++) {
                for (int i = Math.max(0, i0); i < Math.min(w, i1); i++) {
                    // The pixel's point on the ring's plane, in ring units.
                    double dx = (i + 0.5 - cu) / s / radius;
                    double dz = (j + 0.5 - cv) / (s * sin) / radius;
                    double dist = Math.hypot(dx, dz);
                    double fw = dist == 0 ? 1 : (Math.abs(dx) + Math.abs(dz) / sin) / dist / (s * radius);
                    fw = Math.max(fw, 1e-3);
                    double cover = Math.max(0, Math.min(dist + fw / 2, RING_OUTER) - Math.max(dist - fw / 2, RING_INNER));
                    cover = Math.min(1, cover / fw);
                    if (cover <= 0) {
                        continue;
                    }
                    int o = j * w + i;
                    float dd = (float) (cd + dz * radius * cos);
                    boolean front = dd >= depth[o];
                    if (front == hidden) {
                        continue;
                    }
                    rgb[o] = blend(rgb[o], colour, alpha * cover);
                    if (hidden) {
                        depth[o] = dd;
                    }
                }
            }
        }

        /**
         * A camera-facing sprite of {@code px} ({@code fw} by {@code fh} straight ARGB) whose texel {@code ax, ay} stands
         * at screen {@code u, v}, {@code scale} texels a unit, all at depth {@code d}. Sampled as spriteFilter.ts samples:
         * the nearest texel magnified, a box over the pixel's footprint minified. Solid, it draws where nothing nearer
         * is and writes its depth; {@code hidden}, only where something nearer is, at {@code opacity}.
         */
        void sprite(int[] px, int fw, int fh, double ax, double ay, double scale, double u, double v, float d,
                double opacity, boolean hidden, boolean writeHidden) {
            double k = scale / s;
            int i0 = Math.max(0, (int) Math.floor(u - ax / k) - 1);
            int i1 = Math.min(w, (int) Math.ceil(u + (fw - ax) / k) + 1);
            int j0 = Math.max(0, (int) Math.floor(v - ay / k) - 1);
            int j1 = Math.min(h, (int) Math.ceil(v + (fh - ay) / k) + 1);
            double foot = Math.max(k - SHARPEN, 1);
            for (int j = j0; j < j1; j++) {
                double ty = ay + (j + 0.5 - v) * k;
                for (int i = i0; i < i1; i++) {
                    int o = j * w + i;
                    boolean front = d >= depth[o];
                    if (front == hidden) {
                        continue;
                    }
                    double tx = ax + (i + 0.5 - u) * k;
                    int c;
                    double cover;
                    if (k <= 1) {
                        int qx = (int) Math.floor(tx);
                        int qy = (int) Math.floor(ty);
                        if (qx < 0 || qy < 0 || qx >= fw || qy >= fh) {
                            continue;
                        }
                        c = px[qy * fw + qx];
                        cover = (c >>> 24) / 255.0;
                    } else {
                        double lx = Math.max(tx - foot / 2, 0);
                        double hx = Math.min(tx + foot / 2, fw);
                        double ly = Math.max(ty - foot / 2, 0);
                        double hy = Math.min(ty + foot / 2, fh);
                        if (lx >= hx || ly >= hy) {
                            continue;
                        }
                        double sr = 0;
                        double sg = 0;
                        double sb = 0;
                        double sa = 0;
                        for (int y = (int) Math.floor(ly); y < hy; y++) {
                            double wy = Math.min(y + 1, hy) - Math.max(y, ly);
                            for (int x = (int) Math.floor(lx); x < hx; x++) {
                                int t = px[y * fw + x];
                                double a = (t >>> 24) / 255.0;
                                if (a == 0) {
                                    continue;
                                }
                                double wt = (Math.min(x + 1, hx) - Math.max(x, lx)) * wy * a;
                                sr += (t >> 16 & 255) * wt;
                                sg += (t >> 8 & 255) * wt;
                                sb += (t & 255) * wt;
                                sa += wt;
                            }
                        }
                        if (sa <= 0) {
                            continue;
                        }
                        c = (int) Math.round(sr / sa) << 16 | (int) Math.round(sg / sa) << 8 | (int) Math.round(sb / sa);
                        cover = sa / (foot * foot);
                    }
                    if (cover < ALPHA_TEST) {
                        continue;
                    }
                    rgb[o] = blend(rgb[o], c & 0xffffff, Math.min(1, cover) * opacity);
                    if (!hidden || writeHidden) {
                        depth[o] = d;
                    }
                }
            }
        }
    }

    /**
     * A player layer's pixels recoloured as the viewer's shader does (World3DPlayerSprites): the alpha byte tags the
     * part, 0xFF as it is, 0xFE hair, 0xFD top, 0xFC bottom, 0xFB skin; the red byte is the shade. Opaque where tagged.
     */
    static int[] recolour(int[] raw, int hair, int top, int bottom, int skin) {
        int[] out = new int[raw.length];
        for (int i = 0; i < raw.length; i++) {
            int t = raw[i];
            int tag = t >>> 24;
            if (tag == 0) {
                continue;
            }
            int shade = t >> 16 & 255;
            int rgb = switch (tag) {
                case 0xff -> t & 0xffffff;
                case 0xfe -> shaded(hair, shade);
                case 0xfd -> shaded(top, shade);
                case 0xfc -> shaded(bottom, shade);
                case 0xfb -> (int) Math.round((skin >> 16 & 255) * 255.0 / 256) << 16
                        | ((skin >> 8 & 255) * shade + 127) / 255 << 8
                        | ((skin & 255) * shade + 127) / 255;
                default -> t & 0xffffff;
            };
            out[i] = 0xff000000 | rgb;
        }
        return out;
    }

    private static int shaded(int pal, int shade) {
        return ((pal >> 16 & 255) * shade + 127) / 255 << 16 | ((pal >> 8 & 255) * shade + 127) / 255 << 8
                | ((pal & 255) * shade + 127) / 255;
    }

    private static int blend(int dst, int src, double a) {
        if (a >= 1) {
            return src;
        }
        int r = (int) Math.round((src >> 16 & 255) * a + (dst >> 16 & 255) * (1 - a));
        int g = (int) Math.round((src >> 8 & 255) * a + (dst >> 8 & 255) * (1 - a));
        int b = (int) Math.round((src & 255) * a + (dst & 255) * (1 - a));
        return r << 16 | g << 8 | b;
    }

    /**
     * One axis of a resample: output sample {@code i} at {@code origin + r * i} in source pixels (pixel n spans n to n +
     * 1) takes {@code n[i]} source pixels from {@code start[i]}, weighted: their overlap with a box {@code r} wide where
     * the source is finer ({@code r > 1}), else linearly between the two nearest pixel middles.
     */
    record Taps(int[] start, int[] n, float[] weight) {

        static final int MAX = 4;

        static Taps of(double origin, double r, int count, int size) {
            int[] start = new int[count];
            int[] n = new int[count];
            float[] weight = new float[count * MAX];
            for (int i = 0; i < count; i++) {
                double p = origin + r * i;
                if (r > 1) {
                    double lo = p - r / 2;
                    double hi = p + r / 2;
                    int x0 = Math.max(0, (int) Math.floor(lo));
                    int x1 = Math.min(size, (int) Math.ceil(hi));
                    start[i] = x0;
                    n[i] = Math.min(MAX, x1 - x0);
                    double sum = 0;
                    for (int k = 0; k < n[i]; k++) {
                        double wt = Math.min(x0 + k + 1, hi) - Math.max(x0 + k, lo);
                        weight[i * MAX + k] = (float) wt;
                        sum += wt;
                    }
                    for (int k = 0; k < n[i]; k++) {
                        weight[i * MAX + k] /= (float) sum;
                    }
                } else {
                    double x = p - 0.5;
                    int x0 = Math.clamp((long) Math.floor(x), 0, size - 2);
                    double f = Math.clamp(x - x0, 0, 1);
                    start[i] = x0;
                    n[i] = 2;
                    weight[i * MAX] = (float) (1 - f);
                    weight[i * MAX + 1] = (float) f;
                }
            }
            return new Taps(start, n, weight);
        }

        int first() {
            return start[0];
        }

        int last() {
            return start[start.length - 1] + n[n.length - 1] - 1;
        }
    }

    private static int parse(String s) {
        try {
            return Integer.parseInt(s.trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private static int clamp(int i, int n) {
        return Math.max(0, Math.min(n - 1, i));
    }
}
