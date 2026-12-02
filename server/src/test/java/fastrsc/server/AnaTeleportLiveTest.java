package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.SpellDef;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A teleport cast holding Ana in a barrel is refused as Jagex's server refuses it, a
 * deliberate deviation (design §2, U105): her second line two ticks after the first, the caster busy between, so a cast
 * then has no answer, and the caster stays. Upstream calls {@code mes} and {@code delay} from the spell's packet
 * handler (SpellHandler.java:1833-1836), which have no plugin task there (Functions.java:197): the packet fails and the
 * player is logged out. On a live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class AnaTeleportLiveTest {

    /** {@code ItemId.ANA_IN_A_BARREL}. */
    private static final int ANA_IN_A_BARREL = 1039;

    @Test
    void aTeleportHoldingAnaIsRefused(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("caster", 10, 120, 648));
                LiveWorld.Client client = live.logIn("caster")) {
            int spell = live.call(() -> {
                GameWorld world = live.server.world();
                List<SpellDef> spells = world.image.definitions().spells();
                int index = -1;
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("Varrock teleport")) {
                        index = i;
                    }
                }
                Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("caster"));
                int magic = world.skills.index("Magic");
                p.level[magic] = 99;
                p.maxLevel[magic] = 99;
                for (SpellDef.RuneCost r : spells.get(index).requiredRunes()) {
                    p.inventory.add(new Item(r.rune(), r.count(), false, false));
                }
                p.inventory.add(new Item(ANA_IN_A_BARREL, 1, false, false));
                return index;
            });
            assertTrue(spell >= 0, "the Varrock teleport");
            live.ticks(2);
            byte[] cast = ByteBuffer.allocate(2).putShort((short) spell).array();
            client.send(137, cast);
            long first = tickOf(live, client, "You can't teleport while holding Ana,");
            boolean busy = live.of("caster", p -> p.busy);
            assertTrue(busy, "busy between her lines");
            client.send(137, cast);
            long second = tickOf(live, client, "It's just too difficult to concentrate.");
            assertEquals(first + 2, second, "her second line two ticks after the first");
            live.ticks(3);
            assertEquals(1, client.text().split("You can't teleport while holding Ana,", -1).length - 1, "the cast between unanswered");
            boolean free = !live.of("caster", p -> p.busy);
            assertTrue(free, "free after her second line");
            assertNotNull(live.online("caster"), "still in the world");
            assertFalse(client.closed(), "the connection open");
            assertEquals(List.of(120, 648), live.of("caster", p -> List.of(p.x, p.y)), "not teleported");
        }
    }

    /** The tick the line came in: the world's tick read on the game thread, between ticks, once the client has it. */
    private static long tickOf(LiveWorld live, LiveWorld.Client client, String line) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!client.text().contains(line)) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + line);
            Thread.sleep(5);
        }
        return live.tick();
    }
}
