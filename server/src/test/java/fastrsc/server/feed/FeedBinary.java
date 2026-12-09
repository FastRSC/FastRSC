package fastrsc.server.feed;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The feed's binary frames read back as a map service reads them (rsc-map-renderer's {@code WorldWire.Decoder}): each
 * class's rows by key as {@link FeedJson.Model} holds them, Longs, Strings and nulls with the trailing nulls cut, and
 * the chat as the JSON frames' {@code {k, f, i, t, m}}, a line's speaker and the line over its head filled in from the
 * speaker's row where the frame leaves them to it, and the teleport bubbles as the JSON frames' lists.
 */
final class FeedBinary {

    final Map<String, Map<Long, List<Object>>> classes = new LinkedHashMap<>();
    final List<Map<String, Object>> chat = new ArrayList<>();
    /** The teleport bubbles of every tick frame, each as the JSON frames' {@code [x, z, kind, flags]}. */
    final List<List<Long>> bubbles = new ArrayList<>();
    /** The projectiles of every tick frame, each as the JSON frames' {@code [class, key, class, key, type]}. */
    final List<List<Object>> projectiles = new ArrayList<>();
    /** The ticks timed and the memory read of every tick frame, as the JSON frames' lists, each tick whole. */
    final List<List<Long>> ticks = new ArrayList<>();
    final List<List<Long>> memory = new ArrayList<>();
    long tick = -1;
    int fulls;
    /** The last tick frame's bytes: its head, each class's section, its chat. */
    final int[] sizes = new int[5];
    /** The head byte of each chat line of the last tick frame. */
    final List<Integer> heads = new ArrayList<>();
    /** Each patch record of the last tick frame, by class: its row's key, its head byte and its mask (0 for none). */
    final Map<String, List<long[]>> patches = new LinkedHashMap<>();
    Object[] hello;
    /**
     * Each details frame, as the JSON frames' {@code d}: its tick and its players' records, each with the lists it
     * carries.
     */
    final List<Map<String, Object>> details = new ArrayList<>();
    /** Each views frame, as the JSON frames' {@code d}. */
    final List<Map<String, Object>> views = new ArrayList<>();
    /** The keys a record with both lists was sent of, which a record leaving a list out stands on. */
    private final java.util.Set<Long> whole = new java.util.HashSet<>();
    /** Records that left a list out, so a test can see the frames did. */
    int listsLeftOut;

    private byte[] b;
    private int at;
    private int end;

    FeedBinary() {
        for (String c : List.of("players", "npcs", "ground", "objects", "walls")) {
            classes.put(c, new LinkedHashMap<>());
        }
    }

    /** The classes whose sections come before the chat; the scenery classes come after the memory. */
    private static final List<String> MOBS = List.of("players", "npcs", "ground");
    private static final List<String> SCENERY = List.of("objects", "walls");

    /** Every frame of {@code framed}, each after its length. */
    void apply(byte[] framed) {
        b = framed;
        at = 0;
        while (at < framed.length) {
            int len = (int) uvarint();
            end = at + len;
            frame();
            if (at != end) {
                throw new AssertionError("bytes after a frame: " + (end - at));
            }
        }
    }

