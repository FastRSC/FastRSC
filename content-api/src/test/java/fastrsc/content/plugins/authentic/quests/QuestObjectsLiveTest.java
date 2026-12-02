package fastrsc.content.plugins.authentic.quests;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.Npc;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Quest objects whose scripts throw where a player meets them, deliberate deviations (design §2, U131, U132). A Draynor Manor
 * lever inspected before any pull is up, where upstream's read of the key only a pull stores throws and shows nothing
 * (ErnestTheChicken.java:199-217, :220-226; U131). The Legends Quest flame wall investigated with Ungadulu away talks
 * with the Ungadulu it spawns, where upstream hands the dialogue null (LegendsQuestWallObjects.java:213-218,
 * LegendsQuestUngadulu.java:681; U132). On a live Uranium world with its content over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class QuestObjectsLiveTest {

    private static final int USER = 10;
    /** {@code QuestObjects.LEVERA} (ErnestTheChicken.java). */
    private static final int LEVER_A = 124;
    /** {@code LegendsQuestWallObjects.FLAME_WALL}. */
    private static final int FLAME_WALL = 210;
    /** {@code NpcId.UNGADULU}. */
    private static final int UNGADULU = 766;
    /** {@code Quests.LEGENDS_QUEST}. */
    private static final int LEGENDS_QUEST = 49;

    @Test
    void aLeverNeverPulledIsUp(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("visitor", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("visitor")) {
            int[] lever = live.call(world -> {
                for (SceneryLoc o : world.image.spawns().scenery()) {
                    // Draynor Manor's lever A, at x 225 (ErnestTheChicken.java:733); another spawn of the id stands elsewhere.
                    if (o.id() == LEVER_A && o.x() == 225) {
                        return new int[] {o.x(), o.y(),
                                "inspect".equalsIgnoreCase(world.image.definitions().scenery(LEVER_A).command1()) ? 136 : 79};
                    }
                }
                return null;
            });
            assertNotNull(lever, "lever A");
            assertNotNull(live.besideTile("visitor", lever[0], lever[1]), "a free tile near it");
            live.ticks(3);
            client.send(lever[2], ByteBuffer.allocate(4).putShort((short) lever[0]).putShort((short) lever[1]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("The lever is up"), "the lever inspected");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    @Test
    void theFlameWallTalksWithTheUngaduluItSpawns(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("legend", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("legend")) {
            // South of the octagram, beside its wall at (453, 3704), facing north (direction 0); Ungadulu taken away.
            int opcode = live.call(world -> {
                var p = world.onlinePlayer.apply(Logins.usernameToHash("legend"));
                p.setQuestStage(LEGENDS_QUEST, 2);
                for (Npc n : world.npcs) {
                    if (n != null && n.id == UNGADULU) {
                        world.unregisterNpc(n);
                    }
                }
                p.x = 453;
                p.y = 3703;
                world.regions.moved(p);
                return "investigate".equalsIgnoreCase(world.image.definitions().boundary(FLAME_WALL).command1()) ? 14 : 127;
            });
            live.ticks(3);
            client.send(opcode, ByteBuffer.allocate(5).putShort((short) 453).putShort((short) 3704).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("You see a white robed figure gesturing to you."), "Ungadulu's lines");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }
}
