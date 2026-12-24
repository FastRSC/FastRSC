import java.io.BufferedOutputStream;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import java.util.function.LongFunction;
import java.util.zip.Deflater;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.live.WorldWire.Bubble;
import openrsc.livemap.live.WorldWire.Changes;
import openrsc.livemap.live.WorldWire.Chat;
import openrsc.livemap.live.WorldWire.ClassDelta;
import openrsc.livemap.live.WorldWire.Decoder;
import openrsc.livemap.live.WorldWire.Details;
import openrsc.livemap.live.WorldWire.Frame;
import openrsc.livemap.live.WorldWire.Held;
import openrsc.livemap.live.WorldWire.Hello;
import openrsc.livemap.live.WorldWire.Keys;
import openrsc.livemap.live.WorldWire.Memory;
import openrsc.livemap.live.WorldWire.PlayerDetails;
import openrsc.livemap.live.WorldWire.Projectile;
import openrsc.livemap.live.WorldWire.QuestStage;
import openrsc.livemap.live.WorldWire.Skill;
import openrsc.livemap.live.WorldWire.Tick;
import openrsc.livemap.live.WorldWire.TickTime;
import openrsc.livemap.live.WorldWire.Worn;

/**
 * Writes WorldWire's vectors from the map renderer's own class: streams of frames, each a hello, ticks full and delta
 * of every class over a reader's held rows, details frames, deflated frames, and at a stream's end often a frame broken
 * on purpose. Each frame's inputs, then {@code = } and the bytes Java wrote in hex, then the lines {@code | } of what a
 * {@link Decoder} following the stream read from them (or {@code ! } and its {@code Malformed} message). A stream's
 * {@code state} is the decoder's keys and rows, in its maps' order. tests/world_wire.rs writes and reads each frame
 * with the Rust port and compares both.
 *
 * <p>Strings are their UTF-8 bytes in hex, {@code -} when empty, {@code ~} for null. A row's cells are joined by
 * commas: {@code ~} null, a number, or {@code s} and the string's hex.
 *
 * <p>{@code java -cp fastrsc-server.jar rust/map/tests/vectors/WorldWireVectors.java >
 * rust/map/tests/vectors/world-wire.txt}, the jar the server's, which holds {@code openrsc.livemap.live.WorldWire}.
 */
public final class WorldWireVectors {
    static final long SEED = 20261224L;
    static final int STREAMS = 190;
    static final HexFormat HEX = HexFormat.of();
    static final Random r = new Random(SEED);
    static PrintStream out;
    static final Map<String, Integer> counts = new TreeMap<>();

    static final int W = WorldWire.WIDTH;
    static final int[] DX = {0, 1, 1, 1, 0, -1, -1, -1};
    static final int[] DZ = {-1, -1, 0, 1, 1, 1, 0, -1};

    static final String[] NAMES = {
        "Zezima", "Bob", "Man", "Guard", "Lumbridge Guide", "", "Ünïcödé", "日本語", "x😀y", "a,b|c:d", "  spaced  ",
        "Hans", "Goblin", "Coins", "Rune 2h", "Tree", "Door"
    };
    static final String[] TEXTS = {
        "hello", "buying gf", "", "selling lobs 200ea", "😀😀", "ça va?", "a\tb", "line, with | odd : chars", "hi",
        "@red@wildy now", "日本語のテキスト"
    };

    static int count(String kind) {
        return counts.merge(kind, 1, Integer::sum);
    }

    public static void main(String[] args) {
        out = new PrintStream(
                new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false, StandardCharsets.UTF_8);
        out.println("# WorldWire vectors: rust/map/tests/vectors/WorldWireVectors.java, seed " + SEED);
        handcrafted();
        for (int s = 0; s < STREAMS; s++) {
            stream(s);
        }
        squeezes();
        inflates();
        out.println("# counts " + counts);
        out.flush();
    }

    // ---- text ----

    static String hex(String s) {
        return s == null ? "~" : s.isEmpty() ? "-" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    static String bytes(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    static String cell(Object o) {
        if (o == null) {
            return "~";
        }
        if (o instanceof String s) {
            return "s" + (s.isEmpty() ? "" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8)));
        }
        return String.valueOf((Long) o);
    }

    static String cells(List<Object> row) {
        if (row.isEmpty()) {
            return "-";
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < row.size(); i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(cell(row.get(i)));
        }
        return sb.toString();
    }

    static String longs(Iterable<Long> keys) {
        StringBuilder sb = new StringBuilder();
        for (long k : keys) {
            if (!sb.isEmpty()) {
                sb.append(',');
            }
            sb.append(k);
        }
        return sb.isEmpty() ? "-" : sb.toString();
    }

    static String longs(long[] keys) {
        List<Long> l = new ArrayList<>();
        for (long k : keys) {
            l.add(k);
        }
        return longs(l);
    }

    static String chatFields(Chat c) {
        return c.kind() + " " + hex(c.from()) + " " + c.index() + " " + hex(c.to()) + " " + hex(c.text()) + " " + c.seq()
                + " " + c.at() + " " + (c.distant() ? 1 : 0) + " " + longs(c.heard());
    }

    // ---- decoding ----

