package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.CELL_DOOR_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.CELL_DOOR_KEY_TAKEN;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY_TAKEN;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.TOURIST_TRAP;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.holds;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickAt;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickOf;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The guards' searches in Tourist Trap take each key held on a draw of its own, the cell door key on 1 in 6 and the
 * main gate key on 1 in 4, and run at Jagex's pacing from the search where the recordings show the scene.
 * A deliberate deviation (design §2, U188).
 * Upstream's Captain Siad search draws once, 0 to 3, for one key at most (TouristTrap.java:2010-2027), and the guards
 * who find a player in the cave without slave robes take the cell door key always (:1074-1089, :2263-2275); each paces
 * its lines three ticks apart. On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GuardSearchLiveTest {

    private static final int USER = 10;
    private static final String PLUGIN = "authentic.quests.members.touristtrap.TouristTrap";
    /** {@code NpcId.CAPTAIN_SIAD}, {@code NpcId.MINING_SLAVE} and {@code NpcId.ANA}. */
    private static final int CAPTAIN_SIAD = 702;
    private static final int MINING_SLAVE = 671;
    private static final int ANA = 554;
    /** {@code NpcId.ROWDY_SLAVE}, who picks fights there. */
    private static final int ROWDY_SLAVE = 718;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    /**
     * The player put beside the first NPC of {@code id} within 10 tiles of {@code nearX},{@code nearY}, or on
     * {@code stand} where players stood to talk to it, at stage 5 with both keys: the NPC's index.
     */
    private static int beside(ContentLiveWorld live, String name, int id, int nearX, int nearY, int[] stand) throws Exception {
        int[] npc = live.call(world -> {
            for (var n : world.npcs) {
                if (n != null && n.id == id && Math.abs(n.x - nearX) <= 10 && Math.abs(n.y - nearY) <= 10) {
                    n.resetPath();
                    n.lastMovement = world.gameTime();
                    return new int[] {n.index, n.x, n.y};
                }
            }
            return null;
        });
        assertNotNull(npc, "npc " + id);
        if (stand == null) {
            assertNotNull(live.besideTile(name, npc[1], npc[2]), "a free tile beside npc " + id);
        } else {
            live.call(world -> {
                var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
                p.x = stand[0];
                p.y = stand[1];
                world.regions.moved(p);
                return null;
            });
        }
        live.of(name, p -> {
            p.setQuestStage(TOURIST_TRAP, 5);
            GuardScene.bothKeys(p);
            return null;
        });
        live.ticks(3);
        return npc[0];
    }

    @Test
    void captainSiadsGuardsCanTakeBothKeysAtJagexsPacing(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("siad", PLUGIN, s -> GuardScene.takes(s, true, true));
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int siad = beside(live, name, CAPTAIN_SIAD, 85, 1747, new int[] {84, 1745});
            client.send(153, ByteBuffer.allocate(2).putShort((short) siad).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Fire!Fire!"), "the captain's menu");
            client.send(116, (byte) 2);
            long search = tickOf(live, client, "The Guards search you!");
            long help = tickOf(live, client, "Some guards rush to help the captain.");
            long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
            long line = tickOf(live, client, "Guards: Into the cell you go!");
            long cell = tickAt(live, name, 89, 801);
            assertEquals(2, help - search, "the guards' help after the search");
            assertEquals(2, beaten - help, "the beating after the help");
            assertEquals(4, line - beaten, "the cell's line after the beating");
            assertEquals(0, cell - line, "in the cell with the line");
            String text = client.text();
            assertTrue(text.indexOf(CELL_DOOR_KEY_TAKEN) >= 0 && text.indexOf(METAL_KEY_TAKEN) > text.indexOf(CELL_DOOR_KEY_TAKEN),
                    "the cell door key's line, then the main gate key's");
            assertFalse(holds(live, name, CELL_DOOR_KEY), "the cell door key taken");
            assertFalse(holds(live, name, METAL_KEY), "the main gate key taken");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void theGuardsWhoFindNoSlaveAtTheMinesTakeTheMainGateKeyAndLeaveTheCellDoorKey(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("slave", PLUGIN, s -> GuardScene.takes(s, false, true));
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            live.call(world -> {
                for (var n : world.npcs) {
                    if (n != null && n.id == ROWDY_SLAVE) {
                        world.unregisterNpc(n);
                    }
                }
                return null;
            });
            int slave = beside(live, name, MINING_SLAVE, 82, 3623, null);
            client.send(153, ByteBuffer.allocate(2).putShort((short) slave).array());
            long search = tickOf(live, client, "The Guards search you!");
            long help = tickOf(live, client, "Some guards rush to help their comrade.");
            long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
            long cell = tickAt(live, name, 89, 801);
            // Jagex's pacing from the help, two ticks to the beating and nine to the cell; below stage 9, upstream's cell.
            assertEquals(2, help - search, "the guards' help after the search");
            assertEquals(2, beaten - help, "the beating after the help");
            assertEquals(7, cell - beaten, "the cell after the beating");
            assertTrue(client.text().contains(METAL_KEY_TAKEN), "the main gate key found");
            assertFalse(client.text().contains(CELL_DOOR_KEY_TAKEN), "the cell door key not found");
            assertTrue(holds(live, name, CELL_DOOR_KEY), "the cell door key kept");
            assertFalse(holds(live, name, METAL_KEY), "the main gate key taken");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void theGuardsWhoFindNoSlaveWithAnaCanTakeNeitherKey(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("ana", PLUGIN, s -> GuardScene.takes(s, false, false));
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int ana = beside(live, name, ANA, 66, 3605, null);
            client.send(153, ByteBuffer.allocate(2).putShort((short) ana).array());
            long search = tickOf(live, client, "The Guards search you!");
            long help = tickOf(live, client, "Some guards rush to help their comrade.");
            long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
            long cell = tickAt(live, name, 75, 3625);
            assertEquals(2, help - search, "the guards' help after the search");
            assertEquals(2, beaten - help, "the beating after the help");
            assertEquals(7, cell - beaten, "the cell after the beating");
            assertFalse(client.text().contains(CELL_DOOR_KEY_TAKEN), "the cell door key not found");
            assertFalse(client.text().contains(METAL_KEY_TAKEN), "the main gate key not found");
            assertTrue(holds(live, name, CELL_DOOR_KEY), "the cell door key kept");
            assertTrue(holds(live, name, METAL_KEY), "the main gate key kept");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }
}
