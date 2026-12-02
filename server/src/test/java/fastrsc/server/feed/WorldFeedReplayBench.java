package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.Mob;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.GZIPInputStream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the feed's thread costs a tick for a recorded feed ({@code -Pfastrsc.feed.recording=<feed.ndjson[.gz]>}, the
 * frames a world sent): each frame is turned back into the sample the game thread handed over, applied, and its frame
 * timed and measured per class, from tick {@code -Pfastrsc.feed.from} to {@code -Pfastrsc.feed.to}, with a JSON reader,
 * with a binary one, and with none (the diff alone, which a frame's encoding is the rest of). The JSON frames the replay makes are compared with the recorded ones, and the world the binary
 * ones leave with the recorded world. Tagged {@code soak}, so it runs only in {@code soakTest}.
 */
@Tag("soak")
class WorldFeedReplayBench {

    private static final List<String> CLASSES = List.of("players", "npcs", "ground");

    @Test
    void costPerTick() throws Exception {
        Path recording = Path.of(System.getProperty("fastrsc.feed.recording", "feed.ndjson.gz"));
        long from = Long.parseLong(System.getProperty("fastrsc.feed.from", "900"));
        long to = Long.parseLong(System.getProperty("fastrsc.feed.to", "1880"));
        StringBuilder out = new StringBuilder();
        out.append(String.format("recording %s, ticks %d to %d%n", recording.getFileName(), from, to));
        for (int pass = 0; pass < 9; pass++) {
            boolean binary = pass % 3 == 1;
            boolean none = pass % 3 == 2;
            Result r = replay(recording, from, to, binary, none);
            if (pass < 3) {
                continue;
            }
            if (none) {
                out.append(String.format("no reader pass %d: %d ticks; feed thread %.1f µs a tick, %d B allocated a tick%n",
                        pass, r.ticks, r.ns / 1e3 / r.ticks, r.alloc / r.ticks));
                continue;
            }
            out.append(String.format("%s pass %d: %d ticks, %d frames as recorded; feed thread %.1f µs a tick, %d B allocated a tick;"
                    + " %.0f B a tick (players %.0f, npcs %.0f, ground %.0f, chat %.0f)%n", binary ? "binary" : "JSON", pass, r.ticks, r.same, r.ns / 1e3 / r.ticks,
                    r.alloc / r.ticks, (double) r.bytes / r.ticks, (double) r.parts[0] / r.ticks, (double) r.parts[1] / r.ticks,
                    (double) r.parts[2] / r.ticks, (double) r.parts[3] / r.ticks));
            out.append(String.format("  a full snapshot at tick %d: %d B, %.1f ms%n", to, r.fullBytes, r.fullNs / 1e6));
            assertTrue(r.ticks > 0);
        }
        System.out.print(out);
    }

    static final class Result {
        long ticks;
        long same;
        long ns;
        long alloc;
        long bytes;
        long fullBytes;
        long fullNs;
        final long[] parts = new long[4];
    }

    private static Result replay(Path recording, long from, long to, boolean binary, boolean none) throws IOException {
        Result res = new Result();
        WorldFeed feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), line -> {});
        WorldFeed.Reader reader = feed.subscribe(4, binary);
        if (none) {
            feed.unsubscribe(reader);
        }
        FeedBinary decoded = new FeedBinary();
        FeedJson.Model recorded = new FeedJson.Model();
        Map<String, Map<Long, List<Object>>> rows = new HashMap<>();
        for (String c : CLASSES) {
            rows.put(c, new LinkedHashMap<>());
        }
        try (BufferedReader lines = open(recording)) {
            for (String line; (line = lines.readLine()) != null; ) {
                Map<String, Object> f = FeedJson.frame(line.getBytes(StandardCharsets.UTF_8));
                if (!"tick".equals(f.get("e"))) {
                    continue;
                }
                recorded.apply(f);
                Map<?, ?> d = (Map<?, ?>) f.get("d");
                long tick = ((Number) d.get("tick")).longValue();
                FeedTick t = sample(d, rows, tick);
                long a0 = allocated();
                long t0 = System.nanoTime();
                feed.applyForTest(t);
                long t1 = System.nanoTime();
                long a1 = allocated();
                byte[] sent = null;
                for (byte[] b; (b = reader.frames.poll()) != null; ) {
                    sent = b;
                }
                if (none) {
                    if (tick >= from && tick < to) {
                        res.ticks++;
                        res.ns += t1 - t0;
                        res.alloc += a1 - a0;
                    }
                    if (tick == to) {
                        break;
                    }
                    continue;
                }
                if (tick >= from && tick < to && sent != null) {
                    res.ticks++;
                    res.ns += t1 - t0;
                    res.alloc += a1 - a0;
                    res.bytes += sent.length;
                    if (binary) {
                        decoded.apply(sent);
                        for (int i = 0; i < 3; i++) {
                            res.parts[i] += decoded.sizes[i + 1];
                        }
                        res.parts[3] += decoded.sizes[4];
                        if (decoded.classes.equals(recorded.classes)) {
                            res.same++;
                        }
                    } else {
                        String s = new String(sent, StandardCharsets.UTF_8);
                        if (s.equals(line + "\n")) {
                            res.same++;
                        }
                        split(s, res.parts);
                    }
                } else if (binary && sent != null) {
                    decoded.apply(sent);
                }
                if (tick == to) {
                    WorldFeed.Reader late = feed.subscribe(4, binary);
                    FeedTick quiet = new FeedTick();
                    quiet.reset(tick + 1, false);
                    long s0 = System.nanoTime();
                    feed.applyForTest(quiet);
                    long s1 = System.nanoTime();
                    res.fullBytes = late.frames.poll().length;
                    res.fullNs = s1 - s0;
                    break;
                }
            }
        }
        return res;
    }

    /** Adds the bytes of each class's and the chat's part of a JSON frame to {@code into}. */
    private static void split(String frame, long[] into) {
        List<String> markers = List.of(",\"players\":", ",\"npcs\":", ",\"ground\":", ",\"chat\":");
        for (int i = 0; i < markers.size(); i++) {
            int at = frame.indexOf(markers.get(i));
            if (at < 0) {
                continue;
            }
            int end = frame.length() - 3;
            for (int j = i + 1; j < markers.size(); j++) {
                int next = frame.indexOf(markers.get(j));
                if (next >= 0) {
                    end = next;
                    break;
                }
            }
            into[i] += end - at;
        }
    }

    /** The sample the game thread handed over for a recorded frame, the recorded rows brought up to it. */
    private static FeedTick sample(Map<?, ?> d, Map<String, Map<Long, List<Object>>> rows, long tick) {
        FeedTick t = new FeedTick();
        boolean full = Boolean.TRUE.equals(d.get("full"));
        t.reset(tick, full);
        for (String cls : CLASSES) {
            Map<Long, List<Object>> pool = rows.get(cls);
            Map<?, ?> c = (Map<?, ?>) d.get(cls);
            List<Long> fresh = new ArrayList<>();
            List<Long> changed = new ArrayList<>();
            List<Long> lookChanged = new ArrayList<>();
            List<Long> wornChanged = new ArrayList<>();
            if (full) {
                pool.clear();
            }
            if (c != null) {
                for (Object u : list(c.get("u"))) {
                    List<Object> row = new ArrayList<>((List<?>) u);
                    while (row.size() < WorldFeed.WIDTH) {
                        row.add(null);
                    }
                    long key = num(row.get(0));
                    pool.put(key, row);
                    fresh.add(key);
                }
                for (Object p : list(c.get("p"))) {
                    List<?> patch = (List<?>) p;
                    long key = num(patch.get(0));
                    List<Object> row = pool.get(key);
                    for (int i = 1; i + 1 < patch.size(); i += 2) {
                        int col = (int) num(patch.get(i));
                        row.set(col, patch.get(i + 1));
                        if (col == WorldFeed.LOOK) {
                            lookChanged.add(key);
                        }
                        if (col == WorldFeed.WORN) {
                            wornChanged.add(key);
                        }
                    }
                    changed.add(key);
                }
                for (Object r : list(c.get("r"))) {
                    long key = num(r);
                    pool.remove(key);
                    switch (cls) {
                        case "players" -> t.playerGone((int) key);
                        case "npcs" -> t.npcGone((int) key);
                        default -> t.itemGone((int) key);
                    }
                }
            }
            List<Long> order = new ArrayList<>(fresh);
            order.addAll(changed);
            for (long key : order) {
                List<Object> row = pool.get(key);
                boolean isNew = fresh.contains(key);
                switch (cls) {
                    case "players" -> player(t, row, tick, isNew, isNew || lookChanged.contains(key), isNew || wornChanged.contains(key));
                    case "npcs" -> npc(t, row, tick, isNew);
                    default -> item(t, row);
                }
            }
        }
        for (Object o : list(d.get("chat"))) {
            Map<?, ?> c = (Map<?, ?>) o;
            t.chat((String) c.get("k"), (String) c.get("f"), c.containsKey("i") ? (int) num(c.get("i")) : -1, (String) c.get("t"),
                    (String) c.get("m"));
        }
        return t;
    }

    private static void player(FeedTick t, List<Object> row, long tick, boolean isNew, boolean look, boolean gearChanged) {
        int o = t.addPlayer();
        int[] r = t.player;
        long flags = row.get(WorldFeed.FLAGS) == null ? 0 : num(row.get(WorldFeed.FLAGS));
        String token = (String) row.get(WorldFeed.LOOK);
        r[o + FeedTick.P_INDEX] = (int) num(row.get(WorldFeed.KEY));
        r[o + FeedTick.P_X] = (int) num(row.get(WorldFeed.X));
        r[o + FeedTick.P_Y] = (int) num(row.get(WorldFeed.Z));
        r[o + FeedTick.P_SPRITE] = (int) num(row.get(WorldFeed.DIR));
        r[o + FeedTick.P_HITS] = (int) num(row.get(WorldFeed.HP));
        r[o + FeedTick.P_MAX_HITS] = (int) num(row.get(WorldFeed.MAX_HP));
        r[o + FeedTick.P_COMBAT] = row.get(WorldFeed.COMBAT) == null ? -1 : (int) num(row.get(WorldFeed.COMBAT));
        r[o + FeedTick.P_BITS] = (row.get(WorldFeed.IN_COMBAT) != null ? FeedTick.IN_COMBAT : 0)
                | (row.get(WorldFeed.SKULLED) != null ? FeedTick.SKULLED : 0) | ((flags & WorldFeed.OPTED_OUT) != 0 ? FeedTick.OPTED_OUT : 0)
                | ((flags & WorldFeed.HIDDEN_STAFF) != 0 ? FeedTick.HIDDEN : 0) | (token != null && token.startsWith("|") ? FeedTick.NO_SPRITES : 0)
                | (isNew ? FeedTick.NEW : 0);
        r[o + FeedTick.P_GROUP] = (int) num(row.get(WorldFeed.GROUP));
        r[o + FeedTick.P_DAMAGE] = now(row, WorldFeed.DMG_TICK, tick) ? (int) num(row.get(WorldFeed.DMG)) : Mob.NO_DAMAGE;
        r[o + FeedTick.P_BUBBLE] = now(row, WorldFeed.BUBBLE_TICK, tick) ? (int) num(row.get(WorldFeed.BUBBLE)) : -1;
        r[o + FeedTick.P_LOOK] = look && token != null ? 1 : 0;
        if (look && token != null) {
            String[] halves = token.split("\\|", -1);
            if (!halves[0].isEmpty()) {
                String[] worn = halves[0].split(",");
                for (int s = 0; s < 12; s++) {
                    r[o + FeedTick.P_WORN + s] = Integer.parseInt(worn[s]);
                }
            }
            String[] colours = halves[1].split(",");
            for (int s = 0; s < 4; s++) {
                r[o + FeedTick.P_COLOURS + s] = Integer.parseInt(colours[s]);
            }
        }
        r[o + FeedTick.P_EQUIP_SET] = gearChanged ? 1 : 0;
        if (gearChanged) {
            for (int s = 0; s < FeedTick.EQUIP_SLOTS; s++) {
                r[o + FeedTick.P_EQUIP + 2 * s] = -1;
                r[o + FeedTick.P_EQUIP + 2 * s + 1] = 0;
            }
            if (row.get(WorldFeed.WORN) instanceof String gear) {
                for (String e : gear.split(",")) {
                    String[] f = e.split(":");
                    int at = o + FeedTick.P_EQUIP + 2 * Integer.parseInt(f[0]);
                    r[at] = Integer.parseInt(f[1]);
                    r[at + 1] = Integer.parseInt(f[2]);
                }
            }
        }
        int refs = (o / FeedTick.PLAYER) * FeedTick.PLAYER_REFS;
        t.playerRefs[refs] = row.get(WorldFeed.NAME);
        t.playerRefs[refs + 1] = now(row, WorldFeed.MSG_TICK, tick) ? row.get(WorldFeed.MSG) : null;
    }

    private static void npc(FeedTick t, List<Object> row, long tick, boolean isNew) {
        int o = t.addNpc();
        int[] r = t.npc;
        r[o + FeedTick.N_INDEX] = (int) num(row.get(WorldFeed.KEY));
        r[o + FeedTick.N_ID] = (int) num(row.get(WorldFeed.ID));
        r[o + FeedTick.N_X] = (int) num(row.get(WorldFeed.X));
        r[o + FeedTick.N_Y] = (int) num(row.get(WorldFeed.Z));
        r[o + FeedTick.N_SPRITE] = (int) num(row.get(WorldFeed.DIR));
        r[o + FeedTick.N_HITS] = (int) num(row.get(WorldFeed.HP));
        r[o + FeedTick.N_MAX_HITS] = (int) num(row.get(WorldFeed.MAX_HP));
        r[o + FeedTick.N_COMBAT] = (int) num(row.get(WorldFeed.COMBAT));
        r[o + FeedTick.N_BITS] = (row.get(WorldFeed.IN_COMBAT) != null ? FeedTick.IN_COMBAT : 0) | (isNew ? FeedTick.NEW : 0);
        r[o + FeedTick.N_DAMAGE] = now(row, WorldFeed.DMG_TICK, tick) ? (int) num(row.get(WorldFeed.DMG)) : Mob.NO_DAMAGE;
        int refs = (o / FeedTick.NPC) * FeedTick.NPC_REFS;
        t.npcRefs[refs] = row.get(WorldFeed.NAME);
        t.npcRefs[refs + 1] = now(row, WorldFeed.MSG_TICK, tick) ? row.get(WorldFeed.MSG) : null;
    }

    private static void item(FeedTick t, List<Object> row) {
        int o = t.addItem();
        int[] r = t.item;
        r[o + FeedTick.G_KEY] = (int) num(row.get(WorldFeed.KEY));
        r[o + FeedTick.G_ID] = (int) num(row.get(WorldFeed.ID));
        r[o + FeedTick.G_X] = (int) num(row.get(WorldFeed.X));
        r[o + FeedTick.G_Y] = (int) num(row.get(WorldFeed.Z));
        r[o + FeedTick.G_AMOUNT] = (int) num(row.get(WorldFeed.AMOUNT));
        r[o + FeedTick.G_NOTED] = row.get(WorldFeed.NOTED) != null ? 1 : 0;
        r[o + FeedTick.G_PUBLIC] = row.get(WorldFeed.FLAGS) != null && (num(row.get(WorldFeed.FLAGS)) & WorldFeed.PUBLIC_ITEM) != 0 ? 1 : 0;
    }

    private static boolean now(List<Object> row, int tickColumn, long tick) {
        return row.get(tickColumn) != null && num(row.get(tickColumn)) == tick;
    }

    private static long num(Object o) {
        return ((Number) o).longValue();
    }

    private static List<?> list(Object o) {
        return o == null ? List.of() : (List<?>) o;
    }

    private static BufferedReader open(Path p) throws IOException {
        InputStream in = Files.newInputStream(p);
        if (p.toString().endsWith(".gz")) {
            in = new GZIPInputStream(in, 1 << 16);
        }
        return new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8), 1 << 16);
    }

    private static long allocated() {
        return ((com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean()).getCurrentThreadAllocatedBytes();
    }
}
