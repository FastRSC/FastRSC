package fastrsc.server.social;

import java.util.Arrays;

/**
 * Who in a world list has whom as a friend: for each hash, the players of the list whose friends hold it, in the list's
 * order (server index). A login, a logout and a privacy change reach only players who list their subject
 * (Social.java:126-128, PlayerSaveRequest.java:75-79, PlayerSettings.java:57-63), so walking these is walking the list
 * and skipping the rest. Each player is held at its server index from its entry to its leaving, and every change to its
 * friends in between is told. Game thread.
 *
 * @param <P> the world's player
 */
public final class FriendIndex<P> {

    /** The players who list a hash, by server index. */
    public static final class Listers<P> {
        private Object[] players = new Object[2];
        private int[] indices = new int[2];
        private int size;

        public int size() {
            return size;
        }

        @SuppressWarnings("unchecked")
        public P get(int i) {
            return (P) players[i];
        }

        private void add(P p, int index) {
            int at = size;
            while (at > 0 && indices[at - 1] > index) {
                at--;
            }
            if (size == players.length) {
                players = Arrays.copyOf(players, size * 2);
                indices = Arrays.copyOf(indices, size * 2);
            }
            System.arraycopy(players, at, players, at + 1, size - at);
            System.arraycopy(indices, at, indices, at + 1, size - at);
            players[at] = p;
            indices[at] = index;
            size++;
        }

        private boolean remove(P p) {
            for (int i = 0; i < size; i++) {
                if (players[i] == p) {
                    System.arraycopy(players, i + 1, players, i, size - i - 1);
                    System.arraycopy(indices, i + 1, indices, i, size - i - 1);
                    players[--size] = null;
                    return true;
                }
            }
            return false;
        }
    }

    private final Listers<P> none = new Listers<>();
    private final fastrsc.server.model.LongMap<Listers<P>> byFriend = new fastrsc.server.model.LongMap<>(1024);
    /** The world list as the index holds it, by server index. */
    private Object[] members = new Object[2048];
    private int count;

    /** {@code p} joined the list at {@code index}, with these friends. */
    public void entered(P p, int index, Iterable<Long> friends) {
        if (index < 0) {
            throw new IllegalArgumentException("no index");
        }
        if (index >= members.length) {
            members = Arrays.copyOf(members, Math.max(members.length * 2, index + 1));
        }
        if (members[index] != null) {
            throw new IllegalStateException("index " + index + " is held");
        }
        members[index] = p;
        count++;
        for (long h : friends) {
            listers(h).add(p, index);
        }
    }

    /** {@code p} at {@code index} left the list, with these friends; nothing for a player the index does not hold. */
    public void left(P p, int index, Iterable<Long> friends) {
        if (!holds(p, index)) {
            return;
        }
        // The index is let go whatever a friend's entry does, so the next player given it can enter.
        RuntimeException first = null;
        for (long h : friends) {
            try {
                drop(p, h);
            } catch (RuntimeException e) {
                if (first == null) {
                    first = e;
                }
            }
        }
        members[index] = null;
        count--;
        if (first != null) {
            throw first;
        }
    }

    /** Whether the index holds {@code p} at {@code index}. */
    public boolean holdsAt(P p, int index) {
        return holds(p, index);
    }

    /** {@code p} at {@code index} gained {@code hash} as a friend, which it did not have; nothing for one not held. */
    public void added(P p, int index, long hash) {
        if (holds(p, index)) {
            listers(hash).add(p, index);
        }
    }

    /** {@code p} at {@code index} lost {@code hash} as a friend, which it had; nothing for one not held. */
    public void removed(P p, int index, long hash) {
        if (holds(p, index)) {
            drop(p, hash);
        }
    }

    /** The players of the list who have {@code hash} as a friend, by server index. */
    public Listers<P> of(long hash) {
        Listers<P> l = byFriend.get(hash);
        return l == null ? none : l;
    }

    /** How many players the list holds. */
    public int count() {
        return count;
    }

    private boolean holds(P p, int index) {
        return index >= 0 && index < members.length && members[index] == p;
    }

    private void drop(P p, long hash) {
        Listers<P> l = byFriend.get(hash);
        if (l == null || !l.remove(p)) {
            throw new IllegalStateException("the friend " + hash + " was never indexed");
        }
        if (l.size == 0) {
            byFriend.remove(hash);
        }
    }

    private Listers<P> listers(long hash) {
        Listers<P> l = byFriend.get(hash);
        if (l == null) {
            l = new Listers<>();
            byFriend.put(hash, l);
        }
        return l;
    }
}
