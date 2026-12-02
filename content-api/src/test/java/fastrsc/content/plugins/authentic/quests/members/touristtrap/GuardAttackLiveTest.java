package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.CELL_DOOR_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY_TAKEN;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.TOURIST_TRAP;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.holds;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickAt;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickOf;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickWhen;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A guard of the mining camp attacked: "Guards! Guards!", the guard's attack a tick on, the guards' search of a player
 * holding a key two ticks after that, and the scene at Jagex's pacing. A deliberate deviation (design §2, U188).
 * Upstream's attacked guards wait three ticks before attacking and never search (TouristTrap.java:3024-3054). The desert's
 * lines come two ticks apart, the cart leaving with the player. A deliberate deviation (design §2, U190). On a live
 * Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GuardAttackLiveTest {

    private static final int USER = 10;
    private static final String PLUGIN = "authentic.quests.members.touristtrap.TouristTrap";
    /** {@code NpcId.MERCENARY} and {@code NpcId.MERCENARY_ESCAPEGATES}. */
    private static final int MERCENARY = 668;
    private static final int ESCAPE_GATES = 670;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    /** The player beside the first guard of {@code id} near {@code x},{@code y}, at stage 5, holding the main gate key or none. */
    private static int besideGuard(ContentLiveWorld live, String name, int id, int x, int y, boolean metalKey) throws Exception {
        int[] npc = live.call(world -> {
            for (var n : world.npcs) {
                if (n != null && n.id == id && Math.abs(n.x - x) <= 6 && Math.abs(n.y - y) <= 6) {
                    n.resetPath();
                    n.lastMovement = world.gameTime();
                    return new int[] {n.index, n.x, n.y};
                }
            }
            return null;
        });
        assertNotNull(npc, "guard " + id);
        assertNotNull(live.besideTile(name, npc[1], npc[2]), "a free tile beside guard " + id);
        live.of(name, p -> {
            p.setQuestStage(TOURIST_TRAP, 5);
            p.inventory.clear();
            if (metalKey) {
                p.inventory.add(new Item(METAL_KEY, 1, false, false));
            }
            return null;
        });
        live.ticks(3);
        return npc[0];
    }

    private static long attack(ContentLiveWorld live, ContentLiveWorld.Client client, int guard) throws Exception {
        client.send(190, ByteBuffer.allocate(2).putShort((short) guard).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("Yes, I want to attack him."), "the attack's menu");
        client.send(116, (byte) 0);
        return tickOf(live, client, "You decide to attack the guard.");
    }

    /** The desert from "Nearby guards", in ticks after the line said there: Jagex's 5, 7 and 9, the cart leaving with the player. */
    static void toTheDesert(ContentLiveWorld live, ContentLiveWorld.Client client, String name, long nearby) throws Exception {
        int[] start = live.of(name, p -> new int[] {p.x, p.y});
        long bundled = tickOf(live, client, "You're bundled into the back of a cart and blindfolded...");
        long later = tickOf(live, client, "Sometime later you wake up in the desert.");
        long cart = tickOf(live, client, "The guards move off in the cart leaving you stranded in the desert.");
        long desert = tickWhen(live, () -> Boolean.TRUE.equals(live.of(name, p -> Math.abs(p.x - start[0]) + Math.abs(p.y - start[1]) > 10)),
                "the desert");
        assertEquals(5, bundled - nearby, "bundled after nearby guards");
        assertEquals(7, later - nearby, "awake after nearby guards");
        assertEquals(9, cart - nearby, "the cart leaving after nearby guards");
        assertEquals(cart, desert, "in the desert with the cart's line");
    }

    @Test
    void anAttackedGuardSearchesAPlayerHoldingAKey(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("keyed", PLUGIN, s -> s.nextInt(4) == 0);
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int guard = besideGuard(live, name, MERCENARY, 94, 807, true);
            long decide = attack(live, client, guard);
            long attacked = tickOf(live, client, "You are under attack!");
            long search = tickOf(live, client, "The Guards search you!");
            long nearby = tickOf(live, client, "Nearby guards quickly grab you and rough you up a bit.");
            assertEquals(1, attacked - decide, "the guard's attack");
            assertEquals(3, search - decide, "the search");
            assertEquals(5, nearby - search, "nearby guards after the search");
            toTheDesert(live, client, name, nearby);
            assertTrue(client.text().contains(METAL_KEY_TAKEN), "the main gate key found");
            assertFalse(holds(live, name, METAL_KEY), "the main gate key taken");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void anAttackedGuardDoesNotSearchAPlayerHoldingNoKey(@TempDir Path dir) throws Exception {
        String name = "keyless";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int guard = besideGuard(live, name, MERCENARY, 94, 807, false);
            long decide = attack(live, client, guard);
            long attacked = tickOf(live, client, "You are under attack!");
            long nearby = tickOf(live, client, "Nearby guards quickly grab you and rough you up a bit.");
            assertEquals(1, attacked - decide, "the guard's attack");
            assertEquals(6, nearby - decide, "nearby guards");
            toTheDesert(live, client, name, nearby);
            assertFalse(client.text().contains("The Guards search you!"), "no search");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    @Test
    void theEscapeGatesGuardAttackedSearchesAndJails(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("gates", PLUGIN, s -> s.nextInt(4) != 0);
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int guard = besideGuard(live, name, ESCAPE_GATES, 89, 806, true);
            long decide = attack(live, client, guard);
            long search = tickOf(live, client, "The Guards search you!");
            long more = tickOf(live, client, "More guards rush to catch you.");
            long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
            long cell = tickAt(live, name, 89, 801);
            assertEquals(3, search - decide, "the search");
            assertEquals(2, more - search, "more guards after the search");
            assertEquals(3, beaten - more, "the beating after more guards");
            assertEquals(8, cell - beaten, "the cell after the beating");
            assertTrue(holds(live, name, METAL_KEY), "the main gate key kept");
            assertFalse(holds(live, name, CELL_DOOR_KEY), "no cell door key");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }
}
