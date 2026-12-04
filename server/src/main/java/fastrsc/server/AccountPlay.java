package fastrsc.server;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * A world's players' account state against the account's row (docs/account-changes.md §4.2, §4.6), on the game thread.
 * The play's group and user flags are compared with what the world last knew stored ({@link Player#accountFlags}), and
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

    /** {@code p}'s play's account state written where it differs from what this world last knew stored. */
    void change(Player p) {
        boolean rank = p.groupId != p.accountRank;
        CharacterStore.UserFlags flags = p.flags;
        CharacterStore.UserFlags was = p.accountFlags;
        boolean flagged = flags != was && !flags.equals(was);
        if (!rank && !flagged) {
            return;
        }
        List<CharacterStore.FlagChange> changed = new ArrayList<>();
        if (flagged) {
            for (CharacterStore.Flag f : CharacterStore.Flag.values()) {
                if (!Objects.equals(flags.get(f), was.get(f))) {
                    changed.add(new CharacterStore.FlagChange(f, flags.get(f), CharacterStore.FlagMode.SET));
                }
            }
        }
        p.accountRank = p.groupId;
        p.accountFlags = flags;
        write(p, new CharacterStore.AccountChange(p.username, rank ? p.groupId : null, null, changed, false, null, "in play", null, null));
    }

    /**
     * {@code ::ipmute}'s lift of a player's mutes on a world other than the one that lifted the IP's (SuperModerator.java
     * :666-668), as {@code setMuteExpires} stores it (Player.java:1358-1361): each end set to 0 in play, and written only
     * where the account still holds what this world last knew, so a mute made elsewhere after the lift is not undone.
     */
    void lift(Player p) {
        change(p);
        CharacterStore.UserFlags was = p.accountFlags;
        List<CharacterStore.FlagChange> changes = new ArrayList<>();
        for (CharacterStore.Flag f : List.of(CharacterStore.Flag.GLOBAL_MUTE, CharacterStore.Flag.MUTE_EXPIRES)) {
            changes.add(new CharacterStore.FlagChange(f, 0L, CharacterStore.FlagMode.SET_IF, was.get(f)));
        }
        p.flags = p.flags.with(CharacterStore.Flag.GLOBAL_MUTE, 0L).with(CharacterStore.Flag.MUTE_EXPIRES, 0L);
        p.accountFlags = p.flags;
        write(p, new CharacterStore.AccountChange(p.username, null, null, changes, false, null, "ip unmute", null, null));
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
        p.flags = s.flags();
        p.accountRank = s.rank();
        p.accountFlags = s.flags();
    }
}
