package fastrsc.server.view;

import fastrsc.server.model.player.Player;
import java.util.Arrays;
import java.util.Iterator;
import java.util.NoSuchElementException;

/**
 * The players a client has been told of, upstream's {@code localPlayers}, a {@code LinkedHashSet<Player>}
 * (Player.java:125): one entry per player, by identity, in the order each was added, a removed one gone from
 * its place and one added again at the end. Membership is looked up by the player's index, which is
 * fixed from its world entry; at most {@link #CAPACITY} entries. Game thread.
 *
 * <p>Each entry also holds upstream's {@code knownPlayersAppearanceIDs} for its player (Player.java:123): that
 * map gains a key only for a local player (Player.java:669-681, GameStateUpdater.java:663) and loses it as the
 * player leaves the local set (GameStateUpdater.java:405-407), and no two players online share a username, so
 * its keys are the entries' and an entry added is one the map does not know.
 */
final class LocalPlayers implements Iterable<Player> {

    /**
     * The most any view holds, a custom client's, its count sent in 8 bits; positions are kept in a byte. An authentic
     * client's holds fewer ({@code ClientProfile.maxPlayersInView}), a deliberate deviation (design §2, U45).
     */
    static final int CAPACITY = 255;

    /** A known appearance id for an entry whose appearance was never sent. */
    static final long UNKNOWN = Long.MIN_VALUE;

    private Player[] order = new Player[16];
    /** Each entry's player index, as it was when added. */
    private int[] indexOf = new int[16];
    /** Each entry's appearance id as last sent, or {@link #UNKNOWN}. */
    private long[] known = new long[16];
    /** By player index: the entry's position plus one, or 0 for none. */
    private byte[] at = new byte[64];
    private int size;
    private boolean dropped;

    int size() {
        return size;
    }

    /** The entry at {@code i}; null for one {@link #drop dropped} since the last {@link #compact}. */
    Player get(int i) {
        return order[i];
    }

    boolean contains(Player p) {
        return contains(p, p.index);
    }

    /** Whether an entry has index {@code k}, whoever's. */
    boolean holds(int k) {
        return k >= 0 && k < at.length && at[k] != 0;
    }

    /** {@link #contains} for {@code p}, whose index is {@code k}. */
    boolean contains(Player p, int k) {
        return positionOf(p, k) >= 0;
    }

    /** The position of {@code p}'s entry, whose index is {@code k}; -1 for none. */
    int positionOf(Player p, int k) {
        if (k < 0 || k >= at.length) {
            return -1;
        }
        int i = (at[k] & 0xFF) - 1;
        return i >= 0 && order[i] == p ? i : -1;
    }

    /** The player index of the entry at {@code i}, as it was when added. */
    int indexAt(int i) {
        return indexOf[i];
    }

    /** Adds {@code p}, which is not here, at the end, its appearance not known. */
    void add(Player p) {
        add(p, p.index);
    }

    /** {@link #add} for {@code p}, whose index is {@code k}. */
    void add(Player p, int k) {
        if (k < 0) {
            throw new IllegalArgumentException(p.username + " has no index");
        }
        if (size == CAPACITY) {
            throw new IllegalStateException("more than " + CAPACITY + " players in view");
        }
        if (k >= at.length) {
            at = Arrays.copyOf(at, Math.max(at.length * 2, k + 1));
        }
        if (at[k] != 0) {
            // Two players hold an index only while one has logged out, and the view drops it before it adds again.
            throw new IllegalStateException(p.username + " shares index " + k + " with " + order[(at[k] & 0xFF) - 1].username);
        }
        if (size == order.length) {
            int grown = Math.min(order.length * 2, CAPACITY);
            order = Arrays.copyOf(order, grown);
            indexOf = Arrays.copyOf(indexOf, grown);
            known = Arrays.copyOf(known, grown);
        }
        order[size] = p;
        indexOf[size] = k;
        known[size] = UNKNOWN;
        at[k] = (byte) (size + 1);
        size++;
    }

    /**
     * {@code Player.requiresAppearanceUpdateFor} for the entry at {@code i} (Player.java:669-681): whether its
     * appearance id is not the one last sent, which it then becomes.
     */
    boolean appearanceChanged(int i, int appearanceId) {
        long was = known[i];
        known[i] = appearanceId;
        return was == UNKNOWN || was != appearanceId;
    }

    /** The appearance id last sent for the entry at {@code i}, or the unknown one. */
    long knownAt(int i) {
        return known[i];
    }

    /** The appearance id last sent for {@code p}, which is here: {@code known}, as {@link #knownAt} gave it. */
    void known(Player p, long known) {
        this.known[(at[p.index] & 0xFF) - 1] = known;
    }

    /** The appearance id last sent for the entry at {@code i}: {@code known}, as {@link #knownAt} gave it. */
    void setKnownAt(int i, long known) {
        this.known[i] = known;
    }

    /**
     * Removes the entry at {@code i} from the set, its known appearance with it, at once; its place stays empty,
     * and the others where they are, until {@link #compact}.
     */
    void drop(int i) {
        at[indexOf[i]] = 0;
        order[i] = null;
        dropped = true;
    }

    /** Closes up the places {@link #drop} left, the entries' order kept. */
    void compact() {
        if (!dropped) {
            return;
        }
        int w = 0;
        for (int r = 0; r < size; r++) {
            Player p = order[r];
            if (p == null) {
                continue;
            }
            if (w != r) {
                order[w] = p;
                indexOf[w] = indexOf[r];
                known[w] = known[r];
                at[indexOf[w]] = (byte) (w + 1);
            }
            w++;
        }
        Arrays.fill(order, w, size, null);
        size = w;
        dropped = false;
    }

    @Override
    public Iterator<Player> iterator() {
        return new Iterator<>() {
            private int next;

            @Override
            public boolean hasNext() {
                while (next < size && order[next] == null) {
                    next++;
                }
                return next < size;
            }

            @Override
            public Player next() {
                if (!hasNext()) {
                    throw new NoSuchElementException();
                }
                return order[next++];
            }
        };
    }
}
