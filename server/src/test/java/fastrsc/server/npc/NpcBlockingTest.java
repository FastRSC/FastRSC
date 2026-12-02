package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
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
import org.junit.jupiter.api.Test;

/**
 * NPCs blocking NPCs. Upstream lets {@code npc_blocking} decide for an NPC walker, so at 2 only an aggressive NPC blocks
 * one (PathValidation.java:671-686), and any failed step drops the walk (WalkingQueue.java:93-96). Jagex's NPCs never step
 * onto a tile another NPC holds or past a mob beside a diagonal; an idle walk or a retreat that a mob blocks waits and steps
 * on once the tile frees, or steps along the axis with the more of the walk left, or else the other, and keeps its wait
 * when a roll's walk would only wait too, as the recordings show,
 * a deliberate deviation (design §2, U230). Cows on an open field north of Lumbridge. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcBlockingTest {

    private static final int COW = 6;
    private static final int X = 140;
    private static final int Y = 628;

    private static Npc cow(GameWorld world, int x, int y) {
        Npc n = world.registerNpc(new NpcLoc(COW, x, y, x - 10, x + 10, y - 10, y + 10));
        n.teleporting = false;
        return n;
    }

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** The field is open: every step this test takes passes the walls. */
    private static void open(Pathing pathing, Npc walker) {
        for (int dx = -1; dx <= 4; dx++) {
            for (int dy = -1; dy <= 3; dy++) {
                for (int sx = -1; sx <= 1; sx++) {
                    for (int sy = -1; sy <= 1; sy++) {
                        assertTrue(pathing.checkAdjacent(walker, X + dx, Y + dy, X + dx + sx, Y + dy + sy), "an open field at " + (X + dx) + ", " + (Y + dy));
                    }
                }
            }
        }
    }

    @Test
    void everyNpcBlocksAnNpcAndAPlayerStillPasses() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y);
        assertFalse(pathing.checkAdjacent(walker, X, Y, X + 1, Y), "a cow on the tile blocks a cow");
        Player p = TestWorld.player(world, "walker", 1, X + 2, Y);
        assertTrue(pathing.checkAdjacentForPlayer(p, X + 2, Y, X + 1, Y), "npc_blocking 2 still lets a player onto a cow's tile");
    }

    @Test
    void aDiagonalStepNeverPassesAMobBesideIt() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y);
        assertFalse(pathing.checkAdjacent(walker, X, Y, X + 1, Y + 1), "a cow beside the diagonal");
        assertFalse(pathing.checkAdjacent(walker, X, Y, X + 1, Y - 1), "a cow beside the other diagonal");
        assertTrue(pathing.checkAdjacent(walker, X, Y, X - 1, Y + 1), "the far diagonals are open");
        TestWorld.player(world, "standing", 1, X - 1, Y);
        assertFalse(pathing.checkAdjacent(walker, X, Y, X - 1, Y + 1), "a player beside the diagonal");
    }

    @Test
    void aHeldWalkWaitsAndStepsOnOnceTheTileFrees() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        Npc blocker = cow(world, X + 1, Y);
        pathing.walk(walker, X + 3, Y, true);
        assertEquals(3, walker.pathLen);
        pathing.step(walker);
        assertEquals(X, walker.x, "the step a cow blocks waits");
        assertTrue(walker.held);
        assertEquals(3, walker.pathLen, "the walk is kept, its step still first");
        pathing.step(walker);
        assertEquals(X, walker.x);
        pathing.moveTo(blocker, X + 1, Y + 2);
        pathing.step(walker);
        assertEquals(X + 1, walker.x, "the tile freed, the walk steps on");
        assertFalse(walker.held);
        pathing.step(walker);
        pathing.step(walker);
        assertEquals(X + 3, walker.x);
        assertTrue(walker.finishedPath());
    }

    @Test
    void aBlockedDiagonalStepsAlongTheAxisWithMoreToGoAndWalksOn() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y + 1);
        pathing.walk(walker, X + 3, Y + 2, true);
        pathing.step(walker);
        assertEquals(X + 1, walker.x, "three to go east, two north: east");
        assertEquals(Y, walker.y);
        for (int t = 0; t < 6 && !walker.finishedPath(); t++) {
            pathing.step(walker);
        }
        assertEquals(X + 3, walker.x, "the walk goes on to its end");
        assertEquals(Y + 2, walker.y);
        assertTrue(walker.finishedPath());
    }

    @Test
    void aBlockedDiagonalStepsAlongTheOtherAxisWhenThatOneIsBlocked() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y + 1);
        cow(world, X + 1, Y);
        pathing.walk(walker, X + 3, Y + 2, true);
        pathing.step(walker);
        assertEquals(X, walker.x, "east blocked: the cow goes north");
        assertEquals(Y + 1, walker.y);
        assertFalse(walker.held);
    }

    @Test
    void aStraightWalkTurnsAtTheNpcAheadWhereItGoesOnDiagonally() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y);
        pathing.walk(walker, X + 2, Y + 1, true);
        pathing.step(walker);
        assertEquals(X, walker.x, "the diagonal past the cow ahead is blocked, east is the cow: the walk turns north");
        assertEquals(Y + 1, walker.y);
        for (int t = 0; t < 4 && !walker.finishedPath(); t++) {
            pathing.step(walker);
        }
        assertEquals(X + 2, walker.x, "and walks on to its end");
        assertEquals(Y + 1, walker.y);
    }

    @Test
    void aBlockedDiagonalWaitsWhenBothAxesAreBlocked() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y + 1);
        cow(world, X + 1, Y);
        cow(world, X, Y + 1);
        pathing.walk(walker, X + 3, Y + 2, true);
        pathing.step(walker);
        assertEquals(X, walker.x, "east and north blocked: the cow waits");
        assertEquals(Y, walker.y);
        assertTrue(walker.held);
    }

    @Test
    void aWalkThatDoesNotHoldIsDroppedAsUpstreams() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        cow(world, X + 1, Y);
        pathing.walk(walker, X + 3, Y, false);
        pathing.step(walker);
        assertEquals(X, walker.x);
        assertTrue(walker.finishedPath(), "a chase's or a plugin's walk ends at the block");
        assertFalse(walker.held);
    }

    @Test
    void anNpcAPluginSpawnedWalksAndBlocksAsUpstreams() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Pathing pathing = new Pathing(world);
        Npc walker = cow(world, X, Y);
        open(pathing, walker);
        Npc summoned = cow(world, X + 1, Y);
        summoned.shouldRespawn = false;
        assertTrue(pathing.checkAdjacent(walker, X, Y, X + 1, Y), "a summoned cow does not block a cow");
        walker.shouldRespawn = false;
        Npc other = cow(world, X, Y + 1);
        assertTrue(pathing.checkAdjacent(walker, X, Y, X, Y + 1), "nor is a summoned cow blocked by a cow");
        assertTrue(pathing.checkAdjacent(walker, X, Y, X + 1, Y + 1), "and it passes a cow beside a diagonal");
        assertTrue(other.shouldRespawn);
    }

    @Test
    void anIdleNpcWaitingOnAnNpcStillStartsWalks() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc walker = cow(world, X, Y);
        open(ai.pathing(), walker);
        cow(world, X + 1, Y).busy = true;
        ai.pathing().walk(walker, X + 1, Y, true);
        for (int t = 0; t < 400 && walker.x == X && walker.y == Y; t++) {
            world.advanceTick();
            ai.process();
        }
        assertTrue(walker.x != X || walker.y != Y, "a roll's walk replaces the held one, so the cow leaves within 400 ticks");
    }

    @Test
    void aWaitingNpcKeepsItsWalkWhenARollsWalkWouldOnlyWaitToo() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc walker = cow(world, X, Y);
        open(ai.pathing(), walker);
        Npc blocker = null;
        for (int dx = -1; dx <= 1; dx++) {
            for (int dy = -1; dy <= 1; dy++) {
                if (dx != 0 || dy != 0) {
                    Npc c = cow(world, X + dx, Y + dy);
                    c.busy = true;
                    if (dx == 1 && dy == 0) {
                        blocker = c;
                    }
                }
            }
        }
        ai.pathing().walk(walker, X + 3, Y, true);
        for (int t = 0; t < 200; t++) {
            world.advanceTick();
            ai.process();
            assertEquals(X, walker.x, "every step from the tile waits on a cow");
            assertTrue(walker.held);
            int end = walker.path[walker.pathHead + walker.pathLen - 1];
            assertEquals(X + 3, fastrsc.world.map.WorldArea.x(end), "the walk held is the one it began");
            assertEquals(Y, fastrsc.world.map.WorldArea.y(end));
        }
        ai.pathing().moveTo(blocker, X + 1, Y + 5);
        world.advanceTick();
        ai.process();
        assertEquals(X + 1, walker.x, "the tile freed, the held walk steps into it");
    }

    @Test
    void aRetreatWaitsOnAnNpcThenEndsAtItsTime() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc walker = cow(world, X, Y);
        open(ai.pathing(), walker);
        cow(world, X + 1, Y).busy = true;
        world.advanceTick();
        walker.state = NpcAi.State.RETREAT;
        walker.combatTimer = world.gameTime();
        ai.pathing().walk(walker, X + 3, Y, true);
        for (int t = 0; t < 5; t++) {
            world.advanceTick();
            ai.process();
        }
        assertEquals(X, walker.x);
        assertTrue(walker.held, "the retreat waits behind the cow");
        assertEquals(NpcAi.State.RETREAT, walker.state);
        for (int t = 0; t < 15 * (int) Math.ceil(640.0 / world.gameTick); t++) {
            world.advanceTick();
            ai.process();
        }
        assertEquals(NpcAi.State.ROAM, walker.state, "a retreat waiting on a mob ends as a finished one");
    }
}