    private void frame() {
        int kind = u8();
        if (kind == FeedWire.HELLO) {
            List<String> table = new ArrayList<>();
            hello = new Object[] {uvarint(), uvarint(), nstring(table), nstring(table), uvarint(), uvarint()};
            return;
        }
        if (kind == FeedWire.DETAILS) {
            details.add(details());
            return;
        }
        if (kind == FeedWire.VIEWS) {
            views.add(views());
            return;
        }
        if (kind != FeedWire.TICK) {
            throw new AssertionError("no such frame kind " + kind);
        }
        int start = at - 1;
        boolean full = (u8() & 1) != 0;
        tick = uvarint();
        if (full) {
            fulls++;
        }
        sizes[0] = at - start;
        int i = 1;
        for (String c : MOBS) {
            int from = at;
            sections(c, full);
            sizes[i++] = at - from;
        }
        int from = at;
        List<String> table = new ArrayList<>();
        long lines = uvarint();
        if (lines > 0 && uvarint() != 0) {
            throw new AssertionError("the feed's chat lines are numbered");
        }
        Map<Long, List<Object>> players = classes.get("players");
        heads.clear();
        for (int l = 0; l < lines; l++) {
            int head = u8();
            heads.add(head);
            Map<String, Object> line = new LinkedHashMap<>();
            line.put("k", FeedWire.CHAT_KINDS.get(head & 3));
            String sender = (head & FeedWire.CHAT_FROM_SPEAKER) != 0 ? null : nstring(table);
            Long index = nint();
            String to = nstring(table);
            String text = nstring(table);
            List<Object> row = index == null ? null : players.get(index);
            if ((head & (FeedWire.CHAT_FROM_SPEAKER | FeedWire.CHAT_OVERHEAD)) != 0 && row == null) {
                throw new AssertionError("a line of a speaker not held: " + index);
            }
            if ((head & FeedWire.CHAT_FROM_SPEAKER) != 0) {
                sender = (String) row.get(WorldFeed.NAME);
            }
            if ((head & FeedWire.CHAT_OVERHEAD) != 0) {
                Object[] r = Arrays.copyOf(row.toArray(), WorldFeed.WIDTH);
                r[WorldFeed.MSG] = text;
                r[WorldFeed.MSG_TICK] = tick;
                players.put(index, cut(r));
            }
            line.put("f", sender);
            if (index != null) {
                line.put("i", index);
            }
            if (to != null) {
                line.put("t", to);
            }
            line.put("m", text);
            if ((head & FeedWire.CHAT_HEARD) != 0) {
                List<Long> heard = new ArrayList<>();
                long last = 0;
                for (long k = uvarint(); k > 0; k--) {
                    last += uvarint();
                    heard.add(last);
                }
                line.put("h", heard);
            }
            chat.add(line);
        }
        sizes[4] = at - from;
        long n = uvarint();
        for (int k = 0; k < n; k++) {
            bubbles.add(List.of(uvarint(), uvarint(), uvarint(), uvarint(), uvarint(), uvarint()));
        }
        n = uvarint();
        for (int k = 0; k < n; k++) {
            long kinds = uvarint();
            projectiles.add(List.of((kinds & 1) != 0 ? "npcs" : "players", uvarint(),
                    (kinds & 2) != 0 ? "npcs" : "players", uvarint(), uvarint()));
        }
        n = uvarint();
        for (int k = 0; k < n; k++) {
            List<Long> r = new ArrayList<>(List.of(tick - uvarint(), uvarint(), uvarint()));
            r.add(less(uvarint()));
            r.add(less(uvarint()));
            ticks.add(r);
        }
        n = uvarint();
        for (int k = 0; k < n; k++) {
            List<Long> r = new ArrayList<>(List.of(tick - uvarint(), uvarint(), uvarint(), uvarint(), uvarint()));
            r.add(less(uvarint()));
            memory.add(r);
        }
        for (String c : SCENERY) {
            sections(c, full);
        }
    }

    private void sections(String cls, boolean full) {
        Map<Long, List<Object>> pool = classes.get(cls);
        if (full) {
            pool.clear();
        }
        List<long[]> records = new ArrayList<>();
        patches.put(cls, records);
        signedIds = SCENERY.contains(cls);
        section(pool, records);
        signedIds = false;
    }

    /** Whether the section being read writes its ids as nints: the scenery classes. */
    private boolean signedIds;

    /** A count plus one, 0 for none, as the JSON frames' value or null. */
    private static Long less(long v) {
        return v == 0 ? null : v - 1;
    }

