package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
import fastrsc.world.spawn.MoveRestrict;
import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The floor restriction (U246). Upstream's NPCs walk any floor; Jagex's NPCs of a restricted type never stepped onto the
 * floor kind it forbids, outdoors only or indoors only, indoors being a tile whose ground overlay is a floor of type 2,
 * as the recordings show, a deliberate deviation (design §2, U246). An idle walk or a retreat (a walk that holds, U230)
 * ends at such a step; a chase's or a plugin's walk takes it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcFloorRestrictTest {

    private static final int TICKS = 1500;
    private static final int COW = 6;
    private static final int SHEEP = 2;
    private static final int JAILGUARD = 127;
    private static final int BANDIT = 232;
    private static final int NOTERAZZO = 233;
    private static final int BANKER = 95;
    private static final int[][] D = {{0, -1}, {1, -1}, {1, 0}, {1, 1}, {0, 1}, {-1, 1}, {-1, 0}, {-1, -1}};

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /**
     * Every NPC of a restricted type standing beside the floor its type forbids, after the world's NPCs have roamed for 500
     * ticks: a walk that holds, to that tile, ends at the step and leaves the NPC where it stood; the same walk that does
     * not hold takes the step.
     */
    @Test
    void aHoldingWalkEndsAtAStepOntoTheForbiddenFloorAndOtherWalksTakeIt() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        for (int t = 1; t <= 500; t++) {
            world.advanceTick();
            ai.process();
        }
        Pathing pathing = new Pathing(world);
        int held = 0;
        int taken = 0;
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            int restrict = MoveRestrict.of(n.id);
            if (restrict == MoveRestrict.NONE || pathing.forbidden(n, n.x, n.y)) {
                continue;
            }
            for (int[] d : D) {
                int x = n.x + d[0];
                int y = n.y + d[1];
                if (!pathing.forbidden(n, x, y)) {
                    continue;
                }
                int sx = n.x;
                int sy = n.y;
                pathing.walk(n, x, y, true);
                if (n.pathLen != 1) {
                    n.resetPath();
                    continue;
                }
                pathing.step(n);
                assertEquals(sx, n.x, "NPC " + n.id + " at " + sx + "," + sy + " stepping to " + x + "," + y);
                assertEquals(sy, n.y);
                assertEquals(0, n.pathLen);
                held++;
                pathing.walk(n, x, y, false);
                pathing.step(n);
                if (n.x == x && n.y == y) {
                    taken++;
                }
                break;
            }
        }
        assertTrue(held > 20, "holding walks onto the forbidden floor: " + held);
        assertTrue(taken > 2, "the same walks that do not hold, taking the step: " + taken);
    }

    /**
     * On the seeded world with no players no NPC of a restricted type steps onto the floor it forbids, so outdoors-only
     * types hold no tick indoors and indoors-only types none outdoors, but where one starts on it, where Jagex's hold
     * their kind: cows 0 indoors of 5,557,524 idle ticks, sheep 0 of 2,240,197, jailguards 0 of 606,847, bandits 0 of
     * 106,217 (upstream's walks: 0.007, 0.000, 0.079 and 0.097 indoors); Noterazzo 1.000 indoors of 116,104 (upstream's
     * 0.491), bankers 1.000 of 6,285,918.
     */
    @Test
    void noRestrictedNpcStepsOntoTheFloorItsTypeForbids() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        Pathing pathing = new Pathing(world);
        Map<Integer, long[]> share = new HashMap<>();
        int[] x = new int[world.npcCount];
        int[] y = new int[world.npcCount];
        boolean[] startForbidden = new boolean[world.npcCount];
        for (int i = 0; i < world.npcCount; i++) {
            x[i] = world.npcs[i].x;
            y[i] = world.npcs[i].y;
            startForbidden[i] = pathing.forbidden(world.npcs[i], x[i], y[i]);
        }
        long unrestrictedCrossings = 0;
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                boolean moved = n.x != x[i] || n.y != y[i];
                if (MoveRestrict.of(n.id) == MoveRestrict.NONE) {
                    if (moved && pathing.indoors(n.x, n.y) != pathing.indoors(x[i], y[i])) {
                        unrestrictedCrossings++;
                    }
                } else {
                    if (moved) {
                        assertTrue(!pathing.forbidden(n, n.x, n.y), "NPC " + n.id + " stepped from " + x[i] + "," + y[i]
                                + " onto " + n.x + "," + n.y + ", tick " + t);
                    }
                    if (!startForbidden[i]) {
                        long[] s = share.computeIfAbsent(n.id, k -> new long[2]);
                        s[0]++;
                        if (pathing.indoors(n.x, n.y)) {
                            s[1]++;
                        }
                    }
                }
                x[i] = n.x;
                y[i] = n.y;
            }
        }
        assertTrue(unrestrictedCrossings > 100, "unrestricted NPCs crossing between the floor kinds: " + unrestrictedCrossings);
        for (int id : new int[] {COW, SHEEP, JAILGUARD, BANDIT}) {
            assertEquals(0, share.get(id)[1], "type " + id + "'s ticks indoors");
        }
        for (int id : new int[] {NOTERAZZO, BANKER}) {
            assertEquals(share.get(id)[0], share.get(id)[1], "type " + id + "'s ticks indoors");
        }
    }
}
