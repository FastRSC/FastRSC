package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.Arrays;
import org.junit.jupiter.api.Test;

/**
 * {@code npc_sleep} on a seeded Uranium world: with no player near, every idle NPC of the world's spawns sleeps where it
 * stands; woken, it has caught up on its idle walking, so the NPCs stand spread over their boxes as those of a world that
 * ran them all along, not on the tiles they fell asleep on. Needs {@code -Dfastrsc.dataRoot}.
 */
class NpcSleepTest {

    private static final int TICKS = 600;

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** Per NPC slot: 1 where it stands off the tile it spawned on, 0 on it, -1 for no NPC; and its tile packed, last. */
    private static long[] where(GameWorld world) {
        long[] w = new long[world.npcCount * 2];
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            w[2 * i] = n == null ? -1 : n.x != n.loc.startX() || n.y != n.loc.startY() ? 1 : 0;
            w[2 * i + 1] = n == null ? -1 : ((long) n.x << 32) | n.y;
        }
        return w;
    }

    private static double offSpawn(long[] w) {
        int off = 0;
        int all = 0;
        for (int i = 0; i < w.length; i += 2) {
            if (w[i] >= 0) {
                all++;
                off += (int) w[i];
            }
        }
        return off / (double) all;
    }

    /**
     * {@code TICKS} ticks of a world with no player, its NPCs asleep when {@code sleep}: where they stand; when sleeping,
     * after a pass with a player beside every NPC, which wakes them all, where they stood before it in {@code beforeWaking}.
     */
    private static long[] run(boolean sleep, long[] beforeWaking) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        NpcStatRestore restore = new NpcStatRestore(world);
        if (sleep) {
            ai.sleepFarFromPlayers();
        }
        long[] start = where(world);
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.sleepPass(new int[0], new int[0], 0, restore);
            restore.process(ai::asleep);
            ai.process();
        }
        if (!sleep) {
            return where(world);
        }
        long[] slept = where(world);
        System.arraycopy(slept, 0, beforeWaking, 0, slept.length);
        int sleepers = 0;
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null && ai.asleep(world.npcs[i])) {
                sleepers++;
                assertEquals(start[2 * i + 1], slept[2 * i + 1], "NPC " + i + " stands where it fell asleep");
            }
        }
        assertTrue(sleepers > world.npcCount * 9 / 10, "nearly every NPC asleep: " + sleepers + " of " + world.npcCount);
        boolean[] wasAsleep = new boolean[world.npcCount];
        Npc first = null;
        for (int i = 0; i < world.npcCount; i++) {
            wasAsleep[i] = world.npcs[i] != null && ai.asleep(world.npcs[i]);
            if (wasAsleep[i] && first == null) {
                first = world.npcs[i];
            }
        }
        int fx = first.x;
        int fy = first.y;
        // The tick's end, as GameServer's update phase clears it.
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                world.npcs[i].teleporting = false;
            }
        }
        ai.wakeNear(new int[] {fx}, new int[] {fy}, 1);
        int distance = world.config.client().viewDistance() * 8 - 1 + NpcAi.WAKE_MARGIN;
        for (int i = 0; i < world.npcCount; i++) {
            if (wasAsleep[i]) {
                Npc n = world.npcs[i];
                int x = (int) (slept[2 * i + 1] >> 32);
                int y = (int) slept[2 * i + 1];
                boolean near = Math.abs(x - fx) <= distance && Math.abs(y - fy) <= distance;
                assertEquals(!near, ai.asleep(n), "NPC " + i + (near ? " beside the player wakes" : " far from the player sleeps on"));
                // A viewer may know it where it slept: one woken onto another tile is sent anew, not as a step.
                assertEquals(n.x != x || n.y != y, n.teleporting, "NPC " + i + " shown as a teleport exactly when it woke elsewhere");
            }
        }
        int[] xs = new int[world.npcCount];
        int[] ys = new int[world.npcCount];
        int k = 0;
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                xs[k] = world.npcs[i].x;
                ys[k++] = world.npcs[i].y;
            }
        }
        world.advanceTick();
        ai.sleepPass(xs, ys, k, restore);
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                assertFalse(ai.asleep(world.npcs[i]), "NPC " + i + " woken");
            }
        }
        return where(world);
    }

    @Test
    void woken_npcs_stand_where_their_idle_walks_could_have_taken_them() throws Exception {
        long[] awake = run(false, null);
        long[] beforeWaking = new long[awake.length];
        long[] woken = run(true, beforeWaking);
        double ran = offSpawn(awake);
        double caughtUp = offSpawn(woken);
        System.out.printf("off their spawn tile: %.3f after %d ticks awake, %.3f asleep, %.3f woken%n", ran, TICKS,
                offSpawn(beforeWaking), caughtUp);
        assertTrue(ran > 0.3, "the awake world's NPCs wander off their spawn tiles: " + ran);
        assertEquals(ran, caughtUp, 0.05, "woken NPCs off their spawn tiles as often as the awake world's");
        long[] again = run(true, new long[awake.length]);
        assertTrue(Arrays.equals(woken, again), "the same seed wakes them to the same tiles");
    }
}
