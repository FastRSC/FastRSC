package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The teleport bubbles as each audience is sent them: staff every one the feed sends, with its flags, one a tile and
 * kind; a public viewer only those on a tile outside the hidden area none of whose records gives away a player in the
 * wilderness or the hidden area, opted out or invisible, and without their flags or that player's tile. A bubble goes in the frame of its tick, even one that changes nothing else, and never in a seed.
 */
class PublicBubblesTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";

    private static String player(int key, int x, int z, String look, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"P" + key + "\",2,null,10,10,3,\"" + look
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private static final class Feed {
        final FeedWorld world = new FeedWorld(1);
        final WorldHub hub =
                new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER, new PublicIds(), WorldHub.DEFLATE_TICKS);
        long tick;

        Feed() {
            hub.publish(world, world.apply(MAPPER.readTree(HELLO), 0));
        }

        void tick(String body) {
            tick++;
            String frame = "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + (body.isEmpty() ? "" : "," + body) + "}}";
            hub.publish(world, world.apply(MAPPER.readTree(frame), tick * 640));
        }
    }

    private static List<List<Long>> bubbles(JsonNode world) {
        List<List<Long>> out = new ArrayList<>();
        for (JsonNode b : world.path("bubbles")) {
            List<Long> one = new ArrayList<>();
            b.forEach(v -> one.add(v.asLong()));
            out.add(one);
        }
        return out;
    }

    @Test
    void thePublicIsSentABubbleOnlyWhereARowWouldBeAndNeverInASeed() throws Exception {
        Feed f = new Feed();
        AnonymousViewer anon = new AnonymousViewer(f.hub, List.of("P1", "P2", "P3"));
        anon.nextWorld();
        Viewer staff = new Viewer(true);
        f.hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        staff.next("world");
        f.tick("\"full\":true,\"players\":{\"u\":[" + player(1, 200, 650, "walker", 0) + ","
                + player(2, 205, 650, "hider", 2) + "," + player(3, 220, 300, "wilder", 1) + "]}");
        anon.nextWorld();
        assertEquals(3, staff.next("world").get("players").get("u").size(), "staff are sent every player");

        List<List<Long>> sent = List.of(
                List.of(200L, 650L, 0L, 0L, 200L, 650L),
                List.of(230L, 650L, 1L, 0L, 226L, 652L),
                List.of(205L, 650L, 0L, 2L, 205L, 650L),
                List.of(206L, 651L, 1L, 4L, 210L, 655L),
                List.of(220L, 300L, 0L, 1L, 220L, 300L),
                List.of(210L, 440L, 1L, 1L, 210L, 426L),
                List.of(300L, 440L, 1L, 0L, 300L, 428L),
                List.of(100L, 200L, 0L, 0L, 100L, 445L),
                List.of(100L, 944L + 200L, 0L, 0L, 100L, 944L + 440L),
                List.of(240L, 660L, 0L, 0L, 238L, 662L),
                List.of(240L, 660L, 0L, 2L, 241L, 663L));
        f.tick("\"bubbles\":" + MAPPER.writeValueAsString(sent));
        JsonNode seen = anon.nextWorld();
        assertEquals(
                List.of(List.of(200L, 650L, 0L, 0L, 200L, 650L), List.of(230L, 650L, 1L, 0L, 230L, 650L)),
                bubbles(seen),
                "a frame of bubbles alone: the public's two, a teleport and a telegrab outside the hidden area, giving"
                        + " no one away and without the caster's tile; none of an opted-out player, invisible staff, a"
                        + " player in the wilderness or the hidden area's margin, on a tile of the hidden area on any"
                        + " floor, nor one sent a player at a time where any of them is hidden");
        assertEquals(
                List.of(
                        List.of(200L, 650L, 0L, 0L, 200L, 650L),
                        List.of(230L, 650L, 1L, 0L, 226L, 652L),
                        List.of(205L, 650L, 0L, 2L, 205L, 650L),
                        List.of(206L, 651L, 1L, 4L, 210L, 655L),
                        List.of(220L, 300L, 0L, 1L, 220L, 300L),
                        List.of(210L, 440L, 1L, 1L, 210L, 426L),
                        List.of(300L, 440L, 1L, 0L, 300L, 428L),
                        List.of(100L, 200L, 0L, 0L, 100L, 445L),
                        List.of(100L, 944L + 200L, 0L, 0L, 100L, 944L + 440L),
                        List.of(240L, 660L, 0L, 2L, 238L, 662L)),
                bubbles(staff.next("world")),
                "staff are sent every bubble with its flags, one a tile and kind, its records' flags joined");

        f.tick("\"bubbles\":[[205,650,0,2,205,650],[100,200,1,0,100,200]]");
        anon.drainQuiet();
        assertEquals(
                List.of(List.of(205L, 650L, 0L, 2L, 205L, 650L), List.of(100L, 200L, 1L, 0L, 100L, 200L)),
                bubbles(staff.next("world")),
                "no frame for the public of hidden bubbles alone, as staff get theirs");

        f.tick("\"players\":{\"p\":[[1,2,201]]},\"bubbles\":[[200,650,0,0,200,650]]");
        AnonymousViewer late = new AnonymousViewer(f.hub, List.of("P1", "P2", "P3"));
        JsonNode seed = late.nextWorld();
        assertTrue(seed.get("full").asBoolean());
        assertFalse(seed.has("bubbles"), "a seed carries no bubble: " + seed);
        Viewer lateStaff = new Viewer(true);
        f.hub.join(Subs.of(lateStaff.client), "token2", WorldHub.FIRST);
        assertFalse(lateStaff.next("world").has("bubbles"), "nor staff's");
        assertEquals(
                List.of(List.of(200L, 650L, 0L, 0L, 200L, 650L)),
                bubbles(anon.nextWorld()),
                "with a step, in its frame");
        assertEquals(3, anon.bubbles.size());
        late.drainQuiet();
    }

    @Test
    void aFeedFrameWithABubbleOutOfRangeIsRefused() {
        FeedWorld w = new FeedWorld(1);
        w.apply(MAPPER.readTree(HELLO), 0);
        w.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true}}"), 0);
        for (String bad : List.of(
                "[[-1,650,0,0,200,650]]",
                "[[200,650,0,0,-1,650]]",
                "[[200,650,0,0]]",
                "[[200,\"650\",0,0,200,650]]",
                "[200]")) {
            assertThrows(
                    FeedWorld.BadFrame.class,
                    () -> w.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"bubbles\":" + bad + "}}"), 0),
                    bad);
        }
        WorldWire.Tick t = new WorldWire.Tick(
                3, false, java.util.Map.of(), List.of(), List.of(new WorldWire.Bubble(200, 650, -1, 0, 200, 650)));
        assertThrows(FeedWorld.BadFrame.class, () -> w.apply(t, 0), "a binary frame's bubble of a kind below 0");
    }
}
