package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.ArrayList;
import java.util.List;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The action bubbles (the item over a player's head as it mines, fishes and so on) as each audience is sent them: every
 * player near one in the game sees it, so the public is sent a player's bubble with its tick, in the frame it comes in,
 * as staff are; but only of a row the public is sent. No bubble of a player in the wilderness or the hidden area, opted
 * out or invisible reaches it, and none goes with a player as it steps into the wilderness.
 */
class PublicActionBubblesTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    private static final List<String> NAMES = List.of("P1", "P2", "P3", "P4", "P5");
    private static final int BUBBLE = WorldWire.BUBBLE;
    private static final int BUBBLE_TICK = WorldWire.BUBBLE_TICK;
    /** An item the game shows over a miner's head: a pickaxe's id is all the map needs. */
    private static final long PICKAXE = 156;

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

    /** A patch of a player's bubble, as the feed sends it: the item and the tick it was shown on. */
    private static String bubble(int key, long item, long tick) {
        return "[" + key + "," + BUBBLE + "," + item + "," + BUBBLE_TICK + "," + tick + "]";
    }

    @Test
    void thePublicIsSentTheBubbleOfAPlayerItIsSentAndOfNoOther() throws Exception {
        Feed f = new Feed();
        AnonymousViewer anon = new AnonymousViewer(f.hub, NAMES);
        anon.nextWorld();
        Viewer staff = new Viewer(true);
        f.hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        staff.next("world");
        f.tick("\"full\":true,\"players\":{\"u\":["
                + player(1, 200, 650, "miner", 0) + ","
                + player(2, 205, 650, "hider", 2) + ","
                + player(3, 220, 300, "wilder", 1) + ","
                + player(4, 210, 655, "staff", 4) + ","
                + player(5, 300, 428, "margin", 0) + "]}");
        anon.nextWorld();
        staff.next("world");
        assertEquals(1, anon.rows.get("players").size(), "the miner alone: " + anon.rows);
        long miner = anon.keyOf("miner");

        // The hidden players mine: no frame for the public, every bubble for staff.
        long hidden = f.tick + 1;
        f.tick("\"players\":{\"p\":[" + bubble(2, PICKAXE, hidden) + "," + bubble(3, PICKAXE, hidden) + ","
                + bubble(4, PICKAXE, hidden) + "," + bubble(5, PICKAXE, hidden) + "]}");
        anon.drainQuiet();
        assertEquals(
                4,
                staff.next("world").path("players").path("p").size(),
                "staff see the opted-out, wilderness, invisible and hidden-area players' bubbles");

        long shown = f.tick + 1;
        f.tick("\"players\":{\"p\":[" + bubble(1, PICKAXE, shown) + "]}");
        JsonNode frame = anon.nextWorld();
        assertEquals(
                MAPPER.readTree("[[" + miner + "," + BUBBLE + "," + PICKAXE + "," + BUBBLE_TICK + "," + shown + "]]"),
                frame.path("players").path("p"),
                "the miner's bubble, in the frame of its tick, under the public's id: " + frame);
        assertEquals(List.of(PICKAXE, shown), pair(anon.rows.get("players").get(miner)));
        assertEquals(
                MAPPER.readTree("[[1," + BUBBLE + "," + PICKAXE + "," + BUBBLE_TICK + "," + shown + "]]"),
                staff.next("world").path("players").path("p"),
                "staff's the same, under the feed's key");

        // A bubble as the miner steps into the wilderness: the row goes, the bubble with it.
        long stepped = f.tick + 1;
        f.tick("\"players\":{\"p\":[[1,3,300,16," + PICKAXE + ",17," + stepped + ",18,1]]}");
        JsonNode gone = anon.nextWorld();
        assertEquals(MAPPER.readTree("[" + miner + "]"), gone.path("players").path("r"), "the miner is gone: " + gone);
        assertEquals(0, gone.path("players").path("p").size(), "and no patch of its bubble: " + gone);
        assertNull(anon.keyOf("miner"));
    }

    private static List<@Nullable Object> pair(@Nullable List<@Nullable Object> row) {
        List<@Nullable Object> out = new ArrayList<>();
        out.add(row != null && BUBBLE < row.size() ? row.get(BUBBLE) : null);
        out.add(row != null && BUBBLE_TICK < row.size() ? row.get(BUBBLE_TICK) : null);
        return out;
    }
}
