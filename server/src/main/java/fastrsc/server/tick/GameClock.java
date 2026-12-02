package fastrsc.server.tick;

import java.util.function.LongSupplier;

/**
 * A world's two clocks, in milliseconds. Upstream reads one, the host's ({@code System.currentTimeMillis()}); the
 * reference too off lockstep, and under lockstep counts a tick's length per tick from its clock origin (reference
 * Server.java:1481-1485).
 *
 * <ul>
 *   <li>The game clock is for time elapsed within one world, where the time of day does not matter: combat, NPC AI,
 *   stat restoration, ground items, menus, every in-world timer. It is {@link #GAME_EPOCH} plus a tick's length per
 *   tick counted, live and in lockstep alike, so a timer fires on its tick however the ticks' starts wander (design
 *   §2). Nothing on it is stored, sent, or compared across worlds.
 *   <li>The wall clock is for what time it is, and for every time that outlives a session: a stored stamp or end
 *   (bans, mutes, IP sanctions, account and log stamps, a cache key's timer), a time on the bus, a calendar read. Live
 *   it is the host's clock; in lockstep or with a set clock origin, the recorded one: the origin plus a tick's length
 *   per tick.
 * </ul>
 */
public final class GameClock {

    /**
     * The game clock at tick 0: 10^15 ms, the year 33,658 as a date, so a game time that leaks into a stored or shown
     * time is plain at a glance, and a stamp of 0 reads as long ago, as upstream's "never" does.
     */
    public static final long GAME_EPOCH = 1_000_000_000_000_000L;

    private final int gameTick;
    private final LongSupplier tick;
    private final LongSupplier wall;

    private GameClock(int gameTick, LongSupplier tick, LongSupplier wall) {
        this.gameTick = gameTick;
        this.tick = tick;
        this.wall = wall;
    }

    /** Lockstep, or a set clock origin (a replay, a test): the wall clock {@code origin} plus a tick's length a tick. */
    public static GameClock stepped(long origin, int gameTick, LongSupplier tick) {
        return new GameClock(gameTick, tick, () -> origin + tick.getAsLong() * gameTick);
    }

    /** A live world: the wall clock {@code wall}, the host's. */
    public static GameClock live(int gameTick, LongSupplier tick, LongSupplier wall) {
        return new GameClock(gameTick, tick, wall);
    }

    /** The game time: {@link #GAME_EPOCH} plus a tick's length per tick counted, between ticks the coming tick's. */
    public long game() {
        return GAME_EPOCH + tick.getAsLong() * gameTick;
    }

    /** The wall time. */
    public long wall() {
        return wall.getAsLong();
    }
}
