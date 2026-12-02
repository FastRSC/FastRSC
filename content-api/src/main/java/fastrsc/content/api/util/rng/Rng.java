package fastrsc.content.api.util.rng;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.player.Player;

/**
 * The reference's {@code Rng} (util/rng/Rng.java), as its patched plugins reach it: a scope in which every draw takes one
 * named stream, over the plugin's own.
 */
public final class Rng {

    private Rng() {}

    /**
     * Reference Rng.java:72-74: {@code purpose}'s stream of {@code owner}, a player's by its username hash
     * (Rng.java:111-116). Content opens one only for a player.
     */
    public static Scope scope(Purpose purpose, Mob owner) {
        if (!(owner instanceof Player p)) {
            throw new fastrsc.server.Unreachable("content opens a scope only for a player (PlayerModerator.java:1324), not " + purpose.name() + " owned by " + owner);
        }
        return new Scope(fastrsc.content.runtime.Detached.enterScope(
                p.getWorld().engine().streams.stream(purpose.name(), p.getUsernameHash())));
    }
}
