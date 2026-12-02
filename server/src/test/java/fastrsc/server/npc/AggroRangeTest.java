package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.spawn.NpcLoc;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * The aggression range. Upstream's scan takes any player within {@code aggro_range}, 1 for every NPC (U35), on every turn
 * (NpcBehavior.java:105-131), a chase goes on at a wall until the target leaves the box and four (:181-237), each of its
 * ticks holds the next walk off for five (:211, :158), and a Rowdy Guard's line comes with the hunt's start (Rowdy.java:12-35).
 * Jagex's UndeadOnes and Rowdy Guards hunt a player from 4 tiles on the turn it becomes one they may hunt that near,
 * whoever moved or by its fight's end, stand at a wall that stops the hunt without holding a walk off, and the guard's
 * catch takes two turns, its line on each, as the recordings show, a deliberate deviation (design §2, U231). Every other type keeps upstream's. Open ground north of Lumbridge, and the
 * undead camp's north-west pen. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class AggroRangeTest {

    private static final int UNDEAD_ONE = 542;
    private static final int ROWDY_GUARD = 716;
    private static final int MOSS_GIANT = 104;
    private static final int COW = 6;
    private static final int X = 140;
    private static final int Y = 628;

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** An NPC whose box is its tile: its wander never moves it, and a player four tiles off is inside the box and four. */
    private static Npc npc(GameWorld world, int id, int x, int y) {
        Npc n = world.registerNpc(new NpcLoc(id, x, y, x, x, y, y));
        n.teleporting = false;
        return n;
    }

    private static void moveTo(GameWorld world, Player p, int x, int y) {
        p.x = x;
        p.y = y;
        world.regions.moved(p);
    }

    /** One tick of the NPC phase. */
    private static void turn(GameWorld world, NpcAi ai) {
        world.advanceTick();
        ai.process();
    }

    /** How many times the bytes sent hold {@code text}. */
    private static int count(byte[] sent, String text) {
        byte[] t = text.getBytes(StandardCharsets.ISO_8859_1);
        int n = 0;
        outer:
        for (int i = 0; i + t.length <= sent.length; i++) {
            for (int j = 0; j < t.length; j++) {
                if (sent[i + j] != t[j]) {
                    continue outer;
                }
            }
            n++;
        }
        return n;
    }

    @Test
    void anUndeadOneHuntsAPlayerWhoComesWithinFourTiles() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc n = npc(world, UNDEAD_ONE, X, Y);
        Player p = TestWorld.player(world, "walker", 1, X + 5, Y);
        turn(world, ai);
        assertEquals(NpcAi.State.ROAM, n.state, "five tiles is out of range");
        moveTo(world, p, X + 4, Y);
        turn(world, ai);
        assertEquals(NpcAi.State.AGGRO, n.state, "hunted from four");
        assertSame(p, n.target);
        assertEquals(X + 1, n.x, "its first step is the hunt's");
    }

    @Test
    void aRowdyGuardHuntsFromFourAndAMossGiantKeepsAggroRangeOne() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc guard = npc(world, ROWDY_GUARD, X, Y);
        Npc giant = npc(world, MOSS_GIANT, X, Y + 20);
        Player g = TestWorld.player(world, "toguard", 1, X + 6, Y);
        Player m = TestWorld.player(world, "togiant", 2, X + 6, Y + 20);
        turn(world, ai);
        moveTo(world, g, X + 4, Y);
        moveTo(world, m, X + 2, Y + 20);
        turn(world, ai);
        assertSame(g, guard.target, "a Rowdy Guard hunts from four");
        assertEquals(NpcAi.State.ROAM, giant.state, "a moss giant does not from two");
        moveTo(world, m, giant.x + 1, giant.y);
        turn(world, ai);
        assertSame(m, giant.target, "and does from one, as upstream's");
    }

    @Test
    void aPlayerAlreadyInRangeIsNotHuntedWhereAnotherTypeIsEveryTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc undead = npc(world, UNDEAD_ONE, X, Y);
        Npc giant = npc(world, MOSS_GIANT, X, Y + 20);
        Player u = TestWorld.player(world, "byundead", 1, X + 8, Y);
        Player m = TestWorld.player(world, "bygiant", 2, X + 8, Y + 20);
        turn(world, ai);
        // Both come in while the scan waits out a combat timer (NpcBehavior.java:105), and stay.
        undead.combatTimer = world.gameTime();
        giant.combatTimer = world.gameTime();
        moveTo(world, u, X + 1, Y);
        moveTo(world, m, X + 1, Y + 20);
        for (int t = 0; t < 5; t++) {
            turn(world, ai);
            assertEquals(NpcAi.State.ROAM, undead.state);
        }
        for (int t = 0; t < 10; t++) {
            turn(world, ai);
            moveTo(world, u, undead.x + (t % 2 == 0 ? 2 : 1), undead.y);
            assertEquals(NpcAi.State.ROAM, undead.state, "moving within four is no entry");
        }
        assertSame(m, giant.target, "a moss giant takes a player standing beside it");
    }

    @Test
    void aLoginWithinRangeIsAnEntry() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc n = npc(world, UNDEAD_ONE, X, Y);
        turn(world, ai);
        Player p = TestWorld.player(world, "arrives", 1, X + 3, Y + 2);
        turn(world, ai);
        assertSame(p, n.target, "a player not there at the turn before was farther");
    }

    @Test
    void aFightsEndWithinRangeIsAnEntry() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc n = npc(world, UNDEAD_ONE, X, Y);
        Npc opponent = npc(world, COW, X + 6, Y + 6);
        Player p = TestWorld.player(world, "fighting", 1, X + 3, Y + 2);
        p.opponent = opponent;
        p.sprite = 8;
        for (int t = 0; t < 3; t++) {
            turn(world, ai);
            assertEquals(NpcAi.State.ROAM, n.state, "a player in a fight is not hunted");
        }
        p.opponent = null;
        p.sprite = 0;
        turn(world, ai);
        assertSame(p, n.target, "the fight's end within four is an entry");
    }

    @Test
    void aHuntAWallStopsStandsThereAndHoldsNoWalkOff() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        // The north-west pen's spawn box (NpcLocs.json), the NPC in its middle; the player in the corridor east of the fence.
        Npc n = world.registerNpc(new NpcLoc(UNDEAD_ONE, 384, 849, 380, 390, 845, 850));
        n.teleporting = false;
        // No wander before the hunt: the roll waits five ticks past lastMovement (NpcBehavior.java:158).
        n.lastMovement = world.gameTime();
        long lastMovement = n.lastMovement;
        Player p = TestWorld.player(world, "safespot", 1, 393, 852);
        turn(world, ai);
        moveTo(world, p, 387, 852);
        turn(world, ai);
        assertEquals(NpcAi.State.AGGRO, n.state, "hunted from three");
        assertEquals(385, n.x);
        assertEquals(850, n.y, "a step to the fence");
        for (int t = 0; t < 8; t++) {
            turn(world, ai);
            assertEquals(NpcAi.State.AGGRO, n.state, "the hunt stands at the wall");
            assertEquals(385, n.x);
            assertEquals(850, n.y);
        }
        assertEquals(lastMovement, n.lastMovement, "and holds no walk off");
        moveTo(world, p, 399, 852);
        turn(world, ai);
        assertEquals(NpcAi.State.ROAM, n.state, "the player out of the box and four, the hunt ends");
        assertNull(n.target);
    }

    @Test
    void aHuntAnNpcBlocksKeepsChasing() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc n = npc(world, UNDEAD_ONE, X, Y);
        npc(world, COW, X + 1, Y);
        Player p = TestWorld.player(world, "behindcow", 1, X + 6, Y);
        turn(world, ai);
        moveTo(world, p, X + 4, Y);
        turn(world, ai);
        assertEquals(NpcAi.State.AGGRO, n.state);
        for (int t = 0; t < 5; t++) {
            turn(world, ai);
            assertEquals(NpcAi.State.AGGRO, n.state, "a cow in the way keeps the chase");
            assertFalse(n.held, "a chase never holds");
        }
    }

    @Test
    void aChasingNpcsIdleWalkNeverHolds() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc giant = npc(world, MOSS_GIANT, X, Y);
        npc(world, COW, X + 1, Y);
        ai.pathing().walk(giant, X + 4, Y, true);
        ai.pathing().step(giant);
        assertTrue(giant.held, "an idle walk waits behind the cow");
        // The player comes beside it just hit: the chase starts but walks only next tick (NpcBehavior.java:211-213).
        Player p = TestWorld.player(world, "justhit", 1, X - 1, Y);
        p.combatState = Mob.CombatState.WAITING;
        p.combatTimer = world.gameTime() + world.gameTick;
        turn(world, ai);
        assertSame(p, giant.target);
        assertEquals(X, giant.x, "no chase step yet");
        assertFalse(giant.held, "the idle walk drops as upstream's, a deliberate deviation (design §2, U230)");
    }

    @Test
    void aRowdyGuardsCatchTakesTwoTurnsWithItsLineOnEach() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        NpcAi ai = ai(world);
        Npc guard = npc(world, ROWDY_GUARD, X, Y);
        Player p = TestWorld.player(world, "spotted", 1, X + 6, Y);
        turn(world, ai);
        p.out.take();
        moveTo(world, p, X + 4, Y);
        String line = "A nearby guard spots you and decides to give you some trouble.";
        int caughtFrom = -1;
        int firstLine = -1;
        int[] lines = new int[8];
        for (int t = 0; t < 8 && caughtFrom < 0; t++) {
            int from = Math.max(Math.abs(guard.x - p.x), Math.abs(guard.y - p.y));
            turn(world, ai);
            lines[t] = count(p.out.take(), line);
            if (lines[t] > 0 && firstLine < 0) {
                firstLine = t;
                assertEquals(2, from, "the line first as the guard steps in from two");
                assertEquals(NpcAi.State.AGGRO, guard.state, "with no fight yet");
            }
            if (guard.state == NpcAi.State.COMBAT) {
                caughtFrom = t;
            }
        }
        assertTrue(firstLine >= 0, "a line");
        assertEquals(firstLine + 1, caughtFrom, "the fight on the next turn");
        assertEquals(1, lines[firstLine], "one line at the catch test");
        assertEquals(1, lines[caughtFrom], "and one with the fight's start");
    }
}
