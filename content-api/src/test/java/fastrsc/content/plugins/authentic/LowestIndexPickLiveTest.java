package fastrsc.content.plugins.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * At the sites the recordings show it, the NPC a plugin picks is the one of the lowest index within the reach Jagex's
 * reached, a deliberate deviation (design §2, U189): the customs official at Brimhaven's gangplank searches the player
 * from up to 8 tiles, where upstream's search reaches 4 (BoatFromBrimhaven.java:78, Functions.java:609-627); and of the
 * two ogres at the north-west gate, the one of the lower index speaks, where upstream's takes the last in view order
 * (WatchTowerGateObstacles.java:77). On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LowestIndexPickLiveTest {

    private static final int USER = 10;

    private static Player player(GameWorld world, String name) {
        return world.onlinePlayer.apply(Logins.usernameToHash(name));
    }

    /** The NPCs of the id, by index. */
    private static List<Npc> npcs(GameWorld world, int id) {
        List<Npc> out = new ArrayList<>();
        for (Npc n : world.npcs) {
            if (n != null && n.id == id) {
                out.add(n);
            }
        }
        return out;
    }

    /** Puts the NPC on the tile, its walk put off; a move puts it last in its region's order (Region.java:173-196). */
    private static void put(GameWorld world, Npc n, int x, int y) {
        n.resetPath();
        n.x = x;
        n.y = y;
        n.lastMovement = world.gameTime();
        world.regions.moved(n);
    }

    private static void putPlayer(GameWorld world, String name, int x, int y) {
        Player p = player(world, name);
        p.x = x;
        p.y = y;
        world.regions.moved(p);
    }

    /** The scenery's first command (custom opcode 136) at the tile. */
    private static void opLoc(ContentLiveWorld.Client client, int x, int y) throws Exception {
        client.send(136, ByteBuffer.allocate(4).putShort((short) x).putShort((short) y).array());
    }

    private static Integer interacting(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> p.interactingNpc == null ? null : p.interactingNpc.index);
    }

    /** The customs officials (NpcId.CUSTOMS_OFFICIAL) and Brimhaven's gangplank to Ardougne, boarded from x 467 (BoatFromBrimhaven.java:74-78). */
    static final class CustomsOfficial {

        private static final int OFFICIAL = 317;
        private static final int[] GANGPLANK = {468, 651};
        private static final int[] PIER = {467, 651};
        private static final String NONE_NEAR = "I need to speak to the customs official before boarding the ship.";

        /** The player on the pier beside the gangplank, the lower index's official {@code near} tiles south, the other {@code far}. */
        private static int board(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int near, int far) throws Exception {
            int official = live.call(world -> {
                List<Npc> officials = npcs(world, OFFICIAL);
                assertEquals(2, officials.size(), "Brimhaven's two officials");
                putPlayer(world, name, PIER[0], PIER[1]);
                put(world, officials.get(0), PIER[0], PIER[1] + near);
                put(world, officials.get(1), PIER[0], PIER[1] + far);
                return officials.get(0).index;
            });
            live.ticks(2);
            opLoc(client, GANGPLANK[0], GANGPLANK[1]);
            ContentLiveWorld.waitFor(() -> interacting(live, name) != null || client.text().contains(NONE_NEAR), "the official, or none near");
            return official;
        }

        @Test
        void anOfficialSevenTilesAwaySearchesThePlayer(@TempDir Path dir) throws Exception {
            String name = "boarder";
            try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                    ContentLiveWorld.Client client = live.logIn(name)) {
                int official = board(live, client, name, 7, 11);
                assertFalse(client.text().contains(NONE_NEAR), "an official found 7 tiles away");
                assertEquals(official, interacting(live, name), "the official 7 tiles away talks");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }

        @Test
        void noOfficialWithinEightTilesLetsNoneBoard(@TempDir Path dir) throws Exception {
            String name = "boarder";
            try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                    ContentLiveWorld.Client client = live.logIn(name)) {
                board(live, client, name, 9, 11);
                assertTrue(client.text().contains(NONE_NEAR), "none within 8 tiles");
                assertNull(interacting(live, name), "no official talks");
            }
        }
    }

    /** The ogres of the north-west gate (NpcId.OGRE_GUARD_WESTGATE) and the gate, 989 at 666,772 (WatchTowerGateObstacles.java:76-89). */
    static final class WestGate {

        private static final int OGRE = 676;
        private static final int[] GATE = {666, 772};
        /** {@code Quests.WATCHTOWER}. */
        private static final int WATCHTOWER = 44;

        @Test
        void theOgreOfTheLowerIndexSpeaksThoughTheOtherIsLastInView(@TempDir Path dir) throws Exception {
            String name = "friend";
            try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                    ContentLiveWorld.Client client = live.logIn(name)) {
                int[] indexes = live.call(world -> {
                    List<Npc> ogres = npcs(world, OGRE);
                    assertEquals(2, ogres.size(), "the gate's two ogres");
                    player(world, name).setQuestStage(WATCHTOWER, -1);
                    putPlayer(world, name, GATE[0] - 1, GATE[1]);
                    // The lower index put first, so the other is last in the region's order: upstream's pick.
                    put(world, ogres.get(0), GATE[0] - 2, GATE[1] + 1);
                    put(world, ogres.get(1), GATE[0] - 3, GATE[1]);
                    return new int[] {ogres.get(0).index, ogres.get(1).index};
                });
                live.ticks(2);
                opLoc(client, GATE[0], GATE[1]);
                ContentLiveWorld.waitFor(() -> interacting(live, name) != null, "an ogre speaks");
                Integer spoke = interacting(live, name);
                assertNotNull(spoke);
                assertTrue(indexes[0] < indexes[1]);
                assertEquals(indexes[0], spoke, "the ogre of the lower index");
                ContentLiveWorld.waitFor(() -> live.<Boolean>of(name, p -> p.x == 667 && p.y == 773), "let through the gate");
            }
        }
    }
}
