package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The live ticks' times and the memory as each audience is sent them: staff as the feed sends them, the public without
 * the players online the feed counts with each tick (it holds invisible staff); in each tick frame, even one that
 * changes nothing else; and in a seed, the last {@link FeedWorld#TIMES_KEPT_MS} of them, so a new viewer's graph starts
 * full. The hello names the game tick.
 */
class TickTimesTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    private static String hello(int tickMs) {
        return "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"tickMs\":" + tickMs
                + ",\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    }

    private static FeedWorld.Change apply(FeedWorld w, String frame) {
        return w.apply(MAPPER.readTree(frame), 1_000);
    }

    @Test
    void eachAudienceIsSentTheTicksAndANewViewerTheLastOnes() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER, new PublicIds(), WorldHub.DEFLATE_TICKS);
        Viewer staff = new Viewer(true);
        Viewer anon = new Viewer(false);
        hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        hub.join(Subs.of(anon.client), null, WorldHub.FIRST);
        hub.publish(w, apply(w, hello(430)));
        hub.publish(w, apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":10,\"full\":true}}"));
        staff.next("world");
        anon.next("world");
        hub.publish(
                w,
                apply(
                        w,
                        "{\"e\":\"tick\",\"d\":{\"tick\":11,\"ticks\":[[10,2500,40,96,3]],"
                                + "\"memory\":[[10,300000,500000,2,1,null]]}}"));
        JsonNode s = staff.next("world");
        assertEquals("[[10,2500,40,96,3]]", s.get("ticks").toString(), "staff: the players online too");
        assertEquals("[[10,300000,500000,2,1,null]]", s.get("memory").toString());
        JsonNode a = anon.next("world");
        assertEquals("[[10,2500,40,96,null]]", a.get("ticks").toString(), "the public: no count of players");
        assertEquals("[[10,300000,500000,2,1,null]]", a.get("memory").toString());

        hub.publish(w, apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":12,\"ticks\":[[11,2600,0,null,3]]}}"));
        assertEquals("[[11,2600,0,null,null]]", anon.next("world").get("ticks").toString(), "a frame of nothing else");

        Viewer late = new Viewer(false);
        hub.join(Subs.of(late.client), null, WorldHub.FIRST);
        assertEquals(430, late.hellos.take().tickMs(), "the hello names the tick");
        JsonNode seed = late.next("world");
        assertTrue(seed.get("full").asBoolean());
        assertEquals(
                "[[10,2500,40,96,null],[11,2600,0,null,null]]",
                seed.get("ticks").toString(),
                "the seed's history");
        assertEquals(1, seed.get("memory").size());
        Viewer lateStaff = new Viewer(true);
        hub.join(Subs.of(lateStaff.client), "token2", WorldHub.FIRST);
        assertEquals(
                "[[10,2500,40,96,3],[11,2600,0,null,3]]",
                lateStaff.next("world").get("ticks").toString());
    }

    /** Ticks older than {@link FeedWorld#TIMES_KEPT_MS} by the hello's tick are let go, and so is all of it with the feed. */
    @Test
    void theWorldKeepsTheLastTimesOnly() {
        FeedWorld w = new FeedWorld(1);
        apply(w, hello(500));
        apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true}}");
        long kept = FeedWorld.TIMES_KEPT_MS / 500;
        for (long t = 2; t <= kept + 50; t++) {
            apply(
                    w,
                    "{\"e\":\"tick\",\"d\":{\"tick\":" + t + ",\"ticks\":[[" + (t - 1) + ",1000,0,1,1]],\"memory\":[["
                            + (t - 1) + ",1,2,0,0,null]]}}");
        }
        assertEquals(kept, w.ticksKept().size(), "the last 90 s of 500 ms ticks");
        assertEquals(50, w.ticksKept().getFirst().tick());
        assertEquals(w.ticksKept().size(), w.memoryKept().size());
        w.lost();
        assertEquals(List.of(), w.ticksKept());
        assertEquals(List.of(), w.memoryKept());
    }

    /** A record the wire could not carry, or of a tick after its frame's, is refused with its frame. */
    @Test
    void aRecordOutOfRangeIsRefused() {
        for (String bad : List.of(
                "\"ticks\":[[13,1,0,0,0]]",
                "\"ticks\":[[11,-1,0,0,0]]",
                "\"ticks\":[[11,1,0,0]]",
                "\"ticks\":[[11,1,null,0,0]]",
                "\"memory\":[[11,1,1,1,-2,null]]",
                "\"memory\":[[11,1,\"x\",1,1,null]]")) {
            FeedWorld w = new FeedWorld(1);
            apply(w, hello(640));
            apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":10,\"full\":true}}");
            assertThrows(
                    FeedWorld.BadFrame.class, () -> apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":12," + bad + "}}"), bad);
            assertEquals(10, w.tick(), bad);
        }
        WorldWire.Tick t = new WorldWire.Tick(
                5,
                false,
                java.util.Map.of(),
                List.of(),
                List.of(),
                List.of(new WorldWire.TickTime(6, 1, 0, 0, 0)),
                List.of());
        FeedWorld w = new FeedWorld(1);
        apply(w, hello(640));
        apply(w, "{\"e\":\"tick\",\"d\":{\"tick\":4,\"full\":true}}");
        assertThrows(FeedWorld.BadFrame.class, () -> w.apply(t, 0), "a binary frame's too");
    }
}
