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
     * A hello of a format the reader does not know stops it, however the rest of the frame reads: kind and format lead
     * a hello in every format. A hello never goes deflated.
     */
    @Test
    void aHelloOfAnotherFormatStopsTheReader() {
        byte[] hello = WorldWire.hello(1, "authentic", "World 1", 1);
        assertEquals(WorldWire.HELLO, hello[0]);
        assertEquals(WorldWire.WORLD_FORMAT, hello[1]);
        byte[] next = hello.clone();
        next[1] = (byte) (WorldWire.DETAILS_FORMAT + 1);
        WorldWire.UnknownFormat e =
                assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(next));
        assertEquals(WorldWire.DETAILS_FORMAT + 1, e.format());
        byte[] other = {WorldWire.HELLO, (byte) 0x80, 0x01, 9, 9, 9};
        assertEquals(
                128,
                assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(other))
                        .format());
        assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(WorldWire.deflated(next)));
        byte[] older = formerHello(WorldWire.OLDEST_FORMAT);
        WorldWire.Decoder d = new WorldWire.Decoder();
        assertEquals(WorldWire.OLDEST_FORMAT, ((WorldWire.Hello) d.decode(older)).format(), "a feed may be older");
        assertEquals(WorldWire.OLDEST_FORMAT, d.format());
        byte[] none = {WorldWire.HELLO, 0, 1, 0, 0, 1};
        assertThrows(WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(none));
    }

    /**
     * A feed of the format before, which a map service still reads: its keys gone and patched as gaps of keys, no
     * steps, its chat lines whole. The frames are format 1's of {@code theScenarioIsTheGoldenOne}, as written then.
     */
    @Test
    void framesOfTheFormatBeforeReadAsTheyDid() throws IOException {
        JsonNode old;
        try (java.io.InputStream in = WorldWireTest.class.getResourceAsStream("worldWire.format1.json")) {
            old = MAPPER.readTree(java.util.Objects.requireNonNull(in).readAllBytes());
        }
        WorldWire.Decoder d = new WorldWire.Decoder();
        for (JsonNode f : old.get("frames")) {
            WorldWire.Frame read = d.decode(HexFormat.of().parseHex(f.get("hex").asString()));
            if (read instanceof WorldWire.Tick t) {
                assertEquals(f.get("json"), MAPPER.readTree(MAPPER.writeValueAsString(WorldWire.json(t))));
                assertEquals(f.get("chat").size(), t.chat().size());
                for (int i = 0; i < t.chat().size(); i++) {
                    JsonNode c = f.get("chat").get(i);
                    assertEquals(c.get("from").asString(), t.chat().get(i).from());
                    assertEquals(c.get("text").asString(), t.chat().get(i).text());
                }
            } else {
                assertEquals(1, ((WorldWire.Hello) read).format());
            }
            assertEquals(f.get("rows"), MAPPER.readTree(MAPPER.writeValueAsString(rows(d))));
        }
    }

    @Test
    void theScenarioReadsBack() {
        WorldWire.Decoder d = new WorldWire.Decoder();
        List<byte[]> frames = scenario();
        WorldWire.Hello h = (WorldWire.Hello) d.decode(frames.get(0));
        assertEquals(new WorldWire.Hello(WorldWire.WORLD_FORMAT, 1, "authentic", "World 1", 1), h);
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
                19,
                frames.get(5).length,
                "an empty tick: a head of three bytes, four counts of each class, no chat, no bubble, no tick timed"
                        + " and no memory read");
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
                21,
                frame.length,
                "a head of three bytes, the players' empty section, the NPCs' counts, its rank and direction, the"
                        + " rest, no bubble, no tick timed and no memory read");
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
        byte[] gonePatched = {WorldWire.TICK, 0, 5, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0x20, 2, 0, 0, 0, 0, 0};
        assertThrows(WorldWire.Malformed.class, () -> d.decode(gonePatched), "gone and patched");
        byte[] past = {WorldWire.TICK, 0, 5, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0x20, 2, 0, 0, 0, 0, 0};
        assertThrows(WorldWire.Malformed.class, () -> d.decode(past), "rank 1 of one row");
        byte[] nowhere = {WorldWire.TICK, 0, 5, 0, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0};
        assertThrows(
                WorldWire.Malformed.class,
                () -> new WorldWire.Decoder().decode(nowhere),
                "a full record without a place");
    }

    /**
     * A tick frame's teleport bubbles follow its chat, from format 4: written and read back, in the JSON delta too; a
     * reader of format 3 reads a frame without them and refuses one with them.
     */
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
        assertEquals(0, none[none.length - 3], "none: a count of 0, before the ticks' and the memory's");
        assertNull(WorldWire.json((WorldWire.Tick) new WorldWire.Decoder().decode(none))
                .get("bubbles"));

        WorldWire.Decoder former = new WorldWire.Decoder();
        former.decode(formerHello(3));
        assertEquals(3, former.format());
        WorldWire.Tick old = (WorldWire.Tick) former.decode(Arrays.copyOf(none, none.length - 3));
        assertEquals(List.of(), old.bubbles(), "a frame of format 3 has none");
        assertThrows(WorldWire.Malformed.class, () -> former.decode(frame), "and reads no bubble list");
        byte[] cut = Arrays.copyOf(frame, frame.length - 1);
        assertThrows(WorldWire.Malformed.class, () -> new WorldWire.Decoder().decode(cut), "a bubble cut short");
    }

    /**
     * A line marked distant, or followed by the players it was sent to, is format 6's: its reader is told so, a reader of
     * format 5 refuses the frame. A reader of format 6 is told whom each line went to, none for a line that names no one.
     */
    @Test
    void aDistantLineIsMarkedFromFormatSix() {
        Writer w = new Writer();
        Map<String, WorldWire.Changes> first = w.changes();
        first.get("players").full(1, row(1L, 0L, 120L, 650L, "Alpha"));
        byte[] seed = w.tick(1, true, first);
        List<WorldWire.Chat> lines = List.of(
                new WorldWire.Chat("public", "Alpha", 1, null, "near", 7, 1_764_000_000_000L, false, List.of()),
                new WorldWire.Chat(
                        "global", "Bravo", -1, null, "far", 8, 1_764_000_000_000L, true, List.of(1L, 9L, 300L)));
        byte[] chat = w.tick(2, false, w.changes(), lines, null);
        WorldWire.Decoder now = new WorldWire.Decoder();
        now.decode(WorldWire.hello(1, "r", "w", 1));
        now.decode(seed);
        assertEquals(lines, ((WorldWire.Tick) now.decode(chat)).chat());
        byte[] five = WorldWire.hello(1, "r", "w", 1);
        five[1] = 5;
        WorldWire.Decoder before = new WorldWire.Decoder();
        before.decode(five);
        before.decode(seed);
        assertThrows(WorldWire.Malformed.class, () -> before.decode(chat));
    }

    /** A hello of format {@code format}, before 5: without the game tick's ms. */
    private static byte[] formerHello(int format) {
        byte[] hello = WorldWire.hello(1, "r", "w", 1);
        hello[1] = (byte) format;
        return Arrays.copyOf(hello, hello.length - 1);
    }

    /**
     * A tick frame's live ticks timed and memory read follow its bubbles, from format 5: written and read back, each
     * tick as the frame's less it, the unknowns as -1, in the JSON delta too; the hello names the game tick. A reader of
     * format 4 reads a frame without them and refuses one with them.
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
        WorldWire.Decoder former = new WorldWire.Decoder();
        WorldWire.Hello old = (WorldWire.Hello) former.decode(formerHello(4));
        assertEquals(0, old.tickMs(), "a hello of format 4 does not say");
        byte[] none = WorldWire.tick(7, false, Map.of(), null);
        WorldWire.Tick bare = (WorldWire.Tick) former.decode(Arrays.copyOf(none, none.length - 2));
        assertEquals(List.of(), bare.ticks(), "a frame of format 4 has none");
        assertThrows(WorldWire.Malformed.class, () -> former.decode(frame), "and reads no list of them");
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

    /** After a hello of format 8, a details record says which of its lists follow; one left out reads as null. */
    @Test
    void aDetailsFrameOfFormat8LeavesListsOut() {
        List<WorldWire.Held> inv = List.of(new WorldWire.Held(10, 25, 0));
        List<WorldWire.Held> bank = List.of(new WorldWire.Held(546, 300, 0));
        List<WorldWire.PlayerDetails> players = List.of(
                new WorldWire.PlayerDetails(3, "Bob", inv, null),
                new WorldWire.PlayerDetails(4, "Ann", null, bank),
                new WorldWire.PlayerDetails(5, "Cy", inv, bank),
                new WorldWire.PlayerDetails(7, null, List.of(), List.of()));
        WorldWire.Decoder reader = new WorldWire.Decoder();
        reader.decode(WorldWire.hello(new WorldWire.Hello(WorldWire.DETAILS_FORMAT, 1, "authentic", "1", 1, 640)));
        byte[] frame = WorldWire.details(4711, players, WorldWire.DETAILS_FORMAT);
        assertEquals(new WorldWire.Details(4711, players), reader.decode(frame));
        assertThrows(IllegalArgumentException.class, () -> WorldWire.details(4711, players), "no list left out before format 8");
        WorldWire.Decoder seven = new WorldWire.Decoder();
        seven.decode(WorldWire.hello(new WorldWire.Hello(WorldWire.FORMAT, 1, "authentic", "1", 1, 640)));
        byte[] whole = WorldWire.details(4711, List.of(players.get(2)));
        assertEquals(new WorldWire.Details(4711, List.of(players.get(2))), seven.decode(whole), "format 7 carries both");
    }
}
