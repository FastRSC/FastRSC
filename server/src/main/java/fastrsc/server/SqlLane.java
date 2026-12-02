package fastrsc.server;

import fastrsc.server.event.EventStore;
import fastrsc.server.event.GameEvent;
import fastrsc.server.persist.CharacterStore;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletionException;
import java.util.function.Consumer;

/**
 * Upstream's SQL thread pool ({@code Server.submitSql}, Server.java:1087-1093): content's work that reads the store and
 * hands what it found back to the game as events (PlayerModerator.java:119-273). Work asked for in a tick runs between
 * that tick and the next, before the other worlds' messages and the login thread's pass: on the game thread in lockstep
 * and test mode, as the reference's SQL thread, started in the tick, has finished by the next; live, on a worker. The
 * events it adds reach the world's store once it is done, in the order it added them, so they run in the next pass of the
 * event phase, as upstream's added from its SQL thread do.
 */
public final class SqlLane {

    /** The events the work running on this thread has added so far; null off the work. */
    private static final ThreadLocal<List<GameEvent>> ADDED = new ThreadLocal<>();

    private final Handoff handoff;
    private final CharacterStore store;
    private final EventStore events;
    private final Consumer<String> log;
    private final List<Runnable> asked = new ArrayList<>();
    /** What a "not built" refusal in the work does, set by the server. */
    public NotBuilt notBuilt = NotBuilt.STOPPING;

    public SqlLane(Handoff handoff, CharacterStore store, EventStore events, Consumer<String> log) {
        this.handoff = handoff;
        this.store = store;
        this.events = events;
        this.log = log;
    }

    /** {@code submitSql(runnable)}: the work, for the next boundary. */
    public void submit(Runnable work) {
        asked.add(work);
    }

    /** Takes an event the running work adds, to hand over once the work is done; false off the work. */
    public static boolean added(GameEvent e) {
        List<GameEvent> added = ADDED.get();
        if (added == null) {
            return false;
        }
        added.add(e);
        return true;
    }

    /** The work asked for since the last boundary, in the order asked. */
    public void runBetweenTicks() {
        if (asked.isEmpty()) {
            return;
        }
        List<Runnable> batch = List.copyOf(asked);
        asked.clear();
        for (Runnable work : batch) {
            handoff.then(handoff.compute(() -> run(work)), (added, e) -> {
                if (e != null) {
                    log.accept("the SQL thread: " + e);
                    return;
                }
                for (GameEvent event : added) {
                    events.add(event);
                }
            });
        }
    }

    /**
     * The work, collecting the events it adds. A refusal of the port fails where it is thrown. Anything else ends the work
     * with what it had added: the pool's future keeps the failure and nobody reads it (Server.java:1087-1089).
     */
    private List<GameEvent> run(Runnable work) {
        List<GameEvent> added = new ArrayList<>();
        ADDED.set(added);
        try {
            work.run();
        } catch (RuntimeException e) {
            if (e instanceof UnsupportedOperationException u) {
                notBuilt.contain(u, "the world", "the SQL pool's work");
            }
            log.accept("the SQL thread: " + e);
        } finally {
            ADDED.remove();
        }
        return added;
    }

    /** {@code playerIps}, read where the work runs. */
    public Optional<CharacterStore.PlayerIps> playerIps(String username) {
        return join(store.playerIps(username));
    }

    /** {@code linkedPlayers}, read where the work runs. */
    public List<CharacterStore.LinkedPlayer> linkedPlayers(List<String> ips) {
        return join(store.linkedPlayers(ips));
    }

    /**
     * A staff command's read of the store, {@code then} on the game thread with its value, or with its failure (its value
     * null) once that is logged. Waited for here in lockstep and test mode, on the SQL pool's work, and once it is done;
     * live, the tick goes on while it is read.
     */
    public <T> void read(java.util.concurrent.CompletableFuture<T> f, String what, java.util.function.BiConsumer<T, Throwable> then) {
        if (handoff.waits() || onWork() || f.isDone()) {
            T v;
            try {
                v = join(f);
            } catch (StoreFailure e) {
                log.accept("could not read " + what + ": " + e.getCause());
                then.accept(null, e.getCause());
                return;
            }
            then.accept(v, null);
            return;
        }
        handoff.then(f, (v, e) -> {
            if (e != null) {
                Throwable cause = e instanceof CompletionException && e.getCause() != null ? e.getCause() : e;
                log.accept("could not read " + what + ": " + cause);
                then.accept(null, cause);
                return;
            }
            then.accept(v, null);
        });
    }

