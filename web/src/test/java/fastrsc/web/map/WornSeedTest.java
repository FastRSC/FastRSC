package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What a viewer is sent of a player's worn items, by every path a page starts from: a fresh viewer's seed, public and
 * staff, after the items changed; a seed after the feed was lost and read again; a rebuild; and a service restarted,
 * which takes back each login's public id ({@link KeptIds}), so a page whose socket comes back to it finds the player
 * it had selected under the id it had, wearing what it wears now.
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

    private static void publish(WorldHub hub, FeedWorld w, String frame) {
        hub.publish(w, w.apply(MAPPER.readTree(frame), 1_000));
    }

    /** A world whose player first wore a helmet and now wears a plate body too. */
    private static FeedWorld worldWearingPlate(WorldHub hub, FeedWorld w) {
        publish(hub, w, hello());
        publish(hub, w, full(1, player("Walker", "walker", HELMET)));
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[7," + WORN + ",\"" + PLATE + "\"]]}}}");
        return w;
    }

    private static @Nullable Object staffWorn(Viewer staff) throws InterruptedException {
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
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(hub, w);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
        anon.nextWorld();
        assertEquals(PLATE, publicWorn(anon), "the public's seed");
        Viewer staff = new Viewer(true);
        hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        assertEquals(PLATE, staffWorn(staff), "staff's seed");
    }

    /**
     * A feed lost and read again: the world is emptied, and its first full snapshot brings each login back under its
     * id, wearing what it wears now; another player at the index has a new one.
     */
    @Test
    void aFeedLostAndReadAgainSeedsWhatThePlayerWearsNow() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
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

    /**
     * An id taken back is its login's alone: one the first full snapshot does not show is dropped, so the same name at
     * the key later is a new login; one the snapshot shows hidden waits under its id until it is in sight.
     */
    @Test
    void anIdTakenBackIsItsLoginsAlone() throws Exception {
        FeedWorld before = new FeedWorld(1);
        WorldHub old = new WorldHub(List.of(before), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(old, before);
        AnonymousViewer watching = new AnonymousViewer(old, List.of("Walker"));
        watching.nextWorld();
        long id = watching.keyOf("walker");
        KeptIds kept = old.keptIds(System.currentTimeMillis());

        FeedWorld absent = new FeedWorld(1);
        WorldHub a = new WorldHub(List.of(absent), ViewScope.PUBLIC, MAPPER);
        a.restoreIds(kept);
        AnonymousViewer va = new AnonymousViewer(a, List.of("Walker"));
        va.nextWorld();
        publish(a, absent, hello());
        publish(a, absent, "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true}}");
        publish(
                a,
                absent,
                "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"u\":[" + player("Walker", "walker", PLATE) + "]}}}");
        va.nextWorld();
        assertNotEquals(id, va.keyOf("walker"), "not in the first snapshot: a login after it has a new id");

        FeedWorld hidden = new FeedWorld(1);
        WorldHub h = new WorldHub(List.of(hidden), ViewScope.PUBLIC, MAPPER);
        h.restoreIds(kept);
        AnonymousViewer vh = new AnonymousViewer(h, List.of("Walker"));
        vh.nextWorld();
        publish(h, hidden, hello());
        publish(h, hidden, full(1, player("Walker", "walker", PLATE, 2)));
        publish(h, hidden, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[7,18,null]]}}}");
        vh.nextWorld();
        assertEquals(id, vh.keyOf("walker"), "opted out through the snapshot, back under its id");
        assertEquals(PLATE, publicWorn(vh));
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

    /**
     * A restart of the service: the stopping one leaves its ids, the next takes them back before any frame and is fed
     * the worlds afresh, a full snapshot first. A login still at its index under the same name keeps its id and is sent
     * wearing what it wears now; another login at the index, or a service given no ids, gives a new one.
     */
    @Test
    void aRestartedServiceKeepsEachLoginsIdAndSendsWhatItWearsNow(@TempDir Path dir) throws Exception {
        FeedWorld before = new FeedWorld(1);
        WorldHub old = new WorldHub(List.of(before), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(old, before);
        AnonymousViewer watching = new AnonymousViewer(old, List.of("Walker"));
        watching.nextWorld();
        long id = watching.keyOf("walker");
        Path file = dir.resolve("public-ids.json");
        old.keptIds(System.currentTimeMillis()).save(file, MAPPER);
        String saved = Files.readString(file);
        assertFalse(saved.contains("Walker"), "no name in the file: " + saved);

        KeptIds kept = KeptIds.take(file, MAPPER, System.currentTimeMillis());
        assertNotNull(kept);
        assertFalse(Files.exists(file), "taken once");
        FeedWorld after = new FeedWorld(1);
        WorldHub restarted = new WorldHub(List.of(after), ViewScope.PUBLIC, MAPPER);
        restarted.restoreIds(kept);
        AnonymousViewer back = new AnonymousViewer(restarted, List.of("Walker"));
        back.nextWorld();
        publish(restarted, after, hello());
        publish(restarted, after, full(1, player("Walker", "walker", PLATE)));
        back.nextWorld();
        assertEquals(id, back.keyOf("walker"), "the login's id, as before the restart");
        assertEquals(PLATE, publicWorn(back), "wearing what it wears now");
        AnonymousViewer fresh = new AnonymousViewer(restarted, List.of("Walker"));
        fresh.nextWorld();
        assertEquals(id, fresh.keyOf("walker"));
        assertEquals(PLATE, publicWorn(fresh));

        FeedWorld other = new FeedWorld(1);
        WorldHub otherHub = new WorldHub(List.of(other), ViewScope.PUBLIC, MAPPER);
        otherHub.restoreIds(old.keptIds(System.currentTimeMillis()));
        AnonymousViewer newcomer = new AnonymousViewer(otherHub, List.of("Walker", "Newcomer"));
        newcomer.nextWorld();
        publish(otherHub, other, hello());
        publish(otherHub, other, full(1, player("Newcomer", "newcomer", PLATE)));
        newcomer.nextWorld();
        Long now = newcomer.keyOf("newcomer");
        assertNotNull(now);
        assertNotEquals(id, now, "another login at the index: a new id");

        FeedWorld none = new FeedWorld(1);
        WorldHub unkept = new WorldHub(List.of(none), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer plain = new AnonymousViewer(unkept, List.of("Walker"));
        plain.nextWorld();
        publish(unkept, none, hello());
        publish(unkept, none, full(1, player("Walker", "walker", PLATE)));
        plain.nextWorld();
        assertNotEquals(id, plain.keyOf("walker"), "no ids kept: a new id");
        assertEquals(PLATE, publicWorn(plain));
    }

    @Test
    void idsSavedLongAgoOrUnreadableAreNotTakenBack(@TempDir Path dir) throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        worldWearingPlate(hub, w);
        Path file = dir.resolve("public-ids.json");
        long saved = 1_000_000;
        hub.keptIds(saved).save(file, MAPPER);
        assertNull(KeptIds.take(file, MAPPER, saved + KeptIds.KEPT_MS + 1), "too old");
        assertFalse(Files.exists(file), "and deleted");
        hub.keptIds(saved).save(file, MAPPER);
        assertNotNull(KeptIds.take(file, MAPPER, saved + KeptIds.KEPT_MS), "within its time");
        Files.writeString(file, "{not json");
        assertNull(KeptIds.take(file, MAPPER, saved));
        assertFalse(Files.exists(file));
        assertNull(KeptIds.take(file, MAPPER, saved), "none");
    }
}
