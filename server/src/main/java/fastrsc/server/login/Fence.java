package fastrsc.server.login;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.LongMap;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;

/**
 * The account fence (docs/item-integrity.md §15.4): every account this world holds, by username hash, from the login's
 * answer to its release. A login of a fenced account is refused "already logged in" (4). A departing player's fence
 * owns its final save: the row every try writes, and whether the store has that try now. It is released only when the
 * final save is answered committed or refused as its session lost, or when an admission is not made. Game thread.
 */
public final class Fence {

    /** Where a fenced account's player is. */
    public enum Hold {
        /** Answered and loaded, its join held. */
        LOADED,
        /** In the world. */
        IN_WORLD,
        /** Out of the world, its final save not yet answered. */
        DEPARTING
    }

    /** One fenced account. */
    public static final class Entry {
        public final Player player;
        /** The username hash the account was fenced under, whatever the player is named by its release. */
        final long hash;
        Hold hold = Hold.LOADED;
        /** The final row once taken; null before, or while it could not be built. */
        CharacterRow row;
        /** Whether the store has a try of the final save it has not answered. */
        boolean asked;

        public boolean asked() {
            return asked;
        }

        Entry(Player player) {
            this.player = player;
            this.hash = player.usernameHash;
        }

        public Hold hold() {
            return hold;
        }

        public CharacterRow row() {
            return row;
        }
    }

    private final LongMap<Entry> byHash = new LongMap<>();
    private final Map<Player, Entry> byPlayer = new IdentityHashMap<>();
    private final Collection<Entry> entries = Collections.unmodifiableCollection(byPlayer.values());

    /** Whether the account of {@code usernameHash} is held here. */
    public boolean holds(long usernameHash) {
        return byHash.get(usernameHash) != null;
    }

    /** The player that holds the account of {@code usernameHash} here; null for none. */
    public Player player(long usernameHash) {
        Entry e = byHash.get(usernameHash);
        return e == null ? null : e.player;
    }

    /** {@code p}'s entry; null when it is not fenced. */
    public Entry of(Player p) {
        return byPlayer.get(p);
    }

    /** {@code p} answered and loaded: its account fenced. */
    void loaded(Player p) {
        Entry e = new Entry(p);
        Entry was = byHash.get(p.usernameHash);
        if (was != null) {
            throw new IllegalStateException(p.username + " is fenced already, as " + was.hold);
        }
        byHash.put(p.usernameHash, e);
        byPlayer.put(p, e);
    }

    /** {@code p} is in the world. */
    public void admitted(Player p) {
        entry(p).hold = Hold.IN_WORLD;
    }

    /** {@code p} left the world: its final save the fence's. */
    void departing(Player p) {
        entry(p).hold = Hold.DEPARTING;
        p.departing = true;
    }

    CharacterRow row(Player p) {
        Entry e = byPlayer.get(p);
        return e == null ? null : e.row;
    }

    void row(Player p, CharacterRow row) {
        entry(p).row = row;
    }

    void asked(Player p, boolean asked) {
        Entry e = byPlayer.get(p);
        if (e != null) {
            e.asked = asked;
        }
    }

    /** The account is free here. */
    void release(Player p) {
        Entry e = byPlayer.remove(p);
        if (e != null && byHash.get(e.hash) == e) {
            byHash.remove(e.hash);
        }
        p.departing = false;
    }

    private Entry entry(Player p) {
        Entry e = byPlayer.get(p);
        if (e == null) {
            throw new IllegalStateException(p.username + " is not fenced");
        }
        return e;
    }

    /** The departing players, by username. */
    public List<Player> departing() {
        return players(e -> e.hold == Hold.DEPARTING);
    }

    /** The departing players whose final save the store does not have now, by username. */
    public List<Player> departingUnasked() {
        return players(e -> e.hold == Hold.DEPARTING && !e.asked);
    }

    /** Where the fence's two tables disagree: empty while each entry is in both, under the hash it was fenced under. */
    public List<String> disagreements() {
        List<String> out = new ArrayList<>();
        if (byHash.size() != byPlayer.size()) {
            out.add(byHash.size() + " accounts fenced by hash, " + byPlayer.size() + " by player");
        }
        for (Entry e : byPlayer.values()) {
            if (byHash.get(e.hash) != e) {
                out.add(e.player.username + " fenced by player, not by its hash");
            }
        }
        return out;
    }

    /** Every entry, for the membership check: a view, read while the fence does not change. */
    public Collection<Entry> entries() {
        return entries;
    }

    private List<Player> players(java.util.function.Predicate<Entry> which) {
        List<Player> out = new ArrayList<>();
        for (Entry e : byPlayer.values()) {
            if (which.test(e)) {
                out.add(e.player);
            }
        }
        out.sort(Comparator.comparing((Player p) -> p.username));
        return out;
    }
}
