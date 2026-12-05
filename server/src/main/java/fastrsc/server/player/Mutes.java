package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;

/** A player's mutes, its user's (Player.java:1346-1376, :2120-2136), on wall time, a mute's end being stored. */
public final class Mutes {

    private Mutes() {}

    /** {@code getMuteExpires}: the mute's end, 0 without one; -1 is permanent. */
    public static long muteExpires(Player p) {
        Long end = p.flags.muteExpires();
        return end == null ? 0 : end;
    }

    /** {@code isMuted}. */
    public static boolean isMuted(GameWorld world, Player p) {
        long expires = muteExpires(p);
        if (expires == 0) {
            return false;
        }
        if (expires == -1) {
            return true;
        }
        return expires - world.wallTime() > 0;
    }

    /** {@code isGlobalMuted} (Player.java:2130-2136): a global mute stored that is for good or has not ended. */
    public static boolean isGlobalMuted(GameWorld world, Player p) {
        Long g = p.flags.globalMute();
        return g != null && (g - world.wallTime() > 0 || g == -1);
    }

    /** {@code isShadowMuted}. */
    public static boolean isShadowMuted(Player p) {
        return Boolean.TRUE.equals(p.flags.shadowMute());
    }
}