    /** One class's section; ranks count among the keys held before it, ascending. */
    private void section(Map<Long, List<Object>> pool, List<long[]> records) {
        long[] held = pool.keySet().stream().mapToLong(Long::longValue).sorted().toArray();
        List<String> table = new ArrayList<>();
        long n = uvarint();
        long rank = -1;
        for (int i = 0; i < n; i++) {
            rank += 1 + uvarint();
            if (pool.remove(held[(int) rank]) == null) {
                throw new AssertionError("a removal of a row not held: " + held[(int) rank]);
            }
        }
        n = uvarint();
        long key = -1;
        for (int i = 0; i < n; i++) {
            key += 1 + uvarint();
            Object[] row = new Object[WorldFeed.WIDTH];
            row[WorldFeed.KEY] = key;
            row[WorldFeed.ID] = signedIds ? nint() : uvarint();
            record(row, table, new ArrayList<>(), key);
            pool.put(key, cut(row));
        }
        long steps = uvarint();
        long[] stepped = new long[(int) (steps >>> 1)];
        if ((steps & 1) != 0) {
            int bytes = (held.length + 7) >>> 3;
            int s = 0;
            for (int r = 0; r < held.length; r++) {
                if ((b[at + (r >>> 3)] & (1 << (r & 7))) != 0) {
                    stepped[s++] = held[r];
                }
            }
            if (s != stepped.length) {
                throw new AssertionError("a bitmap of " + s + " steps for " + stepped.length);
            }
            at += bytes;
        } else {
            rank = -1;
            for (int i = 0; i < stepped.length; i++) {
                rank += 1 + uvarint();
                stepped[i] = held[(int) rank];
            }
        }
        int bits = 0;
        int have = 0;
        for (long k : stepped) {
            if (have < 3) {
                bits |= u8() << have;
                have += 8;
            }
            int d = bits & 7;
            bits >>>= 3;
            have -= 3;
            List<Object> was = pool.get(k);
            Object[] row = Arrays.copyOf(was.toArray(), WorldFeed.WIDTH);
            row[WorldFeed.X] = (Long) row[WorldFeed.X] + FeedWire.DX[d];
            row[WorldFeed.Z] = (Long) row[WorldFeed.Z] + FeedWire.DZ[d];
            row[WorldFeed.DIR] = (long) d;
            pool.put(k, cut(row));
        }
        n = uvarint();
        rank = -1;
        for (int i = 0; i < n; i++) {
            rank += 1 + uvarint();
            key = held[(int) rank];
            List<Object> was = pool.get(key);
            if (was == null) {
                throw new AssertionError("a patch of a row not held: " + key);
            }
            Object[] row = Arrays.copyOf(was.toArray(), WorldFeed.WIDTH);
            record(row, table, records, key);
            pool.put(key, cut(row));
        }
    }

