package fastrsc.server;

import fastrsc.server.login.Session;
import fastrsc.server.model.player.Player;
import fastrsc.server.social.Peer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The world list's tables: the players in join order, by server index, by username hash, their connections and their
 * peers. Only admission puts a player in them and only departure takes it out, all of them at once
 * (docs/item-integrity.md §15.4). Game thread.
 */
final class Roster {

    final List<Player> players = new ArrayList<>();
    /** Players by server index; an index is the lowest free one (EntityList.java:45-59). */
    final Player[] slots = new Player[fastrsc.server.model.PidOrder.SLOTS];
    /** {@link #players} by username hash. */
    final fastrsc.server.model.PlayersByHash byHash = new fastrsc.server.model.PlayersByHash(players);
    /** The world list's players as other players' socials read them, by server index. */
    final List<Peer> peers = new ArrayList<>();
    final Map<Player, Session> sessionOf = new HashMap<>();
    private List<Player> byIndex = List.of();
    private boolean stale = true;
    /** Per slot, the {@link #disagreements} check that last found the slot's player in the list. */
    private final long[] listedAt = new long[slots.length];
    private long checks;
    /** Whether the last {@link #listed} marked a slot twice. */
    private boolean twice;

    /** The lowest free server index. */
    int freeSlot() {
        int index = 0;
        while (slots[index] != null) {
            index++;
        }
        return index;
    }

    /** Whether {@code p} is in the tables. */
    boolean has(Player p) {
        return p.index >= 0 && p.index < slots.length && slots[p.index] == p;
    }

    /** {@code p} in every table at {@code index}, its connection {@code s} and its peer {@code peer}. */
    void put(Player p, int index, Session s, Peer peer) {
        if (slots[index] != null) {
            throw new IllegalStateException("slot " + index + " holds " + slots[index].username);
        }
        p.index = index;
        slots[index] = p;
        players.add(p);
        byHash.added(p);
        int at = 0;
        while (at < peers.size() && peers.get(at).index() < index) {
            at++;
        }
        peers.add(at, peer);
        s.player = p;
        sessionOf.put(p, s);
        stale = true;
    }

    /** {@code p} out of every table it is in; nothing for one it is not. Its index -1 (EntityList.java:117-121). */
    void take(Player p, Peer peer) {
        if (has(p)) {
            slots[p.index] = null;
            players.remove(p);
            byHash.removed(p);
            stale = true;
        }
        peers.remove(peer);
        sessionOf.remove(p);
        p.index = -1;
    }

    /**
     * {@code World.getPlayers()}: the players in the world list, by server index, as a list that stays as it was made
     * when the world list changes; made again only after a player joined or left.
     */
    List<Player> byIndex() {
        if (stale) {
            List<Player> out = new ArrayList<>(players.size());
            for (Player p : slots) {
                if (p != null) {
                    out.add(p);
                }
            }
            byIndex = java.util.Collections.unmodifiableList(out);
            stale = false;
        }
        return byIndex;
    }

    /**
     * What every table and {@code p}'s membership say of each player they hold: empty when they agree that a player is in
     * the world exactly when it is in all of them, its membership in the world and not removed.
     */
    List<String> disagreements() {
        List<String> out = new ArrayList<>();
        java.util.function.Predicate<Player> listed = listed();
        if (listed == null) {
            java.util.Set<Player> set = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            set.addAll(players);
            if (set.size() != players.size()) {
                out.add("a player twice in the world list");
            }
            listed = set::contains;
        } else if (twice) {
            out.add("a player twice in the world list");
        }
        int inSlots = 0;
        for (int i = 0; i < slots.length; i++) {
            Player p = slots[i];
            if (p == null) {
                continue;
            }
            inSlots++;
            if (p.index != i) {
                out.add(p.username + " in slot " + i + " with index " + p.index);
            }
            if (!listed.test(p)) {
                out.add(p.username + " in slot " + i + ", not in the list");
            }
        }
        if (inSlots != players.size()) {
            out.add(players.size() + " in the list, " + inSlots + " in slots");
        }
        for (Player p : players) {
            if (!p.membership.inWorld()) {
                out.add(p.username + " in the world list as " + p.membership.state());
            }
            if (p.removed) {
                out.add(p.username + " in the world list, removed");
            }
            if (byHash.get(p.usernameHash) == null) {
                out.add(p.username + " not found by its hash");
            }
            if (!sessionOf.containsKey(p)) {
                out.add(p.username + " with no session");
            }
        }
        for (Player p : sessionOf.keySet()) {
            if (!listed.test(p)) {
                out.add(p.username + " with a session, not in the world list");
            }
        }
        if (peers.size() != players.size()) {
            out.add(peers.size() + " peers for " + players.size() + " players");
        }
        return out;
    }

    /**
     * Whether a player is in the list, by its slot: each listed player's slot marked by this check, which while every
     * listed player is in its own slot is in the list exactly when its slot holds it and is marked; {@link #twice} whether
     * one was marked twice. Null when a listed player is not in its slot.
     */
    private java.util.function.Predicate<Player> listed() {
        long check = ++checks;
        twice = false;
        for (Player p : players) {
            if (!has(p)) {
                return null;
            }
            if (listedAt[p.index] == check) {
                twice = true;
            }
            listedAt[p.index] = check;
        }
        return p -> has(p) && listedAt[p.index] == check;
    }
}
