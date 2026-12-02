package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.spawn.NpcLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * How often an NPC at rest steps toward a player, by the player's distance at the NPC's turn and whether it has just
 * come that near, in a seeded world against Jagex's NPCs in the 10,034 recordings (`scratch/aggro/out/hunt6.txt`,
 * `entry.txt`; the turn after the player's move). Upstream's UndeadOnes hunt only from {@code aggro_range} 1
 * (NpcBehavior.java:51-63, :111; U35); Jagex's hunt a player who becomes one they may hunt within 4, by coming near or
 * by the end of the player's fight, none already so, and a hunt a wall stops stands there,
 * a deliberate deviation (design §2, U231). Jagex's answer: reachable, 0.72 at 3 tiles and 0.82 at 4, 0.09 at 5; a player moving within 4 for two
 * ticks or more 0.003 and 0.002; at the undead camp's safespot, the turn after the player's fight ends, 0.62 at 3 and 0.51
 * at 4, against 0.02 to 0.03 at other lags; a hunt frozen at a fence 0.000; other aggressive types pooled 0.03 at 2 to
 * 5. Bounds are wide; the player's moves come from a seeded {@link Random}. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class AggroRangeRatesTest {

    private static final int UNDEAD_ONE = 542;
    private static final int MOSS_GIANT = 104;

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    private static int cheb(int ax, int ay, int bx, int by) {
        return Math.max(Math.abs(ax - bx), Math.abs(ay - by));
    }

    /** Rest turns and steps toward the player, by [entered 1, else 0][distance at the turn]. */
    private record Rates(long[][] rows, long[][] toward, double huntingShare) {
        double rate(int entered, int from, int to) {
            long n = 0;
            long k = 0;
            for (int d = from; d <= to; d++) {
                n += rows[entered][d];
                k += toward[entered][d];
            }
            assertTrue(n >= 200, "rows at " + from + " to " + to + ", entered " + entered + ": " + n);
            return k / (double) n;
        }
    }

    /**
     * {@code ticks} ticks: each tick the NPC phase, then the player's move, which {@code mover} makes. A row is an NPC at
     * rest (roaming, out of combat, still the tick before) 2 to 10 tiles from the player at its turn.
     */
    private static Rates run(GameWorld world, List<Npc> npcs, Player p, int ticks, Runnable mover) {
        NpcAi ai = ai(world);
        int n = npcs.size();
        int[] lx = new int[n];
        int[] ly = new int[n];
        int[] before = new int[n];
        boolean[] movedLast = new boolean[n];
        for (int i = 0; i < n; i++) {
            lx[i] = npcs.get(i).x;
            ly[i] = npcs.get(i).y;
            before[i] = 99;
        }
        long[][] rows = new long[2][11];
        long[][] toward = new long[2][11];
        long hunting = 0;
        for (int t = 0; t < ticks; t++) {
            world.advanceTick();
            int[] d = new int[n];
            boolean[] rest = new boolean[n];
            for (int i = 0; i < n; i++) {
                Npc q = npcs.get(i);
                d[i] = cheb(q.x, q.y, p.x, p.y);
                rest[i] = !movedLast[i] && q.state == NpcAi.State.ROAM && !q.inCombat();
            }
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc q = npcs.get(i);
                boolean moved = q.x != lx[i] || q.y != ly[i];
                if (rest[i] && d[i] >= 2 && d[i] <= 10) {
                    int e = d[i] <= 4 && before[i] > 4 ? 1 : 0;
                    rows[e][d[i]]++;
                    if (moved && cheb(q.x, q.y, p.x, p.y) < d[i]) {
                        toward[e][d[i]]++;
                    }
                }
                if (q.state == NpcAi.State.AGGRO) {
                    hunting++;
                }
                movedLast[i] = moved;
                lx[i] = q.x;
                ly[i] = q.y;
                before[i] = d[i];
            }
            mover.run();
        }
        return new Rates(rows, toward, hunting / (double) ((long) ticks * n));
    }

    private static void moveTo(GameWorld world, Player p, int x, int y) {
        p.x = x;
        p.y = y;
        world.regions.moved(p);
    }

    /**
     * Open ground, one NPC: the player stands 12 tiles off, and now and then comes to a tile 3 to 7 tiles from it for one
     * tick, so a hunt's first step is seen and never reaches a fight.
     */
    private static Rates openGround(int id) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Npc n = world.registerNpc(new NpcLoc(id, 140, 628, 135, 145, 623, 633));
        n.teleporting = false;
        Player p = TestWorld.player(world, "visitor", 1, 152, 628);
        Random r = new Random(231);
        return run(world, List.of(n), p, 20_000, () -> {
            if (cheb(n.x, n.y, p.x, p.y) <= 7 || r.nextInt(4) != 0) {
                moveTo(world, p, n.x + 12, n.y);
            } else {
                int d = 3 + r.nextInt(5);
                int o = r.nextInt(2 * d + 1) - d;
                int[][] at = {{d, o}, {-d, o}, {o, d}, {o, -d}};
                int[] k = at[r.nextInt(4)];
                moveTo(world, p, n.x + k[0], n.y + k[1]);
            }
        });
    }

    @Test
    void anUndeadOneAnswersAnEntryWithinFourOnOpenGround() throws Exception {
        Rates undead = openGround(UNDEAD_ONE);
        double in = undead.rate(1, 3, 4);
        double out = undead.rate(0, 5, 7);
        assertTrue(in >= 0.6, "entered at 3 to 4: " + in + " (Jagex 0.72 to 0.82)");
        assertTrue(out <= 0.15, "at 5 to 7: " + out + " (Jagex 0.09 at 5)");
        Rates giant = openGround(MOSS_GIANT);
        double other = giant.rate(1, 3, 4);
        assertTrue(other <= 0.15, "a moss giant entered at 3 to 4: " + other + " (Jagex, other types, 0.03)");
    }

    /**
     * The undead camp's two west pens, their spawns as NpcLocs.json has them; the player stands at the safespot between
     * them, 387,852, in a fight for 20 ticks of each 30 and out of one for 10, as Jagex's safespot players are most of the
     * time (`scratch/aggro-range/pens`).
     */
    @Test
    void theCampsPenUndeadHuntAtAFightsEndAndStandAtTheFence() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Npc> npcs = new ArrayList<>();
        for (Npc n : new Npc[] {world.registerNpc(new NpcLoc(UNDEAD_ONE, 385, 850, 380, 390, 845, 850)),
                world.registerNpc(new NpcLoc(UNDEAD_ONE, 385, 854, 380, 390, 849, 859))}) {
            n.teleporting = false;
            npcs.add(n);
        }
        Npc opponent = world.registerNpc(new NpcLoc(6, 400, 830, 400, 400, 830, 830));
        Player p = TestWorld.player(world, "safespot", 1, 387, 852);
        NpcAi ai = ai(world);
        int n = npcs.size();
        int[] lx = new int[n];
        int[] ly = new int[n];
        boolean[] movedLast = new boolean[n];
        boolean[] huntedLast = new boolean[n];
        // The turn after the fight's end: [rows, toward]. Every later turn out of the fight finds the pens' NPCs hunting.
        long[] rest = new long[2];
        long frozen = 0;
        long frozenSteps = 0;
        boolean fightingBefore = false;
        for (int t = 0; t < 30_000; t++) {
            boolean fighting = t % 30 < 20;
            p.opponent = fighting ? opponent : null;
            p.sprite = fighting ? 8 : 0;
            world.advanceTick();
            int[] d = new int[n];
            boolean[] atRest = new boolean[n];
            for (int i = 0; i < n; i++) {
                Npc q = npcs.get(i);
                d[i] = cheb(q.x, q.y, p.x, p.y);
                atRest[i] = !movedLast[i] && q.state == NpcAi.State.ROAM && !q.inCombat();
            }
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc q = npcs.get(i);
                boolean moved = q.x != lx[i] || q.y != ly[i];
                if (!fighting && fightingBefore && atRest[i] && d[i] >= 3 && d[i] <= 4) {
                    rest[0]++;
                    if (moved && cheb(q.x, q.y, p.x, p.y) < d[i]) {
                        rest[1]++;
                    }
                }
                boolean hunted = q.state == NpcAi.State.AGGRO;
                if (!fighting && hunted && huntedLast[i] && !movedLast[i]) {
                    frozen++;
                    if (moved) {
                        frozenSteps++;
                    }
                }
                huntedLast[i] = hunted;
                movedLast[i] = moved;
                lx[i] = q.x;
                ly[i] = q.y;
            }
            fightingBefore = fighting;
        }
        System.out.println("pens: after a fight's end " + rest[1] + " of " + rest[0] + ", frozen steps " + frozenSteps + " of " + frozen);
        assertTrue(rest[0] >= 200, "rest turns at 3 to 4 after a fight's end: " + rest[0]);
        double atEnd = rest[1] / (double) rest[0];
        assertTrue(atEnd >= 0.3 && atEnd <= 0.8, "the turn after the fight's end, at 3 to 4: " + atEnd + " (Jagex 0.51 to 0.62)");
        assertTrue(frozen >= 200, "hunts standing: " + frozen);
        assertTrue(frozenSteps / (double) frozen <= 0.02, "a hunt at the fence steps in " + frozenSteps + " of " + frozen + " (Jagex 0.000)");
    }
}
