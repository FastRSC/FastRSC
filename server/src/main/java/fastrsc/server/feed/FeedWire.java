package fastrsc.server.feed;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * The feed's binary frames, rsc-map-renderer's {@code WorldWire} of its one format, {@link #FORMAT}
 * (docs/2026-11-24-world-map.md §6, the binary protocol): a world's rows of {@link WorldFeed#COLUMNS} and each sample's
 * changes to them. On the feed's stream each frame follows its length as a varint.
 *
 * <p>A frame starts with its kind: {@link #HELLO} (the format, the world, its realm and name, the interval, the game
 * tick's length in ms) or {@link #TICK}: its flags (1 full), the tick, a section each of players, NPCs and ground items,
 * then the chat, then the teleport bubbles ({@link #bubbles}), then the projectiles ({@link #projectiles}), then the
 * ticks' times and the memory ({@link #ticks}),
 * then a section each of the {@code objects} and {@code walls} classes: the scenery and boundaries that differ from the
 * world's boot, keyed by {@link WorldFeed#objectKey}, an id of -1 the booted object gone; their ids, a full record's and
 * a patch's, are {@link Buf#nint}s, where every other class's are varints. A
 * section is the rows gone, the full records (rows new or replacing another mob's), the steps and the patch records. A
 * row the reader holds is named by its rank among the keys it held before the frame, ascending from 0; a full record's
 * row by its key. Each list is in ascending order, each rank or key as its gap from the last. The steps are the rows
 * that took one step and changed nothing else their record would carry (a line over the head the chat carries is not
 * in it): their ranks as gaps or as a bitmap over the rows held, whichever is
 * shorter, then each one's direction in three bits. A patch record is a head byte, its low four bits the motion (0
 * none, 1 to 8 one step in direction {@code m - 1}, which also turns the row's {@code dir} to it, 9 the place as two
 * varints), bit 4 {@code dir}, bit 5 {@code hp}, bit 6 a hit this tick, bit 7 a mask of the other columns; a full
 * record is the row's id and a patch record against an empty row. A chat line that is its speaker's line over the head
 * this tick says so, and the speaker's record leaves the line out. A chat line sent to any player ({@link #CHAT_HEARD})
 * ends with their count and their keys, ascending, each as its gap from the last; one without was sent to none.
 *
 * <p>{@link #DETAILS}, sent only to a reader that watches players ({@code PUT /v1/feed/watch}), so a reader that never
 * asks never meets one: the tick, the count of records, then each: the player's key, its name (0 for none: the player
 * gone from the world; else {@code 2(n + 1)} and {@code n} bytes of UTF-8), and with a name the bits of the parts that
 * follow ({@link #DETAIL_INV} to {@link #DETAIL_EQUIPMENT}), in the bits' order: the inventory's count and each item's
 * id, amount and bits (1 a bank note, 2 wielded); the bank's the same; the skills' count and each one's current
 * level, max level and experience in quarter points; the quests' count and each one's id and stage as a
 * {@link Buf#nint}; the cache's count and each entry's key as a name is written, its kind (0 int, 1 string, 2 boolean,
 * 3 long) and its value: an int's a {@link Buf#nint}, a string's as a name is written, a boolean's 0 or 1, a long's
 * eight bytes from the highest; the fatigue; the equipment's count and each item's slot, id, amount and bits. A part
 * left out is as the reader's last record of the player left it. A reader is sent the inventory and bank of a player
 * it has just begun to watch, and after a full snapshot, with every other part the feed has of it.
 *
 * <p>{@link #VIEWS}, sent only to a reader that follows players' views: the tick, the count of records, then each: the
 * player's key, then 0 for the player gone from the world, else its scenery cells plus one and three lists, its players'
 * indexes, its NPCs' indexes and its ground items' keys, each a count and then each one ascending as its gap from the
 * last less one (the first's from -1).
 */
final class FeedWire {

    private FeedWire() {}

    /** The format the hello names: {@code WorldWire.FORMAT}, which a reader of any other refuses. */
    static final int FORMAT = 10;
    static final int HELLO = 1;
    static final int TICK = 2;
    /** A frame of watched players' inventories and banks; 3 is the browser's deflated frame, which a feed never sends. */
    static final int DETAILS = 4;
    /**
     * A frame of followed players' views, fastrsc's own, which {@code WorldWire} does not read: a reader that follows no
     * view never meets one.
     */
    static final int VIEWS = 64;
    /** A details record's bits: its inventory follows, its bank follows. */
    static final int DETAIL_INV = 1;
    static final int DETAIL_BANK = 2;
    static final int DETAIL_BOTH = DETAIL_INV | DETAIL_BANK;
    /** A details record's bits for the parts a probed player's alone carry ({@link FeedTick.More}). */
    static final int DETAIL_SKILLS = 4;
    static final int DETAIL_QUESTS = 8;
    static final int DETAIL_CACHE = 16;
    static final int DETAIL_FATIGUE = 32;
    static final int DETAIL_EQUIPMENT = 64;
    static final int DETAIL_MORE = DETAIL_SKILLS | DETAIL_QUESTS | DETAIL_CACHE | DETAIL_FATIGUE | DETAIL_EQUIPMENT;

    /** A step's tile offsets by direction, {@code Mob.direction}'s 0 to 7 (Formulae.java:134-164). */
    static final int[] DX = {0, 1, 1, 1, 0, -1, -1, -1};
    static final int[] DZ = {-1, -1, 0, 1, 1, 1, 0, -1};

    static final int MOVE_ABSOLUTE = 9;
    static final int H_DIR = 1 << 4;
    static final int H_HP = 1 << 5;
    static final int H_HIT = 1 << 6;
    static final int H_EXT = 1 << 7;
    private static final int EXT_ID = 0;
    private static final int EXT_NAME = 1;
    private static final int EXT_BOOLS = 2;
    private static final int EXT_MAX_HP = 3;
    private static final int EXT_COMBAT = 4;
    private static final int EXT_LOOK = 5;
    private static final int EXT_DMG = 6;
    private static final int EXT_MSG = 7;
    private static final int EXT_BUBBLE = 8;
    private static final int EXT_FLAGS = 9;
    private static final int EXT_AMOUNT = 10;
    /** A player's worn items: {@code n + 1} (0 for null), then {@code n} entries of slot, id and amount. */
    private static final int EXT_WORN = 11;

    static final List<String> CHAT_KINDS = List.of(FeedTick.PUBLIC, FeedTick.PRIVATE, FeedTick.CLAN, FeedTick.GLOBAL);
    /** A chat line's head: its kind in bits 0 and 1, then these. */
    static final int CHAT_FROM_SPEAKER = 1 << 2;
    static final int CHAT_OVERHEAD = 1 << 3;
    /** The players whose game clients were sent the line follow it; without it, none was. */
    static final int CHAT_HEARD = 1 << 5;

    private static final Object[] EMPTY = new Object[WorldFeed.WIDTH];

    /** A growable buffer with the format's primitives. */
    static final class Buf {
        byte[] b = new byte[4096];
        int n;
        /** The strings of the section being written, by their place in it. */
        final Map<String, Integer> table = new HashMap<>();
        int strings;

        private void room(int more) {
            if (n + more > b.length) {
                b = Arrays.copyOf(b, Math.max(b.length * 2, n + more));
            }
        }

        void u8(int v) {
            room(1);
            b[n++] = (byte) v;
        }

        void uvarint(long v) {
            if (v < 0) {
                throw new IllegalArgumentException("a negative varint: " + v);
            }
            room(10);
            while ((v & ~0x7FL) != 0) {
                b[n++] = (byte) ((v & 0x7F) | 0x80);
                v >>>= 7;
            }
            b[n++] = (byte) v;
        }

        void nint(Long v) {
            uvarint(v == null ? 0 : ((v << 1) ^ (v >> 63)) + 1);
        }

        void nstring(String s) {
            if (s == null) {
                uvarint(0);
                return;
            }
            Integer at = table.get(s);
            if (at != null) {
                uvarint(2L * at + 1);
                return;
            }
            byte[] utf8 = s.getBytes(StandardCharsets.UTF_8);
            uvarint(2L * (utf8.length + 1));
            room(utf8.length);
            System.arraycopy(utf8, 0, b, n, utf8.length);
            n += utf8.length;
            table.put(s, strings++);
        }

        /** {@code s} as {@code 2(n + 1)} and its {@code n} bytes of UTF-8, never a back reference. */
        void plain(String s) {
            byte[] utf8 = s.getBytes(StandardCharsets.UTF_8);
            uvarint(2L * (utf8.length + 1));
            room(utf8.length);
            System.arraycopy(utf8, 0, b, n, utf8.length);
            n += utf8.length;
        }

        void newSection() {
            table.clear();
            strings = 0;
        }

        /** The bytes written, after their length as a varint: one frame of the stream. */
        byte[] framed() {
            int len = n;
            byte[] out = new byte[varintLength(len) + len];
            int i = 0;
            long v = len;
            while ((v & ~0x7FL) != 0) {
                out[i++] = (byte) ((v & 0x7F) | 0x80);
                v >>>= 7;
            }
            out[i++] = (byte) v;
            System.arraycopy(b, 0, out, i, len);
            return out;
        }
    }

    static int varintLength(long v) {
        int n = 1;
        for (; (v & ~0x7FL) != 0; v >>>= 7) {
            n++;
        }
        return n;
    }

    /**
     * One class's keys as every reader holds them, ascending: the rows a frame's ranks count among. A frame is ranked
     * against the keys before it, which {@link #apply} then brings up to the frame.
     */
    static final class Keys {
        private int[] k = new int[256];
        private int n;
        private int[] next = new int[256];

        int size() {
            return n;
        }

        int rank(int key) {
            return rank(key, 0);
        }

        /** The rank of {@code key}, which is no lower than {@code from}. */
        int rank(int key, int from) {
            int r = Arrays.binarySearch(k, from, n, key);
            if (r < 0) {
                throw new IllegalStateException("a key no reader holds: " + key);
            }
            return r;
        }

        /** The keys after a frame: {@code gone} out, {@code added} in, both ascending; an added key already held stays once. */
        void apply(int[] gone, int[] added) {
            if (gone.length == 0 && added.length == 0) {
                return;
            }
            if (next.length < n + added.length) {
                next = new int[Math.max(next.length * 2, n + added.length)];
            }
            int out = 0;
            int g = 0;
            int a = 0;
            int i = 0;
            while (i < n) {
                int key = k[i];
                int stop = Math.min(g < gone.length ? gone[g] : Integer.MAX_VALUE, a < added.length ? added[a] : Integer.MAX_VALUE);
                if (key < stop) {
                    int run = i + 1;
                    while (run < n && k[run] < stop) {
                        run++;
                    }
                    System.arraycopy(k, i, next, out, run - i);
                    out += run - i;
                    i = run;
                    continue;
                }
                if (a < added.length && added[a] < key) {
                    next[out++] = added[a++];
                    continue;
                }
                if (a < added.length && added[a] == key) {
                    a++;
                }
                while (g < gone.length && gone[g] < key) {
                    g++;
                }
                if (g < gone.length && gone[g] == key) {
                    g++;
                } else {
                    next[out++] = key;
                }
                i++;
            }
            while (a < added.length) {
                next[out++] = added[a++];
            }
            int[] t = k;
            k = next;
            next = t;
            n = out;
        }

        void clear() {
            n = 0;
        }

        int[] toArray() {
            return Arrays.copyOf(k, n);
        }
    }

    static byte[] hello(WorldFeed.Identity id, int tickMs) {
        Buf out = new Buf();
        out.u8(HELLO);
        out.uvarint(FORMAT);
        out.uvarint(id.world());
        out.nstring(id.realm());
        out.nstring(id.name());
        out.uvarint(id.interval());
        out.uvarint(tickMs);
        return out.framed();
    }

    /** A {@link #DETAILS} frame of {@code records} at {@code tick}, after its length. */
    static byte[] details(long tick, List<WorldFeed.Details> records) {
        Buf out = new Buf();
        out.u8(DETAILS);
        out.uvarint(tick);
        out.uvarint(records.size());
        for (WorldFeed.Details d : records) {
            out.uvarint(d.key());
            if (d.name() == null) {
                out.uvarint(0);
                continue;
            }
            out.plain(d.name());
            int lists = d.lists();
            out.uvarint(lists);
            for (int list = DETAIL_INV; list <= DETAIL_BANK; list <<= 1) {
                if ((lists & list) == 0) {
                    continue;
                }
                int[] items = list == DETAIL_INV ? d.inv() : d.bank();
                out.uvarint(items.length / 3);
                for (int v : items) {
                    out.uvarint(Math.max(0, v));
                }
            }
            if ((lists & DETAIL_SKILLS) != 0) {
                long[] k = d.skills();
                out.uvarint(k.length / 3);
                for (long v : k) {
                    out.uvarint(Math.max(0, v));
                }
            }
            if ((lists & DETAIL_QUESTS) != 0) {
                int[] q = d.quests();
                out.uvarint(q.length / 2);
                for (int i = 0; i < q.length; i += 2) {
                    out.uvarint(Math.max(0, q[i]));
                    out.nint((long) q[i + 1]);
                }
            }
            if ((lists & DETAIL_CACHE) != 0) {
                Object[] c = d.cache();
                out.uvarint(c.length / 2);
                for (int i = 0; i < c.length; i += 2) {
                    out.plain((String) c[i]);
                    switch (c[i + 1]) {
                        case Integer v -> {
                            out.uvarint(0);
                            out.nint((long) v);
                        }
                        case Boolean v -> {
                            out.uvarint(2);
                            out.uvarint(v ? 1 : 0);
                        }
                        case Long v -> {
                            out.uvarint(3);
                            for (int shift = 56; shift >= 0; shift -= 8) {
                                out.u8((int) (v >>> shift));
                            }
                        }
                        default -> {
                            out.uvarint(1);
                            out.plain((String) c[i + 1]);
                        }
                    }
                }
            }
            if ((lists & DETAIL_FATIGUE) != 0) {
                out.uvarint(Math.max(0, d.fatigue()));
            }
            if ((lists & DETAIL_EQUIPMENT) != 0) {
                int[] e = d.equipment();
                out.uvarint(e.length / 4);
                for (int v : e) {
                    out.uvarint(Math.max(0, v));
                }
            }
        }
        return out.framed();
    }

    /** A {@link #VIEWS} frame of {@code records} at {@code tick}. */
    static byte[] views(long tick, List<WorldFeed.View> records) {
        Buf out = new Buf();
        out.u8(VIEWS);
        out.uvarint(tick);
        out.uvarint(records.size());
        for (WorldFeed.View v : records) {
            out.uvarint(v.key());
            if (v.players() == null) {
                out.uvarint(0);
                continue;
            }
            out.uvarint(v.cells() + 1L);
            for (int[] list : new int[][] {v.players(), v.npcs(), v.ground()}) {
                out.uvarint(list.length);
                long last = -1;
                for (int k : list) {
                    out.uvarint(k - last - 1);
                    last = k;
                }
            }
        }
        return out.framed();
    }

    /** The head of a tick frame. */
    static void head(Buf out, long tick, boolean full) {
        out.u8(TICK);
        out.u8(full ? 1 : 0);
        out.uvarint(tick);
    }

    /**
     * One class's section of a delta, ranked against {@code held}, the keys before it, which it then brings up to the
     * delta. A row whose key {@code overhead} marks has its line over the head in the chat, and its record leaves it out.
     */
    static void section(Buf out, WorldFeed.Delta d, long tick, Keys held, boolean[] overhead) {
        section(out, d, tick, held, overhead, false);
    }

    /**
     * {@link #section(Buf, WorldFeed.Delta, long, Keys, boolean[])}, a row's id written as {@link Buf#nint} when
     * {@code signedIds} (the scenery classes, whose id -1 is a booted object gone), else as a varint.
     */
    static void section(Buf out, WorldFeed.Delta d, long tick, Keys held, boolean[] overhead, boolean signedIds) {
        out.newSection();
        int[] gone = d.r.stream().mapToInt(Integer::intValue).sorted().toArray();
        ranks(out, gone, held);
        int[] order = order(d.u.size(), i -> (int) d.u.get(i)[WorldFeed.KEY]);
        int[] fullKeys = new int[order.length];
        out.uvarint(order.length);
        long last = -1;
        for (int j = 0; j < order.length; j++) {
            Object[] row = d.u.get(order[j]);
            int key = (int) row[WorldFeed.KEY];
            fullKeys[j] = key;
            out.uvarint(key - last - 1);
            last = key;
            id(out, num(row, WorldFeed.ID), signedIds);
            write(out, EMPTY, row, tick, plan(EMPTY, row, tick, true, elided(overhead, key)), signedIds);
        }
        int[] patches = order(d.pk.size(), d.pk::get);
        int[] stepRanks = new int[patches.length];
        int[] stepDirs = new int[patches.length];
        int steps = 0;
        int[] rest = new int[patches.length];
        long[] restPlans = new long[patches.length];
        int others = 0;
        int lastRank = 0;
        for (int i : patches) {
            int key = d.pk.get(i);
            long plan = plan(d.pWas.get(i), d.pNow.get(i), tick, false, elided(overhead, key));
            if (plan == 0) {
                continue;
            }
            if (plan >= 1 && plan <= 8) {
                lastRank = held.rank(key, lastRank);
                stepRanks[steps] = lastRank;
                stepDirs[steps++] = (int) plan - 1;
            } else {
                rest[others] = i;
                restPlans[others++] = plan;
            }
        }
        steps(out, stepRanks, stepDirs, steps, held.size());
        out.uvarint(others);
        last = -1;
        int from = 0;
        for (int j = 0; j < others; j++) {
            int i = rest[j];
            int r = held.rank(d.pk.get(i), from);
            from = r;
            out.uvarint(r - last - 1);
            last = r;
            write(out, d.pWas.get(i), d.pNow.get(i), tick, restPlans[j], signedIds);
        }
        held.apply(gone, fullKeys);
    }

    /** {@code held} brought up to {@code d} with no frame written, for a sample no binary reader reads. */
    static void advance(WorldFeed.Delta d, Keys held) {
        int[] gone = d.r.stream().mapToInt(Integer::intValue).sorted().toArray();
        int[] added = new int[d.u.size()];
        for (int i = 0; i < added.length; i++) {
            added[i] = (int) d.u.get(i)[WorldFeed.KEY];
        }
        Arrays.sort(added);
        held.apply(gone, added);
    }

    private static boolean elided(boolean[] overhead, int key) {
        return overhead != null && key < overhead.length && overhead[key];
    }

    /**
     * The steps: {@code 2n} and the {@code n} ranks as gaps, or {@code 2n + 1} and a bitmap over the {@code held}
     * rows (rank {@code r} bit {@code r % 8} of byte {@code r / 8}), whichever is shorter; then the directions, three
     * bits each from the low bits up, in rank order.
     */
    static void steps(Buf out, int[] ranks, int[] dirs, int n, int held) {
        if (n == 0) {
            out.uvarint(0);
            return;
        }
        int gaps = 0;
        int last = -1;
        for (int i = 0; i < n; i++) {
            gaps += varintLength(ranks[i] - last - 1);
            last = ranks[i];
        }
        int bitmap = (held + 7) >>> 3;
        if (bitmap < gaps) {
            out.uvarint(2L * n + 1);
            out.room(bitmap);
            int base = out.n;
            Arrays.fill(out.b, base, base + bitmap, (byte) 0);
            for (int i = 0; i < n; i++) {
                out.b[base + (ranks[i] >>> 3)] |= (byte) (1 << (ranks[i] & 7));
            }
            out.n += bitmap;
        } else {
            out.uvarint(2L * n);
            last = -1;
            for (int i = 0; i < n; i++) {
                out.uvarint(ranks[i] - last - 1);
                last = ranks[i];
            }
        }
        int bits = 0;
        int have = 0;
        for (int i = 0; i < n; i++) {
            bits |= dirs[i] << have;
            have += 3;
            if (have >= 8) {
                out.u8(bits);
                bits >>>= 8;
                have -= 8;
            }
        }
        if (have > 0) {
            out.u8(bits);
        }
    }

    /** A section holding every row of {@code rows} as a full record. */
    static void fullSection(Buf out, List<Object[]> rows, long tick) {
        fullSection(out, rows, tick, false);
    }

    /** {@link #fullSection(Buf, List, long)}, its ids as {@link #section} writes them with {@code signedIds}. */
    static void fullSection(Buf out, List<Object[]> rows, long tick, boolean signedIds) {
        out.newSection();
        out.uvarint(0);
        int[] order = order(rows.size(), i -> ((Number) rows.get(i)[WorldFeed.KEY]).intValue());
        out.uvarint(order.length);
        long last = -1;
        for (int i : order) {
            Object[] row = rows.get(i);
            int key = ((Number) row[WorldFeed.KEY]).intValue();
            out.uvarint(key - last - 1);
            last = key;
            id(out, num(row, WorldFeed.ID), signedIds);
            write(out, EMPTY, row, tick, plan(EMPTY, row, tick, true, false), signedIds);
        }
        out.uvarint(0);
        out.uvarint(0);
    }

    /**
     * Each chat line's head: its kind, {@link #CHAT_FROM_SPEAKER} when its speaker's row (in {@code players}, after the
     * sample) bears the name it is from, and {@link #CHAT_OVERHEAD} when that row's line over the head is it, typed this
     * tick (a {@link WorldFeed#DIALOGUE} line of the same words is not the chat's); {@code overhead} is set at each such
     * speaker's key.
     */
    static int[] chatHeads(FeedTick t, Object[][] players, long tick, boolean[] overhead) {
        int[] heads = new int[t.chats];
        for (int c = 0; c < t.chats; c++) {
            int b = c * FeedTick.CHAT_REFS;
            int head = CHAT_KINDS.indexOf((String) t.chat[b]);
            int from = t.chatFrom[c];
            Object[] row = from >= 0 && from < players.length ? players[from] : null;
            if (row != null) {
                if (Objects.equals(row[WorldFeed.NAME], t.chat[b + 1])) {
                    head |= CHAT_FROM_SPEAKER;
                }
                if (Objects.equals(row[WorldFeed.MSG], t.chat[b + 3]) && Objects.equals(num(row, WorldFeed.MSG_TICK), tick)
                        && (flags(row) & WorldFeed.DIALOGUE) == 0) {
                    head |= CHAT_OVERHEAD;
                    overhead[from] = true;
                }
            }
            if (t.chatHeard[c] != null && t.chatHeard[c].length > 0) {
                head |= CHAT_HEARD;
            }
            heads[c] = head;
        }
        return heads;
    }

    /** The sample's chat lines, unnumbered, each led by its head from {@link #chatHeads}. */
    static void chat(Buf out, FeedTick t, int[] heads) {
        out.newSection();
        out.uvarint(t.chats);
        if (t.chats == 0) {
            return;
        }
        out.uvarint(0);
        for (int c = 0; c < t.chats; c++) {
            int b = c * FeedTick.CHAT_REFS;
            out.u8(heads[c]);
            if ((heads[c] & CHAT_FROM_SPEAKER) == 0) {
                out.nstring((String) t.chat[b + 1]);
            }
            out.nint(t.chatFrom[c] < 0 ? null : (long) t.chatFrom[c]);
            out.nstring((String) t.chat[b + 2]);
            out.nstring((String) t.chat[b + 3]);
            if ((heads[c] & CHAT_HEARD) != 0) {
                int[] heard = t.chatHeard[c];
                out.uvarint(heard.length);
                long last = 0;
                for (int key : heard) {
                    out.uvarint(key - last);
                    last = key;
                }
            }
        }
    }

    /**
     * The sample's teleport bubbles: their count, then each one's six varints: its tile, its kind (0 a
     * teleport, 1 a telegrab), its flags ({@link FeedTick#B_FLAGS}) and the tile of the player it gives away.
     */
    static void bubbles(Buf out, FeedTick t) {
        out.uvarint(t.bubbles);
        for (int i = 0; i < t.bubbles * FeedTick.BUBBLE; i++) {
            out.uvarint(t.bubble[i]);
        }
    }

    /** The sample's projectiles: their count, then each one's four varints, its kinds, caster, victim and type. */
    static void projectiles(Buf out, FeedTick t) {
        out.uvarint(t.projectiles);
        for (int i = 0; i < t.projectiles * FeedTick.PROJECTILE; i++) {
            out.uvarint(t.projectile[i]);
        }
    }

    /**
     * The sample's live ticks timed and memory read. The ticks' count, then each one's five varints: its tick
     * as the frame's less it, its time on the game thread and how late it started, in µs, the KiB the game thread
     * allocated in it plus one (0 unknown), and the players online plus one (0 unknown). Then the memory records' count,
     * and each one's six varints: its tick as the frame's less it, the heap used and committed in KiB, the collections and
     * their pauses' ms since the record before, and the last pause's ms plus one (0 for none yet).
     */
    static void ticks(Buf out, FeedTick t) {
        out.uvarint(t.timed);
        for (int i = 0; i < t.timed; i++) {
            int b = i * FeedTick.TIMED;
            long[] r = t.time;
            out.uvarint(t.tick - r[b + FeedTick.T_TICK]);
            out.uvarint(r[b + FeedTick.T_NANOS] / 1_000);
            out.uvarint(r[b + FeedTick.T_LATE] / 1_000);
            out.uvarint(r[b + FeedTick.T_ALLOCATED] < 0 ? 0 : r[b + FeedTick.T_ALLOCATED] / 1_024 + 1);
            out.uvarint(r[b + FeedTick.T_PLAYERS] < 0 ? 0 : r[b + FeedTick.T_PLAYERS] + 1);
        }
        out.uvarint(t.memories);
        for (int i = 0; i < t.memories; i++) {
            int b = i * FeedTick.MEMORY;
            long[] m = t.memory;
            out.uvarint(t.tick - m[b + FeedTick.M_TICK]);
            out.uvarint(m[b + FeedTick.M_USED] / 1_024);
            out.uvarint(m[b + FeedTick.M_COMMITTED] / 1_024);
            out.uvarint(m[b + FeedTick.M_COLLECTIONS]);
            out.uvarint(m[b + FeedTick.M_PAUSED_MS]);
            out.uvarint(m[b + FeedTick.M_LAST_PAUSE_MS] < 0 ? 0 : m[b + FeedTick.M_LAST_PAUSE_MS] + 1);
        }
    }

    /** Whether two rows differ in any column the format carries. */
    static boolean differ(Object[] was, Object[] now) {
        for (int c = 1; c < WorldFeed.WIDTH; c++) {
            if (!Objects.equals(was[c], now[c])) {
                return true;
            }
        }
        return false;
    }

    private static void ranks(Buf out, int[] keys, Keys held) {
        out.uvarint(keys.length);
        long last = -1;
        for (int k : keys) {
            int r = held.rank(k, (int) (last + 1));
            out.uvarint(r - last - 1);
            last = r;
        }
    }

    private static int[] order(int n, java.util.function.IntUnaryOperator key) {
        long[] packed = new long[n];
        for (int i = 0; i < n; i++) {
            packed[i] = (long) key.applyAsInt(i) << 32 | i;
        }
        Arrays.sort(packed);
        int[] out = new int[n];
        for (int i = 0; i < n; i++) {
            out[i] = (int) packed[i];
        }
        return out;
    }

    /**
     * What {@code now}'s record against {@code was} holds: its head in the low byte, its mask above; 0 when nothing,
     * and 1 to 8 for a step and nothing else the record would carry. {@code noLine} leaves the line over the head out, as the chat carries it.
     */
    static long plan(Object[] was, Object[] now, long tick, boolean absolute, boolean noLine) {
        int head = 0;
        int implied = -1;
        if (absolute || !same(was, now, WorldFeed.X) || !same(was, now, WorldFeed.Z)) {
            Long x0 = num(was, WorldFeed.X);
            Long z0 = num(was, WorldFeed.Z);
            int step = absolute || x0 == null || z0 == null
                    ? -1
                    : direction(num(now, WorldFeed.X) - x0, num(now, WorldFeed.Z) - z0);
            if (step >= 0) {
                head = step + 1;
                implied = step;
            } else {
                head = MOVE_ABSOLUTE;
            }
        }
        boolean dirOut = implied >= 0 ? !Objects.equals(num(now, WorldFeed.DIR), (long) implied) : !same(was, now, WorldFeed.DIR);
        if (dirOut) {
            head |= H_DIR;
        }
        if (!same(was, now, WorldFeed.HP)) {
            head |= H_HP;
        }
        boolean dmgChanged = !same(was, now, WorldFeed.DMG) || !same(was, now, WorldFeed.DMG_TICK);
        boolean hit = dmgChanged && now[WorldFeed.DMG] != null && now[WorldFeed.DMG_TICK] != null && num(now, WorldFeed.DMG_TICK) == tick;
        if (hit) {
            head |= H_HIT;
        }
        long mask = 0;
        if (!absolute && !same(was, now, WorldFeed.ID)) {
            mask |= 1L << EXT_ID;
        }
        if (!same(was, now, WorldFeed.NAME)) {
            mask |= 1L << EXT_NAME;
        }
        if (bools(was) != bools(now)) {
            mask |= 1L << EXT_BOOLS;
        }
        if (!same(was, now, WorldFeed.MAX_HP)) {
            mask |= 1L << EXT_MAX_HP;
        }
        if (!same(was, now, WorldFeed.COMBAT)) {
            mask |= 1L << EXT_COMBAT;
        }
        if (!same(was, now, WorldFeed.LOOK)) {
            mask |= 1L << EXT_LOOK;
        }
        if (dmgChanged && !hit) {
            mask |= 1L << EXT_DMG;
        }
        if (!noLine && (!same(was, now, WorldFeed.MSG) || !same(was, now, WorldFeed.MSG_TICK))) {
            mask |= 1L << EXT_MSG;
        }
        if (!same(was, now, WorldFeed.BUBBLE) || !same(was, now, WorldFeed.BUBBLE_TICK)) {
            mask |= 1L << EXT_BUBBLE;
        }
        if (flags(was) != flags(now)) {
            mask |= 1L << EXT_FLAGS;
        }
        if (!same(was, now, WorldFeed.AMOUNT)) {
            mask |= 1L << EXT_AMOUNT;
        }
        if (!same(was, now, WorldFeed.WORN)) {
            mask |= 1L << EXT_WORN;
        }
        if (mask != 0) {
            head |= H_EXT;
        }
        return mask << 8 | head;
    }

    /** Whether a column is the same in both rows: a column's values are all of one type (WorldFeed's rows). */
    private static boolean same(Object[] was, Object[] now, int col) {
        Object a = was[col];
        Object b = now[col];
        return a == b || (a != null && a.equals(b));
    }

    /** A row's id: a varint, 0 for none; with {@code signed}, {@link Buf#nint}. */
    private static void id(Buf out, Long id, boolean signed) {
        if (signed) {
            out.nint(id);
        } else {
            out.uvarint(id == null ? 0 : id);
        }
    }

    /** The record {@link #plan} planned, its id as {@link #id} writes it. */
    private static void write(Buf out, Object[] was, Object[] now, long tick, long plan, boolean signedIds) {
        int head = (int) (plan & 0xFF);
        long mask = plan >>> 8;
        out.u8(head);
        if ((head & 0xF) == MOVE_ABSOLUTE) {
            out.uvarint(num(now, WorldFeed.X));
            out.uvarint(num(now, WorldFeed.Z));
        }
        if ((head & H_DIR) != 0) {
            out.nint(num(now, WorldFeed.DIR));
        }
        if ((head & H_HP) != 0) {
            out.nint(num(now, WorldFeed.HP));
        }
        Long dmg = num(now, WorldFeed.DMG);
        if ((head & H_HIT) != 0) {
            out.nint(dmg);
        }
        if (mask == 0) {
            return;
        }
        out.uvarint(mask);
        if ((mask & (1L << EXT_ID)) != 0) {
            id(out, num(now, WorldFeed.ID), signedIds);
        }
        if ((mask & (1L << EXT_NAME)) != 0) {
            out.nstring((String) now[WorldFeed.NAME]);
        }
        if ((mask & (1L << EXT_BOOLS)) != 0) {
            out.u8(bools(now));
        }
        if ((mask & (1L << EXT_MAX_HP)) != 0) {
            out.nint(num(now, WorldFeed.MAX_HP));
        }
        if ((mask & (1L << EXT_COMBAT)) != 0) {
            out.nint(num(now, WorldFeed.COMBAT));
        }
        if ((mask & (1L << EXT_LOOK)) != 0) {
            look(out, (String) now[WorldFeed.LOOK]);
        }
        if ((mask & (1L << EXT_DMG)) != 0) {
            out.nint(dmg);
            ntick(out, num(now, WorldFeed.DMG_TICK), tick);
        }
        if ((mask & (1L << EXT_MSG)) != 0) {
            out.nstring((String) now[WorldFeed.MSG]);
            ntick(out, num(now, WorldFeed.MSG_TICK), tick);
        }
        if ((mask & (1L << EXT_BUBBLE)) != 0) {
            out.nint(num(now, WorldFeed.BUBBLE));
            ntick(out, num(now, WorldFeed.BUBBLE_TICK), tick);
        }
        if ((mask & (1L << EXT_FLAGS)) != 0) {
            out.uvarint(flags(now));
        }
        if ((mask & (1L << EXT_AMOUNT)) != 0) {
            out.nint(num(now, WorldFeed.AMOUNT));
        }
        if ((mask & (1L << EXT_WORN)) != 0) {
            worn(out, (String) now[WorldFeed.WORN]);
        }
    }

    /** A {@link WorldFeed#WORN} token: 0 for null, else the count of its entries plus one and each as three varints. */
    private static void worn(Buf out, String token) {
        if (token == null) {
            out.uvarint(0);
            return;
        }
        String[] entries = token.split(",");
        out.uvarint(entries.length + 1);
        for (String e : entries) {
            int a = e.indexOf(':');
            int b = e.indexOf(':', a + 1);
            out.uvarint(Long.parseLong(e, 0, a, 10));
            out.uvarint(Long.parseLong(e, a + 1, b, 10));
            out.uvarint(Long.parseLong(e, b + 1, e.length(), 10));
        }
    }

    private static void ntick(Buf out, Long t, long tick) {
        out.nint(t == null ? null : tick - t);
    }

    static int direction(long dx, long dz) {
        for (int d = 0; d < 8; d++) {
            if (DX[d] == dx && DZ[d] == dz) {
                return d;
            }
        }
        return -1;
    }

    private static int bools(Object[] row) {
        if (row[WorldFeed.IN_COMBAT] == null && row[WorldFeed.SKULLED] == null && row[WorldFeed.NOTED] == null) {
            return 0;
        }
        return (truthy(row, WorldFeed.IN_COMBAT) ? 1 : 0) | (truthy(row, WorldFeed.SKULLED) ? 2 : 0) | (truthy(row, WorldFeed.NOTED) ? 4 : 0);
    }

    private static boolean truthy(Object[] row, int col) {
        Long v = num(row, col);
        return v != null && v != 0;
    }

    private static long flags(Object[] row) {
        Object v = row[WorldFeed.FLAGS];
        return v == null ? 0 : ((Number) v).longValue();
    }

    /** An appearance token: 2 the four colours, 3 the twelve sprites and the colours, as varints; 1 and the string else. */
    private static void look(Buf out, String token) {
        if (token == null) {
            out.uvarint(0);
            return;
        }
        long[] parts = lookParts(token);
        if (parts == null) {
            out.uvarint(1);
            out.nstring(token);
            return;
        }
        out.uvarint(parts.length == 4 ? 2 : 3);
        for (long p : parts) {
            out.uvarint(p);
        }
    }

    private static long[] lookParts(String token) {
        int bar = token.indexOf('|');
        if (bar < 0 || token.indexOf('|', bar + 1) >= 0) {
            return null;
        }
        long[] sprites = bar == 0 ? new long[0] : numbers(token.substring(0, bar), 12);
        long[] colours = numbers(token.substring(bar + 1), 4);
        if (sprites == null || colours == null) {
            return null;
        }
        long[] out = Arrays.copyOf(sprites, sprites.length + 4);
        System.arraycopy(colours, 0, out, sprites.length, 4);
        return out;
    }

    private static long[] numbers(String s, int count) {
        String[] parts = s.split(",", -1);
        if (parts.length != count) {
            return null;
        }
        long[] out = new long[count];
        for (int i = 0; i < count; i++) {
            String p = parts[i];
            if (p.isEmpty() || p.length() > 9 || (p.length() > 1 && p.charAt(0) == '0')) {
                return null;
            }
            for (int j = 0; j < p.length(); j++) {
                if (p.charAt(j) < '0' || p.charAt(j) > '9') {
                    return null;
                }
            }
            out[i] = Long.parseLong(p);
        }
        return out;
    }

    private static Long num(Object[] row, int col) {
        Object v = row[col];
        return v == null ? null : ((Number) v).longValue();
    }
}
