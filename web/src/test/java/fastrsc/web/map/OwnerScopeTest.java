package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A session owning characters through the hub: the public map, and over it its own layer ({@link OwnerScope}), what
 * each of its characters' game clients holds as the server's view of that player says ({@link FeedWorld.View}), the
 * wilderness included, and the lines that reached them; another session, owning none of them, and one owning none at
 * all, the public map alone.
 */
class OwnerScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

    private final FeedWorld world = new FeedWorld(1);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private final List<Set<Long>> asked = new CopyOnWriteArrayList<>();
    private long tick = 100;

    private void publish(String body) {
        tick++;
        hub.publish(
                world, world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":" + tick + "," + body + "}}"), 1_000));
    }

    private static String player(int key, int x, int z, String name, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private static String npc(int key, int x, int z, String name) {
        return "[" + key + ",50," + x + "," + z + ",\"" + name
                + "\",2,null,7,7,21,null,null,null,null,null,null,null,null," + (wild(x, z) ? 1 : "null") + "]";
    }

    /** A ground item, every player's ({@code open}) or its owner's alone. */
    private static String item(int key, int x, int z, boolean open) {
        return "[" + key + ",526," + x + "," + z
                + ",null,null,null,null,null,null,null,null,null,null,null,null,null,null,"
                + ((open ? FeedWorld.PUBLIC_ITEM : 0) | (wild(x, z) ? 1 : 0)) + ",1]";
    }

    private static String object(int x, int z, String name) {
        return "[" + ((((long) x & 0x1FFF) << 16) | (((long) z & 0x1FFF) << 3)) + ",1," + x + "," + z + ",\"" + name
                + "\",0" + (wild(x, z) ? ",null".repeat(WorldWire.FLAGS - 6) + ",1" : "") + "]";
    }

    private static boolean wild(int x, int z) {
        return AnonymousViewer.inWilderness(x, z);
    }

    private static String line(String kind, String from, int index, String text, String heard) {
        return "{\"k\":\"" + kind + "\",\"f\":\"" + from + "\",\"i\":" + index + ",\"m\":\"" + text + "\",\"h\":["
                + heard + "]}";
    }

    private static FeedWorld.View view(long cells, long[] players, long[] npcs, long[] ground) {
        return new FeedWorld.View(cells, players, npcs, ground);
    }

    /** Sends the world the views given, by the feed's key of the player whose view each is. */
    private void views(Map<Long, FeedWorld.@Nullable View> views) {
        hub.publish(world, world.views(views));
    }

    /**
     * Owner in Lumbridge and Wildling in the wilderness at 218,380, both owned; Townie beside Owner, owned by nobody here;
     * around Wildling Near, Far, and Shy, opted out of the public map; a Skeleton in Wildling's view and one beyond; an
     * item Wildling's alone in its view, one beyond; a tree in the scenery cells about Wildling and one beyond.
     */
    private void start() {
        world.askWith(asked::add);
        hub.publish(
                world,
                world.apply(
                        MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\","
                                + "\"interval\":1,\"columns\":" + COLUMNS + "}}"),
                        1_000));
        publish("\"full\":true,\"players\":{\"u\":["
                + String.join(
                        ",",
                        player(0, 130, 652, "Owner", 0),
                        player(1, 133, 652, "Townie", 0),
                        player(2, 218, 380, "Wildling", 1),
                        player(3, 224, 386, "Near", 1),
                        player(5, 260, 380, "Far", 1),
                        player(6, 220, 380, "Shy", 1 | 2))
                + "]},\"npcs\":{\"u\":[" + npc(1, 214, 376, "Skeleton") + "," + npc(2, 238, 376, "Skeleton")
                + "]},\"ground\":{\"u\":[" + item(1, 222, 382, false) + "," + item(2, 262, 384, true)
                + "]},\"objects\":{\"u\":[" + object(219, 381, "Tree") + "," + object(260, 381, "Tree") + "]}");
    }

    /** The views the server would hand over: Owner's holding Townie, Wildling's Near, Shy, the near Skeleton and item. */
    private void firstViews() {
        Map<Long, FeedWorld.@Nullable View> v = new HashMap<>();
        v.put(0L, view(2, new long[] {1}, new long[0], new long[0]));
        v.put(2L, view(2, new long[] {3, 6}, new long[] {1}, new long[] {1}));
        views(v);
    }

    /** A viewer's rows rebuilt from its frames, the public's and its layer's apart, and the lines of its layer. */
    private static final class Seen {
        final LayerViewer viewer = new LayerViewer();
        final Map<String, Map<Long, List<@Nullable Object>>> rows = pools();
        final Map<String, Map<Long, List<@Nullable Object>>> own = pools();
        final List<String> lines = new ArrayList<>();
        int ownFrames;
        WorldHub.Watcher watcher;

        private static Map<String, Map<Long, List<@Nullable Object>>> pools() {
            Map<String, Map<Long, List<@Nullable Object>>> out = new LinkedHashMap<>();
            for (String cls : FeedWorld.CLASSES) {
                out.put(cls, new LinkedHashMap<>());
            }
            return out;
        }

        /** Reads every frame sent within {@code ms} of the last. */
        Seen read(long ms) throws InterruptedException {
            for (String f; (f = viewer.sent.poll(ms, TimeUnit.MILLISECONDS)) != null; ) {
                JsonNode n = MAPPER.readTree(f);
                switch (n.get("e").asString()) {
                    case "world" -> apply(n.get("d"), rows);
                    case "own" -> {
                        ownFrames++;
                        apply(n.get("d"), own);
                    }
                    case "ownChat" -> n.get("d").get("lines").forEach(l -> lines.add(l.get("text").asString()));
                    case "chat" -> throw new AssertionError("a public frame with lines: " + f);
                    default -> {}
                }
            }
            return this;
        }

        private static void apply(JsonNode d, Map<String, Map<Long, List<@Nullable Object>>> into) {
            if (d.path("full").asBoolean()) {
                into.values().forEach(Map::clear);
            }
            for (String cls : FeedWorld.CLASSES) {
                Map<Long, List<@Nullable Object>> pool = into.get(cls);
                for (JsonNode row : d.path(cls).path("u")) {
                    List<@Nullable Object> r = new ArrayList<>();
                    row.forEach(v -> r.add(v.isNull() ? null : v.isString() ? v.asString() : v.asLong()));
                    pool.put(row.get(0).asLong(), r);
                }
                for (JsonNode p : d.path(cls).path("p")) {
                    List<@Nullable Object> r = pool.get(p.get(0).asLong());
                    assertNotNull(r, "a patch of a row not sent: " + p);
                    for (int k = 1; k + 1 < p.size(); k += 2) {
                        while (r.size() <= p.get(k).asInt()) {
                            r.add(null);
                        }
                        JsonNode v = p.get(k + 1);
                        r.set(p.get(k).asInt(), v.isNull() ? null : v.isString() ? v.asString() : v.asLong());
                    }
                }
                for (JsonNode r : d.path(cls).path("r")) {
                    assertNotNull(pool.remove(r.asLong()), "a removal of a row not sent: " + r);
                }
            }
        }

        /** The rows of {@code cls} the page shows: its layer's over the public's, by key. */
        Map<Long, List<@Nullable Object>> shown(String cls) {
            Map<Long, List<@Nullable Object>> out = new LinkedHashMap<>(rows.get(cls));
            out.putAll(own.get(cls));
            return out;
        }

        /** The tiles of the rows of {@code cls} shown, each {@code "x,z"}. */
        Set<String> tiles(String cls) {
            Set<String> out = new TreeSet<>();
            for (List<@Nullable Object> r : shown(cls).values()) {
                out.add(r.get(WorldWire.X) + "," + r.get(WorldWire.Z));
            }
            return out;
        }

        /** The names of the players shown, a nameless one as {@code ?x,z}. */
        Set<String> names() {
            Set<String> out = new TreeSet<>();
            for (List<@Nullable Object> r : shown("players").values()) {
                out.add(r.size() > WorldWire.NAME && r.get(WorldWire.NAME) instanceof String n
                        ? n
                        : "?" + r.get(WorldWire.X) + "," + r.get(WorldWire.Z));
            }
            return out;
        }

        /** The key of the player shown at {@code x}, {@code z}; null for none. */
        @Nullable
        Long playerAt(long x, long z) {
            for (Map.Entry<Long, List<@Nullable Object>> e : shown("players").entrySet()) {
                if (e.getValue().get(WorldWire.X).equals(x) && e.getValue().get(WorldWire.Z).equals(z)) {
                    return e.getKey();
                }
            }
            return null;
        }
    }

    private Seen owner(String session, String... owns) throws InterruptedException {
        Seen s = new Seen();
        s.watcher = hub.joinOwner(Subs.of(s.viewer.client), session, Set.of(owns), WorldHub.FIRST);
        return s.read(300);
    }

    @Test
    void anOwnerSeesWhatItsCharactersClientsHoldAndTheLinesTheyWereSent() throws Exception {
        start();
        Seen own = owner("own", "OWNER", "wildling");
        assertEquals(Set.of(0L, 2L), world.viewed(), "the feed is asked for both characters' views");
        assertEquals(Set.of("?133,652", "Owner", "Wildling"), own.names(), "before the views come: the characters");
        firstViews();
        own.read(300);
        Seen other = owner("other", "Someone");
        Seen none = owner("none");

        assertEquals(
                Set.of("Owner", "Townie", "Wildling", "Near", "Shy"),
                own.names(),
                "the characters, and the players their clients hold by name, Shy, opted out, included; not Far");
        assertEquals(Set.of("214,376"), own.tiles("npcs"), "the Skeleton in Wildling's view, not the one beyond");
        assertEquals(Set.of("222,382"), own.tiles("ground"), "Wildling's own item; not the one beyond its view");
        assertEquals(Set.of("219,381"), own.tiles("objects"), "the tree in the cells about Wildling");
        List<@Nullable Object> near = own.shown("players").get(own.playerAt(224, 386));
        assertEquals(3L, near.get(WorldWire.COMBAT), "a row as the client has it: its combat level");
        assertEquals(10L, near.get(WorldWire.MAX_HP));
        assertEquals(1L, near.get(WorldWire.FLAGS), "never the map's own flags");
        List<@Nullable Object> shy = own.shown("players").get(own.playerAt(220, 380));
        assertEquals(1L, shy.get(WorldWire.FLAGS));
        assertTrue(shy.size() <= WorldWire.AMOUNT || shy.get(WorldWire.AMOUNT) == null, "nor a player's group: " + shy);

        for (Seen s : List.of(other, none)) {
            assertEquals(Set.of("?130,652", "?133,652"), s.names(), "the public's view");
            assertEquals(Set.of(), s.tiles("npcs"));
            assertEquals(Set.of(), s.tiles("ground"));
            assertEquals(Set.of(), s.tiles("objects"));
        }
        assertEquals(0, none.ownFrames, "a session owning none is sent no layer");

        // Near says a line Wildling's client is sent; Far one only it hears.
        publish("\"chat\":[" + line("public", "Near", 3, "hello", "2,3,6") + "," + line("public", "Far", 5, "alone", "5")
                + "]");
        own.read(300);
        other.read(300);
        none.read(300);
        assertEquals(List.of("hello"), own.lines);
        assertEquals(List.of(), other.lines);

        // Near leaves Wildling's view and Far comes into it.
        Map<Long, FeedWorld.@Nullable View> v = new HashMap<>();
        v.put(2L, view(2, new long[] {5, 6}, new long[] {1}, new long[] {1}));
        views(v);
        own.read(300);
        assertEquals(Set.of("Owner", "Townie", "Wildling", "Far", "Shy"), own.names());
        assertEquals(Set.of("?130,652", "?133,652"), other.read(300).names());

        // Townie is flagged as in the wilderness, still in Owner's view: still shown, named.
        publish("\"players\":{\"p\":[[1,18,1]]}");
        own.read(300);
        assertTrue(own.names().contains("Townie"));
        assertEquals(Set.of("?130,652"), other.read(300).names(), "the public is not sent it there");
    }

    @Test
    void aPlayerKeepsItsIdBetweenTheLayerAndThePublicMap() throws Exception {
        start();
        Seen own = owner("own", "Wildling");
        firstViews();
        own.read(300);
        long near = own.own.get("players").entrySet().stream()
                .filter(e -> "Near".equals(e.getValue().get(WorldWire.NAME)))
                .findFirst()
                .orElseThrow()
                .getKey();
        // Near walks out of the wilderness and out of Wildling's view: the public is sent it under the same id.
        publish("\"players\":{\"p\":[[3,3,460,18,null]]}");
        Map<Long, FeedWorld.@Nullable View> v = new HashMap<>();
        v.put(2L, view(2, new long[] {6}, new long[] {1}, new long[] {1}));
        views(v);
        own.read(300);
        assertFalse(own.own.get("players").containsKey(near), "gone from the layer");
        assertEquals(near, own.playerAt(224, 460), "and the public map holds it under the id the layer did");

        // Wildling logs out: the wilderness goes blank for its owner again, and its view is no longer asked for.
        publish("\"players\":{\"r\":[2]}");
        own.read(300);
        assertEquals(Set.of("130,652", "133,652", "224,460"), own.tiles("players"));
        assertEquals(Set.of(), own.tiles("npcs"));
        assertEquals(Set.of(), own.tiles("ground"));
        assertEquals(Set.of(), own.tiles("objects"));
        assertEquals(Set.of(), world.viewed());
    }

    @Test
    void anOwnerIsSentWhatItsOwnCharactersHoldAndNobodyElses() throws Exception {
        start();
        Seen own = owner("own", "Owner", "Wildling");
        firstViews();
        own.read(300);
        Seen other = owner("other", "Someone");
        long wildling = own.playerAt(218, 380);
        long near = own.playerAt(224, 386);
        long ownerInTown = own.playerAt(130, 652);
        long ownerAsOther = other.playerAt(130, 652);
        asked.clear();

        hub.inspect(other.watcher, ownerAsOther);
        hub.inspect(own.watcher, near);
        assertTrue(asked.isEmpty() || asked.getLast().isEmpty(), "nobody's asked for: " + asked);
        hub.inspect(own.watcher, wildling);
        assertEquals(Set.of(2L), asked.getLast(), "the feed's key of the owner's own character");
        hub.publish(
                world,
                world.apply(
                        new WorldWire.Details(
                                tick,
                                List.of(
                                        new WorldWire.PlayerDetails(
                                                2, "Wildling", List.of(new WorldWire.Held(10, 5, 0)), List.of()),
                                        new WorldWire.PlayerDetails(
                                                0, "Owner", List.of(new WorldWire.Held(10, 9, 0)), List.of()))),
                        1_000));
        List<JsonNode> ownDetails = details(own);
        List<JsonNode> otherDetails = details(other);
        assertEquals(List.of(near), keysOf(ownDetails, true), ownDetails.toString());
        assertEquals(List.of(ownerAsOther), keysOf(otherDetails, true), otherDetails.toString());
        assertEquals(List.of(wildling), keysOf(ownDetails, false), "under the owner's key for it");
        assertEquals(List.of(), keysOf(otherDetails, false), "another session is never sent them");

        hub.inspect(own.watcher, ownerInTown);
        assertEquals(Set.of(0L), asked.getLast());
    }

    private static List<JsonNode> details(Seen s) throws InterruptedException {
        List<JsonNode> out = new ArrayList<>();
        for (String f; (f = s.viewer.sent.poll(300, TimeUnit.MILLISECONDS)) != null; ) {
            JsonNode n = MAPPER.readTree(f);
            if (n.get("e").asString().equals("details")) {
                out.add(n.get("d"));
            }
        }
        return out;
    }

    /** The keys of {@code details}' records that say none will come ({@code none}), or of those that hold. */
    private static List<Long> keysOf(List<JsonNode> details, boolean none) {
        List<Long> out = new ArrayList<>();
        for (JsonNode d : details) {
            if (d.path("none").asBoolean(false) == none) {
                out.add(d.get("key").asLong());
            }
        }
        return out;
    }

    @Test
    void aSessionsLayerGoesWithItsLastViewer() throws Exception {
        start();
        Seen a = owner("own", "Wildling");
        Seen b = owner("own", "Wildling");
        firstViews();
        a.read(300);
        b.read(300);
        assertEquals(a.names(), b.names(), "one session, one layer: the same rows");
        hub.leave(a.watcher);
        hub.leave(b.watcher);
        assertEquals(Set.of(), world.viewed(), "no layer: no view asked for");
        Seen c = owner("own", "Wildling");
        assertEquals(Set.of(2L), world.viewed());
        firstViews();
        c.read(300);
        assertEquals(a.names(), c.names(), "a new layer seeded from the world as it stands");
    }

    /** The layer's filter alone: a row by the views' keys, scenery by the cells about a character, and nothing else. */
    @Test
    void theScopeSendsWhatTheViewsHoldAndNothingElse() {
        start();
        world.view(Set.of(2L));
        Map<Long, FeedWorld.@Nullable View> v = new HashMap<>();
        v.put(2L, view(2, new long[] {3}, new long[] {1}, new long[] {1}));
        world.views(v);
        OwnerScope scope = new OwnerScope(List.of("WILDLING"));
        Map<String, Set<Long>> again = scope.resight(world);
        assertEquals(Set.of(2L), scope.own());
        assertEquals(Set.of(2L, 3L), again.get("players"));
        assertEquals(Set.of(1L), again.get("npcs"));
        assertEquals(Set.of(1L), again.get("ground"));
        assertEquals(1, again.get("objects").size(), "the near tree");
        assertNotNull(scope.row("players", world.row("players", 3)));
        assertNull(scope.row("players", world.row("players", 5)), "Far, out of view");
        assertNull(scope.row("players", world.row("players", 1)), "Townie, in nobody's view of this session's");
        assertNull(scope.row("npcs", world.row("npcs", 2)));
        assertNull(scope.row("ground", world.row("ground", 2)));
        for (long key : world.keys("objects")) {
            List<@Nullable Object> r = world.row("objects", key);
            assertEquals(r.get(WorldWire.X).equals(219L), scope.row("objects", r) != null, r.toString());
        }
        assertEquals(Map.of(), scope.resight(world), "nothing moved");
        assertEquals(List.of(), scope.ticks(List.of(new WorldWire.TickTime(1, 1, 1, 1, 1))), "no tick timed");
    }
}