    /** {@code queryBanPlayer}'s update (MySqlGameDatabase.java:225-251): banned until {@code until}, -1 for good, 0 lifted. */
    public void ban(String username, long until) {
        join(store.ban(username, until));
    }

    /** {@code checkMute}'s read, where the work runs: the character's saved cache value of the key, empty for none. */
    public Optional<String> cacheValue(long characterId, String key) {
        return join(store.cacheValue(characterId, key));
    }

    /**
     * The character saved under {@code username} in this realm, as a staff command reads an offline player's rows on the
     * game thread (PlayerService.java:232-310); empty for none here.
     */
    public Optional<fastrsc.server.persist.CharacterRow> character(String username) {
        return join(store.load(username)).filter(row -> row.id() != 0);
    }

    /** The world's store, for content's staff commands' writes and the loads they wait on. */
    public CharacterStore store() {
        return store;
    }

    /** Whether the game thread waits for the store where it asks (lockstep and test mode). */
    public boolean waits() {
        return handoff.waits();
    }

    /** Whether the calling thread runs the SQL pool's work, which may wait for the store as long as it likes. */
    public static boolean onWork() {
        return ADDED.get() != null;
    }

    /**
     * A staff command's write, which upstream makes on the plugin thread while the game thread waits: waited for here in
     * lockstep and test mode, and on the SQL pool's work; live, left to finish on its lane, after which a failure is
     * logged on the game thread. The world's in-memory reads ({@code StaffIndex}) have taken it already.
     */
    public void write(java.util.concurrent.CompletableFuture<?> f, String what) {
        if (handoff.waits() || onWork()) {
            join(f);
            return;
        }
        handoff.then(f, (v, e) -> {
            if (e != null) {
                log.accept("could not write " + what + ": " + (e instanceof CompletionException && e.getCause() != null ? e.getCause() : e));
            }
        });
    }

    /**
     * {@link #write}, then {@code then} on the game thread once the store has taken the write; a write that failed is
     * logged and {@code then} does not run.
     */
    public void writeThen(java.util.concurrent.CompletableFuture<?> f, String what, Runnable then) {
        if (handoff.waits() || onWork()) {
            join(f);
            then.run();
            return;
        }
        handoff.then(f, (v, e) -> {
            if (e != null) {
                log.accept("could not write " + what + ": " + (e instanceof CompletionException && e.getCause() != null ? e.getCause() : e));
                return;
            }
            then.run();
        });
    }

    /**
     * A staff command's account change of a target another world holds (docs/account-changes.md §4.9): {@code then} on
     * the game thread with its outcome once it commits; before it, {@code outOfReach} once when the change waits for the
     * database. Waited for here in lockstep and test mode. A failure other than an outage is logged, and {@code then}
     * does not run.
     */
    public void change(CharacterStore.AccountChange change, Runnable outOfReach, Consumer<CharacterStore.ChangeOutcome> then) {
        if (handoff.waits() || onWork()) {
            java.util.concurrent.atomic.AtomicBoolean waited = new java.util.concurrent.atomic.AtomicBoolean();
            CharacterStore.ChangeOutcome o = join(store.changeAccount(change, () -> waited.set(true)));
            if (waited.get()) {
                outOfReach.run();
            }
            then.accept(o);
            return;
        }
        java.util.concurrent.CompletableFuture<Void> waiting = new java.util.concurrent.CompletableFuture<>();
        java.util.concurrent.CompletableFuture<CharacterStore.ChangeOutcome> f = store.changeAccount(change, () -> waiting.complete(null));
        handoff.then(waiting, (v, e) -> outOfReach.run());
        handoff.then(f, (o, e) -> {
            if (e != null) {
                log.accept("could not change " + change.username() + "'s account: "
                        + (e instanceof CompletionException && e.getCause() != null ? e.getCause() : e));
                return;
            }
            then.accept(o);
        });
    }

