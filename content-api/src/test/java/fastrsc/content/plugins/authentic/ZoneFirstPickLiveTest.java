package fastrsc.content.plugins.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * At Grip's drinks cabinet in the Heroes' Quest, the pirate guard that speaks is the one of the lowest index in the
 * player's own 8×8 zone, else the lowest outside it, within 8 tiles, as in 49 of 49 recorded scenes (R-149c91b4,
 * R-34c71b76, R-c99f6c49), a deliberate deviation (design §2, U227). Upstream's takes the last in view order within 9
 * (HerosQuest.java:655, Functions.java:609-627); the lowest index alone fits 26. Here the guard outside the zone has the
 * lower index, is nearer and is last in view, so every other rule takes it. On a live Uranium world over sockets; runs
 * only with {@code -Dfastrsc.dataRoot}.
 */
class ZoneFirstPickLiveTest {

    private static final int USER = 10;
    /** {@code NpcId.GUARD_PIRATE} and {@code NpcId.GRIP}. */
    private static final int GUARD = 258;
    private static final int GRIP = 259;
    /** Grip's cupboard, 263 at 461,675; the player beside it at 462,675, in the zone 456-463, 672-679. */
    private static final int[] CUPBOARD = {461, 675};
    private static final int[] STAND = {462, 675};

    private static List<Npc> npcs(GameWorld world, int id) {
        List<Npc> out = new ArrayList<>();
        for (Npc n : world.npcs) {
            if (n != null && n.id == id) {
                out.add(n);
            }
        }
        return out;
    }

    /** Puts the NPC on the tile, its walk put off; a move puts it last in its region's order (Region.java:173-196). */
    private static void put(GameWorld world, Npc n, int x, int y) {
        n.resetPath();
        n.x = x;
        n.y = y;
        n.lastMovement = world.gameTime();
        world.regions.moved(n);
    }

    @Test
    void theGuardInThePlayersZoneSpeaksThoughAnotherOfLowerIndexIsNearer(@TempDir Path dir) throws Exception {
        String name = "hero";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            int[] indexes = live.call(world -> {
                List<Npc> guards = npcs(world, GUARD);
                assertTrue(guards.size() >= 2, "two pirate guards");
                Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
                p.x = STAND[0];
                p.y = STAND[1];
                world.regions.moved(p);
                for (Npc g : guards.subList(2, guards.size())) {
                    put(world, g, 470, 700);
                }
                for (Npc g : npcs(world, GRIP)) {
                    put(world, g, 470, 702);
                }
                // The higher index in the zone, 3 tiles away; then the lower outside it, 2 tiles away and last in view.
                put(world, guards.get(1), 459, 673);
                put(world, guards.get(0), 464, 675);
                return new int[] {guards.get(0).index, guards.get(1).index};
            });
            assertTrue(indexes[0] < indexes[1]);
            live.ticks(2);
            client.send(136, ByteBuffer.allocate(4).putShort((short) CUPBOARD[0]).putShort((short) CUPBOARD[1]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("That's his drinks cabinet"), "a guard speaks");
            assertEquals(indexes[1], live.<Integer>of(name, p -> p.interactingNpc == null ? null : p.interactingNpc.index),
                "the guard in the player's zone");
        }
    }
}
