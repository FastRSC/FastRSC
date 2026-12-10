package fastrsc.server.model;

import fastrsc.server.model.player.Player;
import fastrsc.world.LongMap;
import java.util.List;

/**
 * A world list's players by username hash: what a scan of the list for the first player with a hash finds. The login's
 * online test refuses a second player with a hash already in the list, so each hash maps to its one player; should two
 * ever share one, lookups scan the list as before until one of them leaves. Game thread.
 */
public final class PlayersByHash {

    private final List<Player> list;
    private final LongMap<Player> first = new LongMap<>(2048);
    /** Players added while another with their hash was in the list, and not yet removed. */
    private int shared;

    /** @param list the world list, whose order the scan that a lookup stands for walks */
    public PlayersByHash(List<Player> list) {
        this.list = list;
    }

    /** {@code p} was appended to the list. */
    public void added(Player p) {
        if (first.get(p.usernameHash) == null) {
            first.put(p.usernameHash, p);
        } else {
            shared++;
        }
    }

    /** {@code p} was taken out of the list. */
    public void removed(Player p) {
        if (first.get(p.usernameHash) == p) {
            first.remove(p.usernameHash);
            if (shared > 0) {
                Player next = scan(p.usernameHash);
                if (next != null) {
                    first.put(next.usernameHash, next);
                    shared--;
                }
            }
        } else if (shared > 0) {
            shared--;
        }
    }

    /** The first player in the list with this hash, or null. */
    public Player get(long usernameHash) {
        return shared == 0 ? first.get(usernameHash) : scan(usernameHash);
    }

    /**
     * The first player with this hash in {@code byIndex}, the same players by server index, or null: the one player of the
     * hash while no hash is shared.
     */
    public Player firstByIndex(long usernameHash, List<Player> byIndex) {
        if (shared == 0) {
            return first.get(usernameHash);
        }
        for (Player p : byIndex) {
            if (p.usernameHash == usernameHash) {
                return p;
            }
        }
        return null;
    }

    private Player scan(long usernameHash) {
        for (Player p : list) {
            if (p.usernameHash == usernameHash) {
                return p;
            }
        }
        return null;
    }
}
