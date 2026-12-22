package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The bot lab's calls on a character, each made between ticks: the lab's pokes as the website's staff edits make them
 * (coins as an inventory spawn, a teleport as the tile's edit), a kill as the engine's death with no opponent, a spawn as
 * {@code ::spawnnpc}'s, an NPC's kill as a death to no player's hand and its respawn as its event's. Only under the test
 * capability. Needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class LabCallsLiveTest {

    private static final int COINS = 10;
    private static final int BONES = 20;
    private static final int MUGGER = 21;
    private static final Map<String, String> TEST_MODE = Map.of("test_capability", "true", "boot_seed", "1", "not_built", "contain");

    @Test
    void eachCallIsMadeBetweenTicks(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", TEST_MODE, new LiveWorld.Character("labbot", 10, 120, 648));
                LiveWorld.Client c = world.logIn("labbot")) {
            String coins = "{\"kind\":\"spawn\",\"to\":\"inventory\",\"item\":10,\"noted\":false,\"amount\":50}";
            String granted = world.server.labEdit("labbot", coins);
            assertTrue(granted.startsWith("{\"line\":"), granted);
            String nobody = world.server.labEdit("nobody here", coins);
            assertTrue(nobody.startsWith("{\"refused\":"), nobody);
            long carried = world.of("labbot", p -> carried(p, COINS));
            assertEquals(50, carried, "the coins made");
            LiveWorld.waitFor(() -> c.text().contains("A staff member has given you 50 Coins"), "the coins told");

            assertTrue(world.server.labEdit("labbot", "{\"kind\":\"location\",\"x\":125,\"y\":650}").startsWith("{\"line\":"));
            assertEquals(List.of(125, 650), world.of("labbot", p -> List.of(p.x, p.y)), "moved");
            String looks = world.server.labLooks();
            assertTrue(looks.matches("\\[\\{\"index\":\\d+,\"look\":\"\\d+(,\\d+){11}\\|\\d+(,\\d+){3}\",\"worn\":(null|\"[\\d:,]+\")}]"), looks);
            world.ticks(2);

            assertEquals("{}", world.server.labKill("labbot"));
            var custom = world.server.config().custom();
            assertEquals(List.of(custom.respawnLocationX(), custom.respawnLocationY()), world.of("labbot", p -> List.of(p.x, p.y)),
                    "respawned");
            long kept = world.of("labbot", p -> carried(p, COINS));
            assertEquals(0, kept, "the coins dropped");
            boolean died = world.of("labbot", p -> p.level[SkillTable.HITS] == p.maxLevel[SkillTable.HITS] && p.cache.containsKey("last_death"));
            assertTrue(died, "died");
            List<GroundItem> left = world.call(() -> List.copyOf(world.server.world().ground.at(125, 650)));
            assertEquals(List.of(COINS, BONES), left.stream().map(g -> g.id).sorted().toList(), "the bones and the coins where it died");
            assertTrue(left.stream().allMatch(g -> g.owner == 0), "no killer: the drops are nobody's");
            assertTrue(world.server.labKill("nobody here").startsWith("{\"refused\":"));

            assertEquals("{}", world.server.labSpawnNpc(MUGGER, 125, 651, 1, 5));
            Npc mugger = world.call(() -> {
                var w = world.server.world();
                for (int i = 0; i < w.npcCount; i++) {
                    Npc n = w.npcs[i];
                    if (n != null && n.id == MUGGER && n.loc.startX() == 125 && n.loc.startY() == 651) {
                        return n;
                    }
                }
                return null;
            });
            assertNotNull(mugger, "spawned");
            assertFalse(mugger.shouldRespawn, "never respawns");
            assertEquals(List.of(124, 126, 650, 652), List.of(mugger.loc.minX(), mugger.loc.maxX(), mugger.loc.minY(), mugger.loc.maxY()),
                    "wanders within the radius");
            boolean waits = world.call(() -> world.server.world().events.tracked().stream().anyMatch(e -> e.name().equals("Spawn NPC Command")));
            assertTrue(waits, "its removal waits");
            assertTrue(world.server.labSpawnNpc(-1, 125, 651, 1, 5).startsWith("{\"refused\":"), "no such NPC");

            // A spawn's NPC killed by no one's hand: gone, nothing dropped, its respawn counting down; then back at once.
            Npc man = world.call(() -> {
                var w = world.server.world();
                for (int i = 0; i < w.npcCount; i++) {
                    Npc n = w.npcs[i];
                    if (n != null && n.shouldRespawn && n.def.respawnTime() > 0 && !n.killed && !n.removed) {
                        return n;
                    }
                }
                return null;
            });
            assertNotNull(man, "an NPC that respawns");
            int groundBefore = world.call(() -> world.server.world().ground.at(man.x, man.y).size());
            assertEquals("[]", world.server.labRespawns(), "none waiting");
            assertEquals("{}", world.server.labKillNpc(man.index));
            assertTrue(world.call(() -> man.killed && man.removed && man.respawning), "removed, waiting to respawn");
            assertEquals(groundBefore, world.call(() -> world.server.world().ground.at(man.x, man.y).size()), "nothing dropped");
            String waiting = world.server.labRespawns();
            assertTrue(waiting.startsWith("[{\"index\":" + man.index + ",\"id\":" + man.id + ",\"x\":" + man.loc.startX() + ",\"y\":"
                    + man.loc.startY() + ",\"ticks\":"), waiting);
            assertTrue(world.server.labKillNpc(man.index).startsWith("{\"refused\":"), "dead already");
            world.ticks(1);
            assertEquals("{}", world.server.labRespawnNpc(man.index));
            assertEquals(List.of(false, false, false, man.loc.startX(), man.loc.startY()),
                    world.call(() -> List.of(man.killed, man.removed, man.respawning, man.x, man.y)), "back at its spawn");
            assertEquals("[]", world.server.labRespawns(), "none waiting once back");
            boolean stale = world.call(() -> world.server.world().events.tracked().stream()
                    .anyMatch(e -> e.name().equals("Respawn NPC") && e.running()));
            assertFalse(stale, "its respawn's event stopped");
            assertTrue(world.server.labRespawnNpc(man.index).startsWith("{\"refused\":"), "alive");
            assertTrue(world.server.labKillNpc(-1).startsWith("{\"refused\":"), "no NPC there");
        }
    }

    @Test
    void aLiveWorldTakesNoCall(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of())) {
            assertThrows(IllegalStateException.class, () -> world.server.labKill("labbot"));
            assertThrows(IllegalStateException.class, () -> world.server.labSpawnNpc(MUGGER, 125, 651, 1, 5));
            assertThrows(IllegalStateException.class, () -> world.server.labKillNpc(0));
            assertThrows(IllegalStateException.class, () -> world.server.labRespawnNpc(0));
            assertThrows(IllegalStateException.class, world.server::labRespawns);
            assertThrows(IllegalStateException.class, world.server::labLooks);
            assertThrows(IllegalStateException.class, () -> world.server.labEdit("labbot", "{\"kind\":\"location\",\"x\":125,\"y\":650}"));
            assertThrows(IllegalStateException.class, world.server::labShow);
        }
    }

    private static long carried(Player p, int id) {
        long n = 0;
        for (Item i : p.inventory) {
            if (i.id == id) {
                n += i.amount;
            }
        }
        return n;
    }
}