    /**
     * {@code renamePlayer} and {@code insertFormerName} (MySqlGameDatabase.java:179-221, :2838-2852) as the store makes
     * them ({@link CharacterStore#rename}): {@code then} on the game thread with what became of the rename; before it,
     * {@code outOfReach} once when the rename waits for the database. Waited for here in lockstep and test mode, and left
     * to finish on its lane live, so a logout it follows is not held up. A failure other than an outage is logged, and
     * {@code then} does not run: a player's logout goes on whatever became of its rename. The future answered is done on
     * the game thread once {@code then} has run, or failed with the failure once it is logged.
     */
    @CheckResult
    public java.util.concurrent.CompletableFuture<Void> rename(CharacterStore.Rename r, CharacterStore.Renaming how, Runnable outOfReach,
            Consumer<CharacterStore.Renamed> then) {
        if (handoff.waits() || onWork()) {
            java.util.concurrent.atomic.AtomicBoolean waited = new java.util.concurrent.atomic.AtomicBoolean();
            CharacterStore.Renamed o;
            try {
                o = join(store.rename(r, how, () -> waited.set(true)));
            } catch (StoreFailure e) {
                log.accept("could not rename " + r.oldName() + ": " + e.getCause());
                return java.util.concurrent.CompletableFuture.failedFuture(e.getCause());
            }
            if (waited.get()) {
                outOfReach.run();
            }
            then.accept(o);
            return java.util.concurrent.CompletableFuture.completedFuture(null);
        }
        java.util.concurrent.CompletableFuture<Void> answered = new java.util.concurrent.CompletableFuture<>();
        java.util.concurrent.CompletableFuture<Void> waiting = new java.util.concurrent.CompletableFuture<>();
        java.util.concurrent.CompletableFuture<CharacterStore.Renamed> f = store.rename(r, how, () -> waiting.complete(null));
        handoff.then(waiting, (v, e) -> outOfReach.run());
        handoff.then(f, (o, e) -> {
            if (e != null) {
                Throwable cause = e instanceof CompletionException && e.getCause() != null ? e.getCause() : e;
                log.accept("could not rename " + r.oldName() + ": " + cause);
                answered.completeExceptionally(cause);
                return;
            }
            then.accept(o);
            answered.complete(null);
        });
        return answered;
    }

    /**
     * A staff command's write whose outcome it answers, as upstream answers once its statement has run: {@code then} on
     * the game thread with the write's failure, null once it is written. Waited for here in lockstep and test mode.
     */
    public void writeAnswered(java.util.concurrent.CompletableFuture<?> f, Consumer<Throwable> then) {
        if (handoff.waits() || onWork()) {
            Throwable failure = null;
            try {
                join(f);
            } catch (StoreFailure e) {
                failure = e.getCause();
            }
            then.accept(failure);
            return;
        }
        handoff.then(f, (v, e) -> then.accept(e == null ? null : e instanceof CompletionException && e.getCause() != null ? e.getCause() : e));
    }

    /** The store's answer as {@link #character}'s, for a caller that waits for it its own way. */
    public static <T> T answer(java.util.concurrent.CompletableFuture<T> f) {
        return join(f);
    }

    /** The store's answer; its failure as a {@link StoreFailure}, as upstream's become a {@code GameDatabaseException}. */
    private static <T> T join(java.util.concurrent.CompletableFuture<T> f) {
        try {
            return f.join();
        } catch (CompletionException e) {
            if (e.getCause() instanceof UnsupportedOperationException u) {
                throw u;
            }
            throw new StoreFailure(e.getCause());
        }
    }

    /** A store read that failed. */
    public static final class StoreFailure extends RuntimeException {
        StoreFailure(Throwable cause) {
            super(cause);
        }
    }
}
