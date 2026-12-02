package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;

/** A player's mutes, kept in its cache (Player.java:1346-1376, :2120-2136), on wall time, a mute's end being stored. */
public final class Mutes {

    private Mutes() {}

    /** {@code getMuteExpires}: the {@code mute_expires} Long, 0 without one; -1 is permanent. */
    public static long muteExpires(Player p) {
        return p.cache.containsKey("mute_expires") ? CacheRead.getLong(p, "mute_expires") : 0;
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

    /** {@code isShadowMuted}: the {@code shadow_mute} Boolean. */
    public static boolean isShadowMuted(Player p) {
        return p.cache.containsKey("shadow_mute") && CacheRead.getBoolean(p, "shadow_mute");
    }
}
