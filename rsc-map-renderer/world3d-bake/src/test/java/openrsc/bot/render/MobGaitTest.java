package openrsc.bot.render;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/**
 * A mob's walk as the client steps it ({@link MobGait}): 4 units a 20 ms frame toward the next tile sent, a step frame
 * for each axis moved, faster while more than two tiles are still to walk, placed outright on a tile far off, and
 * standing in the stride it stopped in, facing the way it was last sent.
 */
class MobGaitTest {

    private static final int T = 128;

    /** When the tiles are sent: a while after the mob was placed, as the client is sent a mob's walk. */
    private static final long S = 100 * MobGait.FRAME_MS;

    private static long frames(int n) {
        return S + (long) n * MobGait.FRAME_MS;
    }

    private static int at(int tile) {
        return tile * T + T / 2;
    }

    @Test
    void aStepWestTakesThirtyTwoFramesAndEndsFacingTheWaySent() {
        MobGait g = MobGait.placed(at(100), at(500), 4, -1, 0);
        g.sent(at(101), at(500), 2, -1, S);
        g.stepTo(frames(16));
        assertEquals(at(100) + 64, g.x(), "half way at 16 frames");
        assertEquals(at(500), g.z());
        assertEquals(16, g.stepFrame());
        assertEquals(2, g.direction(), "west, the way it walks");
        g.stepTo(frames(32));
        assertEquals(at(101), g.x());
        assertEquals(32, g.stepFrame());
        g.sent(at(101), at(500), 6, -1, frames(40));
        g.stepTo(frames(41));
        assertEquals(6, g.direction(), "standing, it faces the way it was last sent");
        assertEquals(32, g.stepFrame(), "in the stride it stopped in");
    }

    @Test
    void aDiagonalStepCountsBothAxes() {
        MobGait g = MobGait.placed(at(100), at(500), 0, -1, 0);
        g.sent(at(99), at(499), 7, -1, S);
        g.stepTo(frames(10));
        assertEquals(at(100) - 40, g.x());
        assertEquals(at(500) - 40, g.z());
        assertEquals(20, g.stepFrame());
        assertEquals(7, g.direction(), "north-east: x down is east, z down north");
    }

    @Test
    void moreThanTwoTilesToWalkAreWalkedFaster() {
        MobGait g = MobGait.placed(at(100), at(500), 0, -1, 0);
        g.sent(at(101), at(500), 2, -1, S);
        g.sent(at(102), at(500), 2, -1, S);
        g.sent(at(103), at(500), 2, -1, S);
        g.stepTo(frames(1));
        assertEquals(at(100) + 8, g.x(), "three to walk: two frames' worth a frame");
    }

    @Test
    void aTileFarOffIsJumpedTo() {
        MobGait g = MobGait.placed(at(100), at(500), 0, -1, 0);
        g.sent(at(110), at(500), 0, -1, S);
        g.stepTo(frames(1));
        assertEquals(at(110), g.x());
        assertEquals(0, g.stepFrame());
    }

    @Test
    void oneNpcStepsInPlace() {
        MobGait g = MobGait.placed(at(100), at(500), 0, 43, 0);
        g.stepTo(S);
        int placed = g.stepFrame();
        g.stepTo(frames(30));
        assertEquals(placed + 30, g.stepFrame());
        MobGait other = MobGait.placed(at(100), at(500), 0, 44, 0);
        other.stepTo(frames(30));
        assertEquals(0, other.stepFrame());
    }

    @Test
    void aCopyStepsAlone() {
        MobGait g = MobGait.placed(at(100), at(500), 0, -1, 0);
        g.sent(at(101), at(500), 2, -1, S);
        MobGait later = g.copy();
        later.stepTo(frames(32));
        assertEquals(at(101), later.x());
        assertEquals(at(100), g.x());
    }
}
