package openrsc.livemap.live;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The binary world frames: a fixed scenario byte for byte against {@code live-map-web/src/worldWire.golden.json}
 * (compared as JSON, which Prettier formats), which the page's decoder reads in its own test, and random worlds
 * through an encoder and a decoder.
 */
class WorldWireTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    static final Path GOLDEN = Path.of("../live-map-web/src/worldWire.golden.json");

    /** A row of {@link WorldWire#COLUMNS} from its first columns, the rest null. */
    static List<@Nullable Object> row(@Nullable Object... cols) {
        List<@Nullable Object> r = new ArrayList<>(Arrays.asList(cols));
        while (r.size() < WorldWire.WIDTH) {
            r.add(null);
        }
        return r;
    }

    private static List<@Nullable Object> with(List<@Nullable Object> row, int col, @Nullable Object v) {
        List<@Nullable Object> r = new ArrayList<>(row);
        r.set(col, v);
        return r;
    }

    /**
     * The keys a reader holds, per class, as the frames {@link #tick} wrote leave them: the {@link WorldWire.Changes}
     * of the next frame are against them.
     */
    static final class Writer {
        final Map<String, WorldWire.Keys> held = new LinkedHashMap<>();

        Writer() {
            for (String cls : WorldWire.MOBS) {
                held.put(cls, WorldWire.Keys.EMPTY);
            }
        }

        Map<String, WorldWire.Changes> changes() {
            Map<String, WorldWire.Changes> m = new LinkedHashMap<>();
            for (String cls : WorldWire.MOBS) {
                m.put(cls, new WorldWire.Changes(held.get(cls)));
            }
            return m;
        }

        byte[] tick(
                long tick,
                boolean full,
                Map<String, WorldWire.Changes> c,
                @Nullable List<WorldWire.Chat> chat,
                java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> players) {
            byte[] frame = WorldWire.tick(tick, full, c, chat, players);
            for (String cls : WorldWire.MOBS) {
                WorldWire.Changes ch = c.get(cls);
                held.put(cls, full ? WorldWire.Keys.of(ch.fullKeys()) : ch.after());
            }
            return frame;
        }

        byte[] tick(long tick, boolean full, Map<String, WorldWire.Changes> c) {
            return tick(tick, full, c, null, null);
        }
    }

    /**
     * The scenario's frames: a hello, a full frame, and deltas of every kind of change: steps of every row of a class
     * (a bitmap) beside steps that turn otherwise, events, a removal that ranks the rows after it one lower, a login, a
     * row renewed at its key, a player's id renewed (gone and new at once) beside a lone step ranked after the change,
     * chat whose speaker and line over the head come from the speaker's row, and an empty tick.
     */
    static List<byte[]> scenario() {
        Writer w = new Writer();
        List<byte[]> frames = new ArrayList<>();
        frames.add(WorldWire.hello(1, "authentic", "World 1", 1));
        String look = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
        List<@Nullable Object> alpha = row(
                0L, 0L, 120L, 648L, "Alpha", 4L, null, 7L, 10L, 3L, look, null, null, null, null, null, null, null,
                null, 10L);
        List<@Nullable Object> bravo = row(5L, 0L, 125L, 650L, "Bravo", 0L, null, 10L, 10L, 3L, "|2,8,14,0");
        List<@Nullable Object> odd = row(9L, 0L, 300L, 300L, null, 2L, null, 5L, 5L, null, "not,a|token");
        List<@Nullable Object> delta = row(14L, 0L, 140L, 640L, "Delta", 0L, null, 9L, 9L, 4L, look);
        List<@Nullable Object> man = row(1L, 11L, 126L, 649L, "Man", 2L, null, 7L, 7L, 2L);
        List<@Nullable Object> man2 = row(2L, 11L, 230L, 310L, "Man", 6L, 1L, 7L, 7L, 2L, null, null, 1L, 99L);
        List<@Nullable Object> guard = row(4L, 3L, 150L, 660L, "Guard", 0L, null, 22L, 22L, 21L);
        List<@Nullable Object> cow = row(6L, 6L, 160L, 600L, "Cow", 4L, null, 8L, 8L, 2L);
        List<@Nullable Object> coins = row(
                0L, 10L, 130L, 650L, null, null, null, null, null, null, null, null, null, null, null, null, null, null,
                1L, 25L, null);
        Map<String, WorldWire.Changes> full = w.changes();
        full.get("players").full(0, alpha);
        full.get("players").full(5, bravo);
        full.get("players").full(9, odd);
        full.get("players").full(14, delta);
        full.get("npcs").full(2, man2);
        full.get("npcs").full(1, man);
        full.get("npcs").full(4, guard);
        full.get("npcs").full(6, cow);
        full.get("ground").full(0, coins);
        frames.add(w.tick(100, true, full));

        Map<String, WorldWire.Changes> steps = w.changes();
        List<@Nullable Object> a2 = with(with(alpha, WorldWire.X, 121L), WorldWire.DIR, 2L);
        steps.get("players").patch(0, alpha, a2);
        List<@Nullable Object> b2 = with(with(bravo, WorldWire.Z, 649L), WorldWire.DIR, 6L);
        steps.get("players").patch(5, bravo, b2);
        List<@Nullable Object> d2 = with(delta, WorldWire.Z, 639L);
        steps.get("players").patch(14, delta, d2);
        List<@Nullable Object> m2 = with(with(man, WorldWire.X, 127L), WorldWire.Z, 650L);
        m2 = with(m2, WorldWire.DIR, 3L);
        steps.get("npcs").patch(1, man, m2);
        List<@Nullable Object> man2b = with(with(man2, WorldWire.X, 229L), WorldWire.Z, 309L);
        man2b = with(man2b, WorldWire.DIR, 7L);
        steps.get("npcs").patch(2, man2, man2b);
        List<@Nullable Object> guard2 = with(guard, WorldWire.Z, 659L);
        steps.get("npcs").patch(4, guard, guard2);
        List<@Nullable Object> cow2 = with(with(with(cow, WorldWire.Z, 601L), WorldWire.X, 161L), WorldWire.DIR, 3L);
        steps.get("npcs").patch(6, cow, cow2);
        frames.add(w.tick(101, false, steps));

        Map<String, WorldWire.Changes> events = w.changes();
        List<@Nullable Object> a3 = with(with(a2, WorldWire.DMG, 3L), WorldWire.DMG_TICK, 102L);
        a3 = with(with(a3, WorldWire.HP, 4L), WorldWire.MSG, "hello \"all\"");
        a3 = with(with(a3, WorldWire.MSG_TICK, 102L), WorldWire.IN_COMBAT, 1L);
        a3 = with(with(a3, WorldWire.SKULLED, 1L), WorldWire.FLAGS, 1L);
        a3 = with(with(a3, WorldWire.X, 400L), WorldWire.Z, 3700L);
        events.get("players").patch(0, a2, a3);
        List<@Nullable Object> b3 = with(with(b2, WorldWire.BUBBLE, 35L), WorldWire.BUBBLE_TICK, 102L);
        b3 = with(with(b3, WorldWire.LOOK, "4,5,6,0,0,0,0,0,0,0,0,7|1,2,3,4"), WorldWire.COMBAT, null);
        b3 = with(with(b3, WorldWire.MAX_HP, 12L), WorldWire.DIR, 0L);
        b3 = with(with(b3, WorldWire.X, 126L), WorldWire.Z, 648L);
        b3 = with(with(b3, WorldWire.MSG, "psst"), WorldWire.MSG_TICK, 102L);
        events.get("players").patch(5, b2, b3);
        events.get("players").gone(9);
        List<@Nullable Object> m3 = with(with(m2, WorldWire.DMG, 0L), WorldWire.DMG_TICK, 90L);
        m3 = with(with(m3, WorldWire.NAME, "Woman"), WorldWire.ID, 12L);
        events.get("npcs").patch(1, m2, m3);
        events.get("npcs").gone(2);
        events.get("npcs").full(7, row(7L, 11L, 140L, 655L, "Man", 4L, null, 7L, 7L, 2L));
        events.get("ground").patch(0, coins, with(with(coins, WorldWire.AMOUNT, 26L), WorldWire.FLAGS, null));
        events.get("ground")
                .full(
                        3,
                        row(
                                3L, 20L, 131L, 651L, null, null, null, null, null, null, null, null, null, null, null,
                                null, null, null, null, 1L, 1L));
        List<WorldWire.Chat> chat = List.of(
                new WorldWire.Chat("public", "Alpha", 0, null, "hello \"all\"", 41, 1_764_000_000_000L),
                new WorldWire.Chat("private", "Alpha", 0, "Charlie", "psst", 42, 1_764_000_000_000L),
                new WorldWire.Chat("global", "Nobody", -1, null, "to everyone", 44, 1_764_000_000_000L, true),
                new WorldWire.Chat(
                        "clan", "Alias", 0, "Clan", "clan \"line\"", 45, 1_764_000_000_000L, false, List.of(0L, 5L)));
        Map<Long, List<@Nullable Object>> after = new LinkedHashMap<>();
        after.put(0L, a3);
        after.put(5L, b3);
        after.put(14L, d2);
        frames.add(w.tick(102, false, events, chat, after::get));

        Map<String, WorldWire.Changes> renewed = w.changes();
        renewed.get("players").full(5, row(5L, 0L, 200L, 200L, "Charlie", 4L, null, 9L, 9L, 5L, look));
        renewed.get("players").gone(0);
        renewed.get("players").full(20, with(a3, WorldWire.KEY, 20L));
        renewed.get("players")
                .patch(14, d2, with(with(d2, WorldWire.Z, 638L), WorldWire.WORN, "0:1157:1,3:1289:1,10:11:250"));
        renewed.get("npcs").gone(7);
        renewed.get("npcs").patch(6, cow2, with(with(cow2, WorldWire.X, 160L), WorldWire.DIR, 6L));
        frames.add(w.tick(103, false, renewed, List.of(new WorldWire.Chat("public", "Delta", 14, null, "hi")), null));
        frames.add(w.tick(104, false, w.changes()));
        return frames;
    }

    private static Map<String, WorldWire.Changes> changes() {
        return new Writer().changes();
    }

    /** What a reader holds after each frame: per class its rows by ascending key, trailing nulls cut. */
    private static Map<String, Object> rows(WorldWire.Decoder d) {
        Map<String, Object> out = new LinkedHashMap<>();
        for (String cls : WorldWire.MOBS) {
            List<Object> rows = new ArrayList<>();
            for (List<@Nullable Object> r : new TreeMap<>(d.rows(cls)).values()) {
                int last = r.size() - 1;
                while (last > 0 && r.get(last) == null) {
                    last--;
                }
                rows.add(new ArrayList<>(r.subList(0, last + 1)));
            }
            out.put(cls, rows);
        }
        return out;
    }

    @Test
    void wornItemsGoAsTheirOwnColumnAndOnlyWhenTheyChange() {
        Writer w = new Writer();
        List<@Nullable Object> bare = row(3L, 0L, 120L, 650L, "Delta");
        List<@Nullable Object> armed = with(bare, WorldWire.WORN, "3:1289:1,10:11:250");
        Map<String, WorldWire.Changes> first = w.changes();
        first.get("players").full(3, armed);
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(WorldWire.hello(1, "authentic", "World 1", 1));
        d.decode(w.tick(1, true, first));
        assertEquals("3:1289:1,10:11:250", d.rows("players").get(3L).get(WorldWire.WORN));
        Map<String, WorldWire.Changes> same = w.changes();
        same.get("players").patch(3, armed, with(armed, WorldWire.X, 121L));
        d.decode(w.tick(2, false, same));
        assertEquals("3:1289:1,10:11:250", d.rows("players").get(3L).get(WorldWire.WORN));
        Map<String, WorldWire.Changes> off = w.changes();
        List<@Nullable Object> moved = with(armed, WorldWire.X, 121L);
        off.get("players").patch(3, moved, with(moved, WorldWire.WORN, null));
        d.decode(w.tick(3, false, off));
        assertNull(d.rows("players").get(3L).get(WorldWire.WORN));
    }

    @Test
    void theScenarioIsTheGoldenOne() throws IOException {
        WorldWire.Decoder d = new WorldWire.Decoder();
        List<Object> frames = new ArrayList<>();
        for (byte[] f : scenario()) {
            Map<String, Object> entry = new LinkedHashMap<>();
            entry.put("hex", HexFormat.of().formatHex(f));
            WorldWire.Frame read = d.decode(f);
            if (read instanceof WorldWire.Tick t) {
                entry.put("json", WorldWire.json(t));
                entry.put("chat", t.chat());
            } else {
                entry.put("hello", read);
            }
            entry.put("rows", rows(d));
            frames.add(entry);
        }
        String actual = MAPPER.writerWithDefaultPrettyPrinter().writeValueAsString(Map.of("frames", frames)) + "\n";
        String expected = Files.readString(GOLDEN);
        JsonNode golden = expected.isBlank() ? MAPPER.nullNode() : MAPPER.readTree(expected);
        if (!golden.equals(MAPPER.readTree(actual))) {
            Path out = Path.of("target", "test-results", "worldWire.golden.json");
            Files.createDirectories(out.getParent());
            Files.writeString(out, actual);
            assertEquals(expected, actual, "the frames are " + GOLDEN + "'s; " + out + " has what the encoder made");
        }
        assertEquals(6, golden.get("frames").size());
    }

    /**
     * A hello of another format than the reader's stops it, an older one as a newer one, however the rest of the frame
     * reads: kind and format lead a hello. A hello never goes deflated.
     */
    @Test
    void aHelloOfAnotherFormatStopsTheReader() {
        byte[] hello = WorldWire.hello(1, "authentic", "World 1", 1);
        assertEquals(WorldWire.HELLO, hello[0]);
        assertEquals(WorldWire.FORMAT, hello[1]);
        for (int format : new int[] {WorldWire.FORMAT - 1, WorldWire.FORMAT + 1, 0}) {
            byte[] other = hello.clone();
            other[1] = (byte) format;
            WorldWire.UnknownFormat e =
                    assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(other));
            assertEquals(format, e.format());
            assertThrows(
                    WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(WorldWire.deflated(other)));
        }
        byte[] wide = {WorldWire.HELLO, (byte) 0x80, 0x01, 9, 9, 9};
        assertEquals(
                128,
                assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(wide))
                        .format());
    }

    @Test
    void theScenarioReadsBack() {
        WorldWire.Decoder d = new WorldWire.Decoder();
        List<byte[]> frames = scenario();
        WorldWire.Hello h = (WorldWire.Hello) d.decode(frames.get(0));
        assertEquals(new WorldWire.Hello(1, "authentic", "World 1", 1), h);
        WorldWire.Tick full = (WorldWire.Tick) d.decode(frames.get(1));
        assertTrue(full.full());
        assertEquals(List.of(0L, 5L, 9L, 14L), new ArrayList<>(new TreeMap<>(d.rows("players")).keySet()));
        assertEquals("not,a|token", d.rows("players").get(9L).get(WorldWire.LOOK), "an odd token as it was");
        WorldWire.Tick steps = (WorldWire.Tick) d.decode(frames.get(2));
        assertEquals(
                List.of(List.of(0L, 2L, 121L, 5L, 2L)),
                steps.classes().get("players").p().subList(0, 1));
        WorldWire.Tick events = (WorldWire.Tick) d.decode(frames.get(3));
        List<@Nullable Object> alpha = d.rows("players").get(0L);
        assertEquals(400L, alpha.get(WorldWire.X), "a teleport is a place");
        assertEquals(3L, alpha.get(WorldWire.DMG));
        assertEquals(102L, alpha.get(WorldWire.DMG_TICK), "a hit's tick is the frame's");
        assertEquals("hello \"all\"", alpha.get(WorldWire.MSG));
        assertEquals(1L, alpha.get(WorldWire.SKULLED));
        assertEquals(90L, d.rows("npcs").get(1L).get(WorldWire.DMG_TICK), "an old hit's tick as it was");
        assertEquals("Woman", d.rows("npcs").get(1L).get(WorldWire.NAME));
        assertEquals(List.of(9L), events.classes().get("players").r());
        assertEquals(4, events.chat().size());
        assertEquals(
                new WorldWire.Chat(
                        "global", "Nobody", -1, null, "to everyone", 44, 1_764_000_000_000L, true, List.of()),
                events.chat().get(2));
        assertEquals(List.of(0L, 5L), events.chat().get(3).heard(), "whom a line was sent to");
        assertEquals("Alpha", events.chat().get(1).from(), "a speaker named by its row");
        assertEquals("Alias", events.chat().get(3).from(), "and one whose row bears another name, by the line");
        assertEquals(
                "psst", d.rows("players").get(5L).get(WorldWire.MSG), "a line over a head the chat does not carry");
        assertEquals(null, d.rows("ground").get(0L).get(WorldWire.FLAGS), "flags cleared");
        WorldWire.Tick renewed = (WorldWire.Tick) d.decode(frames.get(4));
        assertEquals("Charlie", renewed.classes().get("players").u().getFirst().get(WorldWire.NAME));
        assertEquals(List.of(0L), renewed.classes().get("players").r());
        assertEquals(List.of(5L, 14L, 20L), new ArrayList<>(new TreeMap<>(d.rows("players")).keySet()));
        assertEquals(638L, d.rows("players").get(14L).get(WorldWire.Z), "a step ranked among the rows before");
        assertEquals(160L, d.rows("npcs").get(6L).get(WorldWire.X));
        assertEquals(
                List.of(5L, 14L, 20L),
                java.util.Arrays.stream(d.keys("players").toArray()).boxed().toList());
        assertEquals(
                new WorldWire.Chat("public", "Delta", 14, null, "hi", 0, 0, false, List.of()),
                renewed.chat().getFirst());
        assertTrue(((WorldWire.Tick) d.decode(frames.get(5)))
                .classes().values().stream().allMatch(WorldWire.ClassDelta::empty));
        assertEquals(
                28,
                frames.get(5).length,
                "an empty tick: a head of three bytes, four counts of each class, no chat, no bubble, no projectile,"
                        + " no tick timed and no memory read");
    }

    @Test
    void aDeflatedFrameReadsAsTheFrame() {
        byte[] full = scenario().get(1);
        byte[] deflated = WorldWire.deflated(full);
        assertEquals(WorldWire.DEFLATED, deflated[0]);
        assertTrue(deflated.length < full.length, deflated.length + " of " + full.length);
        WorldWire.Decoder a = new WorldWire.Decoder();
        WorldWire.Decoder b = new WorldWire.Decoder();
        assertEquals(a.decode(full), b.decode(deflated));
        byte[] tiny = {WorldWire.TICK, 0, 0};
        assertArrayEquals(tiny, WorldWire.deflated(tiny), "a frame deflating to no fewer bytes goes as it is");
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(Arrays.copyOf(deflated, deflated.length - 2)));
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(new byte[] {3, 1, 2, 3}));
    }

    @Test
    void framesThatDoNotReadAreRefused() {
        WorldWire.Decoder d = new WorldWire.Decoder();
        byte[] full = scenario().get(1);
        assertThrows(WorldWire.Malformed.class, () -> d.decode(Arrays.copyOf(full, full.length - 1)));
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(new byte[] {7}));
        byte[] longer = Arrays.copyOf(full, full.length + 1);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(longer));
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(scenario().get(2)),
                "a patch of a row the reader has not");
    }

    @Test
    void randomWorldsReadBackAsTheyWereWritten() {
        Random rnd = new Random(7);
        for (int round = 0; round < 20; round++) {
            WorldWire.Decoder d = new WorldWire.Decoder();
            Map<String, Map<Long, List<@Nullable Object>>> world = new LinkedHashMap<>();
            for (String cls : WorldWire.MOBS) {
                world.put(cls, new TreeMap<>());
            }
            for (long tick = 1000; tick < 1200; tick++) {
                boolean full = tick == 1000 || rnd.nextInt(50) == 0;
                Map<String, WorldWire.Changes> c = new LinkedHashMap<>();
                for (String cls : WorldWire.MOBS) {
                    c.put(cls, new WorldWire.Changes(d.keys(cls)));
                }
                for (String cls : WorldWire.MOBS) {
                    Map<Long, List<@Nullable Object>> pool = world.get(cls);
                    for (int i = 0; i < 6; i++) {
                        long key = rnd.nextInt(40) * (cls.equals("ground") ? 1_000_003L : 1L);
                        List<@Nullable Object> was = pool.get(key);
                        int what = rnd.nextInt(10);
                        if (was != null && what == 0) {
                            pool.remove(key);
                        } else if (was == null || what == 1) {
                            pool.put(key, random(rnd, key, tick));
                        } else {
                            pool.put(key, change(rnd, was, tick));
                        }
                    }
                }
                Map<String, Map<Long, List<@Nullable Object>>> held = new LinkedHashMap<>();
                for (String cls : WorldWire.MOBS) {
                    held.put(cls, d.rows(cls));
                }
                for (String cls : WorldWire.MOBS) {
                    Map<Long, List<@Nullable Object>> pool = world.get(cls);
                    Map<Long, List<@Nullable Object>> before = held.get(cls);
                    WorldWire.Changes ch = c.get(cls);
                    for (Map.Entry<Long, List<@Nullable Object>> e : pool.entrySet()) {
                        List<@Nullable Object> was = full ? null : before.get(e.getKey());
                        if (was == null
                                || !was.get(WorldWire.ID).equals(e.getValue().get(WorldWire.ID))) {
                            ch.full(e.getKey(), e.getValue());
                        } else {
                            ch.patch(e.getKey(), was, e.getValue());
                        }
                    }
                    if (!full) {
                        for (long k : before.keySet()) {
                            if (!pool.containsKey(k)) {
                                ch.gone(k);
                            }
                        }
                    }
                }
                Map<Long, List<@Nullable Object>> players = world.get("players");
                List<WorldWire.Chat> chat = new ArrayList<>();
                for (Map.Entry<Long, List<@Nullable Object>> e : players.entrySet()) {
                    List<@Nullable Object> r = e.getValue();
                    if (rnd.nextInt(4) == 0 && r.get(WorldWire.MSG) instanceof String m) {
                        Object name = r.get(WorldWire.NAME);
                        chat.add(new WorldWire.Chat(
                                "public",
                                rnd.nextBoolean() && name instanceof String n ? n : "other",
                                e.getKey(),
                                null,
                                m,
                                0,
                                0,
                                false,
                                rnd.nextBoolean()
                                        ? List.of()
                                        : List.of(e.getKey(), e.getKey() + 1 + rnd.nextInt(300))));
                    }
                }
                if (rnd.nextInt(5) == 0) {
                    chat.add(new WorldWire.Chat("global", "Nobody", -1, null, "a line", 0, 0, false, List.of()));
                }
                byte[] frame = WorldWire.tick(tick, full, c, chat, players::get);
                WorldWire.Tick t = (WorldWire.Tick) d.decode(frame);
                for (String cls : WorldWire.MOBS) {
                    assertEquals(
                            world.get(cls), new TreeMap<>(d.rows(cls)), "round " + round + " tick " + tick + " " + cls);
                }
                assertEquals(chat, t.chat(), "round " + round + " tick " + tick);
            }
        }
    }

    private static List<@Nullable Object> random(Random rnd, long key, long tick) {
        List<@Nullable Object> r =
                row(key, (long) rnd.nextInt(3), (long) (10 + rnd.nextInt(980)), (long) (10 + rnd.nextInt(3900)));
        for (int c = WorldWire.NAME; c < WorldWire.WIDTH; c++) {
            r.set(c, value(rnd, c, tick));
        }
        return r;
    }

    private static List<@Nullable Object> change(Random rnd, List<@Nullable Object> was, long tick) {
        List<@Nullable Object> r = new ArrayList<>(was);
        if (rnd.nextBoolean()) {
            int d = rnd.nextInt(8);
            r.set(WorldWire.X, (Long) r.get(WorldWire.X) + WorldWire.DX[d]);
            r.set(WorldWire.Z, (Long) r.get(WorldWire.Z) + WorldWire.DZ[d]);
            r.set(WorldWire.DIR, rnd.nextInt(4) == 0 ? (long) rnd.nextInt(10) : (long) d);
        } else if (rnd.nextInt(5) == 0) {
            r.set(WorldWire.X, (long) (10 + rnd.nextInt(980)));
            r.set(WorldWire.Z, (long) (10 + rnd.nextInt(3900)));
        }
        for (int n = rnd.nextInt(3); n > 0; n--) {
            int c = WorldWire.NAME + rnd.nextInt(WorldWire.WIDTH - WorldWire.NAME);
            r.set(c, value(rnd, c, tick));
        }
        return r;
    }

    private static @Nullable Object value(Random rnd, int col, long tick) {
        if (rnd.nextInt(3) == 0) {
            return null;
        }
        return switch (col) {
            case WorldWire.NAME, WorldWire.MSG ->
                List.of("Man", "Ünïcode ✓", "", "a\nb").get(rnd.nextInt(4));
            case WorldWire.LOOK ->
                List.of("1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0", "|1,2,3,4", "x|y", "01,2|3")
                        .get(rnd.nextInt(4));
            case WorldWire.WORN ->
                List.of("3:1289:1", "0:1157:1,4:401:1,10:11:250").get(rnd.nextInt(2));
            case WorldWire.IN_COMBAT, WorldWire.SKULLED, WorldWire.NOTED -> 1L;
            case WorldWire.FLAGS -> (long) (1 + rnd.nextInt(7));
            case WorldWire.DMG_TICK, WorldWire.MSG_TICK, WorldWire.BUBBLE_TICK ->
                tick - rnd.nextInt(3) + (rnd.nextInt(9) == 0 ? 5 : 0);
            case WorldWire.DIR -> (long) rnd.nextInt(10);
            default -> (long) (rnd.nextInt(300) - (rnd.nextInt(10) == 0 ? 100 : 0));
        };
    }

    @Test
    void aLoneStepIsItsRankAndThreeBits() {
        List<@Nullable Object> was = row(3L, 11L, 100L, 100L, "Man", 0L, null, 7L);
        List<@Nullable Object> now = with(with(was, WorldWire.X, 101L), WorldWire.DIR, 2L);
        Map<String, WorldWire.Changes> c = new LinkedHashMap<>(changes());
        c.put("npcs", new WorldWire.Changes(WorldWire.Keys.of(List.of(3L))));
        c.get("npcs").patch(3, was, now);
        c.get("players").patch(4, was, was);
        byte[] frame = WorldWire.tick(5, false, c, null);
        assertEquals(
                30,
                frame.length,
                "a head of three bytes, the players' empty section, the NPCs' counts, its rank and direction, the"
                        + " rest, no bubble, no projectile, no tick timed, no memory read and the scenery's empty"
                        + " sections");
        WorldWire.Decoder d = new WorldWire.Decoder();
        Map<String, WorldWire.Changes> seed = changes();
        seed.get("npcs").full(3, was);
        d.decode(WorldWire.tick(4, true, seed, null));
        WorldWire.Tick t = (WorldWire.Tick) d.decode(frame);
        assertEquals(
                List.of(List.of(3L, 2L, 101L, 5L, 2L)), t.classes().get("npcs").p());
        assertTrue(t.classes().get("players").empty(), "a patch that changes nothing is not sent");
    }

    /** Many steps are a bit each of a bitmap over the rows held and three bits each of direction. */
    @Test
    void manyStepsAreABitmapAndThreeBitsEach() {
        Writer w = new Writer();
        Map<String, WorldWire.Changes> seed = w.changes();
        List<List<@Nullable Object>> rows = new ArrayList<>();
        for (long k = 0; k < 100; k++) {
            List<@Nullable Object> r = row(k * 7, 11L, 100L + k, 100L, "Man", 0L, null, 7L);
            rows.add(r);
            seed.get("npcs").full(k * 7, r);
        }
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(w.tick(4, true, seed));
        Map<String, WorldWire.Changes> c = w.changes();
        for (int k = 0; k < 100; k += 3) {
            List<@Nullable Object> r = rows.get(k);
            int dir = k % 8;
            c.get("npcs")
                    .patch(
                            k * 7L,
                            r,
                            with(
                                    with(
                                            with(r, WorldWire.X, (Long) r.get(WorldWire.X) + WorldWire.DX[dir]),
                                            WorldWire.Z,
                                            (Long) r.get(WorldWire.Z) + WorldWire.DZ[dir]),
                                    WorldWire.DIR,
                                    (long) dir));
        }
        byte[] frame = w.tick(5, false, c);
        d.decode(frame);
        assertEquals(
                1 + 1 + 1 + 13 + 13 + 1, d.sizes()[2], "counts, 34 steps as 13 bytes of bitmap and 13 of directions");
        for (int k = 0; k < 100; k += 3) {
            int dir = k % 8;
            assertEquals(
                    100L + k + WorldWire.DX[dir], d.rows("npcs").get(k * 7L).get(WorldWire.X));
            assertEquals((long) dir, d.rows("npcs").get(k * 7L).get(WorldWire.DIR));
        }
    }

    /** A row named twice in a section, or a rank past the rows held, does not read. */
    @Test
    void aRankTwiceOrPastTheRowsHeldIsRefused() {
        Writer w = new Writer();
        Map<String, WorldWire.Changes> seed = w.changes();
        List<@Nullable Object> r = row(3L, 11L, 100L, 100L, "Man", 0L, null, 7L);
        seed.get("npcs").full(3, r);
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(w.tick(4, true, seed));
        byte[] gonePatched = {
            WorldWire.TICK, 0, 5, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0x20, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        };
        assertThrows(WorldWire.Malformed.class, () -> d.decode(gonePatched), "gone and patched");
        byte[] past = {
            WorldWire.TICK, 0, 5, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0x20, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        };
        assertThrows(WorldWire.Malformed.class, () -> d.decode(past), "rank 1 of one row");
        byte[] nowhere = {
            WorldWire.TICK, 0, 5, 0, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        };
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(nowhere),
                "a full record without a place");
    }

    /** A chat line's head holds six bits; one past them does not read. */
    @Test
    void aChatHeadPastItsBitsIsRefused() {
        byte[] frame = {WorldWire.TICK, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0x40};
        WorldWire.Malformed e = assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(frame));
        assertEquals("no such chat head: 64", e.getMessage());
    }

    /** A tick frame's teleport bubbles follow its chat: written and read back, in the JSON delta too. */
    @Test
    void aTickFramesTeleportBubblesFollowItsChat() {
        List<WorldWire.Bubble> bubbles = List.of(
                new WorldWire.Bubble(200, 650, 0, 0, 200, 650), new WorldWire.Bubble(300, 944 + 650, 1, 6, 301, 1590));
        byte[] frame = WorldWire.tick(7, false, Map.of(), null, null, bubbles);
        WorldWire.Tick t = (WorldWire.Tick) new WorldWire.Decoder().decode(frame);
        assertEquals(bubbles, t.bubbles());
        assertEquals(
                List.of(List.of(200L, 650L, 0L, 0L, 200L, 650L), List.of(300L, 1594L, 1L, 6L, 301L, 1590L)),
                WorldWire.json(t).get("bubbles"));
        byte[] none = WorldWire.tick(7, false, Map.of(), null);
        assertEquals(
                0,
                none[none.length - 12],
                "none: a count of 0, before the projectiles', the ticks', the memory's and the scenery's");
        assertNull(WorldWire.json((WorldWire.Tick) new WorldWire.Decoder().decode(none))
                .get("bubbles"));
        byte[] cut = Arrays.copyOf(frame, frame.length - 1);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(cut), "a bubble cut short");
    }

    /**
     * A tick frame's projectiles follow its bubbles: a player's at an NPC and an NPC's at a player, written and read
     * back, in the JSON delta too.
     */
    @Test
    void aTickFramesProjectilesFollowItsBubbles() {
        List<WorldWire.Projectile> shots = List.of(
                new WorldWire.Projectile(false, 3, true, 400, 2), new WorldWire.Projectile(true, 400, false, 3, 1));
        byte[] frame = WorldWire.tick(7, false, Map.of(), null, null, List.of(), shots, List.of(), List.of());
        WorldWire.Tick t = (WorldWire.Tick) new WorldWire.Decoder().decode(frame);
        assertEquals(shots, t.projectiles());
        assertEquals(
                List.of(List.of("players", 3L, "npcs", 400L, 2L), List.of("npcs", 400L, "players", 3L, 1L)),
                WorldWire.json(t).get("projectiles"));
        assertNull(WorldWire.json(
                        (WorldWire.Tick) new WorldWire.Decoder().decode(WorldWire.tick(7, false, Map.of(), null)))
                .get("projectiles"));
        byte[] cut = Arrays.copyOf(frame, frame.length - 6);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(cut), "a projectile cut short");
    }

    /**
     * A line marked distant, or followed by the players it was sent to, reads as written; a line that names no one was
     * sent to no player.
     */
    @Test
    void aLineSaysWhetherItIsDistantAndWhomItWasSentTo() {
        Writer w = new Writer();
        Map<String, WorldWire.Changes> first = w.changes();
        first.get("players").full(1, row(1L, 0L, 120L, 650L, "Alpha"));
        byte[] seed = w.tick(1, true, first);
        List<WorldWire.Chat> lines = List.of(
                new WorldWire.Chat("public", "Alpha", 1, null, "near", 7, 1_764_000_000_000L, false, List.of()),
                new WorldWire.Chat(
                        "global", "Bravo", -1, null, "far", 8, 1_764_000_000_000L, true, List.of(1L, 9L, 300L)));
        byte[] chat = w.tick(2, false, w.changes(), lines, null);
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(WorldWire.hello(1, "r", "w", 1));
        d.decode(seed);
        assertEquals(lines, ((WorldWire.Tick) d.decode(chat)).chat());
    }

    /**
     * A tick frame's live ticks timed and memory read follow its bubbles: written and read back, each tick as the
     * frame's less it, the unknowns as -1, in the JSON delta too; the hello names the game tick, 0 for unknown.
     */
    @Test
    void aTickFramesTimesFollowItsBubbles() {
        List<WorldWire.TickTime> ticks = List.of(
                new WorldWire.TickTime(98, 4_321, 12, 1_464, 6), new WorldWire.TickTime(99, 650_123, 0, -1, -1));
        List<WorldWire.Memory> memory = List.of(new WorldWire.Memory(98, 307_200, 524_288, 3, 4, -1));
        byte[] frame = WorldWire.tick(100, false, Map.of(), null, null, List.of(), ticks, memory);
        WorldWire.Tick t = (WorldWire.Tick) new WorldWire.Decoder().decode(frame);
        assertEquals(ticks, t.ticks());
        assertEquals(memory, t.memory());
        assertEquals(
                List.of(Arrays.asList(98L, 4321L, 12L, 1464L, 6L), Arrays.asList(99L, 650123L, 0L, null, null)),
                WorldWire.json(t).get("ticks"));
        assertEquals(
                List.of(Arrays.asList(98L, 307200L, 524288L, 3L, 4L, null)),
                WorldWire.json(t).get("memory"));
        assertThrows(
                IllegalArgumentException.class,
                () -> WorldWire.tick(97, false, Map.of(), null, null, List.of(), ticks, List.of()),
                "a tick after its frame's");

        WorldWire.Hello h = (WorldWire.Hello) new WorldWire.Decoder().decode(WorldWire.hello(1, "r", "w", 1, 430));
        assertEquals(430, h.tickMs());
        WorldWire.Hello unknown = (WorldWire.Hello) new WorldWire.Decoder().decode(WorldWire.hello(1, "r", "w", 1));
        assertEquals(0, unknown.tickMs());
        byte[] cut = Arrays.copyOf(frame, frame.length - 1);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(cut), "a record cut short");
    }

    @Test
    void aDetailsFrameReadsAsWritten() {
        List<WorldWire.PlayerDetails> players = List.of(
                new WorldWire.PlayerDetails(
                        3,
                        "Bob",
                        List.of(new WorldWire.Held(10, 2_000_000_000L, 0), new WorldWire.Held(1277, 1, 2)),
                        List.of(new WorldWire.Held(546, 300, 0), new WorldWire.Held(10, 5, 0))),
                new WorldWire.PlayerDetails(1900, "", List.of(), List.of()),
                new WorldWire.PlayerDetails(7, null, List.of(), List.of()));
        byte[] frame = WorldWire.details(4711, players);
        assertEquals(WorldWire.DETAILS, frame[0]);
        WorldWire.Details d = (WorldWire.Details) new WorldWire.Decoder().decode(frame);
        assertEquals(new WorldWire.Details(4711, players), d);
        assertTrue(d.players().get(2).gone());
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(Arrays.copyOf(frame, frame.length - 1)),
                "a record cut short");
        byte[] more = Arrays.copyOf(frame, frame.length + 1);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(more), "a byte after it");
    }

    /** A details record says which of its lists follow; one left out reads as null. */
    @Test
    void aDetailsRecordLeavesListsOut() {
        List<WorldWire.Held> inv = List.of(new WorldWire.Held(10, 25, 0));
        List<WorldWire.Held> bank = List.of(new WorldWire.Held(546, 300, 0));
        List<WorldWire.PlayerDetails> players = List.of(
                new WorldWire.PlayerDetails(3, "Bob", inv, null),
                new WorldWire.PlayerDetails(4, "Ann", null, bank),
                new WorldWire.PlayerDetails(5, "Cy", inv, bank),
                new WorldWire.PlayerDetails(7, null, List.of(), List.of()));
        WorldWire.Decoder reader = new WorldWire.Decoder();
        reader.decode(WorldWire.hello(1, "authentic", "1", 1, 640));
        assertEquals(new WorldWire.Details(4711, players), reader.decode(WorldWire.details(4711, players)));
    }

    /**
     * A record may leave every part out; bits past {@link WorldWire#DETAILS_ALL}, or naming a part the frame stops
     * before, are malformed.
     */
    @Test
    void aDetailsRecordsBitsAreBounded() {
        WorldWire.PlayerDetails neither = new WorldWire.PlayerDetails(9, "Di", null, null);
        byte[] none = WorldWire.details(4711, List.of(neither));
        assertEquals(
                new WorldWire.Details(4711, List.of(neither)), new WorldWire.Decoder().decode(none), "no part follows");
        assertEquals(0, none[none.length - 1], "the record ends with its bits");
        for (int bits : new int[] {WorldWire.DETAILS_SKILLS, WorldWire.DETAILS_EQUIPMENT, WorldWire.DETAILS_ALL}) {
            byte[] bad = none.clone();
            bad[bad.length - 1] = (byte) bits;
            assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(bad), "bits " + bits);
        }
        byte[] past = Arrays.copyOf(none, none.length + 1);
        past[none.length - 1] = (byte) 0x80;
        past[none.length] = 1;
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(past), "bits 128");
        byte[] withInventory = WorldWire.details(
                4711, List.of(new WorldWire.PlayerDetails(9, "Di", List.of(new WorldWire.Held(10, 25, 0)), null)));
        byte[] cut = Arrays.copyOf(withInventory, none.length);
        assertEquals(WorldWire.DETAILS_INVENTORY, cut[cut.length - 1]);
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(cut),
                "the inventory named and not there");
    }

    /** A record's skills, quests, cache of every kind, fatigue and equipment read as written, each part on its own too. */
    @Test
    void aDetailsRecordsOtherPartsReadAsWritten() {
        Map<String, Object> cache = new LinkedHashMap<>();
        cache.put("a_long", Long.MIN_VALUE);
        cache.put("b_int", -7);
        cache.put("c_bool", true);
        cache.put("d_off", false);
        cache.put("e_str", "näme");
        cache.put("f_max", Long.MAX_VALUE);
        WorldWire.PlayerDetails all = new WorldWire.PlayerDetails(
                3,
                "Bob",
                List.of(new WorldWire.Held(10, 25, 0)),
                List.of(),
                List.of(new WorldWire.Skill(1, 99, 52_000_000), new WorldWire.Skill(10, 10, 4_600)),
                List.of(new WorldWire.QuestStage(0, -1), new WorldWire.QuestStage(17, 3)),
                cache,
                150_000L,
                List.of(new WorldWire.Worn(0, 1277, 1, 0), new WorldWire.Worn(12, 11, 500, 0)));
        List<WorldWire.PlayerDetails> players = List.of(
                all,
                new WorldWire.PlayerDetails(4, "Ann", null, null, List.of(), null, null, null, null),
                new WorldWire.PlayerDetails(5, "Cy", null, null, null, List.of(), null, null, null),
                new WorldWire.PlayerDetails(6, "Di", null, null, null, null, Map.of(), null, null),
                new WorldWire.PlayerDetails(7, "Ed", null, null, null, null, null, 0L, null),
                new WorldWire.PlayerDetails(8, "Fy", null, null, null, null, null, null, List.of()),
                new WorldWire.PlayerDetails(9, null, List.of(), List.of()));
        assertEquals(WorldWire.DETAILS_ALL, all.parts());
        WorldWire.Details d = (WorldWire.Details) new WorldWire.Decoder().decode(WorldWire.details(4711, players));
        assertEquals(new WorldWire.Details(4711, players), d);
        assertEquals(
                List.copyOf(cache.keySet()),
                List.copyOf(d.players().get(0).cache().keySet()),
                "the cache in its order");
        assertEquals(Integer.class, d.players().get(0).cache().get("b_int").getClass());
        assertEquals(Long.class, d.players().get(0).cache().get("a_long").getClass());
        assertNull(d.players().get(6).skills(), "a gone record's other parts");
        assertThrows(
                IllegalArgumentException.class,
                () -> WorldWire.details(
                        1,
                        List.of(new WorldWire.PlayerDetails(
                                3, "Bob", null, null, null, null, Map.of("k", 1.5), null, null))),
                "a cache value of no kind");
    }

    /** A cache value of no kind, or an int past an int's range, is malformed. */
    @Test
    void aDetailsCacheValueIsOfItsKind() {
        byte[] frame = WorldWire.details(
                1,
                List.of(new WorldWire.PlayerDetails(3, "Bob", null, null, null, null, Map.of("k", true), null, null)));
        assertEquals(1, frame[frame.length - 1], "a true boolean ends it");
        assertEquals(2, frame[frame.length - 2], "of the boolean kind");
        byte[] kind = frame.clone();
        kind[kind.length - 2] = 4;
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(kind), "kind 4");
        byte[] bool = frame.clone();
        bool[bool.length - 1] = 2;
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(bool), "a boolean of 2");
        byte[] wide = WorldWire.details(
                1,
                List.of(new WorldWire.PlayerDetails(
                        3, "Bob", null, null, null, null, Map.of("k", (long) Integer.MAX_VALUE + 1), null, null)));
        assertEquals(3, wide[wide.length - 9], "of the long kind");
        byte[] zigzag = {(byte) 0x81, (byte) 0x80, (byte) 0x80, (byte) 0x80, 0x10};
        byte[] asInt = Arrays.copyOf(wide, wide.length - 8 + zigzag.length);
        asInt[wide.length - 9] = 0;
        System.arraycopy(zigzag, 0, asInt, wide.length - 8, zigzag.length);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(asInt), "an int past 2^31");
    }
}