    static void dump(Frame f, Decoder d) {
        switch (f) {
            case Hello h -> out.println("| hello " + h.world() + " " + hex(h.realm()) + " " + hex(h.name()) + " "
                    + h.interval() + " " + h.tickMs());
            case Tick t -> {
                int[] sizes = d.sizes();
                StringBuilder sz = new StringBuilder();
                for (int i = 0; i < sizes.length; i++) {
                    sz.append(i > 0 ? "," : "").append(sizes[i]);
                }
                out.println("| tick " + t.tick() + " " + (t.full() ? 1 : 0) + " " + sz);
                out.println("| classes " + String.join(",", t.classes().keySet()));
                for (Map.Entry<String, ClassDelta> e : t.classes().entrySet()) {
                    ClassDelta c = e.getValue();
                    for (List<Object> u : c.u()) {
                        out.println("| u " + e.getKey() + " " + cells(u));
                    }
                    for (List<Object> p : c.p()) {
                        out.println("| p " + e.getKey() + " " + cells(p));
                    }
                    if (!c.r().isEmpty()) {
                        out.println("| r " + e.getKey() + " " + longs(c.r()));
                    }
                }
                for (Chat c : t.chat()) {
                    out.println("| chat " + chatFields(c));
                }
                for (Bubble b : t.bubbles()) {
                    out.println("| bubble " + b.x() + " " + b.z() + " " + b.kind() + " " + b.flags() + " " + b.aboutX()
                            + " " + b.aboutZ());
                }
                for (Projectile p : t.projectiles()) {
                    out.println("| shot " + (p.fromNpc() ? 1 : 0) + " " + p.from() + " " + (p.toNpc() ? 1 : 0) + " "
                            + p.to() + " " + p.type());
                }
                for (TickTime x : t.ticks()) {
                    out.println("| time " + x.tick() + " " + x.micros() + " " + x.lateMicros() + " " + x.allocatedKib()
                            + " " + x.players());
                }
                for (Memory m : t.memory()) {
                    out.println("| mem " + m.tick() + " " + m.usedKib() + " " + m.committedKib() + " "
                            + m.collections() + " " + m.pausedMs() + " " + m.lastPauseMs());
                }
            }
            case Details x -> {
                out.println("| details " + x.tick() + " " + x.players().size());
                for (PlayerDetails p : x.players()) {
                    detailLines("| ", p);
                }
            }
        }
    }

    /** Decodes {@code b}; false when the decoder threw, which ends its stream. */
    static boolean decode(Decoder d, byte[] b) {
        Frame f;
        try {
            f = d.decode(b);
        } catch (WorldWire.UnknownFormat e) {
            out.println("! unknown " + e.format() + " " + e.getMessage());
            count("decode unknown format");
            return false;
        } catch (WorldWire.Malformed e) {
            out.println("! " + e.getMessage());
            count("decode malformed");
            return false;
        } catch (RuntimeException e) {
            throw new IllegalStateException("not Malformed: " + bytes(b), e);
        }
        dump(f, d);
        count("decode ok");
        return true;
    }

    static void state(Decoder d) {
        out.println("state");
        for (String cls : WorldWire.CLASSES) {
            out.println("| keys " + cls + " " + longs(d.keys(cls).toArray()));
            for (Map.Entry<Long, List<Object>> e : d.rows(cls).entrySet()) {
                out.println("| row " + cls + " " + e.getKey() + " " + cells(e.getValue()));
            }
        }
    }

    // ---- values ----

    static long anyLong() {
        return switch (r.nextInt(6)) {
            case 0, 1, 2 -> r.nextInt(101) - 50;
            case 3 -> r.nextInt(100_000);
            case 4 -> (r.nextLong() >> 20);
            default -> r.nextBoolean() ? (1L << 61) - r.nextInt(1000) : -(1L << 61) + r.nextInt(1000);
        };
    }

    static long nonNeg() {
        return switch (r.nextInt(5)) {
            case 0, 1 -> r.nextInt(128);
            case 2 -> r.nextInt(20_000);
            case 3 -> r.nextLong() >>> 20;
            default -> r.nextLong() >>> 1;
        };
    }

    static long key() {
        return switch (r.nextInt(10)) {
            case 0, 1, 2, 3, 4, 5, 6 -> r.nextInt(300);
            case 7, 8 -> r.nextInt(100_000);
            default -> r.nextLong() >>> 14;
        };
    }

    static String name() {
        return NAMES[r.nextInt(NAMES.length)];
    }

    static String text() {
        return r.nextInt(4) == 0 ? "t" + r.nextInt(30) : TEXTS[r.nextInt(TEXTS.length)];
    }

