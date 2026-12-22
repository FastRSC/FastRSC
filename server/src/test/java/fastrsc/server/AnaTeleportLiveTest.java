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
 * then has no answer, and the caster stays. On a world stepped tick by tick, over a socket; needs {@code -Dfastrsc.dataRoot}.
 */
class AnaTeleportLiveTest {

    /** {@code ItemId.ANA_IN_A_BARREL}. */
    private static final int ANA_IN_A_BARREL = 1039;

    @Test
    void aTeleportHoldingAnaIsRefused(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = SteppedWorld.boot(dir, 1, Map.of(), List.of(new SteppedWorld.Character("caster", 120, 648)))) {
            w.login("caster", false);
            w.stepUntil(() -> w.server.online("caster") != null, 50, "logged in");
            int spell = w.call(() -> {
                GameWorld world = w.server.world();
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
            w.step();
            w.step();
            byte[] cast = ByteBuffer.allocate(2).putShort((short) spell).array();
            w.send("caster", 0, new byte[0], 137, cast);
            long first = w.stepUntil(() -> w.text("caster").contains("You can't teleport while holding Ana,"), 20, "her first line");
            assertTrue(w.call(() -> w.server.online("caster").busy), "busy between her lines");
            w.send("caster", 0, new byte[0], 137, cast);
            long second = w.stepUntil(() -> w.text("caster").contains("It's just too difficult to concentrate."), 20, "her second line");
            assertEquals(first + 2, second, "her second line two ticks after the first");
            for (int i = 0; i < 3; i++) {
                w.step();
            }
            assertEquals(1, w.text("caster").split("You can't teleport while holding Ana,", -1).length - 1, "the cast between unanswered");
            assertTrue(w.call(() -> !w.server.online("caster").busy), "free after her second line");
            assertNotNull(w.call(() -> w.server.online("caster")), "still in the world");
            assertFalse(((SteppedWorld.SocketClient) w.client("caster")).closedWithin(0), "the connection open");
            assertEquals(List.of(120, 648), w.call(() -> List.of(w.server.online("caster").x, w.server.online("caster").y)), "not teleported");
        }
    }
}
