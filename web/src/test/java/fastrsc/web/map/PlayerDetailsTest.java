package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What a player holds ({@link WorldWire.Details}) reaches only a viewer whose scope lets it ({@link ViewScope#details})
 * and that inspects that player: staff, never an anonymous viewer, and the feed is asked only for those players.
 */
class PlayerDetailsTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    /** What the feed says Alpha and Wilder hold, which an anonymous viewer may never be sent. */
    private static final List<String> SECRETS = List.of("Alpha", "Wilder", "\"inv\"", "\"bank\"", "details");

    private final FeedWorld world = new FeedWorld(1);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private final List<Set<Long>> asked = new CopyOnWriteArrayList<>();

    private void publish(String frame) {
        hub.publish(world, world.apply(MAPPER.readTree(frame), 1_000));
    }

    private void publish(WorldWire.Details d) {
        // Through the bytes the feed writes, as the service reads them.
        WorldWire.Frame f = new WorldWire.Decoder().decode(WorldWire.details(d.tick(), d.players()));
        hub.publish(world, world.apply(f, 1_000));
    }

    private static String player(int key, int x, int z, String name, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private void start() {
        world.askWith(asked::add);
        publish("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + COLUMNS + "}}");
        publish("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":["
                + player(0, 120, 648, "Alpha", 0) + "," + player(1, 200, 200, "Wilder", 1) + "]}}}");
    }

    private static WorldWire.PlayerDetails holds(long key, String name, long coins) {
        return new WorldWire.PlayerDetails(
                key,
                name,
                List.of(new WorldWire.Held(10, coins, 0), new WorldWire.Held(1277, 1, WorldWire.HELD_WIELDED)),
                List.of(new WorldWire.Held(546, 300, 0)));
    }

    /** The {@code details} frames a viewer was sent, reading every frame within {@code ms} of the last. */
    private static List<JsonNode> details(Viewer v, long ms) throws InterruptedException {
        return details(v.sent, ms);
    }

    private static List<JsonNode> details(LayerViewer v, long ms) throws InterruptedException {
        return details(v.sent, ms);
    }

    private static List<JsonNode> details(java.util.concurrent.BlockingQueue<String> sent, long ms)
            throws InterruptedException {
        List<JsonNode> out = new ArrayList<>();
        for (String f; (f = sent.poll(ms, TimeUnit.MILLISECONDS)) != null; ) {
            JsonNode n = MAPPER.readTree(f);
            if (n.get("e").asString().equals("details")) {
                out.add(n.get("d"));
            }
        }
        return out;
    }

    @Test
    void staffInspectingAPlayerAreSentWhatItHoldsEachTimeTheFeedSendsIt() throws Exception {
        start();
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
        Viewer idle = new Viewer(true);
        hub.join(Subs.of(idle.client), "idle", WorldHub.FIRST);
        details(staff, 200);

        hub.inspect(s, 0);
        assertEquals(Set.of(0L), asked.getLast(), "the feed is asked for the player inspected");
        publish(new WorldWire.Details(101, List.of(holds(0, "Alpha", 25))));
        List<JsonNode> got = details(staff, 300);
        assertEquals(1, got.size(), got.toString());
        assertEquals(
                MAPPER.readTree("{\"world\":1,\"key\":0,\"inv\":[[10,25,0],[1277,1,2]],\"bank\":[[546,300,0]]}"),
                got.getFirst());
        assertEquals(List.of(), details(idle, 200), "a viewer inspecting nobody is sent nobody's");

        // A second viewer inspecting the player is sent what the feed last said at once.
        Viewer late = new Viewer(true);
        WorldHub.Watcher l = hub.join(Subs.of(late.client), "late", WorldHub.FIRST);
        details(late, 200);
        hub.inspect(l, 0);
        assertEquals(25, details(late, 200).getFirst().get("inv").get(0).get(1).asInt());

        // The wilderness hides nothing from staff.
        hub.inspect(s, 1);
        assertEquals(Set.of(0L, 1L), asked.getLast());
        publish(new WorldWire.Details(102, List.of(holds(1, "Wilder", 7))));
        assertEquals(1, details(staff, 300).getFirst().get("key").asInt());

        // Gone: the player logs out, and the feed says so.
        hub.inspect(s, 0);
        publish("{\"e\":\"tick\",\"d\":{\"tick\":103,\"players\":{\"r\":[0]}}}");
        publish(new WorldWire.Details(103, List.of(new WorldWire.PlayerDetails(0, null, List.of(), List.of()))));
        List<JsonNode> gone = details(staff, 300);
        assertEquals(MAPPER.readTree("{\"world\":1,\"key\":0,\"gone\":true}"), gone.getLast(), gone.toString());
        assertNull(world.details(0));

        // Inspecting nobody, and leaving, stop the asking.
        hub.inspect(s, -1);
        hub.leave(l);
        assertEquals(Set.of(), asked.getLast());
    }

    /**
     * A Moderator inspecting an Admin who turns invisible is sent nothing more of the Admin's, not even its logout; and a
     * Player Moderator is never sent what anyone holds.
     */
    @Test
    void aJuniorGroupIsSentNothingOfInvisibleSeniorStaffNorAPlayerModeratorAnything() throws Exception {
        world.askWith(asked::add);
        publish("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + COLUMNS + "}}");
        String admin = "[0,0,120,648,\"Admin\",2,null,10,10,3,\"" + LOOK + "\",null,null,null,null,null,null,null,%s,1]";
        publish("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":[" + admin.formatted("null")
                + "]}}}");
        Viewer mod = new Viewer(true);
        WorldHub.Watcher m = hub.join(Subs.of(mod.client), "mod",
                ViewScope.staff(StaffScope.of(fastrsc.server.staff.StaffRules.MOD,
                        FakeSessions.reads(fastrsc.server.staff.StaffRules.MOD)), Set.of()), WorldHub.FIRST);
        Viewer pmod = new Viewer(true);
        WorldHub.Watcher pm = hub.join(Subs.of(pmod.client), "pmod",
                ViewScope.staff(StaffScope.of(fastrsc.server.staff.StaffRules.PLAYER_MOD,
                        FakeSessions.reads(fastrsc.server.staff.StaffRules.PLAYER_MOD)), Set.of()), WorldHub.FIRST);
        details(mod, 200);
        details(pmod, 200);
        hub.inspect(m, 0);
        hub.inspect(pm, 0);
        assertEquals(List.of(MAPPER.readTree("{\"world\":1,\"key\":0,\"none\":true}")), details(pmod, 200),
                "a Player Moderator is told none will come");
        publish(new WorldWire.Details(101, List.of(holds(0, "Admin", 25))));
        assertEquals(25, details(mod, 300).getFirst().get("inv").get(0).get(1).asInt(), "a Moderator is sent them");

        publish("{\"e\":\"tick\",\"d\":{\"tick\":102,\"players\":{\"u\":[" + admin.formatted("4") + "]}}}");
        assertEquals(Set.of(), asked.getLast(), "invisible: the feed is asked no more");
        publish(new WorldWire.Details(102, List.of(holds(0, "Admin", 26))));
        publish("{\"e\":\"tick\",\"d\":{\"tick\":103,\"players\":{\"r\":[0]}}}");
        publish(new WorldWire.Details(103, List.of(new WorldWire.PlayerDetails(0, null, List.of(), List.of()))));
        assertEquals(List.of(), details(mod, 300), "nor what it holds, nor when it left");
        assertEquals(List.of(), details(pmod, 200));
    }

    @Test
    void anAnonymousViewerIsNeverSentWhatAPlayerHoldsNorMakesTheFeedAsk() throws Exception {
        start();
        AnonymousViewer anon = new AnonymousViewer(hub, SECRETS);
        anon.nextWorld();
        Long alpha = anon.keyOf(LOOK);
        assertNotNull(alpha, "Alpha is shown to the public");
        // By its public id, by the feed's keys of Alpha and of Wilder (whom it is never sent), and by nonsense.
        for (long key : List.of(alpha, 0L, 1L, -5L, 1L << 40)) {
            hub.inspect(anon.watcher, key);
        }
        assertTrue(asked.isEmpty() || asked.getLast().isEmpty(), "the feed is asked for nobody: " + asked);

        // Staff ask for both; the anonymous viewer, still inspecting, is sent neither.
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
        hub.inspect(s, 0);
        publish(new WorldWire.Details(101, List.of(holds(0, "Alpha", 25), holds(1, "Wilder", 7))));
        hub.inspect(anon.watcher, alpha);
        publish(new WorldWire.Details(102, List.of(holds(0, "Alpha", 26))));
        publish(new WorldWire.Details(103, List.of(new WorldWire.PlayerDetails(0, null, List.of(), List.of()))));
        anon.drainQuiet();
        for (String f : anon.frames) {
            assertTrue(!f.contains("\"details\""), "an anonymous viewer was sent details: " + f);
        }
        assertEquals(3, details(staff, 300).size(), "staff were sent Alpha's twice, then its going");
    }

    @Test
    void theJsonFeedsDetailsReadAsTheBinaryOnes() {
        start();
        world.watch(Set.of(0L, 1L, 9L));
        WorldWire.PlayerDetails alpha = holds(0, "Alpha", 25);
        world.apply(
                MAPPER.readTree("{\"e\":\"details\",\"d\":{\"tick\":101,\"players\":[{\"key\":0,\"name\":\"Alpha\","
                        + "\"inv\":[[10,25,0],[1277,1,2]],\"bank\":[[546,300,0]]},{\"key\":1,\"name\":null}]}}"),
                1_000);
        assertEquals(alpha, world.details(0));
        WorldWire.@Nullable PlayerDetails wilder = world.details(1);
        assertNull(wilder, "a gone record holds nothing");
        // A record of a key the world holds no player at is passed over.
        world.apply(new WorldWire.Details(102, List.of(holds(9, "Nobody", 1))), 1_000);
        assertNull(world.details(9));
    }

    /**
     * A record is kept only while its player is watched: once nobody inspects it, inspecting it again waits for the
     * feed's fresh record rather than being sent the old one.
     */
    @Test
    void aPlayerNoLongerWatchedIsSentTheFeedsFreshRecordNotAnOldOne() throws Exception {
        start();
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
        details(staff, 200);
        hub.inspect(s, 0);
        publish(new WorldWire.Details(101, List.of(holds(0, "Alpha", 25))));
        assertEquals(1, details(staff, 300).size());

        hub.inspect(s, -1);
        assertNull(world.details(0), "dropped with the watch");
        // A record the feed sent before it took the watch's end is not kept either.
        publish(new WorldWire.Details(102, List.of(holds(0, "Alpha", 26))));
        assertNull(world.details(0));
        hub.inspect(s, 0);
        assertEquals(List.of(), details(staff, 200), "nothing old sent at once");
        publish(new WorldWire.Details(103, List.of(holds(0, "Alpha", 30))));
        assertEquals(30, details(staff, 300).getFirst().get("inv").get(0).get(1).asInt());
    }

    /**
     * A session's viewer is told at once when a player's details will not come: an owner inspecting another's
     * character, staff at a feed that takes no watch. Staff at a feed that does are told nothing until they come.
     */
    @Test
    void aSessionIsToldAtOnceWhenNoDetailsWillCome() throws Exception {
        start();
        LayerViewer owner = new LayerViewer();
        WorldHub.Watcher o = hub.joinOwner(Subs.of(owner.client), "owner", Set.of("Alpha"), WorldHub.FIRST);
        details(owner, 200);
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
        details(staff, 200);

        hub.inspect(s, 0);
        assertEquals(List.of(), details(staff, 200), "they will come");

        // Wilder is not the owner's: by whatever key the owner names it, none will come.
        for (long key : List.of(1L, 77L)) {
            hub.inspect(o, key);
            assertEquals(
                    List.of(MAPPER.readTree("{\"world\":1,\"key\":" + key + ",\"none\":true}")), details(owner, 200));
        }

        world.takesWatch(false);
        hub.inspect(s, 1);
        assertEquals(List.of(MAPPER.readTree("{\"world\":1,\"key\":1,\"none\":true}")), details(staff, 200));
    }

    /**
     * The player a viewer's pointer rests on is watched ahead of a click and the viewer sent its record as it comes, so
     * the card opened on it is filled at once; inspected then, the record kept goes at once again.
     */
    @Test
    void aPeekedPlayerIsWatchedAheadAndSentAtOnceWhenInspected() throws Exception {
        start();
        Viewer staff = new Viewer(true);
        WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
        details(staff, 200);

        hub.peek(s, 1);
        assertEquals(Set.of(1L), asked.getLast(), "the feed is asked for the player under the pointer");
        publish(new WorldWire.Details(101, List.of(holds(1, "Wilder", 7))));
        List<JsonNode> peeked = details(staff, 200);
        assertEquals(1, peeked.size(), "a peek is sent the record: " + peeked);
        assertEquals(1, peeked.getFirst().get("key").asInt());

        hub.inspect(s, 1);
        List<JsonNode> got = details(staff, 200);
        assertEquals(1, got.size(), got.toString());
        assertEquals(7, got.getFirst().get("inv").get(0).get(1).asInt());

        hub.peek(s, 0);
        assertEquals(Set.of(0L, 1L), asked.getLast());
        hub.peek(s, -1);
        assertEquals(Set.of(1L), asked.getLast());

        // A player whose record is held already, another viewer inspecting it, is sent at once when peeked at.
        Viewer other = new Viewer(true);
        WorldHub.Watcher o = hub.join(Subs.of(other.client), "other", WorldHub.FIRST);
        details(other, 200);
        hub.peek(o, 1);
        List<JsonNode> held = details(other, 200);
        assertEquals(1, held.size(), held.toString());
        assertEquals(7, held.getFirst().get("inv").get(0).get(1).asInt());

        // An anonymous viewer's peek asks for nobody.
        AnonymousViewer anon = new AnonymousViewer(hub, SECRETS);
        anon.nextWorld();
        hub.peek(anon.watcher, anon.keyOf(LOOK));
        assertEquals(Set.of(1L), asked.getLast());
    }
}
