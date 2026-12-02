package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The frames of fastrsc's world feed as its {@code WorldFeedGoldenTest} pins them ({@code feed-golden.ndjson} and
 * {@code feed-golden.hex}, the same files): a world rebuilt from them, the same from either, what a staff viewer and an
 * anonymous one are sent, and the frames refused. What this reader holds after each binary frame is pinned in
 * rsc-map-renderer's {@code live-map-web/src/feedWire.golden.json}, which the page's decoder reads in its own test.
 */
class GoldenFramesTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    /** The page decoder's golden file in the rsc-map-renderer checkout, which the test task names. */
    static final java.nio.file.Path PAGE_GOLDEN = java.nio.file.Path.of(System.getProperty(
            "fastrsc.web.feedWireGolden", "(the test task's fastrsc.web.feedWireGolden)"));

    static List<String> golden() throws IOException {
        try (InputStream in = GoldenFramesTest.class.getResourceAsStream("feed-golden.ndjson")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8).lines().toList();
        }
    }

    /** fastrsc's binary golden frames ({@code feed-golden.hex}, its {@code golden.hex}): a frame a line, after its length. */
    static List<byte[]> goldenBinary() throws IOException {
        try (InputStream in = GoldenFramesTest.class.getResourceAsStream("feed-golden.hex")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8)
                    .lines()
                    .map(java.util.HexFormat.of()::parseHex)
                    .toList();
        }
    }

    /** A feed of the format before, as a world not yet upgraded sends it: its frames as {@link #goldenBinary}'s. */
    static List<byte[]> formerBinary() throws IOException {
        try (InputStream in = GoldenFramesTest.class.getResourceAsStream("feed-golden-format1.hex")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8)
                    .lines()
                    .map(java.util.HexFormat.of()::parseHex)
                    .toList();
        }
    }

    /** A framed binary frame read as the feed client reads it: its length, then the frame. */
    static WorldWire.Frame decode(WorldWire.Decoder d, byte[] framed) {
        int len = 0;
        int at = 0;
        for (int shift = 0; ; shift += 7) {
            int c = framed[at++] & 0xFF;
            len |= (c & 0x7F) << shift;
            if ((c & 0x80) == 0) {
                break;
            }
        }
        assertEquals(framed.length - at, len, "a frame's length");
        return d.decode(framed, at, len);
    }

    @Test
    void theBinaryFramesLeaveTheWorldTheJsonOnesDo() throws IOException {
        FeedWorld json = new FeedWorld(1);
        FeedWorld binary = new FeedWorld(1);
        WorldWire.Decoder d = new WorldWire.Decoder();
        List<String> lines = golden();
        List<byte[]> frames = goldenBinary();
        assertEquals(lines.size(), frames.size(), "a binary frame for each JSON one");
        for (int i = 0; i < lines.size(); i++) {
            FeedWorld.Change a = apply(json, lines.get(i));
            FeedWorld.Change b = binary.apply(decode(d, frames.get(i)), 1_000);
            assertEquals(a.keys(), b.keys(), "frame " + i);
            assertEquals(a.renewed(), b.renewed(), "frame " + i);
            assertEquals(
                    a.chat().stream().map(ChatLine::text).toList(),
                    b.chat().stream().map(ChatLine::text).toList());
            assertEquals(a.bubbles(), b.bubbles(), "frame " + i);
            assertEquals(a.ticks(), b.ticks(), "frame " + i);
            assertEquals(a.memory(), b.memory(), "frame " + i);
            for (String cls : FeedWorld.CLASSES) {
                assertEquals(json.keys(cls), binary.keys(cls), "frame " + i + " " + cls);
                for (long k : json.keys(cls)) {
                    assertEquals(cut(json.row(cls, k)), cut(binary.row(cls, k)), "frame " + i + " " + cls + " " + k);
                }
            }
        }
        assertEquals(json.chat(), binary.chat());
        assertEquals("1", binary.name());
        assertEquals(117, binary.tick());
        byte[] other = WorldWire.hello(1, "authentic", "1", 1);
        other[1] = WorldWire.DETAILS_FORMAT + 1;
        assertThrows(
                WorldWire.UnknownFormat.class, () -> new WorldWire.Decoder().decode(other), "a feed of another format");
        assertThrows(
                FeedWorld.UnknownFormat.class,
                () -> new FeedWorld(1).apply(new WorldWire.Hello(WorldWire.DETAILS_FORMAT + 1, 1, "authentic", "1", 1), 0),
                "a hello of another format");
    }

    /**
     * fastrsc's binary frames, each without its length, with the rows this reader holds after it (per class, by
     * ascending key, trailing nulls cut) and its chat: the page's decoder must hold the same.
     */
    @Test
    void theFeedsFramesLeaveThePageWhatTheyLeaveThisReader() throws IOException {
        WorldWire.Decoder d = new WorldWire.Decoder();
        List<Object> out = new ArrayList<>();
        List<String> classes = FeedWorld.CLASSES;
        for (byte[] framed : goldenBinary()) {
            WorldWire.Frame f = decode(d, framed);
            if (f instanceof WorldWire.Hello h) {
                // The classes the frames of its format carry, as the page holds them.
                classes = h.sections();
            }
            int at = 1;
            while ((framed[at - 1] & 0x80) != 0) {
                at++;
            }
            Map<String, Object> entry = new java.util.LinkedHashMap<>();
            entry.put("hex", java.util.HexFormat.of().formatHex(framed, at, framed.length));
            if (f instanceof WorldWire.Tick t) {
                Map<String, Object> rows = new java.util.LinkedHashMap<>();
                for (String cls : classes) {
                    List<Object> r = new ArrayList<>();
                    for (List<@org.jspecify.annotations.Nullable Object> row :
                            new java.util.TreeMap<>(d.rows(cls)).values()) {
                        r.add(cut(row));
                    }
                    rows.put(cls, r);
                }
                entry.put("rows", rows);
                entry.put("chat", t.chat());
                if (!t.bubbles().isEmpty()) {
                    entry.put("bubbles", t.bubbles());
                }
                if (!t.ticks().isEmpty()) {
                    entry.put("ticks", t.ticks());
                }
                if (!t.memory().isEmpty()) {
                    entry.put("memory", t.memory());
                }
            }
            out.add(entry);
        }
        String actual = MAPPER.writerWithDefaultPrettyPrinter().writeValueAsString(Map.of("frames", out)) + "\n";
        String expected = java.nio.file.Files.exists(PAGE_GOLDEN) ? java.nio.file.Files.readString(PAGE_GOLDEN) : "";
        JsonNode golden = expected.isBlank() ? MAPPER.nullNode() : MAPPER.readTree(expected);
        if (!golden.equals(MAPPER.readTree(actual))) {
            java.nio.file.Path wrote = java.nio.file.Path.of("build", "test-results", "feedWire.golden.json");
            java.nio.file.Files.createDirectories(wrote.getParent());
            java.nio.file.Files.writeString(wrote, actual);
            assertEquals(
                    expected, actual, "the rows are " + PAGE_GOLDEN + "'s; " + wrote + " has what this reader held");
        }
    }

    /**
     * A world feed of the format before leaves the world its JSON frames do, so the map service can be upgraded before
     * the worlds.
     */
    @Test
    void aFeedOfTheFormatBeforeLeavesTheWorldItsJsonDoes() throws IOException {
        List<String> lines;
        try (InputStream in = GoldenFramesTest.class.getResourceAsStream("feed-golden-format1.ndjson")) {
            lines = new String(in.readAllBytes(), StandardCharsets.UTF_8)
                    .lines()
                    .toList();
        }
        List<byte[]> frames = formerBinary();
        FeedWorld json = new FeedWorld(1);
        FeedWorld binary = new FeedWorld(1);
        WorldWire.Decoder d = new WorldWire.Decoder();
        for (int i = 0; i < lines.size(); i++) {
            assertEquals(
                    apply(json, lines.get(i)).keys(),
                    binary.apply(decode(d, frames.get(i)), 1_000).keys());
        }
        assertEquals(WorldWire.OLDEST_FORMAT, d.format());
        for (String cls : FeedWorld.CLASSES) {
            assertEquals(json.keys(cls), binary.keys(cls));
            for (long k : json.keys(cls)) {
                assertEquals(cut(json.row(cls, k)), cut(binary.row(cls, k)), cls + " " + k);
            }
        }
        assertEquals(
                json.chat().stream().map(ChatLine::text).toList(),
                binary.chat().stream().map(ChatLine::text).toList());
    }

    private static List<Object> cut(List<@org.jspecify.annotations.Nullable Object> row) {
        int last = row.size() - 1;
        while (last > 0 && row.get(last) == null) {
            last--;
        }
        return new ArrayList<>(row.subList(0, last + 1));
    }

    private static FeedWorld.Change apply(FeedWorld w, String line) {
        return w.apply(MAPPER.readTree(line), 1_000);
    }

    @Test
    void theWorldIsWhatTheFramesLeft() throws IOException {
        FeedWorld w = new FeedWorld(1);
        List<String> lines = golden();
        assertEquals(Map.of(), apply(w, lines.getFirst()).keys(), "the hello changes no row");
        assertEquals("1", w.name());
        FeedWorld.Change full = apply(w, lines.get(1));
        assertEquals(
                Map.of(
                        "players",
                        java.util.Set.of(0L, 1L, 2L, 3L, 4L),
                        "npcs",
                        java.util.Set.of(0L, 1L),
                        "ground",
                        java.util.Set.of(0L)),
                full.keys());
        for (String line : lines.subList(2, lines.size())) {
            apply(w, line);
        }
        assertTrue(w.live());
        assertEquals(117, w.tick());
        assertEquals(640, w.tickMs());
        assertEquals(
                List.of(
                        new WorldWire.TickTime(113, 4_321, 12, 1_464, 6),
                        new WorldWire.TickTime(114, 650_123, 0, -1, 6),
                        new WorldWire.TickTime(115, 2_000, 0, 0, 7),
                        new WorldWire.TickTime(116, 3_000, 1, 2, 7)),
                w.ticksKept());
        assertEquals(
                List.of(
                        new WorldWire.Memory(114, 307_200, 524_288, 0, 0, -1),
                        new WorldWire.Memory(116, 286_720, 524_288, 3, 4, 1)),
                w.memoryKept());
        assertEquals(List.of(0L, 2L, 3L, 4L, 1L), w.keys("players"));
        assertEquals(List.of(1L), w.keys("npcs"));
        assertEquals(List.of(0L, 2L), w.keys("ground"));
        assertEquals(FeedWorld.PUBLIC_ITEM, w.row("ground", 0).get(18), "the spawn is public");
        assertEquals(FeedWorld.PUBLIC_ITEM, w.row("ground", 2).get(18), "Alpha's drop, public once its time ran out");
        assertEquals(
                List.of(0L, 0L, 128L, 656L, "Alpha", 4L), w.row("players", 0).subList(0, 6), "Alpha teleported last");
        assertEquals(1L, w.row("players", 2).get(18), "Wilder is flagged in the wilderness");
        assertEquals(2L, w.row("players", 3).get(18), "Hider opted out");
        assertEquals(4L, w.row("players", 4).get(18), "Staff is invisible staff");
        assertEquals(3L, w.row("players", 4).get(19), "of group 3");
        List<String> chat = new ArrayList<>();
        for (ChatLine l : w.chat()) {
            chat.add(l.kind() + " " + l.from() + "#" + l.fromIndex() + " " + l.to() + " " + l.text());
        }
        assertEquals(
                List.of(
                        "public Alpha#0 null Hi all",
                        "private Alpha#0 Charlie psst",
                        "global Alpha#0 null to everyone",
                        "clan Alpha#0 Clan clan \"line\""),
                chat);
        assertEquals(112, w.chat().getFirst().tick());
        assertEquals("Hi all", w.row("players", 0).get(14), "the public line, over Alpha's head too");

        FeedWorld.Change lost = w.lost();
        assertEquals(java.util.Set.of(0L, 1L, 2L, 3L, 4L), lost.keys().get("players"));
        assertEquals(0, w.count("players"));
        assertTrue(!w.live() && w.name() == null);
        assertThrows(FeedWorld.BadFrame.class, () -> apply(w, lines.get(2)), "a delta without its full snapshot");
    }

    @Test
    void aStaffViewerIsSentEverythingAndAnAnonymousOneNothing() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w, new FeedWorld(2)), ViewScope.NOTHING, MAPPER);
        Viewer staff = new Viewer(true);
        Viewer anon = new Viewer(false);
        hub.join(staff.client, "token", WorldHub.FIRST);
        WorldHub.Watcher anonWatcher = hub.join(anon.client, null, WorldHub.FIRST);
        assertEquals(0, staff.next("snapshot").size());
        assertEquals(2, staff.next("worlds").size());
        assertEquals(0, anon.next("worlds").size(), "an anonymous viewer is not told the worlds");
        assertFalse(hub.watch(anonWatcher, 1), "nor answered for one");
        assertTrue(staff.next("world").get("full").asBoolean());
        assertEquals(0, staff.next("chat-history").get("lines").size());

        for (String line : golden()) {
            hub.publish(w, apply(w, line));
        }
        Map<Long, List<Object>> players = new HashMap<>();
        rebuild(staff, players, golden().size() - 5);
        Map<Long, List<Object>> expected = new HashMap<>();
        for (long k : w.keys("players")) {
            expected.put(k, new ArrayList<>(w.row("players", k)));
        }
        assertEquals(expected.keySet(), players.keySet());
        assertEquals(List.of(0L, 0L, 121L, 648L), players.get(0L).subList(0, 4));
        JsonNode chat = staff.next("chat");
        assertEquals(1, chat.get("world").asInt());
        assertEquals(4, chat.get("lines").size());
        assertEquals("private", chat.get("lines").get(1).get("kind").asString());
        assertEquals("Charlie", chat.get("lines").get(1).get("to").asString());
        assertEquals(
                "[[121,648,0,0,121,648],[133,653,1,2,124,648]]",
                staff.next("world").get("bubbles").toString(),
                "the teleport's bubble and the opted-out player's telegrab, with its flags");

        assertNull(anon.poll(), "nothing of any world reaches an anonymous viewer, not even an empty seed");

        Viewer late = new Viewer(true);
        hub.join(late.client, "token2", WorldHub.FIRST);
        JsonNode seed = late.next("world");
        assertEquals(
                5, seed.get("players").get("u").size(), "a viewer joining later is seeded with the world as it stands");
        assertEquals(WorldWire.DEFLATED, late.binary.take()[0], "a seed goes deflated");
        assertTrue(
                staff.binary.stream().skip(1).allMatch(b -> b[0] == WorldWire.TICK),
                "and a world's tick frames as they are");
        JsonNode history = late.next("chat-history").get("lines");
        assertEquals(4, history.size());
        assertEquals(
                chat.get("lines").get(0).get("fromIndex"),
                history.get(0).get("fromIndex"),
                "a speaker under the same key in the frames and the history");
    }

    /**
     * A frame that no audience could be sent is refused before any of it is applied: a row without a place, a string in
     * a numeric column, a place below 0, a patch of a place to nothing, worn items the wire could not carry, a chat
     * line of no known kind.
     */
    @Test
    void aFrameNoAudienceCouldBeSentIsRefusedWhole() throws IOException {
        List<String> lines = golden();
        String place = "[9,0,null,648]";
        List<String> bad = List.of(
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"u\":[" + place + "]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"npcs\":{\"u\":[[9,11,\"here\",648]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"npcs\":{\"u\":[[9,11,-4,648]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,3,null]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,5,\"north\"]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,21,\"3:x:1\"]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,21,\"3:-1:1\"]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,21,\"3:1\"]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"p\":[[0,21,\"" + "0:1:1,".repeat(64)
                        + "0:1:1\"]]}}}",
                "{\"e\":\"tick\",\"d\":{\"tick\":200,\"ground\":{\"r\":[0]},\"chat\":[{\"k\":\"\",\"f\":\"A\",\"m\":\"x\"}]}}");
        for (String frame : bad) {
            FeedWorld w = new FeedWorld(1);
            for (String line : lines.subList(0, 2)) {
                apply(w, line);
            }
            List<Long> ground = w.keys("ground");
            assertThrows(FeedWorld.BadFrame.class, () -> apply(w, frame), frame);
            assertEquals(100, w.tick(), "nothing of it applied: " + frame);
            assertEquals(ground, w.keys("ground"));
        }
    }

    @Test
    void aViewerMovedToAnotherWorldIsSentNothingOfTheFirst() throws Exception {
        FeedWorld one = new FeedWorld(1);
        FeedWorld two = new FeedWorld(2);
        WorldHub hub = new WorldHub(List.of(one, two), ViewScope.NOTHING, MAPPER);
        Viewer staff = new Viewer(true);
        WorldHub.Watcher watcher = hub.join(staff.client, "token", WorldHub.FIRST);
        List<String> lines = golden();
        hub.publish(one, apply(one, lines.get(0)));
        hub.publish(one, apply(one, lines.get(1)));
        assertTrue(hub.watch(watcher, 2));
        hub.publish(one, apply(one, lines.get(2)));
        hub.publish(one, apply(one, lines.get(3)));
        List<JsonNode> worldFrames = new ArrayList<>();
        for (String f; (f = staff.poll()) != null; ) {
            JsonNode n = MAPPER.readTree(f);
            if (n.get("e").asString().equals("world")) {
                worldFrames.add(n.get("d"));
            }
        }
        assertEquals(3, worldFrames.size(), "world 1's seed and full snapshot, then world 2's seed: " + worldFrames);
        assertEquals(0, worldFrames.get(2).get("players").get("u").size());
        assertTrue(!hub.watch(watcher, 9), "no world 9");
    }

    /** A line a frame brought and the hub has not yet sent is no viewer's history: it comes once, as chat. */
    @Test
    void aLineNotYetSentIsNotInAJoiningViewersHistory() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.NOTHING, MAPPER);
        List<String> lines = golden();
        int chatAt = lines.size() - 4;
        for (String line : lines.subList(0, chatAt)) {
            hub.publish(w, apply(w, line));
        }
        FeedWorld.Change chat = apply(w, lines.get(chatAt));
        Viewer staff = new Viewer(true);
        hub.join(staff.client, "token", WorldHub.FIRST);
        assertEquals(0, staff.next("chat-history").get("lines").size(), "the lines are not sent yet");
        hub.publish(w, chat);
        assertEquals(4, staff.next("chat").get("lines").size());
        assertNull(staff.poll());
        Viewer later = new Viewer(true);
        hub.join(later.client, "token2", WorldHub.FIRST);
        assertEquals(4, later.next("chat-history").get("lines").size());
    }

    /** Applies the next {@code frames} world frames as live-map's page does. */
    private static void rebuild(Viewer v, Map<Long, List<Object>> players, int frames) throws InterruptedException {
        for (int i = 0; i < frames; i++) {
            JsonNode d = v.next("world");
            if (d.path("full").asBoolean()) {
                players.clear();
            }
            JsonNode c = d.path("players");
            for (JsonNode row : c.path("u")) {
                players.put(row.get(0).asLong(), values(row));
            }
            for (JsonNode p : c.path("p")) {
                List<Object> row = players.get(p.get(0).asLong());
                for (int k = 1; k + 1 < p.size(); k += 2) {
                    int col = p.get(k).asInt();
                    while (row.size() <= col) {
                        row.add(null);
                    }
                    row.set(col, value(p.get(k + 1)));
                }
            }
            for (JsonNode r : c.path("r")) {
                players.remove(r.asLong());
            }
        }
    }

    private static List<Object> values(JsonNode row) {
        List<Object> out = new ArrayList<>();
        row.forEach(n -> out.add(value(n)));
        return out;
    }

    private static Object value(JsonNode n) {
        return n.isNull() ? null : n.isIntegralNumber() ? (Object) n.asLong() : n.asString();
    }

    /** fastrsc's golden stream of a reader watching two players ({@code details-golden.*}), as frames. */
    private static List<String> detailsGolden(String ext) throws IOException {
        try (InputStream in = GoldenFramesTest.class.getResourceAsStream("details-golden." + ext)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8).lines().toList();
        }
    }

    /**
     * fastrsc's details frames, binary and JSON, leave a world the same details after each frame: two players' at
     * first, one's change, one's going and another login's at its key; and a staff viewer inspecting one is sent each of
     * its records, an anonymous viewer none.
     */
    @Test
    void theFeedsDetailsFramesLeaveWhatTheirJsonDoes() throws Exception {
        List<String> json = detailsGolden("ndjson");
        List<String> hex = detailsGolden("hex");
        assertEquals(json.size(), hex.size());
        FeedWorld fromJson = new FeedWorld(1);
        FeedWorld fromBinary = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(fromBinary), ViewScope.PUBLIC, MAPPER);
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(staff.client, "staff", WorldHub.FIRST);
        // Records are kept only of players watched: the first viewer inspects key 0, another key 1.
        WorldHub.Watcher other = hub.join(new Viewer(true).client, "other", WorldHub.FIRST);
        fromJson.watch(java.util.Set.of(0L, 1L));
        fromBinary.watch(java.util.Set.of(0L, 1L));
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Alpha", "Bravo", "Dora", "\"inv\""));
        WorldWire.Decoder d = new WorldWire.Decoder();
        for (int i = 0; i < json.size(); i++) {
            fromJson.apply(MAPPER.readTree(json.get(i)), 1_000);
            hub.publish(
                    fromBinary,
                    fromBinary.apply(decode(d, java.util.HexFormat.of().parseHex(hex.get(i))), 1_000));
            for (long key : List.of(0L, 1L)) {
                assertEquals(fromJson.details(key), fromBinary.details(key), "frame " + i + ", key " + key);
            }
            if (i == 1) {
                hub.inspect(s, 0);
                hub.inspect(other, 1);
                hub.inspect(anon.watcher, 0);
            }
        }
        assertEquals(
                List.of(new WorldWire.Held(10, 30, 0), new WorldWire.Held(1, 1, WorldWire.HELD_WIELDED)),
                fromBinary.details(0).inventory());
        assertEquals("Dora", fromBinary.details(1).name(), "the new login's own, not Bravo's");
        List<Integer> coins = new ArrayList<>();
        for (String f; (f = staff.sent.poll(300, java.util.concurrent.TimeUnit.MILLISECONDS)) != null; ) {
            JsonNode n = MAPPER.readTree(f);
            if (n.get("e").asString().equals("details")) {
                coins.add(n.get("d").get("inv").get(0).get(1).asInt());
            }
        }
        assertEquals(List.of(25, 30), coins, "Alpha's two records");
        for (String f; (f = anon.viewer.sent.poll(300, java.util.concurrent.TimeUnit.MILLISECONDS)) != null; ) {
            assertFalse(MAPPER.readTree(f).get("e").asString().equals("details"), "an anonymous viewer's: " + f);
        }
    }
}
