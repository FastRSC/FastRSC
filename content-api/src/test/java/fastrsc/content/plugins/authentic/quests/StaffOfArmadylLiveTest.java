package fastrsc.content.plugins.authentic.quests;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Regions;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.world.spawn.ItemLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The Staff of Armadyl taken with a guardian of Armadyl near runs Temple of Ikov's own take, a
 * deliberate deviation (design §2, U152): "I shouldn't steal this" at stage 2, "I already have one of those" with one
 * held, else the guardian's "That is not thine to take" and its chase (TempleOfIkov.java:569-583). Away from the
 * guardians a player at stage 2 is refused too, as Jagex's server refused one in Lucien's house, and anyone else takes
 * it. Upstream's take check reads the script context on the game thread and throws (:542-547, Functions.java:630), so
 * the staff is taken as any ground item. On a live Uranium world with its content over sockets; runs only with {@code
 * -Dfastrsc.dataRoot}.
 */
class StaffOfArmadylLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.STAFF_OF_ARMADYL}. */
    private static final int STAFF_OF_ARMADYL = 725;
    /** {@code NpcId.GUARDIAN_OF_ARMADYL_MALE} and {@code _FEMALE}. */
    private static final int GUARDIAN_MALE = 362;
    private static final int GUARDIAN_FEMALE = 363;
    /** {@code Quests.TEMPLE_OF_IKOV}. */
    private static final int TEMPLE_OF_IKOV = 27;

    @Test
    void theGuardiansKeepTheStaff(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("seeker", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("seeker")) {
            int[] staff = live.call(world -> {
                for (ItemLoc i : world.image.spawns().groundItems()) {
                    if (i.id() == STAFF_OF_ARMADYL) {
                        return new int[] {i.x(), i.y()};
                    }
                }
                return null;
            });
            assertNotNull(staff, "the staff's spawn");

            take(live, client, staff, 2, false);
            ContentLiveWorld.waitFor(() -> client.text().contains("I shouldn't steal this"), "stage 2 refused");

            take(live, client, staff, 1, true);
            ContentLiveWorld.waitFor(() -> client.text().contains("I already have one of those"), "one held refused");

            take(live, client, staff, 1, false);
            ContentLiveWorld.waitFor(() -> client.text().contains("That is not thine to take"), "the guardian's line");
            // The chase follows the line's pause (Functions.java:657-678).
            ContentLiveWorld.waitFor(() -> live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("seeker"));
                for (Npc n : world.npcs) {
                    if (n != null && (n.id == GUARDIAN_MALE || n.id == GUARDIAN_FEMALE) && n.target == p
                            && (n.state == NpcAi.State.AGGRO || n.state == NpcAi.State.COMBAT)) {
                        return true;
                    }
                }
                return false;
            }), "a guardian gives chase");
            boolean onTheFloor = live.call(world -> staffOnTheGround(world, staff));
            assertTrue(onTheFloor, "the staff still on the floor");
            boolean taken = live.of("seeker", p -> p.inventory.stream().anyMatch(i -> i.id == STAFF_OF_ARMADYL));
            assertFalse(taken, "none taken");
            assertFalse(live.log().contains("block threw"), live.log());
        }
    }

    @Test
    void awayFromTheGuardiansOnlyStageTwoIsRefused(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("seeker", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("seeker")) {
            // A staff the player dropped where it stands, in Lumbridge, far from any guardian.
            int[] staff = live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("seeker"));
                fastrsc.server.model.GroundItem g = new fastrsc.server.model.GroundItem(STAFF_OF_ARMADYL, 1, false, p.usernameHash,
                        world.gameTime(), p.x, p.y, null);
                world.ground.add(g);
                world.regions.add(g);
                p.setQuestStage(TEMPLE_OF_IKOV, 2);
                return new int[] {p.x, p.y};
            });
            live.ticks(2);
            client.send(247, ByteBuffer.allocate(6).putShort((short) staff[0]).putShort((short) staff[1]).putShort((short) STAFF_OF_ARMADYL)
                    .array());
            ContentLiveWorld.waitFor(() -> client.text().contains("I shouldn't steal this"), "stage 2 refused");
            boolean onTheFloor = live.call(world -> staffOnTheGround(world, staff));
            assertTrue(onTheFloor, "the staff still on the floor");

            live.call(world -> {
                world.onlinePlayer.apply(Logins.usernameToHash("seeker")).setQuestStage(TEMPLE_OF_IKOV, 1);
                return null;
            });
            client.send(247, ByteBuffer.allocate(6).putShort((short) staff[0]).putShort((short) staff[1]).putShort((short) STAFF_OF_ARMADYL)
                    .array());
            ContentLiveWorld.waitFor(() -> live.of("seeker", p -> p.inventory.stream().anyMatch(i -> i.id == STAFF_OF_ARMADYL)),
                    "stage 1 takes it");
            assertFalse(live.log().contains("block threw"), live.log());
        }
    }

    /**
     * The player on the staff's tile at that stage, holding one or none, every guardian on a tile beside it with its walk
     * and roam put off, then the take.
     */
    private static void take(ContentLiveWorld live, ContentLiveWorld.Client client, int[] staff, int stage, boolean holding)
            throws Exception {
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash("seeker"));
            p.setQuestStage(TEMPLE_OF_IKOV, stage);
            p.inventory.removeIf(i -> i.id == STAFF_OF_ARMADYL);
            if (holding) {
                p.inventory.add(new Item(STAFF_OF_ARMADYL, 1, false, false));
            }
            p.x = staff[0];
            p.y = staff[1];
            world.regions.moved(p);
            int placed = 0;
            for (Npc n : world.npcs) {
                if (n != null && (n.id == GUARDIAN_MALE || n.id == GUARDIAN_FEMALE)) {
                    int[] d = new int[][] {{1, 1}, {-1, 1}, {1, -1}, {-1, -1}}[placed++ % 4];
                    n.resetPath();
                    n.lastMovement = world.gameTime();
                    n.x = staff[0] + d[0];
                    n.y = staff[1] + d[1];
                    world.regions.moved(n);
                }
            }
            return placed;
        });
        live.ticks(2);
        boolean onTheFloor = live.call(world -> staffOnTheGround(world, staff));
        assertTrue(onTheFloor, "the staff on the floor");
        client.send(247, ByteBuffer.allocate(6).putShort((short) staff[0]).putShort((short) staff[1]).putShort((short) STAFF_OF_ARMADYL)
                .array());
    }

    private static boolean staffOnTheGround(GameWorld world, int[] staff) {
        return world.regions.items(Regions.regionOf(staff[0], staff[1])).stream()
                .anyMatch(g -> g.id == STAFF_OF_ARMADYL && g.x == staff[0] && g.y == staff[1] && !g.removed);
    }
}
