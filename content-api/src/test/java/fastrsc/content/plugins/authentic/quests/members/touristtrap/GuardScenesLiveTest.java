package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.CELL_DOOR_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY;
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
 * More of Tourist Trap's guard scenes as Jagex's ran them. A mercenary who throws out a player who cannot pay sends it
 * to the desert two ticks a line, the cart leaving with it, a deliberate deviation (design §2, U190); upstream waits
 * three and never says the cart's line there (TouristTrap.java:530-551). Captain Siad, told his plans will be taken,
 * attacks a tick after his guards' search, a deliberate deviation (design §2, U191); upstream's punishment has no attack
 * (:2108-2112). The guards search only a player holding a key, a deliberate deviation (design §2, U188); upstream's
 * search is said to anyone (:2263-2264). On a live Uranium world over sockets; runs only with {@code
 * -Dfastrsc.dataRoot}.
 */
class GuardScenesLiveTest {

    private static final int USER = 10;
    private static final String PLUGIN = "authentic.quests.members.touristtrap.TouristTrap";
    /** {@code NpcId.MERCENARY}, {@code NpcId.CAPTAIN_SIAD} and {@code NpcId.ANA}. */
    private static final int MERCENARY = 668;
    private static final int CAPTAIN_SIAD = 702;
    private static final int ANA = 554;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    /** The first NPC of {@code id} near {@code x},{@code y}, its walk put off: its index and tile. */
    private static int[] npc(ContentLiveWorld live, int id, int x, int y) throws Exception {
        int[] npc = live.call(world -> {
            for (var n : world.npcs) {
                if (n != null && n.id == id && Math.abs(n.x - x) <= 10 && Math.abs(n.y - y) <= 10) {
                    n.resetPath();
                    n.lastMovement = world.gameTime();
                    return new int[] {n.index, n.x, n.y};
                }
            }
            return null;
        });
        assertNotNull(npc, "npc " + id);
        return npc;
    }

    private static void standAt(ContentLiveWorld live, String name, int x, int y) throws Exception {
        live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
            p.x = x;
            p.y = y;
            world.regions.moved(p);
            return null;
        });
    }

    @Test
    void aMercenaryThrowsAPlayerWhoCannotPayOutToTheDesert(@TempDir Path dir) throws Exception {
        String name = "nocoins";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int[] guard = npc(live, MERCENARY, 94, 807);
            assertNotNull(live.besideTile(name, guard[1], guard[2]), "a free tile beside the guard");
            live.of(name, p -> {
                p.setQuestStage(TOURIST_TRAP, 0);
                p.inventory.clear();
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) guard[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("What are you guarding?"), "the guard's menu");
            client.send(116, (byte) 0);
            ContentLiveWorld.waitFor(() -> client.text().contains("Perhaps five gold coins will make it my business?"), "the coins' menu");
            client.send(116, (byte) 0);
            long nearby = tickOf(live, client, "Nearby guards quickly grab you and rough you up a bit.");
            GuardAttackLiveTest.toTheDesert(live, client, name, nearby);
            assertFalse(client.text().contains("The Guards search you!"), "no search");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void captainSiadAttacksAPlayerAfterHisPlans(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("plans", PLUGIN, s -> GuardScene.takes(s, false, false));
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int[] siad = npc(live, CAPTAIN_SIAD, 85, 1747);
            standAt(live, name, 84, 1745);
            live.of(name, p -> {
                p.setQuestStage(TOURIST_TRAP, 5);
                GuardScene.bothKeys(p);
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) siad[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Fire!Fire!"), "the captain's menu");
            client.send(116, (byte) 1);
            ContentLiveWorld.waitFor(() -> client.text().contains("I need to service your chest."), "the second menu");
            client.send(116, (byte) 1);
            ContentLiveWorld.waitFor(() -> client.text().contains("I'm here to take your plans"), "the plans' menu");
            client.send(116, (byte) 0);
            long search = tickOf(live, client, "The Guards search you!");
            long attacked = tickOf(live, client, "You are under attack!");
            long help = tickOf(live, client, "Some guards rush to help the captain.");
            long cell = tickAt(live, name, 89, 801);
            assertEquals(1, attacked - search, "the captain's attack after the search");
            assertEquals(2, help - search, "the guards' help after the search");
            assertEquals(8, cell - search, "the cell after the search");
            assertTrue(holds(live, name, CELL_DOOR_KEY), "the cell door key kept");
            assertTrue(holds(live, name, METAL_KEY), "the main gate key kept");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void theGuardsDoNotSearchAPlayerHoldingNoKey(@TempDir Path dir) throws Exception {
        String name = "nokeys";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int[] ana = npc(live, ANA, 66, 3605);
            assertNotNull(live.besideTile(name, ana[1], ana[2]), "a free tile beside Ana");
            live.of(name, p -> {
                p.setQuestStage(TOURIST_TRAP, 5);
                p.inventory.clear();
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) ana[0]).array());
            long notices = tickOf(live, client, "A guard notices you and starts running after you.");
            long help = tickOf(live, client, "Some guards rush to help their comrade.");
            long cell = tickAt(live, name, 75, 3625);
            assertEquals(3, help - notices, "the guards' help where the search would be");
            assertEquals(12, cell - notices, "the cell");
            assertFalse(client.text().contains("The Guards search you!"), "no search");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }
}
