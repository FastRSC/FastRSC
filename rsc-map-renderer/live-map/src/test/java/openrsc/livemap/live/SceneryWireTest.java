package openrsc.livemap.live;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Format 7's scenery and boundaries: rows of the {@code objects} and {@code walls} classes after the memory, their ids
 * nullable numbers so the map's own object gone (-1) can be one.
 */
class SceneryWireTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** fastrsc's feed's golden walk: a frame a line, binary after its length, and as the feed's JSON. */
    private static final Path HEX = Path.of("../live-map-web/src/sceneryFeed.golden.hex");

    private static final Path JSON = Path.of("../live-map-web/src/sceneryFeed.golden.ndjson");

    private static final WorldWire.Hello HELLO = new WorldWire.Hello(7, 1, "authentic", "1", 1, 640);

    @Test
    void theFeedsGoldenWalkReadsAsItsJson() throws IOException {
        List<String> hex =
                Files.readAllLines(HEX).stream().filter(l -> !l.isBlank()).toList();
        List<String> json =
                Files.readAllLines(JSON).stream().filter(l -> !l.isBlank()).toList();
        assertEquals(json.size(), hex.size());
        WorldWire.Decoder d = new WorldWire.Decoder();
        Map<String, Map<Long, List<@Nullable Object>>> held = new HashMap<>();
        int scenery = 0;
        for (int i = 0; i < hex.size(); i++) {
            WorldWire.Frame f = d.decode(unframed(HexFormat.of().parseHex(hex.get(i))));
            JsonNode line = MAPPER.readTree(json.get(i));
            if (f instanceof WorldWire.Hello h) {
                assertEquals(7, h.format());
                assertEquals(WorldWire.CLASSES, h.sections());
                continue;
            }
            WorldWire.Tick t = (WorldWire.Tick) f;
            assertEquals(line.path("d").path("tick").asLong(), t.tick());
            apply(held, line.path("d"));
            for (String cls : WorldWire.CLASSES) {
                assertEquals(rows(held.getOrDefault(cls, Map.of())), rows(d.rows(cls)), cls + " at frame " + i);
            }
            scenery += d.rows("objects").size() + d.rows("walls").size();
        }
        assertTrue(scenery > 0, "the walk shows live scenery");
        d.decode(WorldWire.tick(HELLO, 200, true, Map.of(), null, null, List.of(), List.of(), List.of()));
        assertTrue(d.rows("objects").isEmpty() && d.rows("walls").isEmpty(), "a full frame without scenery clears it");
        assertEquals(0, d.keys("walls").size());
    }

    @Test
    void anObjectGoneAndOneTurnedReadBack() {
        WorldWire.Changes objects = new WorldWire.Changes();
        objects.full(
                BotLiveEncoder.objectKey(221, 301, 0),
                row(BotLiveEncoder.objectKey(221, 301, 0), 97, 221, 301, "fire"));
        WorldWire.Changes walls = new WorldWire.Changes();
        long gone = BotLiveEncoder.objectKey(134, 654, 0);
        long turned = BotLiveEncoder.objectKey(134, 654, 1);
        walls.full(gone, row(gone, -1, 134, 654, null));
        walls.full(turned, row(turned, 1, 134, 654, "Doorframe"));
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(WorldWire.hello(HELLO));
        d.decode(WorldWire.tick(
                HELLO,
                9,
                true,
                Map.of("objects", objects, "walls", walls),
                null,
                null,
                List.of(),
                List.of(),
                List.of()));
        assertEquals(-1L, d.rows("walls").get(gone).get(WorldWire.ID), "the map's own door gone");
        assertEquals("Doorframe", d.rows("walls").get(turned).get(WorldWire.NAME));

        WorldWire.Changes next = new WorldWire.Changes(d.keys("walls"));
        next.patch(turned, row(turned, 1, 134, 654, "Doorframe"), row(turned, -1, 134, 654, null));
        next.gone(gone);
        WorldWire.Tick t = (WorldWire.Tick) d.decode(
                WorldWire.tick(HELLO, 10, false, Map.of("walls", next), null, null, List.of(), List.of(), List.of()));
        assertEquals(List.of(gone), t.classes().get("walls").r());
        assertEquals(-1L, d.rows("walls").get(turned).get(WorldWire.ID), "a patch to -1");
        assertTrue(t.classes().get("objects").empty());
    }

    @Test
    void aFrameOfTheWorldFormatHasNoScenery() {
        WorldWire.Changes objects = new WorldWire.Changes();
        objects.full(1, row(1, 97, 221, 301, "fire"));
        WorldWire.Decoder d = new WorldWire.Decoder();
        d.decode(WorldWire.hello(1, "authentic", "1", 1, 640));
        WorldWire.Tick t = (WorldWire.Tick) d.decode(WorldWire.tick(9, true, Map.of("objects", objects), null));
        assertEquals(WorldWire.MOBS, new ArrayList<>(t.classes().keySet()));
    }

    /** A line's frame, after its length. */
    private static byte[] unframed(byte[] line) {
        int at = 0;
        while ((line[at] & 0x80) != 0) {
            at++;
        }
        return Arrays.copyOfRange(line, at + 1, line.length);
    }

    private static List<@Nullable Object> row(long key, int id, int x, int z, @Nullable String name) {
        return new ArrayList<>(Arrays.asList(key, (long) id, (long) x, (long) z, name, 0L));
    }

    /** A JSON tick's classes, applied as the page applies a JSON world delta. */
    private static void apply(Map<String, Map<Long, List<@Nullable Object>>> held, JsonNode tick) {
        if (tick.path("full").asBoolean(false)) {
            held.clear();
        }
        for (String cls : WorldWire.CLASSES) {
            JsonNode c = tick.path(cls);
            Map<Long, List<@Nullable Object>> pool = held.computeIfAbsent(cls, k -> new HashMap<>());
            for (JsonNode u : c.path("u")) {
                List<@Nullable Object> row = new ArrayList<>();
                u.forEach(v -> row.add(value(v)));
                pool.put(u.get(0).asLong(), row);
            }
            for (JsonNode p : c.path("p")) {
                List<@Nullable Object> row = new ArrayList<>(pool.get(p.get(0).asLong()));
                for (int i = 1; i + 1 < p.size(); i += 2) {
                    int col = p.get(i).asInt();
                    while (row.size() <= col) {
                        row.add(null);
                    }
                    row.set(col, value(p.get(i + 1)));
                }
                pool.put(p.get(0).asLong(), row);
            }
            for (JsonNode r : c.path("r")) {
                pool.remove(r.asLong());
            }
        }
    }

    private static @Nullable Object value(JsonNode v) {
        return v.isNull() ? null : v.isNumber() ? (Object) v.asLong() : v.asString();
    }

    /** The rows by key, their trailing nulls cut. */
    private static Map<Long, List<@Nullable Object>> rows(Map<Long, List<@Nullable Object>> byKey) {
        Map<Long, List<@Nullable Object>> out = new LinkedHashMap<>();
        byKey.forEach((k, row) -> {
            List<@Nullable Object> r = new ArrayList<>(row);
            while (!r.isEmpty() && r.getLast() == null) {
                r.removeLast();
            }
            out.put(k, r);
        });
        return out;
    }
}
