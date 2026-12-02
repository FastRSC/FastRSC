package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.action.Reach;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The King Black Dragon's breath as it opens on a player (DragonFireBreath.java:18-102), on a live Uranium world, the
 * fight started on the game thread as the NPC's aggression starts it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class DragonBreathLiveTest {

    private static final int KING_BLACK_DRAGON = 477;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    private static final int DEFENSE_CAPE = 1519;
    private static final int HITS = 3;
    private static final int PRAYER = 5;

    /**
     * The shield and the Defense cape take the reduction to -0.05, so the max hit is -3 and the draw of
     * {@code random(0, -3)} throws (DragonFireBreath.java:68-69, :93; DataConversions.java:493-495). The loader catches it
     * and the start scripts after the breath do not run, the King Black Dragon's prayer drain among them
     * (CombatScriptLoader.java:65-75); the fight starts as any does (Mob.java:811-819).
     */
    @Test
    void aBreathWhoseDrawThrowsLeavesTheFightRunningWithoutTheLaterScripts(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("slayer", 10, 120, 648));
                LiveWorld.Client client = live.logIn("slayer")) {
            live.ticks(2);
            String threw = live.call(() -> {
                Player p = live.server.online("slayer");
                Npc kbd = besideNpc(live.server.world(), p, KING_BLACK_DRAGON);
                p.inventory.add(new Item(ANTI_DRAGON_BREATH_SHIELD, 1, false, true));
                p.inventory.add(new Item(DEFENSE_CAPE, 1, false, true));
                p.level[HITS] = 99;
                p.maxLevel[HITS] = 99;
                p.level[PRAYER] = 50;
                p.maxLevel[PRAYER] = 50;
                try {
                    live.server.combatForTest().startCombat(kbd, p);
                } catch (RuntimeException e) {
                    return e.toString();
                }
                return null;
            });
            assertNull(threw, "the fight's start");
            live.call(() -> {
                Player p = live.server.online("slayer");
                assertNotNull(p.combatEvent, "the player's fight");
                assertSame(p.combatEvent, p.opponent.combatEvent, "one fight, the dragon's too");
                assertTrue(p.inCombat());
                assertEquals(99, p.level[HITS], "no breath damage");
                assertEquals(50, p.level[PRAYER], "no prayer drain after the breath");
                return null;
            });
            LiveWorld.waitFor(() -> client.text().contains("You are under attack!"), "the fight's line");
            assertTrue(client.text().contains("The dragon breathes fire at you"));
        }
    }

    /**
     * The first NPC of that id, with the player put on the first tile beside it that it could step to: no wall between
     * them, the tile not blocked (Reach.adjacentDistance), not merely a tile with no wall on any side. Wherever a
     * wandering NPC stands in its box it has one (BesideNpcTest).
     */
    static Npc besideNpc(GameWorld world, Player p, int id) {
        Reach reach = new Reach(world);
        for (Npc n : world.npcs) {
            if (n == null || n.id != id) {
                continue;
            }
            for (int[] d : new int[][] {{0, 1}, {0, -1}, {1, 0}, {-1, 0}, {1, 1}, {1, -1}, {-1, 1}, {-1, -1}}) {
                if (reach.adjacentDistance(n.x, n.y, n.x + d[0], n.y + d[1], true)) {
                    p.x = n.x + d[0];
                    p.y = n.y + d[1];
                    world.regions.moved(p);
                    return n;
                }
            }
        }
        throw new AssertionError("no NPC " + id + " with a free tile beside it");
    }
}
