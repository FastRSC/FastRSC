package fastrsc.server.player;

/**
 * A player's experience in quarter points, as a world holds it ({@code Player.xp}).
 *
 * <p>Upstream holds an int (model/Skills.java:25), added to with int arithmetic (:212) and read unsigned against the
 * limit (:214); its clients are sent the int's bits (Payload235Generator.java:207-224). A world with
 * {@code want_experience_cap} holds that int itself, signed, held at {@code experience_limit}. A world without it holds the
 * true count, 0 to {@link Long#MAX_VALUE}, additions held at the top, where upstream's int goes negative past 2^31 and wraps
 * past 2^32: a deliberate deviation (design §2, D-uncapped-experience). Since the first's values are all ints and the second's are never negative, every
 * view below but the stores is one formula under either.
 */
public final class Xp {

    /** The most an unsigned int holds: the custom client's ceiling. */
    public static final long UNSIGNED_INT_MAX = 0xFFFF_FFFFL;

    private Xp() {}

    /** Whether a world of {@code config} holds experience uncapped: without {@code want_experience_cap}. */
    public static boolean uncapped(fastrsc.world.config.ServerConfig config) {
        return !config.game().wantExperienceCap();
    }

    /** {@code xp} plus {@code delta}: upstream's int sum without the switch, else the true sum within 0 and the top. */
    public static long add(boolean uncapped, long xp, long delta) {
        if (!uncapped) {
            return (int) (xp + delta);
        }
        long sum = xp + delta;
        if (((xp ^ sum) & (delta ^ sum)) < 0) {
            return delta > 0 ? Long.MAX_VALUE : 0;
        }
        return Math.max(0, sum);
    }

    /** A value set: upstream's int without the switch (a long narrowed as upstream's int arithmetic wraps), else floored at 0. */
    public static long set(boolean uncapped, long value) {
        return uncapped ? Math.max(0, value) : (int) value;
    }

    /** Upstream's int of content's API: unsigned with the switch, as upstream compares it against the limit (Skills.java:214). */
    public static long fromInt(boolean uncapped, int value) {
        return uncapped ? Integer.toUnsignedLong(value) : value;
    }

    /** The int content reads ({@code Skills.getExperience}): the value itself without the switch; with it, held at {@link Integer#MAX_VALUE}. */
    public static int asInt(long xp) {
        return (int) Math.min(xp, Integer.MAX_VALUE);
    }

    /**
     * The int an authentic client (177, 203, 235) is sent: each reads it signed and shows a quarter of it (mudclient177
     * {@code mudclient.java:10741}, rscplus {@code Client.java:3650}, rsc-c {@code stats-tab.c:380-382}), so with the switch
     * the largest it shows rightly, {@link Integer#MAX_VALUE}, past it; without, the int's bits.
     */
    public static int authenticWire(long xp) {
        return (int) Math.min(xp, Integer.MAX_VALUE);
    }

    /**
     * The int the custom client is sent: it reads it unsigned and keeps a quarter of it (PacketHandler.java:1990, :2214, :2317),
     * so with the switch {@link #UNSIGNED_INT_MAX} past it; without, the int's bits.
     */
    public static int customWire(long xp) {
        return (int) Math.min(xp, UNSIGNED_INT_MAX);
    }

    /** The count a store keeps, never negative: a capped world's int past 2^31 (a limit past it) negative, read unsigned. */
    public static long stored(long xp) {
        return xp < 0 ? xp & UNSIGNED_INT_MAX : xp;
    }

    /**
     * A stored count as the world holds it: with the switch, itself; without, upstream's int, a count past what an unsigned
     * int holds held at its top.
     */
    public static long loaded(boolean uncapped, long stored) {
        long xp = stored(stored);
        return uncapped ? xp : (int) Math.min(xp, UNSIGNED_INT_MAX);
    }
}
