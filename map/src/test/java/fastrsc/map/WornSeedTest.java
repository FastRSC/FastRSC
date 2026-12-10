package fastrsc.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What a viewer is sent of a player's worn items, by every path a page starts from: a fresh viewer's seed, public and
 * staff, after the items changed; a seed after the feed was lost and read again; and a rebuild.
 */
class WornSeedTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final int WORN = WorldWire.WORN;
    private static final String HELMET = "0:795:1,3:1346:1";
    private static final String PLATE = "0:795:1,3:1346:1,4:401:1";

    private static String hello() {
        return "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    }

    /** A player row at key 7, named {@code name}, its look {@code look}, wearing {@code worn}. */
    private static String player(String name, String look, @Nullable String worn) {
        return player(name, look, worn, 0);
    }

    /** As {@link #player(String, String, String)}, with the flags given (2 opted out). */
    private static String player(String name, String look, @Nullable String worn, int flags) {
        return "[7,0,200,650,\"" + name + "\",2,null,10,10,3,\"" + look
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10,null,"
                + (worn == null ? "null" : "\"" + worn + "\"") + "]";
    }

    private static String full(long tick, String row) {
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"full\":true,\"players\":{\"u\":[" + row + "]}}}";
    }

    private static void publish(MapHub hub, FeedWorld w, String frame) {
        hub.publish(w, w.apply(MAPPER.readTree(frame), 1_000));
    }

    /** A world whose player first wore a helmet and now wears a plate body too. */
    private static FeedWorld worldWearingPlate(MapHub hub, FeedWorld w) {
        publish(hub, w, hello());
        publish(hub, w, full(1, player("Walker", "walker", HELMET)));
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[7," + WORN + ",\"" + PLATE + "\"]]}}}");
        return w;
    }

    private static @Nullable Object staffWorn(FrameViewer staff) throws InterruptedException {
        JsonNode seed = staff.next("world");
        JsonNode row = seed.get("players").get("u").get(0);
        return row.size() > WORN && !row.get(WORN).isNull() ? row.get(WORN).asString() : null;
    }

    private static @Nullable Object publicWorn(AnonymousViewer anon) {
        List<@Nullable Object> row = anon.rows.get("players").get(anon.keyOf("walker"));
        assertNotNull(row, "the player");
        return row.size() > WORN ? row.get(WORN) : null;
    }

    @Test
    void aFreshViewerIsSeededWithWhatThePlayerWearsNow() throws Exception {
        FeedWorld w = new FeedWorld(1);
        MapHub hub = new MapHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(hub, w);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
        anon.nextWorld();
        assertEquals(PLATE, publicWorn(anon), "the public's seed");
        FrameViewer staff = new FrameViewer();
        hub.join(staff, ViewScope.EVERYTHING, MapHub.FIRST);
        assertEquals(PLATE, staffWorn(staff), "staff's seed");
    }

    /**
     * A feed lost and read again: the world is emptied, and its first full snapshot brings each login back under its
     * id, wearing what it wears now; another player at the index has a new one.
     */
    @Test
    void aFeedLostAndReadAgainSeedsWhatThePlayerWearsNow() throws Exception {
        FeedWorld w = new FeedWorld(1);
        MapHub hub = new MapHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(hub, w);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
        anon.nextWorld();
        long id = anon.keyOf("walker");
        hub.publish(w, w.lost());
        anon.nextWorld();
        assertTrue(anon.rows.get("players").isEmpty(), "the lost world is emptied");
        publish(hub, w, hello());
        publish(hub, w, full(40, player("Walker", "walker", PLATE)));
        anon.nextWorld();
        assertEquals(PLATE, publicWorn(anon), "the feed's first full snapshot again");
        assertEquals(id, anon.keyOf("walker"), "under the id it had");
        AnonymousViewer late = new AnonymousViewer(hub, List.of("Walker"));
        late.nextWorld();
        assertEquals(PLATE, publicWorn(late), "and a later seed");
        assertEquals(id, late.keyOf("walker"));

        hub.publish(w, w.lost());
        anon.nextWorld();
        publish(hub, w, hello());
        publish(hub, w, full(80, player("Newcomer", "newcomer", null)));
        anon.nextWorld();
        Long newcomer = anon.keyOf("newcomer");
        assertNotNull(newcomer);
        assertNotEquals(id, newcomer, "another player at the index: a new id");
    }

    /** A feed lost for longer than a reconnection takes: its logins come back under new ids. */
    @Test
    void aFeedLostLongerThanAReconnectionGivesNewIds() throws Exception {
        long[] now = {1_000_000};
        FeedWorld w = new FeedWorld(1);
        ScopedPool pool = new ScopedPool(ViewScope.PUBLIC, new PublicIds(), () -> now[0]);
        pool.delta(w, w.apply(MAPPER.readTree(hello()), 0));
        pool.delta(w, w.apply(MAPPER.readTree(full(1, player("Walker", "walker", PLATE))), 1_000));
        long id = pool.key("players", 7);
        pool.delta(w, w.lost());
        now[0] += ScopedPool.PENDING_MS;
        pool.delta(w, w.apply(MAPPER.readTree(hello()), 0));
        pool.delta(w, w.apply(MAPPER.readTree(full(2, player("Walker", "walker", PLATE))), 2_000));
        assertEquals(id, pool.key("players", 7), "back within the time");
        pool.delta(w, w.lost());
        now[0] += ScopedPool.PENDING_MS + 1;
        pool.delta(w, w.apply(MAPPER.readTree(hello()), 0));
        pool.delta(w, w.apply(MAPPER.readTree(full(3, player("Walker", "walker", PLATE))), 3_000));
        assertNotEquals(id, pool.key("players", 7), "too late: a new id");
    }

    @Test
    void aRebuildKeepsWhatThePlayerWears() throws Exception {
        FeedWorld w = new FeedWorld(1);
        ScopedPool pool = new ScopedPool(ViewScope.PUBLIC, new PublicIds());
        pool.delta(w, w.apply(MAPPER.readTree(hello()), 0));
        pool.delta(w, w.apply(MAPPER.readTree(full(1, player("Walker", "walker", HELMET))), 1_000));
        long id = pool.key("players", 7);
        pool.delta(w, w.apply(MAPPER.readTree(full(2, player("Walker", "walker", PLATE))), 2_000));
        pool.rebuild(w);
        assertEquals(id, pool.key("players", 7));
        JsonNode seed = MAPPER.valueToTree(pool.seed(w).get("players").fullRows());
        assertEquals(PLATE, seed.get(0).get(WORN).asString());
    }
}
