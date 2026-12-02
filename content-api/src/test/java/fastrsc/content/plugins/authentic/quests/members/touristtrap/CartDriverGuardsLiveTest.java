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
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Ana's cart driver, angered, calls the guards, and on a draw of 0 the player is searched, attacked and put in the cell
 * (Tourist_Trap_Mechanism.java:889-909): the mercenary within 15 tiles is the one that speaks and attacks, and with none
 * near one is added at the player, at Jagex's pacing (R-ded04e82). A deliberate deviation (design §2, U187). Upstream's
 * test is inverted (:896): it adds a mercenary only when one is near, and with none near it throws on the null
 * (:900-901), so the player stays free.
 * The search takes each key held on a draw of its own, the cell door key on 1 in 6 and the main gate key on 1 in 4;
 * upstream's search here takes none (:902-904). A deliberate deviation (design §2, U188).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class CartDriverGuardsLiveTest {

    private static final int USER = 10;
    /** {@code NpcId.MINING_CART_DRIVER} and {@code NpcId.MERCENARY}. */
    private static final int CART_DRIVER = 711;
    private static final int MERCENARY = 668;
    /** The cell (Tourist_Trap_Mechanism.java:909). */
    private static final int[] CELL = {89, 801};
    private static final String PLUGIN = "authentic.quests.members.touristtrap.Tourist_Trap_Mechanism";

    /**
     * A name whose draws from the plugin's stream are 0, so the guards notice it (Tourist_Trap_Mechanism.java:890-892),
     * then the search's, taking the keys given. Nothing before the call in this dialogue draws from it.
     */
    private static String noticed(String prefix, boolean cellDoorKey, boolean metalKey) {
        return GuardScene.named(prefix, PLUGIN, s -> s.nextInt(2) == 0 && GuardScene.takes(s, cellDoorKey, metalKey));
    }

    private static Player player(GameWorld world, String name) {
        return world.onlinePlayer.apply(Logins.usernameToHash(name));
    }

    private static Npc driver(GameWorld world) {
        for (Npc n : world.npcs) {
            if (n != null && n.id == CART_DRIVER) {
                return n;
            }
        }
        return null;
    }

    private static int mercenaries(ContentLiveWorld live) throws Exception {
        return live.call(world -> {
            int count = 0;
            for (Npc n : world.npcs) {
                if (n != null && n.id == MERCENARY) {
                    count++;
                }
            }
            return count;
        });
    }

    private static int mercenariesNear(ContentLiveWorld live, String name) throws Exception {
        return live.call(world -> {
            Player p = player(world, name);
            int count = 0;
            for (Npc n : world.npcs) {
                if (n != null && n.id == MERCENARY && Math.max(Math.abs(n.x - p.x), Math.abs(n.y - p.y)) < 15) {
                    count++;
                }
            }
            return count;
        });
    }

    /** Ana in the cart, so the driver talks (Tourist_Trap_Mechanism.java:1197-1199), its walk put off; both keys held. */
    private static void inTheCamp(ContentLiveWorld live, String name) throws Exception {
        live.call(world -> {
            Player p = player(world, name);
            p.setQuestStage(TOURIST_TRAP, 9);
            p.cache.put("ana_in_cart", Boolean.TRUE);
            GuardScene.bothKeys(p);
            Npc n = driver(world);
            n.resetPath();
            n.lastMovement = world.gameTime();
            return null;
        });
    }

    /** "Nice cart.", "Can I help you at all?", "I could help, I know a lot about carts.": the driver calls the guards. */
    private static void angerTheDriver(ContentLiveWorld.Client client, int driver) throws Exception {
        client.send(153, ByteBuffer.allocate(2).putShort((short) driver).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("Pssst..."), "the first menu");
        client.send(116, (byte) 1);
        ContentLiveWorld.waitFor(() -> client.text().contains("Can I help you at all?"), "the cart's menu");
        client.send(116, (byte) 2);
        ContentLiveWorld.waitFor(() -> client.text().contains("I know a lot about carts."), "the help menu");
        client.send(116, (byte) 1);
    }

    /**
     * The scene from "Some guards notice you and come over.", in ticks after it: the attack, the search, "More guards"
     * with any key line, the beating and the cell. Jagex's, with a mercenary near: 2, 3, 5, 8 and 16 (R-ded04e82 at
     * 5:22:53.28 and 5:27:09.14); with one added, upstream's two-tick wait before "Oi" comes first.
     */
    private static void searchedBeatenAndJailed(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int added)
            throws Exception {
        long notice = tickOf(live, client, "Some guards notice you and come over.");
        long attack = tickOf(live, client, "You are under attack!");
        long search = tickOf(live, client, "The Guards search you!");
        long more = tickOf(live, client, "More guards rush to catch you.");
        long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
        long cell = tickAt(live, name, CELL[0], CELL[1]);
        assertEquals(2 + added, attack - notice, "the attack after the notice");
        assertEquals(1, search - attack, "the search after the attack");
        assertEquals(2, more - search, "more guards after the search");
        assertEquals(3, beaten - more, "the beating after more guards");
        assertEquals(8, cell - beaten, "the cell after the beating");
        assertFalse(live.log().contains("plugin threw"), live.log());
    }

    @Test
    void withNoMercenaryNearOneIsAddedAndThePlayerIsJailedWithoutTheCellDoorKey(@TempDir Path dir) throws Exception {
        String name = noticed("alone", true, false);
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            // The driver brought to the player in Lumbridge, far from the camp's mercenaries.
            int driver = live.call(world -> {
                Player p = player(world, name);
                Npc n = driver(world);
                n.x = p.x + 1;
                n.y = p.y;
                world.regions.moved(n);
                return n.index;
            });
            inTheCamp(live, name);
            live.ticks(3);
            assertEquals(0, mercenariesNear(live, name), "no mercenary near");
            int before = mercenaries(live);
            angerTheDriver(client, driver);
            searchedBeatenAndJailed(live, client, name, 2);
            assertEquals(before + 1, mercenaries(live), "one mercenary added");
            assertTrue(client.text().contains(CELL_DOOR_KEY_TAKEN), "the cell door key found");
            assertFalse(client.text().contains(METAL_KEY_TAKEN), "the main gate key not found");
            assertFalse(holds(live, name, CELL_DOOR_KEY), "the cell door key taken");
            assertTrue(holds(live, name, METAL_KEY), "the main gate key kept");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class OneNear {

        @Test
        void theMercenaryNearIsTheOneThatComesAndTheMainGateKeyIsTaken(@TempDir Path dir) throws Exception {
            String name = noticed("camp", false, true);
            try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                    ContentLiveWorld.Client client = live.logIn(name)) {
                int[] at = live.call(world -> {
                    Npc n = driver(world);
                    return new int[] {n.index, n.x, n.y};
                });
                assertNotNull(live.besideTile(name, at[1], at[2]), "a free tile near the driver");
                inTheCamp(live, name);
                live.ticks(3);
                assertTrue(mercenariesNear(live, name) > 0, "a mercenary near");
                int before = mercenaries(live);
                angerTheDriver(client, at[0]);
                searchedBeatenAndJailed(live, client, name, 0);
                assertEquals(before, mercenaries(live), "none added");
                assertTrue(client.text().contains(METAL_KEY_TAKEN), "the main gate key found");
                assertFalse(client.text().contains(CELL_DOOR_KEY_TAKEN), "the cell door key not found");
                assertFalse(holds(live, name, METAL_KEY), "the main gate key taken");
                assertTrue(holds(live, name, CELL_DOOR_KEY), "the cell door key kept");
            }
        }
    }
}
