package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.List;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The projectiles as each audience is sent them: each whose caster and victim the audience holds the rows of, named by
 * the keys it holds them under. The public is sent none from or at a player opted out, in the wilderness or invisible,
 * nor from or at a mob in the hidden area, as it is sent no row of theirs. A projectile goes in the frame of its tick,
 * even one that changes nothing else, and never in a seed.
 */
class PublicProjectilesTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";

    private static String player(int key, int x, int z, String look, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"P" + key + "\",2,null,10,10,3,\"" + look
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private static String npc(int key, int x, int z) {
        return "[" + key + ",11," + x + "," + z + ",\"Man\",0,null,7,7,9]";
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

    private static List<List<Object>> projectiles(JsonNode world) {
        List<List<Object>> out = new ArrayList<>();
        for (JsonNode p : world.path("projectiles")) {
            out.add(List.of(p.get(0).asString(), p.get(1).asLong(), p.get(2).asString(), p.get(3).asLong(),
                    p.get(4).asLong()));
        }
        return out;
    }

    @Test
    void thePublicIsSentAProjectileOnlyBetweenMobsItHoldsAndNeverInASeed() throws Exception {
        Feed f = new Feed();
        AnonymousViewer anon = new AnonymousViewer(f.hub, List.of("P1", "P2", "P3", "P4"));
        anon.nextWorld();
        Viewer staff = new Viewer(true);
        f.hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        staff.next("world");
        f.tick("\"full\":true,\"players\":{\"u\":[" + player(1, 200, 650, "walker", 0) + ","
                + player(2, 205, 650, "hider", 2) + "," + player(3, 220, 300, "wilder", 1) + ","
                + player(4, 206, 651, "staff", 4) + "]},\"npcs\":{\"u\":[" + npc(0, 202, 650) + ","
                + npc(1, 100, 200) + "]}");
        anon.nextWorld();
        staff.next("world");
        Long walker = anon.keyOf("walker");
        assertNotNull(walker);

        f.tick("\"projectiles\":[[\"players\",1,\"npcs\",0,2],[\"npcs\",0,\"players\",1,1],"
                + "[\"players\",2,\"npcs\",0,2],[\"players\",1,\"players\",3,1],[\"players\",4,\"players\",1,1],"
                + "[\"npcs\",1,\"players\",1,1],[\"players\",9,\"npcs\",0,2]]");
        assertEquals(
                List.of(List.of("players", walker, "npcs", 0L, 2L), List.of("npcs", 0L, "players", walker, 1L)),
                projectiles(anon.nextWorld()),
                "a frame of projectiles alone: the public's two, between a player and an NPC it is sent, the player"
                        + " under its public id; none from or at an opted-out player, a player in the wilderness,"
                        + " invisible staff or an NPC in the hidden area");
        assertEquals(
                List.of(
                        List.of("players", 1L, "npcs", 0L, 2L),
                        List.of("npcs", 0L, "players", 1L, 1L),
                        List.of("players", 2L, "npcs", 0L, 2L),
                        List.of("players", 1L, "players", 3L, 1L),
                        List.of("players", 4L, "players", 1L, 1L),
                        List.of("npcs", 1L, "players", 1L, 1L)),
                projectiles(staff.next("world")),
                "staff are sent every one between rows the feed holds, under the feed's keys");

        f.tick("\"projectiles\":[[\"players\",2,\"npcs\",0,2]]");
        anon.drainQuiet();
        assertEquals(
                List.of(List.of("players", 2L, "npcs", 0L, 2L)),
                projectiles(staff.next("world")),
                "no frame for the public of withheld projectiles alone, as staff get theirs");

        f.tick("\"players\":{\"p\":[[1,2,201]]},\"projectiles\":[[\"players\",1,\"npcs\",0,2]]");
        AnonymousViewer late = new AnonymousViewer(f.hub, List.of("P1", "P2", "P3", "P4"));
        assertFalse(late.nextWorld().has("projectiles"), "a seed carries no projectile");
        assertEquals(
                List.of(List.of("players", walker, "npcs", 0L, 2L)),
                projectiles(anon.nextWorld()),
                "with a step, in its frame");
        assertEquals(3, anon.projectiles.size());
        late.drainQuiet();
    }

    @Test
    void aFeedFrameWithAMalformedProjectileIsRefused() {
        FeedWorld w = new FeedWorld(1);
        w.apply(MAPPER.readTree(HELLO), 0);
        w.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true}}"), 0);
        for (String bad : List.of(
                "[[\"players\",-1,\"npcs\",0,2]]",
                "[[\"players\",1,\"npcs\",0,-2]]",
                "[[\"ground\",1,\"npcs\",0,2]]",
                "[[\"players\",1,\"npcs\",0]]",
                "[[\"players\",\"1\",\"npcs\",0,2]]",
                "[1]")) {
            assertThrows(
                    FeedWorld.BadFrame.class,
                    () -> w.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"projectiles\":" + bad + "}}"), 0),
                    bad);
        }
    }
}
