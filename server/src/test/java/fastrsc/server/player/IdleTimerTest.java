package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/** The movement timer each world's tick and {@code idle_timer} give, as a bot reads it. */
class IdleTimerTest {

    /** On Jagex's tick and limit, a count of ticks out of a fight: 500 to the warning, 600 to the time-out. */
    @Test
    void jagexsTickAndLimitCountTicksOutOfAFight() {
        assertEquals(new PlayerEvents.IdleTimer(false, 100), PlayerEvents.idleTimer(640, 300000));
    }

    /** Game time, fights and all: the time-out a minute past the warning, each met on the first tick at or past it. */
    @Test
    void anyOtherWorldCountsGameTime() {
        assertEquals(new PlayerEvents.IdleTimer(true, 139), PlayerEvents.idleTimer(430, 600000));
        assertEquals(new PlayerEvents.IdleTimer(true, 94), PlayerEvents.idleTimer(640, 600000));
    }
}
