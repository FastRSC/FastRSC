package fastrsc.server.login;

import fastrsc.server.model.player.Player;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Set;

/** Saves that commit in one transaction: the players whose next saves they are. Game thread. */
public final class Joint {

    final Set<Player> members = Collections.newSetFromMap(new IdentityHashMap<>());
    /** Set once its saves' failure has put its members together again. */
    boolean rejoined;
}
