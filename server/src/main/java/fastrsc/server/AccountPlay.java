package fastrsc.server;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * A world's players' account state against the account's row (docs/account-changes.md §4.2, §4.6), on the game thread.
 * The play's group and mute keys are compared with what the world last knew stored ({@link Player#accountKeys}), and
 * what differs is written as an account change; a state from the store or another world is taken into the play only
 * once every change of the play's own is written, so the latest version applies and no change of the play is lost to
 * an earlier state.
 */
final class AccountPlay {

    private final Function<CharacterStore.AccountChange, CompletableFuture<Optional<CharacterStore.AccountState>>> store;
    private final Handoff handoff;
    private final Consumer<String> log;
    private final Consumer<Player> groupChanged;

    /**
     * @param groupChanged what {@code setGroupID} does besides the field (Player.java:1985-1988): the appearance flag and
     *     the socials' update
     */
    AccountPlay(Function<CharacterStore.AccountChange, CompletableFuture<Optional<CharacterStore.AccountState>>> store, Handoff handoff,
            Consumer<String> log, Consumer<Player> groupChanged) {
        this.store = store;
        this.handoff = handoff;
        this.log = log;
        this.groupChanged = groupChanged;
    }

    /**
     * {@code p}'s play's account state written where it differs from what this world last knew stored. The keys are
     * compared only when a write may have changed one since they were last found equal.
     */
    void change(Player p) {
        boolean rank = p.groupId != p.accountRank;
        long writes = p.cache.accountWrites();
        if (!rank && writes == p.accountKeysAt) {
            return;
        }
        Map<String, Object> keys = CharacterStore.accountKeys(p.cache);
        if (!rank && keys.equals(p.accountKeys)) {
            p.accountKeysAt = writes;
            return;
        }
        List<CharacterStore.KeyChange> changed = new ArrayList<>();
        for (String k : new TreeSet<>(CharacterStore.ACCOUNT_KEYS)) {
            if (!Objects.equals(keys.get(k), p.accountKeys.get(k))) {
                changed.add(new CharacterStore.KeyChange(k, keys.get(k), CharacterStore.KeyMode.SET, null));
            }
        }
        p.accountRank = p.groupId;
        p.accountKeys = keys;
        p.accountKeysAt = writes;
        write(p, new CharacterStore.AccountChange(p.username, rank ? p.groupId : null, null, changed, false, null, "in play", null, null));
    }

    /**
     * {@code ::ipmute}'s lift of a player's mutes on a world other than the one that lifted the IP's (SuperModerator.java
     * :666-668), as {@code setMuteExpires} stores it (Player.java:1358-1361): each key set to 0 in play, and written only
     * where the account still holds what this world last knew, so a mute made elsewhere after the lift is not undone.
     */
    void lift(Player p) {
        change(p);
        Map<String, Object> was = p.accountKeys;
        List<CharacterStore.KeyChange> keys = new ArrayList<>();
        for (String k : List.of("global_mute", "mute_expires")) {
            keys.add(new CharacterStore.KeyChange(k, 0L, CharacterStore.KeyMode.SET_IF, was.get(k)));
            p.cache.put(k, 0L);
        }
        p.accountKeys = CharacterStore.accountKeys(p.cache);
        p.accountKeysAt = -1;
        write(p, new CharacterStore.AccountChange(p.username, null, null, keys, false, null, "ip unmute", null, null));
    }

    /**
     * A state another world or a tool wrote: taken once the play's own changes, the one made since the last boundary
     * among them, are written.
     */
    void taken(Player p, CharacterStore.AccountState s) {
        later(p, s);
        settle(p);
    }

    private void write(Player p, CharacterStore.AccountChange change) {
        p.accountPending++;
        handoff.then(store.apply(change), (state, e) -> {
            p.accountPending--;
            if (e != null) {
                log.accept("ALERT: an account change of " + p.username + " was not written: " + e);
            } else {
                state.ifPresent(s -> later(p, s));
            }
            settle(p);
        });
    }

    private static void later(Player p, CharacterStore.AccountState s) {
        if (p.accountLater == null || s.version() > p.accountLater.version()) {
            p.accountLater = s;
        }
    }

    /** The latest state taken once nothing of the play's is being written, the play's change since written first. */
    private void settle(Player p) {
        if (p.accountPending > 0 || p.accountLater == null) {
            return;
        }
        change(p);
        if (p.accountPending > 0 || p.accountLater == null) {
            return;
        }
        CharacterStore.AccountState s = p.accountLater;
        p.accountLater = null;
        take(p, s);
    }

    /** The account's state {@code s} into {@code p}'s play when it is later than what the play holds. */
    private void take(Player p, CharacterStore.AccountState s) {
        if (s.version() <= p.accountVersion) {
            return;
        }
        p.accountVersion = s.version();
        if (p.groupId != s.rank()) {
            p.groupId = s.rank();
            groupChanged.accept(p);
        }
        Map<String, Object> keys = s.keys();
        for (String k : CharacterStore.ACCOUNT_KEYS) {
            Object v = keys.get(k);
            if (v == null) {
                p.cache.remove(k);
            } else if (!v.equals(p.cache.get(k))) {
                p.cache.put(k, v);
            }
        }
        p.accountRank = s.rank();
        p.accountKeys = new TreeMap<>(keys);
        p.accountKeysAt = -1;
    }
}
