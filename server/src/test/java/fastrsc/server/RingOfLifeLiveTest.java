package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The ring of life resets its wearer's fight whatever the wearer's sprite (Player.java:3887-3896, Mob.java:824-828): a
 * player fighting an NPC whom another player has turned to face him, as a cracker's use does (HalloweenCracker.java:137-139),
 * is out of {@code inCombat} (Mob.java:1095-1097) with the fight still running; a third party's projectile then takes
 * the wearer to a tenth of his hits (ProjectileEvent.java:68-71), and the NPC is let go at once. On a live Cabbage world,
 * the hit's ring test run on the game thread; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class RingOfLifeLiveTest {

    private static final int RING_OF_LIFE = 1317;
    private static final int HITS = 3;

    @Test
    void theRingEndsTheWearersFightThoughHeFacesAway(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new LiveWorld.Character("wearer", 10, 120, 648));
                LiveWorld.Client client = live.logIn("wearer")) {
            live.ticks(2);
            live.call(() -> {
                GameWorld world = live.server.world();
                Player p = live.server.online("wearer");
                Npc fighter = null;
                Npc shooter = null;
                for (Npc n : world.npcs) {
                    if (n != null && n.def.attackable() && !n.def.aggressive() && !n.inCombat()) {
                        if (fighter == null) {
                            fighter = n;
                        } else if (shooter == null) {
                            shooter = n;
                        }
                    }
                }
                assertNotNull(shooter, "two attackable NPCs");
                p.x = fighter.x;
                p.y = fighter.y;
                world.regions.moved(p);
                p.equipment[world.image.definitions().item(RING_OF_LIFE).wornItemIndex()] = new Item(RING_OF_LIFE, 1, false, true);
                live.server.combatForTest().startCombat(fighter, p);
                assertTrue(p.inCombat());
                p.face(p.x + 1, p.y);
                assertFalse(p.inCombat(), "facing away");
                assertNotNull(p.combatEvent, "the fight still on");
                p.level[HITS] = 1;
                p.maxLevel[HITS] = 10;
                assertTrue(live.server.combatForTest().checkRingOfLife(p, shooter), "the ring shines");
                assertNull(p.combatEvent, "the wearer's fight over");
                assertNull(fighter.combatEvent, "the NPC's fight over");
                assertNull(fighter.opponent, "the NPC let go");
                return null;
            });
        }
    }
}