    private void record(Object[] row, List<String> table, List<long[]> records, long key) {
        int head = u8();
        long[] seen = {key, head, 0};
        records.add(seen);
        int move = head & 0xF;
        if (move >= 1 && move <= 8) {
            row[WorldFeed.X] = (Long) row[WorldFeed.X] + FeedWire.DX[move - 1];
            row[WorldFeed.Z] = (Long) row[WorldFeed.Z] + FeedWire.DZ[move - 1];
            row[WorldFeed.DIR] = (long) (move - 1);
        } else if (move == 9) {
            row[WorldFeed.X] = uvarint();
            row[WorldFeed.Z] = uvarint();
        } else if (move != 0) {
            throw new AssertionError("no such motion " + move);
        }
        if ((head & 0x10) != 0) {
            row[WorldFeed.DIR] = nint();
        }
        if ((head & 0x20) != 0) {
            row[WorldFeed.HP] = nint();
        }
        if ((head & 0x40) != 0) {
            row[WorldFeed.DMG] = nint();
            row[WorldFeed.DMG_TICK] = tick;
        }
        if ((head & 0x80) == 0) {
            return;
        }
        long mask = uvarint();
        seen[2] = mask;
        if ((mask & 1) != 0) {
            row[WorldFeed.ID] = signedIds ? nint() : uvarint();
        }
        if ((mask & 2) != 0) {
            row[WorldFeed.NAME] = nstring(table);
        }
        if ((mask & 4) != 0) {
            int bits = u8();
            row[WorldFeed.IN_COMBAT] = (bits & 1) != 0 ? 1L : null;
            row[WorldFeed.SKULLED] = (bits & 2) != 0 ? 1L : null;
            row[WorldFeed.NOTED] = (bits & 4) != 0 ? 1L : null;
        }
        if ((mask & 8) != 0) {
            row[WorldFeed.MAX_HP] = nint();
        }
        if ((mask & 16) != 0) {
            row[WorldFeed.COMBAT] = nint();
        }
        if ((mask & 32) != 0) {
            row[WorldFeed.LOOK] = look(table);
        }
        if ((mask & 64) != 0) {
            row[WorldFeed.DMG] = nint();
            row[WorldFeed.DMG_TICK] = ntick();
        }
        if ((mask & 128) != 0) {
            row[WorldFeed.MSG] = nstring(table);
            row[WorldFeed.MSG_TICK] = ntick();
        }
        if ((mask & 256) != 0) {
            row[WorldFeed.BUBBLE] = nint();
            row[WorldFeed.BUBBLE_TICK] = ntick();
        }
        if ((mask & 512) != 0) {
            long f = uvarint();
            row[WorldFeed.FLAGS] = f == 0 ? null : f;
        }
        if ((mask & 1024) != 0) {
            row[WorldFeed.AMOUNT] = nint();
        }
        if ((mask & 2048) != 0) {
            long n = uvarint();
            StringBuilder s = new StringBuilder();
            for (long e = 0; e < n - 1; e++) {
                s.append(e == 0 ? "" : ",").append(uvarint()).append(':').append(uvarint()).append(':').append(uvarint());
            }
            row[WorldFeed.WORN] = n == 0 ? null : s.toString();
        }
        if ((mask >>> 12) != 0) {
            throw new AssertionError("no such column in mask " + mask);
        }
    }

    private String look(List<String> table) {
        long tag = uvarint();
        if (tag == 0) {
            return null;
        }
        if (tag == 1) {
            return nstring(table);
        }
        StringBuilder s = new StringBuilder();
        if (tag == 3) {
            for (int i = 0; i < 12; i++) {
                s.append(i == 0 ? "" : ",").append(uvarint());
            }
        }
        s.append('|');
        for (int i = 0; i < 4; i++) {
            s.append(i == 0 ? "" : ",").append(uvarint());
        }
        return s.toString();
    }

    /** A views frame as the JSON frames' {@code d}. */
    private Map<String, Object> views() {
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("tick", uvarint());
        List<Object> players = new ArrayList<>();
        for (long n = uvarint(); n > 0; n--) {
            Map<String, Object> p = new LinkedHashMap<>();
            p.put("key", uvarint());
            long cells = uvarint();
            if (cells == 0) {
                p.put("gone", true);
            } else {
                p.put("cells", cells - 1);
                for (String list : List.of("players", "npcs", "ground")) {
                    List<Object> keys = new ArrayList<>();
                    long last = -1;
                    for (long k = uvarint(); k > 0; k--) {
                        last += uvarint() + 1;
                        keys.add(last);
                    }
                    p.put(list, keys);
                }
            }
            players.add(p);
        }
        d.put("players", players);
        return d;
    }

