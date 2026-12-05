package fastrsc.server.rng;

/**
 * The purposes of the streams fastrsc draws so far, as the registry names them (rng-streams §6). A
 * stream's name is part of its key, so these must match the reference's byte for byte.
 */
public final class Purpose {

    /** World: 1,999 {@code nextInt(i)} per shuffle ({@code PidShuffler.java:20-22}). */
    public static final String PID_SHUFFLE = "pid-shuffle";
    /** World: one {@code nextInt(Integer.MAX_VALUE)} per plugin instance, at boot. */
    public static final String PLUGIN_ORDER = "plugin-order";
    /** Connection (accept ordinal): draw 0, {@code nextInt(Integer.MAX_VALUE)} ({@code RSCSessionIdSender.java:28}). */
    public static final String SESSION_ID = "session-id";
    /** NPC: the roam target ({@code Npc.java:1126-1127}); upstream's coin before it ({@code NpcBehavior.java:160}) is gone (U193). */
    public static final String NPC_ROAM = "npc-roam";
    /** NPC: one {@code nextInt(8 * tickFactor)} each tick the roam is due, idle or on an idle walk, a walk on 0 (U193). */
    public static final String NPC_ROAM_START = "npc-roam-start";
    /** World: a shuffle per login executor queue per lockstep pass, none for fewer than two requests. */
    public static final String LOGIN_ORDER = "login-order";

    /** Player: four {@code nextInt()} per bcrypt salt, {@code Random.nextBytes} of 16 (reference DataConversions.java:143-146). */
    public static final String BCRYPT_SALT = "bcrypt-salt";
    /**
     * World: the holiday drop's spots and items, a walk whose length depends on its own draws
     * ({@code HolidayDropEvent.java:57}, {@code :66}, {@code :69}).
     */
    public static final String HOLIDAY_DROP = "holiday-drop";
    /**
     * The pair: who strikes first in a duel between equal combat levels ({@code PlayerDuelHandler.java:290}),
     * owned by {@link #duelPair}.
     */
    public static final String DUEL_FIRST = "duel-first";

    /**
     * The owner of a pair's stream (rng-streams §3): {@code lo * 0x9e3779b97f4a7c15 + hi} of the two
     * {@code usernameHash}es, {@code lo} the smaller, wrapping.
     */
    public static long duelPair(long a, long b) {
        long lo = Math.min(a, b);
        long hi = Math.max(a, b);
        return lo * 0x9e3779b97f4a7c15L + hi;
    }

    private Purpose() {}
}