    static String look() {
        switch (r.nextInt(12)) {
            case 0, 1, 2, 3 -> {
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < 12; i++) {
                    sb.append(i > 0 ? "," : "").append(r.nextInt(5) == 0 ? r.nextInt(1_000_000_000) : r.nextInt(200));
                }
                sb.append('|');
                for (int i = 0; i < 4; i++) {
                    sb.append(i > 0 ? "," : "").append(r.nextInt(30));
                }
                return sb.toString();
            }
            case 4, 5, 6 -> {
                return "|" + r.nextInt(20) + "," + r.nextInt(20) + "," + r.nextInt(20) + "," + r.nextInt(20);
            }
            default -> {
                String[] odd = {
                    "", "|", "1,2|3,4,5,6", "|1,2,3", "|1,2,3,4,5", "|01,2,3,4", "|0,0,0,0", "|1234567890,1,2,3",
                    "|123456789,1,2,3", "1|2|3", "|1,,2,3", "|a,b,c,d", "|1,2,3,4,", "abc", "|-1,2,3,4", "|+1,2,3,4",
                    "1,2,3,4,5,6,7,8,9,10,11,12|1,2,3,4", "1,2,3,4,5,6,7,8,9,10,11|1,2,3,4", "|١,2,3,4", "x😀|1,2,3,4"
                };
                return odd[r.nextInt(odd.length)];
            }
        }
    }

    static String worn(int n) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < n; i++) {
            sb.append(i > 0 ? "," : "").append(r.nextInt(11)).append(':').append(r.nextInt(1500)).append(':')
                    .append(r.nextInt(10) == 0 ? nonNeg() : 1);
        }
        return sb.toString();
    }

    static String worn() {
        switch (r.nextInt(14)) {
            case 0, 1, 2, 3, 4, 5 -> {
                return worn(1 + r.nextInt(11));
            }
            case 6 -> {
                return "";
            }
            case 7 -> {
                return worn(1 + r.nextInt(3)) + ",";
            }
            case 8 -> {
                return worn(1 + r.nextInt(3)) + ":";
            }
            case 9 -> {
                String[] odd = {",", ",,", "+3:007:1", "١:2:3", "0:0:0", "10:1500:" + Long.MAX_VALUE};
                return odd[r.nextInt(odd.length)];
            }
            case 10 -> {
                return worn(WorldWire.MAX_WORN);
            }
            case 11 -> {
                return worn(40 + r.nextInt(24));
            }
            default -> {
                return worn(1 + r.nextInt(4));
            }
        }
    }

    // ---- rows ----

    static List<Object> row(int ci, long key, long tick) {
        List<Object> row = new ArrayList<>(Collections.nCopies(W, null));
        row.set(WorldWire.KEY, key);
        if (ci >= 3) {
            row.set(WorldWire.ID, r.nextInt(6) == 0 ? Long.valueOf(-1L) : r.nextInt(12) == 0 ? null : Long.valueOf(anyLong()));
        } else {
            row.set(WorldWire.ID, r.nextInt(10) == 0 ? null : nonNeg());
        }
        row.set(WorldWire.X, 2L + r.nextInt(r.nextInt(8) == 0 ? 1_000_000 : 1000));
        row.set(WorldWire.Z, 2L + r.nextInt(r.nextInt(8) == 0 ? 1_000_000 : 4000));
        for (int c = WorldWire.NAME; c < W; c++) {
            if (r.nextInt(ci == 0 ? 2 : 4) == 0) {
                row.set(c, value(c, tick));
            }
        }
        if (ci == 0 && r.nextInt(3) == 0) {
            row.set(WorldWire.WORN, worn());
        }
        if (r.nextInt(4) == 0) {
            int n = 4 + r.nextInt(W - 3);
            while (row.size() > n) {
                row.removeLast();
            }
        } else if (r.nextBoolean()) {
            while (row.size() > 1 && row.getLast() == null) {
                row.removeLast();
            }
        }
        return row;
    }

    static Object value(int c, long tick) {
        if (r.nextInt(8) == 0) {
            return null;
        }
        return switch (c) {
            case WorldWire.NAME -> name();
            case WorldWire.LOOK -> look();
            case WorldWire.MSG -> text();
            case WorldWire.WORN -> worn();
            case WorldWire.ID -> Math.min(nonNeg(), 1L << 61);
            case WorldWire.X, WorldWire.Z -> 2L + r.nextInt(1000);
            case WorldWire.DIR -> r.nextInt(5) == 0 ? (long) (r.nextInt(20) - 5) : (long) r.nextInt(8);
            case WorldWire.IN_COMBAT, WorldWire.SKULLED, WorldWire.NOTED -> (long) new int[] {0, 1, 1, 5, -1}[r.nextInt(5)];
            case WorldWire.DMG_TICK, WorldWire.MSG_TICK, WorldWire.BUBBLE_TICK ->
                r.nextInt(3) == 0 ? tick : tick - r.nextInt(r.nextBoolean() ? 10 : 100_000) + (r.nextInt(10) == 0 ? 5 : 0);
            case WorldWire.FLAGS -> r.nextInt(4) == 0 ? 0L : nonNeg();
            default -> anyLong();
        };
    }

    static void grow(List<Object> row, int n) {
        while (row.size() < n) {
            row.add(null);
        }
    }

    /** A row changed from {@code was} as a world's tick changes one. */
    static List<Object> mutate(int ci, List<Object> was, long tick) {
        List<Object> now = new ArrayList<>(was);
        int kind = r.nextInt(14);
        if (kind <= 3 || kind == 10) {
            int d = r.nextInt(8);
            long x = (Long) now.get(WorldWire.X);
            long z = (Long) now.get(WorldWire.Z);
            if (x < 2 || z < 2) {
                d = 3;
            }
            now.set(WorldWire.X, x + DX[d]);
            now.set(WorldWire.Z, z + DZ[d]);
            int f = r.nextInt(10);
            if (f < 7) {
                grow(now, WorldWire.DIR + 1);
                now.set(WorldWire.DIR, (long) d);
            } else if (f == 8) {
                grow(now, WorldWire.DIR + 1);
                now.set(WorldWire.DIR, r.nextBoolean() ? null : (long) ((d + 1) % 8));
            }
            if (kind == 10) {
                changeSome(now, 1 + r.nextInt(3), tick);
            }
        } else if (kind == 4) {
            if (r.nextBoolean()) {
                now.set(WorldWire.X, 2L + r.nextInt(1000));
            }
            now.set(WorldWire.Z, 2L + r.nextInt(r.nextBoolean() ? 1000 : 1_000_000));
            if (r.nextBoolean()) {
                grow(now, WorldWire.DIR + 1);
                now.set(WorldWire.DIR, (long) r.nextInt(8));
            }
            if (r.nextBoolean()) {
                changeSome(now, 1 + r.nextInt(2), tick);
            }
        } else if (kind == 5) {
            changeSome(now, 1, tick);
        } else if (kind == 6) {
            changeSome(now, 2 + r.nextInt(4), tick);
        } else if (kind == 7) {
            changeSome(now, 18, tick);
        } else if (kind == 8) {
            grow(now, WorldWire.DMG_TICK + 1);
            now.set(WorldWire.DMG, r.nextInt(6) == 0 ? null : (long) r.nextInt(30));
            now.set(WorldWire.DMG_TICK, r.nextInt(4) == 0 ? tick - 1 : tick);
            if (r.nextBoolean()) {
                now.set(WorldWire.HP, (long) r.nextInt(99));
            }
        } else if (kind == 9) {
            if (r.nextBoolean()) {
                int n = 4 + r.nextInt(Math.max(1, now.size() - 3));
                while (now.size() > n) {
                    now.removeLast();
                }
            } else {
                grow(now, W);
                changeSome(now, 1, tick);
            }
        } else if (kind == 11) {
            grow(now, WorldWire.FLAGS + 1);
            now.set(WorldWire.FLAGS, r.nextBoolean() ? null : (long) r.nextInt(8));
            now.set(WorldWire.IN_COMBAT, r.nextBoolean() ? null : (long) r.nextInt(2));
        }
        // kind 12, 13: nothing changes
        return now;
    }

    static void changeSome(List<Object> row, int n, long tick) {
        for (int i = 0; i < n; i++) {
            int c = 1 + r.nextInt(W - 1);
            if (c == WorldWire.X || c == WorldWire.Z) {
                continue;
            }
            grow(row, c + 1);
            row.set(c, value(c, tick));
        }
    }

    // ---- streams ----

    static final class Op {
        final int kind; // 0 gone, 1 full, 2 patch
        final long key;
        final List<Object> was;
        List<Object> now;

        Op(int kind, long key, List<Object> was, List<Object> now) {
            this.kind = kind;
            this.key = key;
            this.was = was;
            this.now = now;
        }
    }

    static final class Sim {
        final List<TreeMap<Long, List<Object>>> sent = new ArrayList<>();
        final Keys[] held = new Keys[5];
        long tick;

        Sim() {
            for (int i = 0; i < 5; i++) {
                sent.add(new TreeMap<>());
                held[i] = Keys.EMPTY;
            }
        }
    }

    static void stream(int s) {
        out.println("stream " + s);
        count("stream");
        Decoder d = new Decoder();
        Sim sim = new Sim();
        sim.tick = switch (r.nextInt(4)) {
            case 0 -> r.nextInt(5);
            case 1 -> r.nextInt(100_000);
            default -> r.nextLong() >>> 24;
        };
        boolean ok = true;
        if (r.nextInt(5) != 0) {
            int world = r.nextInt(4) == 0 ? r.nextInt(Integer.MAX_VALUE) : r.nextInt(10);
            String realm = r.nextInt(4) == 0 ? null : name();
            String nm = r.nextInt(4) == 0 ? null : name();
            int interval = r.nextInt(4) == 0 ? r.nextInt(Integer.MAX_VALUE) : 640;
            int tickMs = new int[] {0, 640, -5, Integer.MAX_VALUE, Integer.MIN_VALUE, 600}[r.nextInt(6)];
            out.println("hello " + world + " " + hex(realm) + " " + hex(nm) + " " + interval + " " + tickMs);
            byte[] b = WorldWire.hello(world, realm, nm, interval, tickMs);
            out.println("= " + bytes(b));
            count("hello");
            ok = decode(d, b);
            if (ok && r.nextInt(8) == 0) {
                ok = deflate(d, b);
            }
        }
        int frames = 1 + r.nextInt(7);
        for (int f = 0; f < frames && ok; f++) {
            int what = r.nextInt(10);
            if (what == 0) {
                byte[] b = details();
                ok = decode(d, b);
                if (ok && r.nextInt(4) == 0) {
                    ok = deflate(d, b);
                }
                continue;
            }
            boolean full = f == 0 ? r.nextInt(5) != 0 : r.nextInt(8) == 0;
            sim.tick += r.nextInt(10) == 0 ? 0 : 1 + r.nextInt(r.nextBoolean() ? 2 : 1000);
            byte[] b = tick(sim, full, true);
            ok = decode(d, b);
            if (ok && full && r.nextInt(3) == 0) {
                ok = deflate(d, b);
            }
        }
        if (ok && r.nextInt(5) < 3) {
            broken(d, sim);
        } else if (ok) {
            state(d);
        }
        out.println("end");
    }

    /** Java's deflated frame of {@code b}, and the decoder's reading of it. */
    static boolean deflate(Decoder d, byte[] b) {
        out.println("deflate");
        byte[] z = WorldWire.deflated(b);
        out.println("= " + bytes(z));
        count(z[0] == WorldWire.DEFLATED ? "deflate packed" : "deflate raw");
        return decode(d, z);
    }

    static byte[] tick(Sim sim, boolean full, boolean emit) {
        long tick = sim.tick;
        List<Map<Long, Op>> ops = new ArrayList<>();
        List<TreeMap<Long, List<Object>>> after = new ArrayList<>();
        for (int ci = 0; ci < 5; ci++) {
            Map<Long, Op> mine = new LinkedHashMap<>();
            TreeMap<Long, List<Object>> was = sim.sent.get(ci);
            TreeMap<Long, List<Object>> now = new TreeMap<>(full ? Map.of() : was);
            if (full) {
                if (r.nextInt(3) != 0 && !was.isEmpty()) {
                    for (Map.Entry<Long, List<Object>> e : was.entrySet()) {
                        List<Object> row = r.nextInt(4) == 0 ? mutate(ci, e.getValue(), tick) : e.getValue();
                        mine.put(e.getKey(), new Op(1, e.getKey(), null, row));
                    }
                }
                int n = r.nextInt(8) == 0 ? r.nextInt(24) : r.nextInt(4);
                for (int i = 0; i < n; i++) {
                    long k = key();
                    mine.put(k, new Op(1, k, null, row(ci, k, tick)));
                }
            } else {
                int busy = r.nextInt(4);
                for (Map.Entry<Long, List<Object>> e : was.entrySet()) {
                    int p = r.nextInt(20);
                    long k = e.getKey();
                    if (p < 1 + busy) {
                        mine.put(k, new Op(0, k, null, null));
                    } else if (p < 2 + busy) {
                        mine.put(k, new Op(1, k, null, row(ci, k, tick)));
                    } else if (p < 6 + 3 * busy) {
                        mine.put(k, new Op(2, k, e.getValue(), mutate(ci, e.getValue(), tick)));
                    }
                }
                int n = r.nextInt(3) == 0 ? r.nextInt(6) : 0;
                for (int i = 0; i < n; i++) {
                    long k = key();
                    if (!was.containsKey(k)) {
                        mine.put(k, new Op(1, k, null, row(ci, k, tick)));
                    }
                }
            }
            for (Op o : mine.values()) {
                if (o.kind == 0) {
                    now.remove(o.key);
                } else {
                    now.put(o.key, o.now);
                }
            }
            ops.add(mine);
            after.add(now);
        }
        // Chat: speakers among the players the reader holds after the frame, some saying the line over their head.
        List<Chat> chat = new ArrayList<>();
        int lines = r.nextInt(3) == 0 ? 1 + r.nextInt(5) : 0;
        boolean numbered = r.nextBoolean();
        long seq = 1 + r.nextInt(1000);
        long at = r.nextBoolean() ? 0 : 1_700_000_000_000L + r.nextInt(1_000_000);
        List<Long> players = new ArrayList<>(after.get(0).keySet());
        for (int i = 0; i < lines; i++) {
            String kind = WorldWire.CHAT_KINDS.get(r.nextInt(4));
            long index;
            String from;
            List<Object> row = null;
            int who = r.nextInt(6);
            if (who == 0 || players.isEmpty()) {
                index = r.nextInt(3) == 0 ? -1 : key();
                row = index < 0 ? null : after.get(0).get(index);
            } else {
                index = players.get(r.nextInt(players.size()));
                row = after.get(0).get(index);
            }
            String text = text();
            if (row != null && r.nextInt(3) != 0) {
                Object n = row.size() > WorldWire.NAME ? row.get(WorldWire.NAME) : null;
                from = n instanceof String ns ? ns : name();
            } else {
                from = name();
            }
            if (row != null && r.nextBoolean()) {
                Map<Long, Op> mine = ops.get(0);
                Op o = mine.get(index);
                List<Object> said = new ArrayList<>(row);
                grow(said, WorldWire.MSG_TICK + 1);
                said.set(WorldWire.MSG, text);
                said.set(WorldWire.MSG_TICK, tick);
                if (o == null) {
                    mine.put(index, new Op(2, index, sim.sent.get(0).get(index), said));
                } else {
                    o.now = said;
                }
                after.get(0).put(index, said);
            }
            String to = r.nextInt(3) == 0 ? name() : null;
            List<Long> heard = new ArrayList<>();
            if (r.nextBoolean()) {
                long h = r.nextInt(3) == 0 ? 0 : key();
                for (int j = 1 + r.nextInt(4); j > 0; j--) {
                    heard.add(h);
                    h += 1 + (r.nextBoolean() ? r.nextInt(3) : key());
                }
            }
            long lineSeq = numbered ? seq : 0;
            seq += 1 + (r.nextInt(4) == 0 ? r.nextInt(100) : 0);
            chat.add(new Chat(kind, from, index, to, text, lineSeq, numbered ? at : r.nextInt(3), r.nextInt(4) == 0, heard));
        }
        boolean speakers = r.nextInt(4) != 0;
        TreeMap<Long, List<Object>> heldPlayers = after.get(0);
        LongFunction<List<Object>> fn = speakers ? heldPlayers::get : null;

        Map<String, Changes> classes = new LinkedHashMap<>();
        if (emit) {
            out.println("tick " + tick + " " + (full ? 1 : 0) + " " + (speakers ? 1 : 0));
        }
        for (int ci = 0; ci < 5; ci++) {
            String cls = WorldWire.CLASSES.get(ci);
            Changes c = full ? new Changes() : new Changes(sim.held[ci]);
            List<Op> order = new ArrayList<>(ops.get(ci).values());
            Collections.shuffle(order, r);
            boolean listed = r.nextInt(6) != 0 || !order.isEmpty() || full;
            if (emit && listed) {
                out.println("cls " + cls + " " + longs(c.held().toArray()));
            }
            for (Op o : order) {
                switch (o.kind) {
                    case 0 -> {
                        c.gone(o.key);
                        if (emit) {
                            out.println("gone " + o.key);
                        }
                    }
                    case 1 -> {
                        c.full(o.key, o.now);
                        if (emit) {
                            out.println("full " + o.key + " " + cells(o.now));
                        }
                    }
                    default -> {
                        c.patch(o.key, o.was, o.now);
                        if (emit) {
                            out.println("patch " + o.key + " " + cells(o.was) + " " + cells(o.now));
                        }
                    }
                }
            }
            if (listed) {
                classes.put(cls, c);
            }
            sim.held[ci] = c.after();
            sim.sent.set(ci, after.get(ci));
        }
        for (Chat c : chat) {
            if (emit) {
                out.println("chat " + chatFields(c));
            }
        }
        List<Bubble> bubbles = new ArrayList<>();
        for (int i = r.nextInt(4) == 0 ? 1 + r.nextInt(3) : 0; i > 0; i--) {
            bubbles.add(new Bubble(nonNeg(), nonNeg(), r.nextInt(2), r.nextInt(8), nonNeg(), nonNeg()));
        }
        List<Projectile> shots = new ArrayList<>();
        for (int i = r.nextInt(4) == 0 ? 1 + r.nextInt(3) : 0; i > 0; i--) {
            shots.add(new Projectile(r.nextBoolean(), key(), r.nextBoolean(), key(), r.nextInt(5)));
        }
        List<TickTime> ticks = new ArrayList<>();
        for (int i = r.nextInt(4) == 0 ? 1 + r.nextInt(3) : 0; i > 0; i--) {
            long t = tick - Math.min(tick, r.nextInt(r.nextBoolean() ? 3 : 1000));
            ticks.add(new TickTime(t, nonNeg(), nonNeg(), r.nextInt(3) == 0 ? -1 : nonNeg(),
                    r.nextInt(3) == 0 ? -1 : r.nextInt(2000)));
        }
        List<Memory> memory = new ArrayList<>();
        for (int i = r.nextInt(4) == 0 ? 1 + r.nextInt(2) : 0; i > 0; i--) {
            long t = tick - Math.min(tick, r.nextInt(r.nextBoolean() ? 3 : 1000));
            memory.add(new Memory(t, nonNeg(), nonNeg(), r.nextInt(50), r.nextInt(5000),
                    r.nextInt(3) == 0 ? -1 : r.nextInt(500)));
        }
        if (emit) {
            for (Bubble b : bubbles) {
                out.println("bubble " + b.x() + " " + b.z() + " " + b.kind() + " " + b.flags() + " " + b.aboutX() + " "
                        + b.aboutZ());
            }
            for (Projectile p : shots) {
                out.println("shot " + (p.fromNpc() ? 1 : 0) + " " + p.from() + " " + (p.toNpc() ? 1 : 0) + " " + p.to()
                        + " " + p.type());
            }
            for (TickTime x : ticks) {
                out.println("time " + x.tick() + " " + x.micros() + " " + x.lateMicros() + " " + x.allocatedKib() + " "
                        + x.players());
            }
            for (Memory m : memory) {
                out.println("mem " + m.tick() + " " + m.usedKib() + " " + m.committedKib() + " " + m.collections() + " "
                        + m.pausedMs() + " " + m.lastPauseMs());
            }
        }
        List<Chat> lines0 = chat.isEmpty() && r.nextBoolean() ? null : chat;
        byte[] b = WorldWire.tick(tick, full, classes, lines0, fn, bubbles, shots, ticks, memory);
        if (emit) {
            out.println("= " + bytes(b));
            count(full ? "tick full" : "tick delta");
        }
        return b;
    }

    // ---- details ----

    static List<Held> held() {
        List<Held> out = new ArrayList<>();
        for (int i = r.nextInt(6) == 0 ? r.nextInt(40) : r.nextInt(5); i > 0; i--) {
            out.add(new Held(nonNeg(), nonNeg(), r.nextInt(4)));
        }
        return out;
    }

    static String heldText(List<Held> held) {
        if (held == null) {
            return "~";
        }
        StringBuilder sb = new StringBuilder();
        for (Held h : held) {
            sb.append(sb.isEmpty() ? "" : ",").append(h.id()).append(':').append(h.amount()).append(':').append(h.bits());
        }
        return sb.isEmpty() ? "-" : sb.toString();
    }

    static void detailLines(String prefix, PlayerDetails p) {
        out.println(prefix + "dp " + p.key() + " " + hex(p.name()));
        out.println(prefix + "inv " + heldText(p.inventory()));
        out.println(prefix + "bank " + heldText(p.bank()));
        StringBuilder sb = new StringBuilder();
        if (p.skills() == null) {
            sb.append('~');
        } else {
            for (Skill k : p.skills()) {
                sb.append(sb.isEmpty() ? "" : ",").append(k.current()).append(':').append(k.max()).append(':')
                        .append(k.xp());
            }
            if (sb.isEmpty()) {
                sb.append('-');
            }
        }
        out.println(prefix + "skills " + sb);
        sb = new StringBuilder();
        if (p.quests() == null) {
            sb.append('~');
        } else {
            for (QuestStage q : p.quests()) {
                sb.append(sb.isEmpty() ? "" : ",").append(q.id()).append(':').append(q.stage());
            }
            if (sb.isEmpty()) {
                sb.append('-');
            }
        }
        out.println(prefix + "quests " + sb);
        sb = new StringBuilder();
        if (p.cache() == null) {
            sb.append('~');
        } else {
            for (Map.Entry<String, Object> e : p.cache().entrySet()) {
                sb.append(sb.isEmpty() ? "" : " ").append(hex(e.getKey())).append(':');
                switch (e.getValue()) {
                    case Integer v -> sb.append("int:").append(v);
                    case String v -> sb.append("string:").append(hex(v));
                    case Boolean v -> sb.append("boolean:").append(v);
                    case Long v -> sb.append("long:").append(v);
                    default -> throw new IllegalStateException();
                }
            }
            if (sb.isEmpty()) {
                sb.append('-');
            }
        }
        out.println(prefix + "cache " + sb);
        out.println(prefix + "fatigue " + (p.fatigue() == null ? "~" : p.fatigue()));
        sb = new StringBuilder();
        if (p.equipment() == null) {
            sb.append('~');
        } else {
            for (Worn w : p.equipment()) {
                sb.append(sb.isEmpty() ? "" : ",").append(w.slot()).append(':').append(w.id()).append(':')
                        .append(w.amount()).append(':').append(w.bits());
            }
            if (sb.isEmpty()) {
                sb.append('-');
            }
        }
        out.println(prefix + "equip " + sb);
    }

    static byte[] details() {
        long tick = nonNeg();
        List<PlayerDetails> players = new ArrayList<>();
        for (int i = r.nextInt(5); i > 0; i--) {
            long key = key();
            if (r.nextInt(5) == 0) {
                players.add(new PlayerDetails(key, null, r.nextBoolean() ? List.of() : null, null));
                continue;
            }
            String nm = name();
            List<Held> inv = r.nextBoolean() ? held() : null;
            List<Held> bank = r.nextBoolean() ? held() : null;
            List<Skill> skills = null;
            if (r.nextBoolean()) {
                skills = new ArrayList<>();
                for (int k = r.nextBoolean() ? 18 : r.nextInt(3); k > 0; k--) {
                    skills.add(new Skill(r.nextInt(120), r.nextInt(120), nonNeg()));
                }
            }
            List<QuestStage> quests = null;
            if (r.nextBoolean()) {
                quests = new ArrayList<>();
                for (int k = r.nextInt(8); k > 0; k--) {
                    quests.add(new QuestStage(r.nextInt(60), r.nextInt(3) == 0 ? -1 : anyLong()));
                }
            }
            Map<String, Object> cache = null;
            if (r.nextBoolean()) {
                cache = new LinkedHashMap<>();
                for (int k = r.nextInt(7); k > 0; k--) {
                    String ck = r.nextInt(5) == 0 ? name() : "key" + r.nextInt(40);
                    Object v = switch (r.nextInt(4)) {
                        case 0 -> new int[] {0, -1, 7, Integer.MIN_VALUE, Integer.MAX_VALUE, r.nextInt()}[r.nextInt(6)];
                        case 1 -> text();
                        case 2 -> r.nextBoolean();
                        default -> new long[] {0, -1, Long.MIN_VALUE, Long.MAX_VALUE, r.nextLong()}[r.nextInt(5)];
                    };
                    cache.put(ck, v);
                }
            }
            Long fatigue = r.nextBoolean() ? nonNeg() : null;
            List<Worn> equipment = null;
            if (r.nextBoolean()) {
                equipment = new ArrayList<>();
                for (int k = r.nextInt(6); k > 0; k--) {
                    equipment.add(new Worn(r.nextInt(11), nonNeg(), nonNeg(), r.nextInt(4)));
                }
            }
            players.add(new PlayerDetails(key, nm, inv, bank, skills, quests, cache, fatigue, equipment));
        }
        out.println("details " + tick + " " + players.size());
        for (PlayerDetails p : players) {
            detailLines("", p);
        }
        byte[] b = WorldWire.details(tick, players);
        out.println("= " + bytes(b));
        count("details");
        return b;
    }

    // ---- frames broken on purpose ----

    static void raw(Decoder d, byte[] b, String kind) {
        out.println("raw " + bytes(b));
        count("raw " + kind);
        decode(d, b);
    }

    static void broken(Decoder d, Sim sim) {
        sim.tick += 1;
        byte[] b = tick(sim, r.nextInt(6) == 0, false);
        int how = r.nextInt(9);
        switch (how) {
            case 0, 1 -> raw(d, Arrays.copyOf(b, r.nextInt(b.length)), "cut");
            case 2, 3 -> {
                byte[] x = b.clone();
                for (int i = 1 + r.nextInt(2); i > 0; i--) {
                    int at = 1 + r.nextInt(x.length - 1);
                    x[at] = r.nextBoolean() ? (byte) r.nextInt(256) : (byte) (x[at] ^ (1 << r.nextInt(8)));
                }
                raw(d, x, "flipped");
            }
            case 4 -> {
                byte[] x = Arrays.copyOf(b, b.length + 1 + r.nextInt(3));
                for (int i = b.length; i < x.length; i++) {
                    x[i] = (byte) r.nextInt(256);
                }
                raw(d, x, "long");
            }
            case 5 -> {
                byte[] x = new byte[1 + r.nextInt(40)];
                r.nextBytes(x);
                x[0] = (byte) new int[] {1, 2, 2, 4}[r.nextInt(4)];
                if (x[0] == 2 && x.length > 1) {
                    x[1] = (byte) (r.nextInt(4) == 0 ? x[1] : 0);
                }
                raw(d, x, "noise");
            }
            case 6 -> {
                byte[] z = WorldWire.deflated(b);
                if (z[0] != WorldWire.DEFLATED) {
                    z = rawDeflate(b, Deflater.BEST_SPEED);
                }
                raw(d, Arrays.copyOf(z, 1 + r.nextInt(z.length - 1)), "deflate cut");
            }
            case 7 -> {
                byte[] z = rawDeflate(b, r.nextBoolean() ? Deflater.DEFAULT_COMPRESSION : Deflater.NO_COMPRESSION);
                int at = 1 + r.nextInt(z.length - 1);
                z[at] = (byte) (z[at] ^ (1 << r.nextInt(8)));
                raw(d, z, "deflate flipped");
            }
            default -> {
                byte[] x = b.clone();
                int at = 1 + r.nextInt(x.length - 1);
                x[at] = (byte) (r.nextBoolean() ? 0xFF : 0x80);
                raw(d, x, "varint");
            }
        }
    }

    /** {@code frame} raw-deflated at {@code level} after the {@link WorldWire#DEFLATED} kind, whatever its size. */
    static byte[] rawDeflate(byte[] frame, int level) {
        Deflater z = new Deflater(level, true);
        z.setInput(frame);
        z.finish();
        byte[] buf = new byte[frame.length * 2 + 64];
        buf[0] = WorldWire.DEFLATED;
        int n = 1;
        while (!z.finished()) {
            n += z.deflate(buf, n, buf.length - n);
        }
        z.end();
        return Arrays.copyOf(buf, n);
    }

    static void fresh(String kind, byte[] b) {
        out.println("stream " + kind);
        raw(new Decoder(), b, kind);
        out.println("end");
    }

    static byte[] b(int... v) {
        byte[] out = new byte[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = (byte) v[i];
        }
        return out;
    }

    static byte[] cat(byte[]... parts) {
        int n = 0;
        for (byte[] p : parts) {
            n += p.length;
        }
        byte[] out = new byte[n];
        int at = 0;
        for (byte[] p : parts) {
            System.arraycopy(p, 0, out, at, p.length);
            at += p.length;
        }
        return out;
    }

    static void handcrafted() {
        byte[] hello = WorldWire.hello(3, "Realm", "World", 640, 600);
        fresh("empty", new byte[0]);
        fresh("kind 0", b(0));
        fresh("kind 5", b(5));
        fresh("kind 255", b(255));
        fresh("hello short", b(1));
        fresh("hello format 11", b(1, 11, 0, 0, 0, 0, 0));
        fresh("hello format 9", b(1, 9));
        fresh("hello format big", b(1, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x02));
        fresh("varint 2^63", b(1, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01));
        fresh("varint 11 bytes", b(1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00));
        fresh("hello trailing", cat(hello, b(0, 1, 2)));
        fresh("hello string long", b(1, 10, 3, 200, 1));
        fresh("hello string backref", b(1, 10, 3, 1, 0, 0, 0));
        fresh("hello string backref 2", b(1, 10, 3, 6, 'a', 'b', 3, 0, 0));
        fresh("hello string backref ok", b(1, 10, 3, 6, 'a', 'b', 1, 0, 0));
        fresh("hello world big", b(1, 10, 0xff, 0xff, 0xff, 0xff, 0x7f, 0, 0, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x85, 0x80,
                0x80, 0x80, 0x80, 0x01));
        fresh("hello utf8 bad", b(1, 10, 0, 20, 0xc3, 0x28, 0xe2, 0x82, 0xed, 0xa0, 0x80, 0xf0, 0x90, 0, 0, 0));
        fresh("hello utf8 bad 2", b(1, 10, 0, 14, 0xf4, 0x90, 0x80, 0x80, 0xc0, 0xff, 0, 0, 0));
        fresh("hello utf8 bad 3", b(1, 10, 0, 12, 0xe0, 0x80, 0x80, 0xf8, 0xe1, 2, 0, 0));
        fresh("tick short", b(2, 0));
        fresh("tick count big", b(2, 0, 5, 0x40));
        fresh("tick empty", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0));
        fresh("tick gone unheld", b(2, 0, 7, 1, 0, 0, 0, 0));
        fresh("tick steps unheld", b(2, 0, 7, 0, 0, 2, 0));
        fresh("tick full no place", b(2, 1, 7, 0, 1, 5, 3, 0, 0, 0));
        fresh("tick full step", b(2, 1, 7, 0, 1, 5, 3, 2, 0, 0));
        fresh("tick full motion 10", b(2, 1, 7, 0, 1, 5, 3, 10, 0, 0));
        fresh("tick mask big", b(2, 1, 7, 0, 1, 5, 3, 0x89, 1, 1, 0x80, 0x20, 0, 0));
        fresh("tick look tag", b(2, 1, 7, 0, 1, 5, 3, 0x89, 1, 1, 0x20, 7, 0, 0));
        fresh("tick worn many", b(2, 1, 7, 0, 1, 5, 3, 0x89, 1, 1, 0x80, 0x10, 70, 0, 0));
        fresh("tick chat head", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0x40));
        fresh("tick chat speaker", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0x04, 3, 0, 0));
        fresh("tick chat heard", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0x20, 0, 0, 0, 0, 2, 5, 0));
        fresh("tick time early", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 9, 0, 0, 0, 0));
        fresh("tick memory early", b(2, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 9, 0, 0, 0, 0, 0));
        fresh("details parts", b(4, 1, 1, 5, 6, 'a', 'b', 0x80, 1));
        fresh("details cache kind", b(4, 1, 1, 5, 6, 'a', 'b', 16, 1, 6, 'k', 'k', 9));
        fresh("details cache int", b(4, 1, 1, 5, 6, 'a', 'b', 16, 1, 6, 'k', 'k', 0, 0x80, 0x80, 0x80, 0x80, 0x20));
        fresh("details cache null key", b(4, 1, 1, 5, 6, 'a', 'b', 16, 1, 0));
        fresh("details cache twice", b(4, 1, 1, 5, 6, 'a', 'b', 16, 2, 6, 'k', 'k', 2, 1, 6, 'k', 'k', 2, 0));
        fresh("details cache bool", b(4, 1, 1, 5, 6, 'a', 'b', 16, 1, 6, 'k', 'k', 2, 2));
        fresh("details cache null string", b(4, 1, 1, 5, 6, 'a', 'b', 16, 1, 6, 'k', 'k', 1, 0));
        fresh("details quest null", b(4, 1, 1, 5, 6, 'a', 'b', 8, 1, 3, 0));
        fresh("details many", cat(b(4, 1, 1, 5, 6, 'a', 'b', 1, 0x91, 0x4e), new byte[10_001]));
        fresh("details gone", b(4, 1, 2, 5, 0, 6, 0));
        fresh("deflated empty", b(3));
        fresh("deflated inner deflated", rawDeflate(b(3, 1, 2), Deflater.DEFAULT_COMPRESSION));
        fresh("deflated inner empty", rawDeflate(new byte[0], Deflater.DEFAULT_COMPRESSION));
        fresh("deflated stored", rawDeflate(hello, Deflater.NO_COMPRESSION));
        fresh("deflated fixed", rawDeflate(hello, Deflater.BEST_COMPRESSION));
        // Hand-built blocks: a block of type 3; a stored block whose lengths disagree; dynamic headers out of range.
        fresh("inflate type 3", b(3, 0x07));
        fresh("inflate stored lengths", b(3, 0x01, 0x05, 0x00, 0xfa, 0xfe, 1, 2, 3, 4, 5));
        fresh("inflate too many", b(3, 0xfd, 0xff, 0xff, 0x00));
        fresh("inflate stored short", b(3, 0x01, 0x05, 0x00, 0xfa, 0xff, 1, 2));
        fresh("inflate stored header short", b(3, 0x01, 0x05, 0x00));
        fresh("inflate fixed far", b(3, 0x03, 0x02, 0x00));
        fresh("inflate trailing", cat(rawDeflate(hello, Deflater.DEFAULT_COMPRESSION), b(1, 2, 3)));
    }

    static void squeezes() {
        for (int i = 0; i < 120; i++) {
            byte[] b;
            int kind = r.nextInt(4);
            if (kind == 0) {
                b = new byte[r.nextInt(12)];
                r.nextBytes(b);
            } else if (kind == 1) {
                b = new byte[64 + r.nextInt(600)];
                r.nextBytes(b);
            } else if (kind == 2) {
                b = new byte[200 + r.nextInt(2000)];
                int period = 1 + r.nextInt(30);
                byte[] unit = new byte[period];
                r.nextBytes(unit);
                for (int j = 0; j < b.length; j++) {
                    b[j] = unit[j % period];
                }
            } else {
                StringBuilder sb = new StringBuilder();
                for (int j = 20 + r.nextInt(150); j > 0; j--) {
                    sb.append(TEXTS[r.nextInt(TEXTS.length)]).append(' ').append(r.nextInt(100)).append(' ');
                }
                b = sb.toString().getBytes(StandardCharsets.UTF_8);
            }
            out.println("squeeze " + bytes(b));
            byte[] z = WorldWire.deflated(b);
            out.println("= " + bytes(z));
            count(z.length > 0 && z[0] == WorldWire.DEFLATED && z != b ? "squeeze packed" : "squeeze raw");
        }
    }

    static void inflates() {
        // Noise after the kind, and streams of frames with a bit flipped: zlib's own messages.
        byte[] hello = WorldWire.hello(7, "Realm", "Name", 640, 600);
        for (int i = 0; i < 250; i++) {
            byte[] x = new byte[2 + r.nextInt(60)];
            r.nextBytes(x);
            x[0] = WorldWire.DEFLATED;
            if (r.nextInt(3) == 0) {
                x[1] = (byte) ((x[1] & ~6) | 4);
            }
            fresh("inflate noise", x);
        }
        for (int i = 0; i < 250; i++) {
            byte[] frame = r.nextBoolean() ? hello : rawText(100 + r.nextInt(500));
            int level = new int[] {Deflater.DEFAULT_COMPRESSION, Deflater.BEST_SPEED, Deflater.NO_COMPRESSION, 9}[r.nextInt(4)];
            byte[] z = rawDeflate(frame, level);
            for (int k = 1 + r.nextInt(2); k > 0; k--) {
                int at = 1 + r.nextInt(z.length - 1);
                z[at] = (byte) (z[at] ^ (1 << r.nextInt(8)));
            }
            if (r.nextInt(4) == 0) {
                z = Arrays.copyOf(z, 1 + r.nextInt(z.length - 1));
            }
            fresh("inflate flipped", z);
        }
        // The bound: a frame of zeros that inflates to the most allowed, and one past it.
        int max = 64 << 20;
        fresh("inflate max", rawDeflate(new byte[max], Deflater.DEFAULT_COMPRESSION));
        fresh("inflate past max", rawDeflate(new byte[max + 1], Deflater.DEFAULT_COMPRESSION));
    }

    /** {@code n} bytes of a details frame's look: text with numbers, which deflates as a world's frames do. */
    static byte[] rawText(int n) {
        StringBuilder sb = new StringBuilder();
        sb.append((char) 4);
        while (sb.length() < n) {
            sb.append(NAMES[r.nextInt(NAMES.length)]).append(r.nextInt(1000));
        }
        return sb.toString().getBytes(StandardCharsets.UTF_8);
    }
}