    private Map<String, Object> details() {
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("tick", uvarint());
        List<Object> players = new ArrayList<>();
        for (long n = uvarint(); n > 0; n--) {
            Map<String, Object> p = new LinkedHashMap<>();
            p.put("key", uvarint());
            long len = uvarint();
            if (len == 0) {
                p.put("name", null);
                whole.remove((Long) p.get("key"));
            } else {
                if (len % 2 != 0) {
                    throw new AssertionError("a details record's name named again");
                }
                int bytes = (int) (len / 2 - 1);
                p.put("name", new String(b, at, bytes, StandardCharsets.UTF_8));
                at += bytes;
                long lists = uvarint();
                for (String part : List.of("inv", "bank")) {
                    if ((lists & (part.equals("inv") ? FeedWire.DETAIL_INV : FeedWire.DETAIL_BANK)) == 0) {
                        if (!whole.contains((Long) p.get("key"))) {
                            throw new AssertionError("a details record leaves out a list never sent: " + p);
                        }
                        listsLeftOut++;
                        continue;
                    }
                    List<Object> items = new ArrayList<>();
                    for (long k = uvarint(); k > 0; k--) {
                        items.add(List.of(uvarint(), uvarint(), uvarint()));
                    }
                    p.put(part, items);
                }
                if ((lists & FeedWire.DETAIL_SKILLS) != 0) {
                    List<Object> skills = new ArrayList<>();
                    for (long k = uvarint(); k > 0; k--) {
                        skills.add(List.of(uvarint(), uvarint(), uvarint()));
                    }
                    p.put("skills", skills);
                }
                if ((lists & FeedWire.DETAIL_QUESTS) != 0) {
                    List<Object> quests = new ArrayList<>();
                    for (long k = uvarint(); k > 0; k--) {
                        quests.add(List.of(uvarint(), nint()));
                    }
                    p.put("quests", quests);
                }
                if ((lists & FeedWire.DETAIL_CACHE) != 0) {
                    List<Object> cache = new ArrayList<>();
                    for (long k = uvarint(); k > 0; k--) {
                        String key = plain();
                        long kind = uvarint();
                        Object value = switch ((int) kind) {
                            case 0 -> nint();
                            case 1 -> plain();
                            case 2 -> uvarint() == 1;
                            case 3 -> {
                                long v = 0;
                                for (int i = 0; i < 8; i++) {
                                    v = v << 8 | u8();
                                }
                                yield v;
                            }
                            default -> throw new AssertionError("a cache value of kind " + kind);
                        };
                        cache.add(List.of(key, kind, value));
                    }
                    p.put("cache", cache);
                }
                if ((lists & FeedWire.DETAIL_FATIGUE) != 0) {
                    p.put("fatigue", uvarint());
                }
                if ((lists & FeedWire.DETAIL_EQUIPMENT) != 0) {
                    List<Object> worn = new ArrayList<>();
                    for (long k = uvarint(); k > 0; k--) {
                        worn.add(List.of(uvarint(), uvarint(), uvarint(), uvarint()));
                    }
                    p.put("equipment", worn);
                }
                if ((lists & FeedWire.DETAIL_BOTH) == FeedWire.DETAIL_BOTH) {
                    whole.add((Long) p.get("key"));
                }
            }
            players.add(p);
        }
        d.put("players", players);
        return d;
    }

    /** A string written without back references. */
    private String plain() {
        long len = uvarint();
        if (len == 0 || len % 2 != 0) {
            throw new AssertionError("a details string of " + len);
        }
        int bytes = (int) (len / 2 - 1);
        String out = new String(b, at, bytes, StandardCharsets.UTF_8);
        at += bytes;
        return out;
    }

    private static List<Object> cut(Object[] row) {
        int last = row.length - 1;
        while (last > 0 && row[last] == null) {
            last--;
        }
        return new ArrayList<>(Arrays.asList(row).subList(0, last + 1));
    }

    private int u8() {
        if (at >= b.length) {
            throw new AssertionError("the frame ends early");
        }
        return b[at++] & 0xFF;
    }

    private long uvarint() {
        long v = 0;
        for (int shift = 0; ; shift += 7) {
            int c = u8();
            v |= (long) (c & 0x7F) << shift;
            if ((c & 0x80) == 0) {
                return v;
            }
        }
    }

    private Long nint() {
        long v = uvarint();
        if (v == 0) {
            return null;
        }
        v--;
        return (v >>> 1) ^ -(v & 1);
    }

    private Long ntick() {
        Long age = nint();
        return age == null ? null : tick - age;
    }

    private String nstring(List<String> table) {
        long v = uvarint();
        if (v == 0) {
            return null;
        }
        if ((v & 1) != 0) {
            return table.get((int) ((v - 1) / 2));
        }
        int len = (int) (v / 2 - 1);
        String s = new String(b, at, len, StandardCharsets.UTF_8);
        at += len;
        table.add(s);
        return s;
    }
}
