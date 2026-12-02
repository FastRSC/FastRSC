package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A frame that fails after its audience's pool took the change: its viewers are closed, to be seeded afresh, and a
 * viewer seeded after it is sent frames whose ranks name the rows it holds.
 */
class WorldHubTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** Every row as the feed sends it, but one row of the next change made unwritable when armed. */
    private static final class Spoiling implements ViewScope {
        final AtomicBoolean armed = new AtomicBoolean();

        @Override
        public List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
            if ("players".equals(cls) && armed.getAndSet(false)) {
                List<@Nullable Object> spoilt = new ArrayList<>(row);
                spoilt.set(FeedWorld.COLUMNS.indexOf("x"), "nowhere");
                return spoilt;
            }
            return row;
        }

        @Override
        public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
            return true;
        }

        @Override
        public boolean distant(ChatLine line) {
            return false;
        }

        @Override
        public ViewScope rows() {
            return this;
        }

        @Override
        public WorldWire.Bubble bubble(List<WorldWire.Bubble> records) {
            return records.getFirst();
        }

        @Override
        public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
            return ticks;
        }

        @Override
        public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
            return memory;
        }

        @Override
        public @Nullable Map<String, Object> listing(FeedWorld world) {
            return ViewScope.EVERYTHING.listing(world);
        }

        @Override
        public boolean ownIds(String cls) {
            return false;
        }

        @Override
        public boolean details(List<@Nullable Object> row) {
            return false;
        }

        @Override
        public Map<String, Set<Long>> resight(FeedWorld world) {
            return Map.of();
        }
    }

    @Test
    void aFrameThatFailsClosesItsAudienceAndALaterSeedIsTheWorld() throws Exception {
        FeedWorld w = new FeedWorld(1);
        Spoiling scope = new Spoiling();
        WorldHub hub = new WorldHub(List.of(w), scope, MAPPER);
        List<String> lines = GoldenFramesTest.golden();
        Viewer early = new Viewer(false);
        hub.join(early.client, null, WorldHub.FIRST);
        Viewer staff = new Viewer(true);
        hub.join(staff.client, "token", WorldHub.FIRST);
        for (String line : lines.subList(0, 3)) {
            hub.publish(w, w.apply(MAPPER.readTree(line), 1_000));
        }
        scope.armed.set(true);
        hub.publish(w, w.apply(MAPPER.readTree(lines.get(3)), 1_000));
        assertTrue(early.closed.await(5, TimeUnit.SECONDS), "the failed frame's audience is closed");
        assertEquals(1, staff.closed.getCount(), "another audience is not");

        Viewer late = new Viewer(false);
        hub.join(late.client, null, WorldHub.FIRST);
        for (String line : lines.subList(4, lines.size())) {
            hub.publish(w, w.apply(MAPPER.readTree(line), 1_000));
        }
        Map<String, Map<Long, List<@Nullable Object>>> held = rebuilt(late, lines.size() - 4 + 1);
        for (String cls : FeedWorld.CLASSES) {
            Map<Long, List<@Nullable Object>> expected = new HashMap<>();
            for (long k : w.keys(cls)) {
                expected.put(k, cut(w.row(cls, k)));
            }
            assertEquals(expected, held.get(cls), cls + ": the viewer seeded after the failure holds the world");
        }
        Map<String, Map<Long, List<@Nullable Object>>> staffHeld = rebuilt(staff, lines.size() - 1);
        assertEquals(held, staffHeld, "and so does the audience whose frames never failed");
    }

    @Test
    void aViewerIsToldThePagesBuildFirst() throws Exception {
        WorldHub hub = new WorldHub(List.of(new FeedWorld(1)), ViewScope.PUBLIC, MAPPER, "world-Ab1.js");
        Viewer v = new Viewer(false);
        hub.join(v.client, null, WorldHub.FIRST);
        JsonNode first = MAPPER.readTree(Objects.requireNonNull(v.poll()));
        assertEquals("build", first.get("e").asString());
        assertEquals("world-Ab1.js", first.get("d").asString());

        Viewer none = new Viewer(false);
        new WorldHub(List.of(new FeedWorld(1)), ViewScope.PUBLIC, MAPPER).join(none.client, null, WorldHub.FIRST);
        assertEquals(
                "snapshot",
                MAPPER.readTree(Objects.requireNonNull(none.poll())).get("e").asString(),
                "a service with no page build sends none");
    }

    /** The rows a viewer holds after its next {@code frames} world frames, applied as the page applies them. */
    private static Map<String, Map<Long, List<@Nullable Object>>> rebuilt(Viewer v, int frames)
            throws InterruptedException {
        Map<String, Map<Long, List<@Nullable Object>>> out = new HashMap<>();
        for (String cls : FeedWorld.CLASSES) {
            out.put(cls, new HashMap<>());
        }
        for (int i = 0; i < frames; i++) {
            JsonNode d = v.next("world");
            for (String cls : FeedWorld.CLASSES) {
                Map<Long, List<@Nullable Object>> rows = out.get(cls);
                if (d.path("full").asBoolean()) {
                    rows.clear();
                }
                JsonNode c = d.path(cls);
                for (JsonNode row : c.path("u")) {
                    rows.put(row.get(0).asLong(), values(row));
                }
                for (JsonNode p : c.path("p")) {
                    List<@Nullable Object> row = rows.get(p.get(0).asLong());
                    for (int k = 1; k + 1 < p.size(); k += 2) {
                        int col = p.get(k).asInt();
                        while (row.size() <= col) {
                            row.add(null);
                        }
                        row.set(col, value(p.get(k + 1)));
                    }
                }
                for (JsonNode r : c.path("r")) {
                    rows.remove(r.asLong());
                }
            }
        }
        for (Map<Long, List<@Nullable Object>> rows : out.values()) {
            rows.replaceAll((k, r) -> cut(r));
        }
        return out;
    }

    private static List<@Nullable Object> values(JsonNode row) {
        List<@Nullable Object> out = new ArrayList<>();
        row.forEach(n -> out.add(value(n)));
        return out;
    }

    private static @Nullable Object value(JsonNode n) {
        return n.isNull() ? null : n.isIntegralNumber() ? (Object) n.asLong() : n.asString();
    }

    private static List<@Nullable Object> cut(@Nullable List<@Nullable Object> row) {
        List<@Nullable Object> r = new ArrayList<>(java.util.Objects.requireNonNull(row));
        while (r.size() > 1 && r.getLast() == null) {
            r.removeLast();
        }
        return r;
    }
}
