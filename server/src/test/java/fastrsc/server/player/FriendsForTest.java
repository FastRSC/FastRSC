package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;

/** A friend or ignore packet handled as the world handles it, for a test outside this package on the game thread. */
public final class FriendsForTest {

    private FriendsForTest() {}

    public static void handle(Friends friends, Player p, Inbound.Op op, String name) {
        friends.handle(p, op, name);
    }
}
