package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * The movement timer as Jagex's on the authentic confs, a deliberate deviation (design §2, U202): a count of the ticks
 * out of combat since the last move, the warning at 500 for upstream's 5 minutes and the time-out 100 after it. Upstream
 * compares game time, fights and all, with 300,000 ms and 360,000 ms (GameStateUpdater.java:121, :130), 469 and 563 ticks
 * at 640 ms a tick; a world at another tick or limit keeps that. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class MovementTimerTest {

    private static final String WARNING = "You have been standing here for 5 mins! Please move to a new area";
    private static final String WARNING_10 = "You have been standing here for 10 mins! Please move to a new area";

    private static Player still(GameWorld world) {
        Player p = TestWorld.player(world, "still", 1, 120, 648);
        p.groupId = 10;
        p.lastMoved = world.gameTime();
        p.lastSaveTime = world.gameTime();
        p.lastClientActivity = world.gameTime();
        p.lastTimedEvent = world.gameTime();
        // The move's own tick: the count starts at 0.
        PlayerEvents.updateTimeouts(world, p, q -> {}, null);
        p.out.take();
        return p;
    }

    /** One tick's time-outs: the autosave and the activity time-out kept out of the way. */
    private static boolean tick(GameWorld world, Player p) {
        return tick(world, p, WARNING);
    }

    private static boolean tick(GameWorld world, Player p, String warning) {
        world.advanceTick();
        p.lastSaveTime = world.gameTime();
        p.lastClientActivity = world.gameTime();
        p.lastTimedEvent = world.gameTime();
        PlayerEvents.updateTimeouts(world, p, q -> {}, null);
        return new String(p.out.take(), StandardCharsets.ISO_8859_1).contains(warning);
    }

    @Test
    void theWarningComes500TicksAfterTheLastMoveAndTheTimeOut100After() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        assertEquals(300000, world.config.game().idleTimer());
        Player p = still(world);
        int warned = -1;
        int kicked = -1;
        for (int t = 1; t <= 700 && kicked < 0; t++) {
            if (tick(world, p)) {
                assertEquals(-1, warned, "warned once");
                warned = t;
            }
            if (p.unregisterRequested) {
                kicked = t;
            }
        }
        assertEquals(500, warned);
        assertEquals(600, kicked);
        assertEquals(Player.Force.FORCED, p.unregisterForce);
    }

    @Test
    void ticksInAFightAreNotCounted() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = still(world);
        Player foe = TestWorld.player(world, "foe", 2, 121, 648);
        int warned = -1;
        for (int t = 1; t <= 700 && warned < 0; t++) {
            if (t == 100) {
                p.opponent = foe;
                p.sprite = 8;
                assertTrue(p.inCombat(), "in the fight");
            }
            if (t == 180) {
                p.opponent = null;
                p.sprite = 0;
            }
            if (tick(world, p)) {
                warned = t;
            }
        }
        assertEquals(580, warned, "500 ticks out of combat: 80 of the 580 were in the fight");
        assertFalse(p.unregisterRequested);
    }

    @Test
    void aMoveStartsTheCountAgain() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = still(world);
        int warned = -1;
        for (int t = 1; t <= 900 && warned < 0; t++) {
            if (t == 300) {
                p.lastMoved = world.gameTime() + world.gameTick;
            }
            if (tick(world, p)) {
                warned = t;
            }
        }
        assertEquals(800, warned, "500 ticks after the move in the 300th");
    }

    @Test
    void coleslawKeepsUpstreamsTimeFightsAndAll() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        assertEquals(430, world.gameTick);
        assertEquals(600000, world.config.game().idleTimer());
        Player p = still(world);
        Player foe = TestWorld.player(world, "foe", 2, 121, 648);
        int warned = -1;
        int kicked = -1;
        for (int t = 1; t <= 1700 && kicked < 0; t++) {
            if (t == 100) {
                p.opponent = foe;
                p.sprite = 8;
            }
            if (t == 180) {
                p.opponent = null;
                p.sprite = 0;
            }
            if (tick(world, p, WARNING_10)) {
                warned = t;
            }
            if (p.unregisterRequested) {
                kicked = t;
            }
        }
        assertEquals(1396, warned, "600,000 ms at 430 ms a tick, the fight counted");
        assertEquals(1535, kicked, "660,000 ms");
    }
}
