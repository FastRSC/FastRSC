package fastrsc.backbone.store;

import fastrsc.backbone.Database;
import fastrsc.backbone.Outage;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.CheckResult;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.persist.SessionLost;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Supplier;

/**
 * One world's characters and its realm's auction house in the deployment's Postgres (design §7, §8; docs/schema.md). The
 * account (name, password, rank, ban, mutes, socials) is the deployment's; the character is this realm's.
 *
 * <ul>
 *   <li><b>Threads.</b> Every call runs on a lane chosen by the character's username hash, a virtual thread taking its
 *       queue in order, so calls about one character run in the order they were made and different characters in
 *       parallel. The writes waiting at the head of a lane commit together, on the lane's own connection. Logins and
 *       account changes have a lane and a connection each of their own.
 *   <li><b>Sessions.</b> A login claims the account's session once its password checks ({@link #claim}), and the claim
 *       puts its epoch on the realm's character as its holder; every save writes the character only where the holder
 *       is still that epoch, and is refused with {@link SessionLost} once another world has taken a later one. The
 *       logout's final save releases the session in the same transaction.
 *   <li><b>Dirty tracking.</b> The store keeps each held character's image as last written and its save sequence; a
 *       save writes the character's row only where the sequence is the image's, and its arrays, bank, presets and
 *       social entries only where they differ from the image.
 *   <li><b>Account state.</b> A load takes the rank, the ban and the mute keys from the account's row; no save writes
 *       them. An account change ({@link #changeAccount}) writes them at once and tells every other world.
 *   <li><b>Every account has a character in every realm</b> (docs/schema.md, Realms): the store writes its realm's
 *       new character ({@link RealmDefaults}) at boot and makes it for each account without one here, and each
 *       account made anywhere is made with it ({@link #newCharacters}), so a load never finds an account without one.
 * </ul>
 */
public final class PgCharacterStore implements WorldStore {

    private static final int INVENTORY = 0;
    private static final int EQUIPMENT = 1;
    private static final int BANK = 2;

    /**
     * The character a registration in this realm makes: the tile, the levels and the experience. Its group is the
     * account's rank, the account's in every realm.
     */
    public record RealmDefaults(int x, int y, int[] level, int[] xp) {}

    /** A username another account already holds, by name or by its hash. */
    public static final class NameTaken extends RuntimeException {
        NameTaken(String username) {
            super("the username " + username + " is taken");
        }
    }

    /** This world instance is down: it may claim nothing. */
    public static final class Fenced extends RuntimeException {
        Fenced(int world) {
            super("world " + world + "'s instance is down");
        }
    }

    /** A session this world holds: lane-confined after the claim. */
    private static final class Held {
        final long account;
        final long hash;
        final long epoch;
        CharacterRow image;
        /** The character's save sequence as {@link #image} stands in the database. */
        long seq;
        /** The commit of the last group asked to write the character; null before any. Its later writes wait for it. */
        volatile CompletableFuture<Void> pending;
        /**
         * Since the character's last answered commit, the database went out of reach at one or more commits, each with
         * its outcome unknown: the save sequence the last of them would have left (-1 for none), and the hand-overs
         * stored if it landed and if it did not. Each such commit wrote against the sequence it found, so the sequence
         * the next write finds tells which; the hand-overs stored then, which the world asks again, are not written
         * again, however many commits in a row went unanswered.
         */
        long unsureSeq = -1;
        /** The save sequences those of them that were a final save's, its session's release in it, would have left. */
        Set<Long> unsureReleases = Set.of();
        List<fastrsc.server.persist.Handover> unsureIfLanded = List.of();
        List<fastrsc.server.persist.Handover> unsureIfNot = List.of();
        /**
         * The other characters of the cluster it was last written with in a group whose transaction met the database out
         * of reach, so may or may not have landed; empty when none. Until a transaction holding all of them commits, it
         * is written only in one, and so is every character of a cluster written with it.
         */
        Set<Long> together = Set.of();
        /** The SHA-256 of the login token whose login this claim is, null for a password's: its logout keeps it open. */
        byte[] token;

        Held(long account, long hash, long epoch, CharacterRow image, long seq) {
            this.account = account;
            this.hash = hash;
            this.epoch = epoch;
            this.image = image;
            this.seq = seq;
        }
    }

    /** The most writes one transaction commits. */
    private static final int MOST_WRITES = 256;
    /** A queue that held more than this many tasks lets its room go once it has emptied: a spike's room is not kept. */
    private static final int KEPT_ROOM = 1024;

    /**
     * Whether a transaction of autosaves alone commits without waiting for the log's flush ({@code synchronous_commit}
     * off), on unless turned off (design §7): a crash of the database loses the last fraction of a second of them, which
     * upstream's store does not, a deliberate deviation (design §2, D-lazy-autosaves).
     */
    private volatile boolean lazyAutosaves = true;

    private final WorldNode node;
    private final Database db;
    private final String realm;
    private final short realmId;
    private final RealmDefaults defaults;
    private final CacheKeys keys;
    private final Lane[] lanes;
    /** The logins' lane, on a connection of its own: no save waits ahead of a login, nor takes its connection. */
    private final Lane loginLane;
    private final Database.Own loginLine;
    /**
     * The game logs' connection, its own, whose transactions commit without waiting for the flush unless a batch holds
     * a record ({@link GameLogs#write}); a batch at a time, the store's close waiting for one in flight.
     */
    private final Database.Own logLine;
    /** The login history's connection, its own, whose transactions commit without waiting for the flush. */
    private final Database.Own historyLine;
    /** The account changes' lane: one account's changes in the order made, each waiting out an outage. */
    private final Lane accountLane;
    private final Outage accountOutage;
    /** Counted down by {@link #close}: what waits out an outage on the account lane gives up. */
    private final java.util.concurrent.CountDownLatch stopped = new java.util.concurrent.CountDownLatch(1);
    /**
     * The sessions as the login lane's login reads saw them, oldest first, for the claims that follow; the login lane's
     * alone. A world reads the logins of its lane ahead of their claims, which come in the order of the reads, so a claim
     * lets go of the reads before its own, whose logins were refused or read again; at most {@link #SEEN} are kept.
     */
    private final java.util.ArrayDeque<Seen> seen = new java.util.ArrayDeque<>();
    private static final int SEEN = 256;
    /**
     * The login reads a login token opened, oldest first, for the claims that follow, as {@link #seen} keeps the reads;
     * the login lane's alone, at most {@link #SEEN}.
     */
    private final java.util.ArrayDeque<Opened> opened = new java.util.ArrayDeque<>();
    private final ExecutorService market;
    private final Map<Long, Held> held = new ConcurrentHashMap<>();
    /**
     * The names of the accounts whose claim or release here failed, its commit perhaps landed: a session that may name
     * this instance with nothing held for it, which {@link #settle} releases once the database answers again.
     */
    private final Set<String> doubtful = ConcurrentHashMap.newKeySet();
    /** Whether a settling of the doubtful sessions is queued on the login lane. */
    private final java.util.concurrent.atomic.AtomicBoolean settling = new java.util.concurrent.atomic.AtomicBoolean();
    private final Runnable stopSettling;
    private final AuctionOps auctions;
    private final Map<Long, Long> epochs = new ConcurrentHashMap<>();
    /** Told the hash of each epoch put or removed, on the lane that did it. */
    private volatile java.util.function.LongConsumer epochMoved = hash -> {};

    /**
     * @param defaults the character a registration here makes, written as the realm's and made at once for every
     *     account without a character here ({@link #settleRealm}); null to leave the realm's as they are
     * @param lanes how many transactions of writes run at once
     */
    public PgCharacterStore(WorldNode node, RealmDefaults defaults, int lanes) {
        this.node = node;
        this.db = node.db();
        this.realm = node.realm();
        this.realmId = node.realmId();
        this.defaults = defaults;
        this.keys = new CacheKeys(db);
        if (defaults != null) {
            int made = settleRealm();
            if (made > 0) {
                node.logLine("made " + made + " accounts' characters in realm " + realm);
            }
        }
        this.lanes = new Lane[lanes];
        for (int i = 0; i < lanes; i++) {
            this.lanes[i] = new Lane("store " + node.number() + " lane " + i, true);
        }
        this.loginLine = db.own("logins " + node.number());
        this.logLine = db.own("game logs " + node.number(), "SET synchronous_commit = off");
        this.historyLine = db.own("login history " + node.number(), "SET synchronous_commit = off");
        this.loginLane = new Lane("store " + node.number() + " logins", false);
        this.accountLane = new Lane("store " + node.number() + " accounts", false);
        this.accountOutage = new Outage("account changes of world " + node.number(), node::logLine);
        this.market = Executors.newSingleThreadExecutor(Thread.ofVirtual().name("store " + node.number() + " market").factory());
        this.auctions = new AuctionOps(realm, realmId, node.instance(), this::post);
        this.stopSettling = node.afterEachBeat(() -> {
            settleDoubts();
            readLogs();
            keepTokensOpen();
        });
    }

    /** When the login tokens of this world's logins were last kept open, in nanoseconds. */
    private volatile long tokensKept = System.nanoTime();
    private final java.util.concurrent.atomic.AtomicBoolean keeping = new java.util.concurrent.atomic.AtomicBoolean();

    /**
     * After a beat that reached the database, once a minute: the login tokens that opened the logins this world holds
     * kept open ({@link SessionTokenRows#keepOpen}), on the login lane, one at a time; a failure is tried again a minute on.
     */
    private void keepTokensOpen() {
        long now = System.nanoTime();
        if (now - tokensKept < 60_000_000_000L || !keeping.compareAndSet(false, true)) {
            return;
        }
        tokensKept = now;
        try {
            login("tokens", () -> {
                try {
                    loginLine.tx(c -> SessionTokenRows.keepOpen(c, node.number(), node.instance()));
                } finally {
                    keeping.set(false);
                }
                return null;
            }).whenComplete((v, e) -> {
                if (e != null && !Outage.outOfReach(e)) {
                    node.logLine("could not keep the login tokens of this world's logins open, trying again in a minute: " + e);
                }
            });
        } catch (java.util.concurrent.RejectedExecutionException closing) {
            keeping.set(false);
        }
    }

    /** A login read's character and the session it saw: the epoch, whether no world held it, the save sequence. */
    private record Seen(CharacterRow row, long epoch, boolean free, long seq) {}

    /** A login read's character and the SHA-256 of the login token that opened it. */
    private record Opened(CharacterRow row, byte[] token) {}

    /**
     * Lets a transaction of the autosave interval's saves alone commit without waiting for the log's flush; every other
     * write (a final save, a trade's or duel's, the login stamp) still waits for it.
     */
    public void lazyAutosaves(boolean on) {
        lazyAutosaves = on;
    }

    /** The world's audit log, whose flush before the saves were asked for each commit of them waits for. */
    private volatile AuditBarrier audit = AuditBarrier.NONE;

    @Override
    public void auditBarrier(AuditBarrier barrier) {
        audit = barrier;
    }

    @Override
    public long epochOf(long usernameHash) {
        return epochs.getOrDefault(usernameHash, 0L);
    }

    /** Who is told each hash whose {@link #epochOf} moves, on the store's thread that moved it. */
    public void onEpochMoved(java.util.function.LongConsumer moved) {
        this.epochMoved = moved;
    }

    private static long hash(String username) {
        return Logins.usernameToHash(username);
    }

    private Lane lane(long hash) {
        return lanes[(int) Math.floorMod(hash, (long) lanes.length)];
    }

    private <T> CompletableFuture<T> on(String kind, long hash, Supplier<T> work) {
        Call<T> call = new Call<>(kind, work);
        lane(hash).submit(List.of(call));
        return call.done;
    }

    /** A login's call, on the logins' lane: its work runs on {@link #loginLine}. */
    private <T> CompletableFuture<T> login(String kind, Supplier<T> work) {
        Call<T> call = new Call<>(kind, work);
        loginLane.submit(List.of(call));
        return call.done;
    }

    // ---- lanes: calls about one character in the order they were made ----

    private sealed interface Task permits Call, Write, Group {}

    /**
     * Writes that commit in one transaction of their own: a group's saves,
     * a deliberate deviation (design §2, D-joint-saves), or an auction house operation with its character. It runs on
     * the lowest of its characters' lanes once every other lane of theirs has reached the {@link #marker} queued with
     * it, so each character's earlier writes are done; a later write of one of its characters waits for the group's
     * commit ({@link Held#pending}), and no other character's does. A group and its
     * markers are queued by one thread at once, and whatever waits, waits for something queued before it, so no two lanes
     * wait on each other.
     */
    private static final class Group implements Task {
        final List<Write> writes;
        /** An auction house operation with its one character's write, or null. */
        final AuctionStore.Op op;
        final CompletableFuture<AuctionStore.Answer> answer;
        /** What the group waits for: its markers reached, and the earlier groups of its characters committed. */
        final List<CompletableFuture<Void>> before = new ArrayList<>();
        final CompletableFuture<Void> committed = new CompletableFuture<>();

        Group(List<Write> writes, AuctionStore.Op op, CompletableFuture<AuctionStore.Answer> answer) {
            this.writes = writes;
            this.op = op;
            this.answer = answer;
        }

        /** What another lane of the group's characters runs when it comes to it: it tells the group it is reached. */
        Call<Void> marker() {
            CompletableFuture<Void> here = new CompletableFuture<>();
            before.add(here);
            return new Call<>("marker", () -> {
                here.complete(null);
                return null;
            });
        }
    }

    /** Any call but a held character's write. */
    private static final class Call<T> implements Task {
        final Supplier<T> work;
        final CompletableFuture<T> done = new CompletableFuture<>();
        final StoreEvents.Call event = new StoreEvents.Call();
        final long asked = System.nanoTime();

        Call(String kind, Supplier<T> work) {
            this.work = work;
            event.kind = kind;
            event.begin();
        }

        void run() {
            event.queued = System.nanoTime() - asked;
            try {
                done.complete(work.get());
            } catch (Throwable t) {
                done.completeExceptionally(new java.util.concurrent.CompletionException(t));
            } finally {
                event.commit();
            }
        }
    }

    /**
     * A held character's write: what it makes of the character as last written, and whether it ends with the session
     * released.
     */
    private static final class Write implements Task {
        final long id;
        java.util.function.UnaryOperator<CharacterRow> change;
        final boolean release;
        /** The autosave interval's save alone, which may commit without waiting for the log's flush. */
        boolean periodic;
        /** The character's username hash, which names its lane. */
        long hash;
        /** What the character took from others, to keep in the transaction that writes it. */
        List<fastrsc.server.persist.Handover> handovers = List.of();
        /** The cluster of linked characters it is written with, within its group; 0 for none ({@code ToSave.joint}). */
        long joint;
        /** The staff edits made to the character not yet known stored, marked made in the transaction that writes it. */
        List<fastrsc.server.persist.StaffEditDone> staffEdits = List.of();
        /** What of a hosted bot's memory changed, written in the transaction that writes the character; null for none. */
        fastrsc.server.persist.HostedMemory.Saved hosted;
        /** The audit log's flush when it was asked for, which its commit waits for; 0 for none. */
        long auditFlush;
        /**
         * The commit of the character's group queued before this write, which a write alone waits for; taken when the
         * write is queued, as a group queued after it waits for it in turn.
         */
        CompletableFuture<Void> after;
        /**
         * The fields a write alone sets, for which a later write alone of them takes its place while it is queued
         * ({@link Lane#push}): a kind's fields no other kind sets. Null for a save.
         */
        String alone;
        /** The later writes alone it took on ({@link #takeOn}), answered as it is. */
        final List<Write> taken = new ArrayList<>();
        final CompletableFuture<Void> done = new CompletableFuture<>();
        /** Once the commit that wrote it is in the log on disk; failed once that can no longer be known. */
        final CompletableFuture<Void> durable = new CompletableFuture<>();
        final StoreEvents.Write event = new StoreEvents.Write();
        final long asked = System.nanoTime();

        Write(String kind, long id, java.util.function.UnaryOperator<CharacterRow> change, boolean release) {
            this.id = id;
            this.change = change;
            this.release = release;
            event.kind = kind;
            event.begin();
        }

        void started(int batch, long at) {
            event.batch = batch;
            event.queued = at - asked;
        }

        /**
         * {@code later}, a write alone of the same kind asked after this one, in this one's place: its fields as
         * {@code later} sets them, and its answer this one's.
         */
        void takeOn(Write later) {
            change = later.change;
            taken.add(later);
        }

        /** Committed; durable at once when its commit waited for the log, else once the lane finds the log holds it. */
        void succeed(boolean waited) {
            for (Write t : taken) {
                t.succeed(waited);
            }
            if (waited) {
                durable.complete(null);
            }
            done.complete(null);
            event.commit();
        }

        void fail(Throwable t, boolean lost) {
            for (Write w : taken) {
                w.fail(t, lost);
            }
            event.lost = lost;
            event.failed = !lost;
            durable.completeExceptionally(new java.util.concurrent.CompletionException(t));
            done.completeExceptionally(new java.util.concurrent.CompletionException(t));
            event.commit();
        }

        /** Durable, or, when {@code known} is false, never known to be; so are the writes it took on. */
        void durable(boolean known) {
            for (Write t : taken) {
                t.durable(known);
            }
            if (known) {
                durable.complete(null);
            } else {
                durable.completeExceptionally(new IllegalStateException("a commit that did not wait for the log, on a"
                        + " connection given up since: a crash of the database may have lost it"));
            }
        }
    }

    /**
     * A commit that did not wait for the log, its writes not yet known durable: the count of connections its lane had
     * opened when it committed, and the log's insert position read on that connection after it, -1 before one is read.
     */
    private static final class Lazy {
        final List<Write> writes;
        final long opened;
        long mark = -1;

        Lazy(List<Write> writes, long opened) {
            this.writes = writes;
            this.opened = opened;
        }
    }

    /**
     * One virtual thread taking its queue in order. A run of writes at the queue's head, as many as are waiting there,
     * commits in one transaction ({@link #commit}): writes that arrive while a commit waits on the log's flush share the
     * next one.
     */
    private final class Lane {
        private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
        private final java.util.concurrent.locks.Condition more = lock.newCondition();
        private java.util.ArrayDeque<Task> queue = new java.util.ArrayDeque<>();
        /** The most tasks {@link #queue} has held since it last let its room go. */
        private int peak;
        /** Each character's queued writes alone, by kind, of those queued after its last other task here. */
        private Map<Long, Map<String, Write>> alone = new HashMap<>();
        private final Thread thread;
        private boolean closing;

        /** The lane's writes' connection, its own. */
        final Database.Own line;
        /** The lazy commits on this lane not yet known durable, in commit order. Lane thread only. */
        private final java.util.ArrayDeque<Lazy> unflushed = new java.util.ArrayDeque<>();
        /** Whether {@link #unflushed} holds any, for the beats' follow-up; and whether a reading of the log is queued. */
        private volatile boolean anyLazy;
        private final java.util.concurrent.atomic.AtomicBoolean reading = new java.util.concurrent.atomic.AtomicBoolean();

        /**
         * @param lazy whether the connection's transactions commit without waiting for the flush unless they say
         *     otherwise: a save lane's, whose common transaction is an autosave (docs/schema.md §2.4)
         */
        Lane(String name, boolean lazy) {
            line = lazy ? db.own(name, "SET synchronous_commit = off") : db.own(name);
            thread = Thread.ofVirtual().name(name).start(this::run);
        }

        /** Throws as {@link #submit} would on a lane let go, queueing nothing. */
        void refuseIfClosed() {
            lock.lock();
            try {
                if (closing) {
                    throw new java.util.concurrent.RejectedExecutionException(thread.getName() + " is closed");
                }
            } finally {
                lock.unlock();
            }
        }

        /** Queues {@code tasks} together, so a run of writes among them is taken at once ({@link #push}). */
        void submit(List<? extends Task> tasks) {
            submitNaming(tasks, List.of());
        }

        /** {@link #submit}, the tasks about the characters {@code names} as well: a group's marker. */
        void submitNaming(List<? extends Task> tasks, List<Long> names) {
            lock.lock();
            try {
                if (closing) {
                    throw new java.util.concurrent.RejectedExecutionException(thread.getName() + " is closed");
                }
                names.forEach(alone::remove);
                tasks.forEach(this::push);
                peak = Math.max(peak, queue.size());
                more.signal();
            } finally {
                lock.unlock();
            }
        }

        /**
         * {@code task} queued, or a write alone taken on by the queued write alone of its kind and character, which
         * then sets what {@code task} sets. That write is the character's last task queued here and waits for the
         * same group, so what it writes in its place is what the two would have left, in the order they were asked.
         * A character's other task, a save or a group's, or a group's marker ({@link #submitNaming}), comes after its
         * writes alone queued before it.
         */
        private void push(Task task) {
            if (task instanceof Write w) {
                if (w.alone != null) {
                    Map<String, Write> queued = alone.computeIfAbsent(w.id, k -> new HashMap<>());
                    Write earlier = queued.get(w.alone);
                    if (earlier != null && earlier.after == w.after) {
                        earlier.takeOn(w);
                        return;
                    }
                    queued.put(w.alone, w);
                } else {
                    alone.remove(w.id);
                }
            } else if (task instanceof Group g) {
                for (Write w : g.writes) {
                    alone.remove(w.id);
                }
            }
            queue.add(task);
        }

        /** The task at the queue's head, taken; the queue's room let go once a spike has emptied it. Under the lock. */
        private Task poll() {
            Task task = queue.poll();
            if (task instanceof Write w && w.alone != null) {
                Map<String, Write> queued = alone.get(w.id);
                if (queued != null && queued.get(w.alone) == w) {
                    queued.remove(w.alone);
                    if (queued.isEmpty()) {
                        alone.remove(w.id);
                    }
                }
            }
            if (queue.isEmpty() && peak > KEPT_ROOM) {
                queue = new java.util.ArrayDeque<>();
                alone = new HashMap<>();
                peak = 0;
            }
            return task;
        }

        /** How many tasks are queued. */
        int depth() {
            lock.lock();
            try {
                return queue.size();
            } finally {
                lock.unlock();
            }
        }

        private void run() {
            List<Write> writes = new ArrayList<>();
            while (true) {
                Task head;
                writes.clear();
                lock.lock();
                try {
                    while (queue.isEmpty()) {
                        if (closing) {
                            return;
                        }
                        more.awaitUninterruptibly();
                    }
                    head = poll();
                    if (head instanceof Write w) {
                        writes.add(w);
                        while (writes.size() < MOST_WRITES && queue.peek() instanceof Write next) {
                            writes.add(next);
                            poll();
                        }
                    }
                } finally {
                    lock.unlock();
                }
                if (head instanceof Call<?> c) {
                    c.run();
                } else if (head instanceof Group g) {
                    try {
                        g.before.forEach(CompletableFuture::join);
                        write(this, g.writes, g.op, g.answer, g.committed);
                    } catch (Throwable t) {
                        for (Write w : g.writes) {
                            if (!w.done.isDone()) {
                                w.fail(t, false);
                            }
                        }
                        if (g.answer != null) {
                            g.answer.completeExceptionally(t);
                        }
                    } finally {
                        g.committed.complete(null);
                    }
                } else {
                    try {
                        write(this, writes, null, null, null);
                    } catch (Throwable t) {
                        // The driver throws errors too, an assertion's among them when its connection dies mid-batch.
                        for (Write w : writes) {
                            if (!w.done.isDone()) {
                                w.fail(t, false);
                            }
                        }
                    }
                }
            }
        }

        /** A commit that did not wait for the log answered {@code writes}, on {@link #line} as it now is. */
        void committedLazily(List<Write> writes) {
            unflushed.add(new Lazy(writes, line.opened()));
            anyLazy = true;
        }

        /**
         * A commit that waited for the log and wrote returned on {@link #line}: each lazy commit before it on the same
         * connection is durable, since the log is written in order. One on a connection since given up may have been
         * lost with the run of the server that ended it, and is never known durable.
         */
        void committedDurably() {
            for (Lazy l; (l = unflushed.poll()) != null; ) {
                durable(l, l.opened == line.opened());
            }
            anyLazy = false;
        }

        /**
         * After a beat, with lazy commits waiting: the log's insert and flush positions read on {@link #line}. A lazy
         * commit marked at an earlier reading on the same connection, with the insert position then, which its commit
         * came before, is durable once the flush has passed that mark; the others take this reading's insert position as
         * their mark.
         */
        void readLog() {
            if (unflushed.isEmpty()) {
                return;
            }
            long[] at = line.autoCommit(c -> {
                try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(
                        "SELECT pg_current_wal_insert_lsn() - '0/0'::pg_lsn, pg_current_wal_flush_lsn() - '0/0'::pg_lsn")) {
                    rs.next();
                    return new long[] {rs.getLong(1), rs.getLong(2)};
                }
            });
            long opened = line.opened();
            for (java.util.Iterator<Lazy> it = unflushed.iterator(); it.hasNext();) {
                Lazy l = it.next();
                if (l.opened != opened || l.mark >= 0 && l.mark <= at[1]) {
                    it.remove();
                    durable(l, l.opened == opened);
                } else if (l.mark < 0) {
                    l.mark = at[0];
                }
            }
            anyLazy = !unflushed.isEmpty();
        }

        /** {@code l}'s writes durable, or, when {@code known} is false, never known to be. */
        private void durable(Lazy l, boolean known) {
            for (Write w : l.writes) {
                w.durable(known);
            }
        }

        /** Lets the lane go once every call already queued has run. */
        void close() {
            lock.lock();
            try {
                closing = true;
                more.signal();
            } finally {
                lock.unlock();
            }
            boolean interrupted = false;
            while (true) {
                try {
                    thread.join();
                    break;
                } catch (InterruptedException e) {
                    interrupted = true;
                }
            }
            for (Lazy l; (l = unflushed.poll()) != null; ) {
                durable(l, false);
            }
            line.close();
            if (interrupted) {
                Thread.currentThread().interrupt();
            }
        }
    }

    // ---- loads: an account in one statement ----

    @Override
    public CompletableFuture<Optional<CharacterRow>> load(String username) {
        return login("load", () -> row(loginLine.autoCommit(c -> read(c, username))));
    }

    @Override
    public CompletableFuture<Optional<ForLogin>> loadForLogin(String username) {
        return loadForLogin(username, null);
    }

    /**
     * The row, its login data and whether login token {@code token} opens it here, from one read; the session as that read
     * saw it is kept for the claim that follows, so the claim need not read the character again, and so is the token
     * that opened it, which the claim and the logout keep open ({@link SessionTokenRows}).
     */
    @Override
    public CompletableFuture<Optional<ForLogin>> loadForLogin(String username, byte[] token) {
        return loadForLogin(username, token, false);
    }

    /**
     * {@link #loadForLogin(String, byte[])}, a hosted bot's token opening a hosted seat's login alone.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    @Override
    public CompletableFuture<Optional<ForLogin>> loadForLogin(String username, byte[] token, boolean hosted) {
        return login("login", () -> {
            Read r = loginLine.autoCommit(c -> readAccount(c, realmId, username, token, hosted, keys));
            Optional<CharacterRow> row = row(r);
            if (row.isPresent() && r.sessionEpoch() >= 0) {
                if (seen.size() == SEEN) {
                    seen.removeFirst();
                }
                seen.addLast(new Seen(row.get(), r.sessionEpoch(), r.sessionFree(), r.stored().seq()));
            }
            boolean opens = row.isPresent() && r.token();
            if (opens) {
                if (opened.size() == SEEN) {
                    opened.removeFirst();
                }
                opened.addLast(new Opened(row.get(), token));
            }
            return row.map(x -> new ForLogin(x, new LoginData(r.account().password(), r.account().salt(), r.account().banned()), opens));
        });
    }

    @Override
    public CompletableFuture<SessionTokens.Opens> tokenKind(byte[] token) {
        return login("token", () -> loginLine.autoCommit(c -> SessionTokenRows.kind(c, token)));
    }

    @Override
    public CompletableFuture<Boolean> keepHostedToken(String username, String token, long unusedMs, long idleMs) {
        return login("hosted token", () -> loginLine.autoCommit(c -> SessionTokenRows.keepHosted(c, username, realmId, token,
                unusedMs, idleMs)));
    }

    @Override
    public CompletableFuture<Boolean> keepLinkToken(String username, String token, long unusedMs, long idleMs) {
        return login("link token", () -> loginLine.autoCommit(c -> SessionTokenRows.keepLink(c, username, token, unusedMs, idleMs)));
    }

    @Override
    public CompletableFuture<byte[]> mapTokenKey(long id) {
        return login("map key", () -> loginLine.autoCommit(c -> {
            try (java.sql.PreparedStatement p = c.prepareStatement("SELECT secret FROM map_token_keys WHERE id = ?")) {
                p.setLong(1, id);
                try (java.sql.ResultSet rs = p.executeQuery()) {
                    return rs.next() ? rs.getBytes(1) : null;
                }
            }
        }));
    }

    /**
     * An account as one read sees it: the account, its character's session in this realm (epoch -1 without a row), its
     * socials, and its character in this realm, null without one.
     */
    private record Read(CharacterRows.Account account, long sessionEpoch, boolean sessionFree, List<CharacterRow.Friend> friends,
            List<CharacterRow.Ignore> ignores, CharacterRows.Stored stored, boolean token) {}

    /**
     * Every row of an account in one statement, one snapshot: the account, its session, its character in the realm with
     * its bank and presets, its friends and ignores gathered into arrays in the order a login puts them back, when its
     * pending recovery change was asked (its primary key's row), and whether the login token its first parameter is the
     * SHA-256 of opens it here ({@link SessionTokenRows#OPENS}; null asks for none).
     */
    private static final String READ = "SELECT " + CharacterRows.ACCOUNT_COLUMNS + ", se.epoch, se.world IS NULL, " + CharacterRows.COLUMNS
            + ", fr.h, fr.n, fr.f, ig.h, ig.f, ps.ps, ps.ct, ps.sl, ps.id, ps.am, ps.nt"
            + ", (SELECT r.set_ws FROM account_recovery r WHERE r.account_id = a.id AND r.pending), " + SessionTokenRows.OPENS
            + " FROM " + CharacterRows.ACCOUNTS + " LEFT JOIN characters c ON c.account_id = a.id AND c.realm = ?"
            + " LEFT JOIN game_sessions se ON se.account_id = a.id AND se.realm = c.realm"
            + " LEFT JOIN character_banks b ON b.character_id = c.id " + CharacterRows.SOCIALS + " " + CharacterRows.PRESETS
            + " WHERE lower(a.username) = lower(?)";

    /** {@link #READ} of the account of the character by its id: a rename on the account lane does not move it. */
    private static final String READ_BY_ID = READ.substring(0, READ.lastIndexOf(" WHERE "))
            + " WHERE a.id = (SELECT account_id FROM characters WHERE id = ?)";

    private static final int READ_SESSION = CharacterRows.ACCOUNT_COLUMN_COUNT + 1;
    private static final int READ_CHARACTER = READ_SESSION + 2;
    private static final int READ_FRIENDS = READ_CHARACTER + CharacterRows.COLUMN_COUNT;
    private static final int READ_IGNORES = READ_FRIENDS + 3;
    private static final int READ_PRESETS = READ_IGNORES + 2;
    private static final int READ_RECOVERY_CHANGE = READ_PRESETS + 6;
    private static final int READ_TOKEN = READ_RECOVERY_CHANGE + 1;

    /** The account named {@code username}, null without one. */
    private Read read(Connection c, String username) throws SQLException {
        return readAccount(c, realmId, username, null, false, keys);
    }

    /** {@code username}'s character in {@code realm} as a login reads it, null without one: for a bench of the read. */
    public static CharacterRow readCharacter(Connection c, String realm, String username, CacheKeys keys) throws SQLException {
        Read r = readAccount(c, realmId(c, realm), username, null, false, keys);
        return r == null || r.stored() == null ? null : r.stored().row();
    }

    /** The id of the realm named {@code realm}. */
    public static short realmId(Connection c, String realm) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM realms WHERE name = ?")) {
            p.setString(1, realm);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new SQLException("no realm " + realm);
                }
                return rs.getShort(1);
            }
        }
    }

    private static Read readAccount(Connection c, short realm, String username, byte[] token, boolean hosted, CacheKeys keys)
            throws SQLException {
        try (PreparedStatement p = c.prepareStatement(READ)) {
            p.setBytes(1, token);
            p.setBoolean(2, hosted);
            p.setShort(3, realm);
            p.setString(4, username);
            return readAccount(c, p, keys);
        }
    }

    /** The character {@code id}'s account and the character, as {@link #read} gives them; null without it. */
    private Read readById(Connection c, long id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(READ_BY_ID)) {
            p.setBytes(1, null);
            p.setBoolean(2, false);
            p.setShort(3, realmId);
            p.setLong(4, id);
            return readAccount(c, p, keys);
        }
    }

    private static Read readAccount(Connection c, PreparedStatement p, CacheKeys keys) throws SQLException {
        try (ResultSet rs = p.executeQuery()) {
            if (!rs.next()) {
                return null;
            }
            CharacterRows.Account account = CharacterRows.Account.read(c, rs, 1);
            long epoch = rs.getObject(READ_SESSION) == null ? -1 : rs.getLong(READ_SESSION);
            boolean free = rs.getBoolean(READ_SESSION + 1);
            List<CharacterRow.Friend> friends = CharacterRows.friends(rs, READ_FRIENDS);
            List<CharacterRow.Ignore> ignores = CharacterRows.ignores(rs, READ_IGNORES);
            CharacterRows.Stored stored = rs.getObject(READ_CHARACTER) == null ? null
                    : CharacterRows.character(c, rs, READ_CHARACTER, account, friends, ignores, READ_PRESETS,
                            rs.getLong(READ_RECOVERY_CHANGE), keys);
            return new Read(account, epoch, free, friends, ignores, stored, rs.getBoolean(READ_TOKEN));
        }
    }

    /**
     * What a load returns of {@code r}: its character. An account without one here is a realm whose store has not
     * booted with its defaults, and loads as no account.
     */
    private static Optional<CharacterRow> row(Read r) {
        return r == null || r.stored() == null ? Optional.empty() : Optional.of(r.stored().row());
    }

    @Override
    public CompletableFuture<List<String>> usernames() {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(
                    "SELECT a.username FROM characters c JOIN accounts a ON a.id = c.account_id WHERE c.realm = ?")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            out.sort(null);
            return out;
        }), market);
    }

    /** Every account of the deployment, its group the account's rank, the same in every realm. */
    @Override
    public CompletableFuture<List<Backbone.Account>> accounts() {
        return CompletableFuture.supplyAsync(() -> db.idempotent(PgCharacterStore::accounts), market);
    }

    /** Every account of the deployment as the socials read it, by id. */
    public static List<Backbone.Account> accounts(Connection c) throws SQLException {
        List<Backbone.Account> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT a.username, a.former_name, u.rank FROM " + CharacterRows.ACCOUNTS
                + " ORDER BY a.id");
                ResultSet rs = p.executeQuery()) {
            while (rs.next()) {
                out.add(new Backbone.Account(rs.getString(1), rs.getString(2), rs.getInt(3)));
            }
        }
        return out;
    }

    @Override
    public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM accounts WHERE creation_ip = ? AND created_ws > ?")) {
                p.setString(1, ip);
                p.setLong(2, sinceSec);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getInt(1);
                }
            }
        }), market);
    }

    // ---- the account's security rows (design §8: the account's, as its password is) ----

    private static long accountId(Connection c, String username) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) = lower(?)")) {
            p.setString(1, username);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new SQLException("no account " + username);
                }
                return rs.getLong(1);
            }
        }
    }

    /** The account's password, legacy salt and ban, as upstream's one {@code banned} column reads. */
    @Override
    public CompletableFuture<Optional<LoginData>> loginData(String username) {
        return login("login data", () -> loginLine.autoCommit(c -> {
            try (PreparedStatement p = c.prepareStatement(
                    "SELECT u.password, u.password_salt, u.banned_until_ms FROM " + CharacterRows.ACCOUNTS
                            + " WHERE lower(a.username) = lower(?)")) {
                p.setString(1, username);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(new LoginData(rs.getString(1), rs.getString(2), rs.getLong(3)))
                            : Optional.<LoginData>empty();
                }
            }
        }));
    }

    /**
     * The former names are the deployment's ({@code account_former_names}); the account is the same whether or not it
     * has a character in this realm. The latest change wins, the later recorded on a tie.
     */
    @Override
    public CompletableFuture<Optional<FormerNameChange>> involuntaryChange(String attempted) {
        return login("former name", () -> loginLine.autoCommit(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, f.change_type FROM account_former_names f"
                    + " JOIN accounts a ON a.id = f.account_id WHERE lower(f.former_name) = lower(?) AND f.change_type IN (1, 3)"
                    + " ORDER BY f.changed_ws DESC, f.account_id DESC, f.ord DESC LIMIT 1")) {
                p.setString(1, attempted);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(new FormerNameChange(rs.getString(1), rs.getInt(2))) : Optional.<FormerNameChange>empty();
                }
            }
        }));
    }

    /** The account's former name ({@code accounts.former_name}), the first by id; its ban as {@link #loginData}'s. */
    @Override
    public CompletableFuture<Optional<FormerNameLogin>> loginDataByFormerName(String formerName) {
        return login("former name", () -> loginLine.autoCommit(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, u.password, u.password_salt, u.banned_until_ms FROM "
                    + CharacterRows.ACCOUNTS + " WHERE lower(a.former_name) = lower(?) AND a.former_name <> '' ORDER BY a.id LIMIT 1")) {
                p.setString(1, formerName);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(new FormerNameLogin(rs.getString(1), new LoginData(rs.getString(2), rs.getString(3),
                            rs.getLong(4)))) : Optional.<FormerNameLogin>empty();
                }
            }
        }));
    }

    // ---- account changes (docs/account-changes.md §4.2) ----

    /**
     * One transaction on the account lane: the session read under a share lock when the change kicks, the account's row
     * locked, the change applied with its version, its staff row, and every other world told within the transaction,
     * so the change is on the bus exactly when it commits. Waits out an outage, logged once as it starts, so one
     * account's changes keep their order, until the store closes ({@link #waitOut}); any other failure is the change's
     * own.
     */
    @Override
    public CompletableFuture<fastrsc.server.persist.CharacterStore.ChangeOutcome> changeAccount(AccountChange change, Runnable outOfReach) {
        Call<fastrsc.server.persist.CharacterStore.ChangeOutcome> call = new Call<>("account", () -> {
            // The version an attempt wrote, kept for the next: an outage at the commit leaves its outcome unknown.
            Long[] attempted = {null};
            boolean waited = false;
            while (true) {
                try {
                    List<Message> after = new ArrayList<>();
                    fastrsc.server.persist.CharacterStore.ChangeOutcome out = accountLane.line.tx(c -> {
                        after.clear();
                        Long tried = attempted[0];
                        fastrsc.server.persist.CharacterStore.ChangeOutcome o = AccountRows.change(c, change, node.number(),
                                m -> post(c, after, m), tried);
                        if (o.changed() == fastrsc.server.persist.CharacterStore.Changed.MADE
                                && (tried == null || !AccountRows.landed(c, o.state().id(), node.number(), tried))) {
                            attempted[0] = o.state().version();
                        }
                        return o;
                    });
                    after.forEach(node.endpoint()::post);
                    accountOutage.reached();
                    return out;
                } catch (RuntimeException e) {
                    waitOut(e, waited ? null : outOfReach, "the account change \"" + change.action() + "\" of " + change.username());
                    waited = true;
                }
            }
        });
        accountLane.submit(List.of(call));
        return call.done;
    }

    /**
     * An account lane call's attempt failed with {@code e}: returns after a pause to try again when the database is out
     * of reach, first running {@code outOfReach} unless null; throws {@code e} on any other failure. Once the store is
     * closing it throws {@code e} too, an ALERT logged naming {@code what}: a stop is not held up by an outage, as its
     * final saves are not (docs/item-integrity.md §12, F8), and the change is made only if an attempt of it landed with
     * its answer lost.
     */
    private void waitOut(RuntimeException e, Runnable outOfReach, String what) {
        if (!accountOutage.waitOut(e)) {
            throw e;
        }
        if (stopped.getCount() == 0) {
            node.logLine("ALERT the store closes with " + what + " waiting out the database: given up, made only if an attempt"
                    + " whose answer was lost landed: " + e);
            throw e;
        }
        if (outOfReach != null) {
            outOfReach.run();
        }
        try {
            stopped.await(1, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException ie) {
            Thread.currentThread().interrupt();
            throw e;
        }
    }

    /**
     * A rename is the account's, deployment-wide, as its name is: the account's name, hash and former name, every
     * account's friend and ignore entries of the old name, and its former names, with the version, its staff row and
     * every other world told. A free session's epoch moves on, so a login that read the character before the rename
     * reads it again at its claim. A session this world still holds for its player logging out (a rename after a save of
     * a player logging out, UsernameChange.java:37-41) keeps its epoch, or its own final save would be refused; a login
     * that read it held reads again at its claim anyway. A session held otherwise, by another world or by this one's
     * claim or player in play, gets the rename parked, never made under its player (docs/account-changes.md §4.9).
     */
    @Override
    public CompletableFuture<fastrsc.server.persist.CharacterStore.Renamed> rename(Rename r,
            fastrsc.server.persist.CharacterStore.Renaming how, Runnable outOfReach) {
        Call<fastrsc.server.persist.CharacterStore.Renamed> call = new Call<>("rename", () -> {
            // Whether an attempt's commit may have landed unseen: an outage at the commit leaves its outcome unknown.
            boolean[] tried = {false};
            boolean waited = false;
            while (true) {
                try {
                    List<Message> after = new ArrayList<>();
                    fastrsc.server.persist.CharacterStore.Renamed out = accountLane.line.tx(c -> {
                        after.clear();
                        fastrsc.server.persist.CharacterStore.Renamed o = renameRows(c, r, how, tried[0], m -> post(c, after, m));
                        tried[0] = true;
                        return o;
                    });
                    after.forEach(node.endpoint()::post);
                    accountOutage.reached();
                    return out;
                } catch (RuntimeException e) {
                    waitOut(e, waited ? null : outOfReach, "the rename of " + r.oldName() + " to " + r.newName());
                    waited = true;
                }
            }
        });
        accountLane.submit(List.of(call));
        return call.done;
    }

    /**
     * {@link #rename}'s transaction. The account is found by the character the rename names, else by its old name (the
     * account tools' names none), and its row locked: nothing is made unless it still has the old name and no other
     * account the new one. A rename asked again after a commit that may have landed unseen finds the account under its
     * new name, and is the rename made. Then the session: free, or this world's own whose player is logging out at
     * {@link fastrsc.server.persist.CharacterStore.Renaming#logoutEpoch}, the rename is made; held otherwise, parked with
     * the holder at its epoch while that world is up with a fresh heartbeat, so its player is never renamed under it.
     */
    private fastrsc.server.persist.CharacterStore.Renamed renameRows(Connection c, Rename r,
            fastrsc.server.persist.CharacterStore.Renaming how, boolean tried, java.util.function.Consumer<Message> post) throws SQLException {
        Long account = null;
        String name = null;
        try (PreparedStatement p = c.prepareStatement(r.characterId() != 0
                ? "SELECT a.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ? FOR UPDATE OF a"
                : "SELECT id, username FROM accounts WHERE lower(username) = lower(?) FOR UPDATE")) {
            if (r.characterId() != 0) {
                p.setLong(1, r.characterId());
            } else {
                p.setString(1, r.oldName());
            }
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    account = rs.getLong(1);
                    name = rs.getString(2);
                }
            }
        }
        if (account == null) {
            return fastrsc.server.persist.CharacterStore.Renamed.GONE;
        }
        boolean caseOnly = r.newName().equalsIgnoreCase(r.oldName());
        if (name.equals(r.newName()) && !r.newName().equals(r.oldName())) {
            // Named anew already: by this rename's earlier attempt, or by the same rename asked twice.
            return tried ? fastrsc.server.persist.CharacterStore.Renamed.MADE : fastrsc.server.persist.CharacterStore.Renamed.GONE;
        }
        if (!name.equalsIgnoreCase(r.oldName())) {
            return fastrsc.server.persist.CharacterStore.Renamed.GONE;
        }
        if (!caseOnly) {
            try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM accounts WHERE (lower(username) = lower(?) OR username_hash = ?) AND id <> ?")) {
                p.setString(1, r.newName());
                p.setLong(2, Logins.usernameToHash(r.newName()));
                p.setLong(3, account);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next()) {
                        return fastrsc.server.persist.CharacterStore.Renamed.TAKEN;
                    }
                }
            }
        }
        // The name is every realm's: each character's session free, or this world's own whose player is logging out; the
        // rename parks with the first realm's holder of the others, and parks again with the next at that one's logout.
        // Each character's row is made first, so a first claim in a realm waits on this lock as on one already there.
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters"
                + " WHERE account_id = ? ORDER BY realm ON CONFLICT DO NOTHING")) {
            p.setLong(1, account);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT s.world, s.epoch, s.instance FROM game_sessions s WHERE s.account_id = ?"
                + " ORDER BY s.realm FOR SHARE")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    int held = rs.getInt(1);
                    boolean free = rs.wasNull();
                    long epoch = rs.getLong(2);
                    long instance = rs.getLong(3);
                    boolean loggingOut = held == node.number() && how.logoutEpoch() != 0 && epoch == how.logoutEpoch();
                    if (free || loggingOut) {
                        continue;
                    }
                    if (!how.park()) {
                        return fastrsc.server.persist.CharacterStore.Renamed.HELD;
                    }
                    if (!alive(c, held, instance, true)) {
                        return fastrsc.server.persist.CharacterStore.Renamed.STALE;
                    }
                    Rename parked = r;
                    if (r.characterId() == 0) {
                        // The account named by one of its characters from here on, so a rename asked again never meets
                        // another account that has taken the old name since.
                        try (PreparedStatement q = c.prepareStatement("SELECT min(id) FROM characters WHERE account_id = ?")) {
                            q.setLong(1, account);
                            try (ResultSet ids = q.executeQuery()) {
                                ids.next();
                                parked = new Rename(ids.getLong(1), r.oldName(), r.newName(), r.formerName(), r.formerHash(),
                                        r.changeType(), r.timeSec(), r.whoChanged(), r.reason());
                            }
                        }
                    }
                    post.accept(AccountRows.parked(new fastrsc.server.social.StaffOrder.RenameParked(parked, held, epoch, how.lines(), how.issuer())));
                    return fastrsc.server.persist.CharacterStore.Renamed.PARKED;
                }
            }
        }
        AccountRows.rename(c, account, r, node.number(), post);
        try (PreparedStatement p = c.prepareStatement("UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL WHERE account_id = ? AND world IS NULL")) {
            p.setLong(1, account);
            p.executeUpdate();
        }
        return fastrsc.server.persist.CharacterStore.Renamed.MADE;
    }

    /** A staff ban is the account's, in every realm: a ban sets its end, a lift clears it. */
    @Override
    public CompletableFuture<Void> ban(String username, long until) {
        return changeAccount(new AccountChange(username, null, until, List.of(), false, null, until == 0 ? "unban" : "ban", null, null), null)
                .thenApply(s -> null);
    }

    /**
     * Each account banned until {@code until} ms, -1 for good, none at 0, one after another, each in a transaction of its
     * own; those of {@code kick} kicked where their session is held, as upstream's one world kicks its banned players
     * online (GameDatabase.java:465-469, :490-493).
     */
    @Override
    public CompletableFuture<Void> banAll(List<String> usernames, long until, java.util.Collection<String> kick) {
        Set<String> kicked = new HashSet<>();
        for (String k : kick) {
            kicked.add(k.toLowerCase(java.util.Locale.ROOT));
        }
        List<CompletableFuture<fastrsc.server.persist.CharacterStore.ChangeOutcome>> each = new ArrayList<>();
        for (String u : usernames) {
            each.add(changeAccount(new AccountChange(u, null, until, List.of(), kicked.contains(u.toLowerCase(java.util.Locale.ROOT)), null,
                    until == 0 ? "unban" : "ban", null, null), null));
        }
        return CompletableFuture.allOf(each.toArray(CompletableFuture[]::new));
    }

    // ---- staff commands (StaffIndex) ----

    /** The deployment's {@code staff_rules}, read as the admin module reads them ({@link fastrsc.backbone.admin.StaffRuleRows}). */
    @Override
    public CompletableFuture<fastrsc.server.staff.StaffRules> staffRules() {
        return CompletableFuture.supplyAsync(() -> db.idempotent(fastrsc.backbone.admin.StaffRuleRows::read), market);
    }

    /**
     * Every account of the deployment with a character, by its character's id: this realm's character where it has one,
     * else its most recent (docs/account-changes.md §4.8). The account's fields (name, rank, ban, mutes) are the
     * account's; the character's (IPs, login date, skill total) that character's.
     */
    @Override
    public CompletableFuture<List<fastrsc.server.persist.StaffIndex.Entry>> staffIndex() {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            List<fastrsc.server.persist.StaffIndex.Entry> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT c.id, a.username, u.rank, u.banned_until_ms, c.last_ip, a.creation_ip,"
                    + " c.last_login_ws, (SELECT coalesce(sum(m), 0) FROM unnest(c.skill_max) m), u.mute_until_ms, u.global_mute_until_ms"
                    + " FROM " + CharacterRows.ACCOUNTS + " JOIN LATERAL (SELECT * FROM characters ch WHERE ch.account_id = a.id"
                    + " ORDER BY ch.realm = ? DESC, ch.last_login_ws DESC, ch.id LIMIT 1) c ON true ORDER BY c.id")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new fastrsc.server.persist.StaffIndex.Entry(rs.getLong(1), rs.getString(2), rs.getInt(3), rs.getLong(4),
                                rs.getString(5), rs.getString(6), rs.getLong(7), rs.getInt(8), rs.getObject(9, Long.class),
                                rs.getObject(10, Long.class)));
                    }
                }
            }
            return out;
        }), market);
    }

    /** The accounts of {@code characterIds}' characters, each named once, in order. */
    private static List<String> accountsOf(Connection c, List<Long> characterIds) throws SQLException {
        List<String> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT ON (a.id) a.username FROM characters ch JOIN accounts a"
                + " ON a.id = ch.account_id WHERE ch.id = ANY (?) ORDER BY a.id")) {
            p.setArray(1, c.createArrayOf("bigint", characterIds.toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
        }
        return out;
    }

    /** {@code characterIds}' accounts, each changed by {@code each} in a transaction of its own, one after another. */
    private CompletableFuture<Void> eachAccount(List<Long> characterIds, java.util.function.Function<String, AccountChange> each) {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> accountsOf(c, characterIds)), market).thenCompose(names -> {
            List<CompletableFuture<fastrsc.server.persist.CharacterStore.ChangeOutcome>> done = new ArrayList<>();
            for (String name : names) {
                done.add(changeAccount(each.apply(name), null));
            }
            return CompletableFuture.allOf(done.toArray(CompletableFuture[]::new));
        });
    }

    /** An offline mute ({@code queryInsertPlayerMute}): the user's {@code flag} of each character's account set. */
    @Override
    public CompletableFuture<Void> insertMute(String username, List<Long> characterIds, Flag flag, long end) {
        return eachAccount(characterIds, name -> new AccountChange(name, null, null,
                List.of(new FlagChange(flag, end, FlagMode.SET)), false, null, "mute", null, null));
    }

    /** {@code updateMute}: the user's {@code flag} of each character's account set where one is stored. */
    @Override
    public CompletableFuture<Void> updateMute(String username, List<Long> characterIds, Flag flag, long end) {
        return eachAccount(characterIds, name -> new AccountChange(name, null, null,
                List.of(new FlagChange(flag, end, FlagMode.UPDATE)), false, null, "mute", null, null));
    }

    /**
     * The lines told, through every world, to each other account of {@code username}'s user that a world holds: the world
     * holding it tells its player ({@code StaffOrder.Told}).
     */
    @Override
    public CompletableFuture<Void> tellOtherCharacters(String username, List<String> lines) {
        if (lines.isEmpty()) {
            return CompletableFuture.completedFuture(null);
        }
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT o.username FROM accounts a JOIN accounts o ON o.user_id = a.user_id"
                    + " AND o.id <> a.id WHERE lower(a.username) = lower(?)"
                    + " AND EXISTS (SELECT 1 FROM game_sessions s WHERE s.account_id = o.id AND s.world IS NOT NULL) ORDER BY o.id")) {
                p.setString(1, username);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            return out;
        }), market).thenAccept(names -> {
            for (String name : names) {
                node.endpoint().post(Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("",
                        new fastrsc.server.social.StaffOrder.Told(name, List.copyOf(lines))))));
            }
        });
    }

    /** Every account whose character in this realm last logged in from the IP, its user's mutes that are stored set to 0. */
    @Override
    public CompletableFuture<Void> clearMutesByLoginIp(String ip) {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " WHERE ch.realm = ? AND ch.last_ip = ANY (?) ORDER BY a.id")) {
                p.setShort(1, realmId);
                p.setArray(2, c.createArrayOf("text", fastrsc.server.net.ClientAddresses.held(ip).toArray()));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            return out;
        }), market).thenCompose(names -> {
            List<CompletableFuture<fastrsc.server.persist.CharacterStore.ChangeOutcome>> done = new ArrayList<>();
            for (String name : names) {
                done.add(changeAccount(new AccountChange(name, null, null, List.of(new FlagChange(Flag.MUTE_EXPIRES, 0L, FlagMode.UPDATE),
                        new FlagChange(Flag.GLOBAL_MUTE, 0L, FlagMode.UPDATE)), false, null,
                        "unmute by IP", null, null), null));
            }
            return CompletableFuture.allOf(done.toArray(CompletableFuture[]::new));
        });
    }

    /** An account change of the account named {@code to}: the password and legacy salt of the one named {@code from}. */
    @Override
    public CompletableFuture<Void> copyPassword(String from, String to) {
        return changeAccount(new AccountChange(to, null, null, List.of(), false, null, "copy password", from, null), null)
                .thenApply(o -> null);
    }

    /**
     * The character's tile, under its session's lock as an item's removal is ({@link #unheld}): refused with
     * {@link fastrsc.server.persist.SessionHeld} while any world holds the character, whose next save would write its own
     * tile over this one.
     */
    @Override
    public CompletableFuture<Void> moveCharacter(String username, long characterId, int x, int y) {
        return on("call", hash(username), () -> db.tx(c -> {
            if (unheld(c, username, characterId) == null) {
                return null;
            }
            // The save sequence moved on, so a login that read the character before reads it again at its claim.
            try (PreparedStatement p = c.prepareStatement("UPDATE characters SET x = ?, y = ?, save_seq = save_seq + 1 WHERE id = ? AND realm = ?")) {
                p.setInt(1, x);
                p.setInt(2, y);
                p.setLong(3, characterId);
                p.setShort(4, realmId);
                p.executeUpdate();
            }
            return null;
        }));
    }

    /**
     * Locks the character's session, free, and its row: a stored item changed outside a save is refused with
     * {@link fastrsc.server.persist.SessionHeld} while any world holds the session, since that world's saves write only
     * what differs from what it loaded and would keep or undo the change by chance. No claim comes between the lock and
     * the commit, and the epoch moves on with the write, so a login that read the character before it reads it again at
     * its claim. Upstream has one world, so a player it does not hold is offline (Admins.java:1738-1754):
     * a deliberate deviation (design §2, D-stored-writes-held).
     */
    private CharacterRows.Stored unheld(Connection c, String username, long characterId) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters"
                + " WHERE id = ? ON CONFLICT DO NOTHING")) {
            p.setLong(1, characterId);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT s.world, a.username, s.realm FROM game_sessions s JOIN characters ch"
                + " ON ch.account_id = s.account_id AND ch.realm = s.realm JOIN accounts a ON a.id = s.account_id WHERE ch.id = ?"
                + " FOR UPDATE OF s")) {
            p.setLong(1, characterId);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                int world = rs.getInt(1);
                if (!rs.wasNull()) {
                    throw new fastrsc.server.persist.SessionHeld(username + " is online on world " + world
                            + ": its stored items change only once it has logged out");
                }
                Read r = read(c, rs.getString(2));
                if (r == null || r.stored() == null || r.stored().row().id() != characterId) {
                    return null;
                }
                try (PreparedStatement e = c.prepareStatement("UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL"
                        + " WHERE account_id = ? AND realm = ?")) {
                    e.setLong(1, r.account().id());
                    e.setShort(2, rs.getShort(3));
                    e.executeUpdate();
                }
                return r.stored();
            }
        }
    }

    /** A character not held written as {@code next} against {@code stored}, its save sequence moved on. */
    private void writeUnheld(Connection c, CharacterRows.Stored stored, CharacterRow next) throws SQLException {
        CharacterRows.Batch b = new CharacterRows.Batch(keys);
        b.add(0, 0, stored.seq(), false, stored.row(), next);
        if (!b.flushCharacters(c).isEmpty()) {
            throw new SQLException("character " + next.id() + " moved while its session was locked");
        }
        b.flushDependents(c, Set.of());
    }

    @Override
    public CompletableFuture<Void> removeItem(String username, long characterId, int container, CharacterRow.Slot loaded) {
        return on("call", hash(username), () -> db.tx(c -> {
            CharacterRows.Stored s = unheld(c, username, characterId);
            if (s != null) {
                // Only the item loaded, where a save since may have put another in its slot: its slot holding it as loaded stands
                // for it, a deliberate deviation (design §2, U177).
                writeUnheld(c, s, withSlots(s.row(), container, slots -> slots.remove(loaded)));
            }
            return null;
        }));
    }

    @Override
    public CompletableFuture<Void> setItemAmount(String username, long characterId, int container, CharacterRow.Slot loaded, int amount) {
        return on("call", hash(username), () -> db.tx(c -> {
            CharacterRows.Stored s = unheld(c, username, characterId);
            if (s != null) {
                writeUnheld(c, s, withSlots(s.row(), container, slots -> slots.replaceAll(x -> x.equals(loaded)
                        ? new CharacterRow.Slot(x.slot(), x.id(), amount, x.noted(), x.wielded()) : x)));
            }
            return null;
        }));
    }

    /** A stored character as one read under its row's lock sees it, with the save sequence it was read at. */
    public record StoredRow(CharacterRow row, long seq) {}

    /**
     * The character {@code characterId} as a login reads it, with its save sequence: for a write of a character no world
     * holds, made by the caller under its session's and its row's locks (docs/staff-edits.md §3); null without it.
     */
    public static StoredRow readStored(Connection c, long characterId, CacheKeys keys) throws SQLException {
        short realm;
        try (PreparedStatement p = c.prepareStatement("SELECT realm FROM characters WHERE id = ?")) {
            p.setLong(1, characterId);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                realm = rs.getShort(1);
            }
        }
        try (PreparedStatement p = c.prepareStatement(READ_BY_ID)) {
            p.setBytes(1, null);
            p.setBoolean(2, false);
            p.setShort(3, realm);
            p.setLong(4, characterId);
            Read r = readAccount(c, p, keys);
            return r == null || r.stored() == null ? null : new StoredRow(r.stored().row(), r.stored().seq());
        }
    }

    /**
     * {@code next} written over {@code stored}, read by {@link #readStored} under the locks the caller still holds, of a
     * character no session holds (its holder 0); its save sequence moved on, so a login that read it before reads it again
     * at its claim. Thrown when the row moved since the read or is held, which the caller's locks and test rule out.
     */
    public static void writeStored(Connection c, CacheKeys keys, StoredRow stored, CharacterRow next) throws SQLException {
        keys.add(CharacterRows.Batch.keysOf(next));
        CharacterRows.Batch b = new CharacterRows.Batch(keys);
        b.add(0, 0, stored.seq(), false, stored.row(), next);
        if (!b.flushCharacters(c).isEmpty()) {
            throw new IllegalStateException("character " + next.id() + " moved while its session and row were locked");
        }
        b.flushDependents(c, Set.of());
    }

    /** {@code r} with one container's slots changed by {@code change}, each other slot at its number ({@link CharacterRows#EMPTY}). */
    private static CharacterRow withSlots(CharacterRow r, int container, java.util.function.Consumer<List<CharacterRow.Slot>> change) {
        List<CharacterRow.Slot> slots = new ArrayList<>(container == INVENTORY ? r.inventory() : container == EQUIPMENT ? r.equipment() : r.bank());
        change.accept(slots);
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), container == INVENTORY ? slots : r.inventory(),
                container == EQUIPMENT ? slots : r.equipment(), container == BANK ? slots : r.bank(), r.cache(), r.quests(), r.kills(),
                r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    /** The world's game log rows, a batch in one transaction, each tagged with this world's number ({@link GameLogs}). */
    @Override
    public fastrsc.server.persist.GameLogWriter.Sink gameLogs() {
        return rows -> {
            synchronized (logLine) {
                logLine.tx(c -> {
                    GameLogs.write(c, node.number(), rows);
                    return null;
                });
            }
        };
    }

    /**
     * The world's login history, a batch in one transaction ({@link LoginHistoryRows}). A batch the database refuses for
     * what a row holds is written a row at a time, and each row it refuses is dropped with a line, so one row never holds
     * up the history; any other failure is the writer's to ask again.
     */
    @Override
    public fastrsc.server.persist.LoginHistory.Sink loginHistory() {
        return rows -> {
            synchronized (historyLine) {
                try {
                    historyLine.tx(c -> {
                        LoginHistoryRows.write(c, node.number(), realmId, node.instance(), rows);
                        return null;
                    });
                } catch (Database.DatabaseException e) {
                    if (!LoginHistoryRows.refusedRow(e)) {
                        throw e;
                    }
                    for (fastrsc.server.persist.LoginHistory.Row r : rows) {
                        try {
                            historyLine.tx(c -> {
                                LoginHistoryRows.write(c, node.number(), realmId, node.instance(), List.of(r));
                                return null;
                            });
                        } catch (Database.DatabaseException one) {
                            if (!LoginHistoryRows.refusedRow(one)) {
                                throw one;
                            }
                            node.logLine("login history: a row refused, dropped: " + r + ": " + one.getMessage());
                        }
                    }
                }
            }
        };
    }

    @Override
    public CompletableFuture<Void> changePassword(String username, String hash, String previous) {
        List<Message> after = new ArrayList<>();
        return on("call", hash(username), () -> {
            db.tx(c -> {
                after.clear();
                long id = accountId(c, username);
                // The tokens the write revokes: the characters they logged in logged out, the player changing it kept.
                long user;
                try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
                    p.setLong(1, id);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        user = rs.getLong(1);
                    }
                }
                AccountRows.logOutTokenLogins(c, user, username, username, node.number(), m -> post(c, after, m));
                // The game password is the user's, every account of theirs: a deliberate deviation (design §2, D-user-state).
                try (PreparedStatement p = c.prepareStatement("UPDATE users SET password = ? WHERE id = ?")) {
                    p.setString(1, hash);
                    p.setLong(2, user);
                    p.executeUpdate();
                }
                if (previous != null) {
                    // savePreviousPasswords (PasswordChangeRequest.java:95-103) on every account the password was.
                    try (PreparedStatement p = c.prepareStatement("UPDATE account_recovery SET earlier_pass = previous_pass,"
                            + " previous_pass = ? WHERE NOT pending AND account_id IN (SELECT id FROM accounts WHERE user_id = ?)")) {
                        p.setString(1, previous);
                        p.setLong(2, user);
                        p.executeUpdate();
                    }
                }
                return null;
            });
            after.forEach(node.endpoint()::post);
            return null;
        });
    }

    @Override
    public CompletableFuture<Optional<ContactDetails>> contactDetails(String username) {
        return on("call", hash(username), () -> db.snapshot(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement("SELECT full_name, zip_code, country, email, modified_ws, ip"
                    + " FROM account_contact_details WHERE account_id = ?")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(new ContactDetails(rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4),
                            rs.getLong(5), rs.getString(6))) : Optional.<ContactDetails>empty();
                }
            }
        }));
    }

    @Override
    public CompletableFuture<Void> putContactDetails(String username, ContactDetails d, boolean insert) {
        return on("call", hash(username), () -> db.tx(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement(insert
                    ? "INSERT INTO account_contact_details (full_name, zip_code, country, email, modified_ws, ip, account_id)"
                            + " VALUES (?, ?, ?, ?, ?, ?, ?)"
                    : "UPDATE account_contact_details SET full_name = ?, zip_code = ?, country = ?, email = ?, modified_ws = ?,"
                            + " ip = ? WHERE account_id = ?")) {
                p.setString(1, d.fullName());
                p.setString(2, d.zipCode());
                p.setString(3, d.country());
                p.setString(4, d.email());
                p.setLong(5, d.dateModified());
                p.setString(6, d.ip());
                p.setLong(7, id);
                p.executeUpdate();
            }
            return null;
        }));
    }

    /** The recovery questions' columns, from {@code at}: questions, answers, set_ws, set_ip, previous_pass, earlier_pass. */
    private static Recovery recovery(ResultSet rs, int at, boolean pending) throws SQLException {
        return new Recovery(List.of(CharacterRows.strings(rs, at)), List.of(CharacterRows.strings(rs, at + 1)), rs.getLong(at + 2),
                rs.getString(at + 3), pending ? null : rs.getString(at + 4), pending ? null : rs.getString(at + 5));
    }

    @Override
    public CompletableFuture<Optional<Recovery>> recovery(String username, boolean pending) {
        return on("call", hash(username), () -> db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT r.questions, r.answers, r.set_ws, r.set_ip, r.previous_pass,"
                    + " r.earlier_pass FROM accounts a JOIN account_recovery r ON r.account_id = a.id AND r.pending = ?"
                    + " WHERE lower(a.username) = lower(?)")) {
                p.setBoolean(1, pending);
                p.setString(2, username);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(recovery(rs, 1, pending)) : Optional.<Recovery>empty();
                }
            }
        }));
    }

    @Override
    public CompletableFuture<Void> addRecovery(String username, Recovery r, boolean pending) {
        return on("call", hash(username), () -> db.tx(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO account_recovery (account_id, pending, questions, answers, set_ws,"
                    + " set_ip) VALUES (?, ?, ?, ?, ?, ?)")) {
                p.setLong(1, id);
                p.setBoolean(2, pending);
                p.setArray(3, c.createArrayOf("text", r.questions().toArray()));
                p.setArray(4, c.createArrayOf("text", r.answers().toArray()));
                p.setLong(5, r.dateSet());
                p.setString(6, r.ipSet());
                p.executeUpdate();
            }
            return null;
        }));
    }

    @Override
    public CompletableFuture<Void> cancelRecoveryChange(String username) {
        return on("call", hash(username), () -> db.tx(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement("DELETE FROM account_recovery WHERE account_id = ? AND pending")) {
                p.setLong(1, id);
                p.executeUpdate();
            }
            return null;
        }));
    }

    @Override
    public CompletableFuture<Void> addSecurityChange(String username, SecurityChange change) {
        return on("call", hash(username), () -> db.tx(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO account_security_changes (account_id, world, event, at_ws, ip, message) VALUES (?, ?, ?, ?, ?, ?)")) {
                p.setLong(1, id);
                p.setInt(2, node.number());
                p.setString(3, change.event());
                p.setLong(4, change.timeSec());
                p.setString(5, change.ip());
                p.setString(6, change.message());
                p.executeUpdate();
            }
            return null;
        }));
    }

    @Override
    public CompletableFuture<List<SecurityChange>> securityChanges(String username) {
        return on("call", hash(username), () -> db.snapshot(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement(
                    "SELECT event, at_ws, ip, message FROM account_security_changes WHERE account_id = ? ORDER BY id")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    List<SecurityChange> out = new ArrayList<>();
                    while (rs.next()) {
                        out.add(new SecurityChange(rs.getString(1), rs.getLong(2), rs.getString(3), rs.getString(4)));
                    }
                    return out;
                }
            }
        }));
    }

    /**
     * The account's password, legacy salt and ban, its recovery questions, and whether a world instance that is up and
     * whose heartbeat is within the deployment's expiry holds its session, as a claim tests its holder (the account is
     * online somewhere in the deployment), in one statement.
     */
    @Override
    public CompletableFuture<Optional<ForRecovery>> forRecovery(String username) {
        return on("call", hash(username), () -> db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT u.password, u.password_salt, u.banned_until_ms, r.questions,"
                    + " r.answers, r.set_ws, r.set_ip, r.previous_pass, r.earlier_pass, EXISTS (SELECT 1 FROM game_sessions s"
                    + " JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up"
                    + " AND w.heartbeat > now() - make_interval(secs => ?) WHERE s.account_id = a.id) FROM " + CharacterRows.ACCOUNTS
                    + " LEFT JOIN account_recovery r ON r.account_id = a.id AND NOT r.pending WHERE lower(a.username) = lower(?)")) {
                p.setDouble(1, node.deployment().expiry().toMillis() / 1000.0);
                p.setString(2, username);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return Optional.<ForRecovery>empty();
                    }
                    Optional<Recovery> questions = rs.getObject(4) == null ? Optional.empty() : Optional.of(recovery(rs, 4, false));
                    return Optional.of(new ForRecovery(new LoginData(rs.getString(1), rs.getString(2), rs.getLong(3)), questions,
                            rs.getBoolean(10)));
                }
            }
        }));
    }

    @Override
    public CompletableFuture<Void> addRecoveryAttempt(String username, long timeSec, String ip) {
        return on("call", hash(username), () -> db.tx(c -> {
            long id = accountId(c, username);
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO account_recovery_attempts (account_id, username, at_ws, ip) VALUES (?, ?, ?, ?)")) {
                p.setLong(1, id);
                p.setString(2, username);
                p.setLong(3, timeSec);
                p.setString(4, ip);
                p.executeUpdate();
            }
            return null;
        }));
    }

    @Override
    public CompletableFuture<Boolean> insertLoginAttempt(long playerId, String ip, long timeSec, int clientVersion, String nonce) {
        if (nonce == null) {
            return CompletableFuture.completedFuture(true);
        }
        return login("login attempt", () -> loginLine.autoCommit(c -> {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO login_nonces (nonce, character_id, at_ws, ip, client_version)"
                    + " VALUES (?, ?, ?, ?, ?) ON CONFLICT (nonce) DO NOTHING")) {
                p.setString(1, nonce);
                p.setLong(2, playerId);
                p.setLong(3, timeSec);
                p.setString(4, ip);
                p.setInt(5, clientVersion);
                return p.executeUpdate() == 1;
            }
        }));
    }

    // ---- the staff's IP lookups (the realm's characters, as upstream's players table is its world's) ----

    /** Upstream's {@code login_ip} is the character's {@code last_ip}; an account with no character here has no row. */
    @Override
    public CompletableFuture<Optional<PlayerIps>> playerIps(String username) {
        return on("call", hash(username), () -> db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT c.last_ip, a.creation_ip FROM characters c JOIN accounts a"
                    + " ON a.id = c.account_id WHERE lower(a.username) = lower(?) AND c.realm = ?")) {
                p.setString(1, username);
                p.setShort(2, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? Optional.of(new PlayerIps(rs.getString(1), rs.getString(2))) : Optional.<PlayerIps>empty();
                }
            }
        }));
    }

    /**
     * The addresses matched exactly against each character's login and creation IP; {@code banned}, the group and the
     * mutes are the account's, as they stand. In character order. An address matches only itself:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    @Override
    public CompletableFuture<java.util.List<LinkedPlayer>> linkedPlayers(java.util.List<String> ips) {
        if (ips.isEmpty()) {
            return CompletableFuture.completedFuture(java.util.List.of());
        }
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT c.id, a.username, u.banned_until_ms, u.rank, u.mute_until_ms,"
                    + " u.global_mute_until_ms FROM characters c JOIN " + CharacterRows.ACCOUNTS + " ON a.id = c.account_id WHERE c.realm = ? AND"
                    + " (c.last_ip = ANY (?) OR a.creation_ip = ANY (?)) ORDER BY c.id")) {
                java.sql.Array any = c.createArrayOf("text", ips.toArray());
                p.setShort(1, realmId);
                p.setArray(2, any);
                p.setArray(3, any);
                java.util.List<LinkedPlayer> out = new ArrayList<>();
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        Long me = rs.getObject(5, Long.class);
                        Long gm = rs.getObject(6, Long.class);
                        out.add(new LinkedPlayer(rs.getLong(1), rs.getString(2), rs.getLong(3), rs.getInt(4), gm, me));
                    }
                }
                return out;
            }
        }), market);
    }

    /** Read as it stands, on the market's pool as {@link #linkedPlayers} is. */
    @Override
    public CompletableFuture<Map<String, Sanctions>> sanctions(java.util.Collection<String> usernames) {
        java.util.List<String> lowered = new ArrayList<>();
        for (String u : usernames) {
            lowered.add(u.toLowerCase(java.util.Locale.ROOT));
        }
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, u.banned_until_ms, u.mute_until_ms, u.global_mute_until_ms"
                    + " FROM " + CharacterRows.ACCOUNTS + " WHERE lower(a.username) = ANY (?)")) {
                p.setArray(1, c.createArrayOf("text", lowered.toArray()));
                Map<String, Sanctions> out = new java.util.HashMap<>();
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.put(rs.getString(1).toLowerCase(java.util.Locale.ROOT), new Sanctions(rs.getLong(2), rs.getLong(3), rs.getLong(4)));
                    }
                }
                return out;
            }
        }), market);
    }

    // ---- registration ----

    /**
     * A new account and its character in this realm, in one transaction: refused with {@link NameTaken} when the
     * username, or its hash, is held anywhere in the deployment. Its session is free.
     */
    @Override
    public CompletableFuture<CharacterRow> create(NewCharacter n) {
        long hash = hash(n.username());
        return login("create", () -> {
            List<Message> after = new ArrayList<>();
            CharacterRow row = loginLine.tx(c -> {
            after.clear();
            long account = insertAccount(c, n.username(), hash, n.password(), n.groupId(), n.createdAt(), n.creationIp());
            post(c, after, Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(new Wire.Account("", n.username(), "", n.groupId()))));
            CharacterRows.insert(c, account, realmId, registered(n), 0, keys);
            for (Message m : newCharacters(c, account, keys)) {
                post(c, after, m);
            }
            return read(c, n.username()).stored().row();
            });
            after.forEach(node.endpoint()::post);
            return row;
        });
    }

    /**
     * The character a registration makes of {@code n} (CharacterCreateRequest.java:201-203, GameDatabase.java:352-394):
     * the players table's row with its defaults and the skills at their definitions' minimum, no items, no iron man row;
     * its first login (a last login of 0) gives the rest.
     */
    static CharacterRow registered(NewCharacter n) {
        return new CharacterRow(0, n.username(), n.password(), n.groupId(), n.x(), n.y(), n.createdAt(), n.lastLogin(),
                n.lastIp(), 0, 0, 0, n.level().clone(), n.level().clone(), CharacterRow.xp(n.xp()), List.of(), List.of(), List.of(), new TreeMap<>(),
                new LinkedHashMap<>(), new LinkedHashMap<>(), CharacterRows.NEW_APPEARANCE, new CharacterRow.Counts(0, 0, 0),
                CharacterRow.Settings.DEFAULT, null, List.of(), List.of(), CharacterRow.noPresets(Player.BANK_PRESETS), null);
    }

    /** A realm's new character as its worlds last wrote it ({@code realms.new_*}). */
    private record RealmNew(short realm, String name, RealmDefaults defaults) {}

    /** An account as a registration of it read: its name, password, rank, creation time and address. */
    private record Made(long id, String username, String password, int rank, long createdAt, String creationIp) {}

    private static final String MADE = "SELECT a.id, a.username, u.password, u.rank, a.created_ws, a.creation_ip FROM accounts a"
            + " JOIN users u ON u.id = a.user_id";

    /**
     * Makes the account's character in every realm whose new character a world has written where it has none, as a
     * registration there makes it ({@link #registered}): made when the account was, from its address, never logged in.
     * The realms' rows are read FOR SHARE, so a store writing its realm's ({@link #settleRealm}) waits for this
     * transaction and then sees the account. Returns what each realm's worlds are told of its character, for their staff
     * index, as a registration there tells them (GameServer's {@code characterMade}), to post with the commit.
     */
    public static List<Message> newCharacters(Connection c, long account, CacheKeys keys) throws SQLException {
        List<RealmNew> realms = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT r.id, r.name, r.new_x, r.new_y, r.new_level, r.new_xp FROM realms r"
                + " WHERE r.new_level IS NOT NULL AND NOT EXISTS (SELECT 1 FROM characters ch WHERE ch.account_id = ? AND ch.realm = r.id)"
                + " ORDER BY r.id FOR SHARE OF r")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    realms.add(new RealmNew(rs.getShort(1), rs.getString(2), new RealmDefaults(rs.getInt(3), rs.getInt(4),
                            ints(rs.getArray(5)), ints(rs.getArray(6)))));
                }
            }
        }
        if (realms.isEmpty()) {
            return List.of();
        }
        Made a;
        try (PreparedStatement p = c.prepareStatement(MADE + " WHERE a.id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                a = made(rs);
            }
        }
        List<Message> told = new ArrayList<>();
        for (RealmNew r : realms) {
            long id = make(c, a, r.realm(), r.defaults(), keys);
            int total = 0;
            for (int level : r.defaults().level()) {
                total += level;
            }
            told.add(Message.of(Message.EVERY_WORLD, Wire.STAFF, Wire.staff(new Wire.Staff(r.name(), new fastrsc.server.social.StaffOrder
                    .CharacterMade(id, a.username(), a.rank(), "0.0.0.0", a.creationIp(), 0, total, r.name())))));
        }
        return told;
    }

    /**
     * Writes {@link #defaults} as this realm's new character, moves every character here never logged in to its tile,
     * and makes it for every account without a character here as {@link #newCharacters} would have: at boot, before any
     * load. The realm's row is locked first, so an account made at the same time either sees the new character or is
     * seen here. Returns how many it made.
     */
    private int settleRealm() {
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE realms SET new_x = ?, new_y = ?, new_level = ?, new_xp = ? WHERE id = ?")) {
                p.setInt(1, defaults.x());
                p.setInt(2, defaults.y());
                p.setArray(3, c.createArrayOf("integer", boxed(defaults.level())));
                p.setArray(4, c.createArrayOf("integer", boxed(defaults.xp())));
                p.setShort(5, realmId);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE characters SET x = ?, y = ? WHERE realm = ? AND last_login_ws = 0"
                    + " AND (x <> ? OR y <> ?)")) {
                p.setInt(1, defaults.x());
                p.setInt(2, defaults.y());
                p.setShort(3, realmId);
                p.setInt(4, defaults.x());
                p.setInt(5, defaults.y());
                p.executeUpdate();
            }
            List<Made> missing = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(MADE + " WHERE NOT EXISTS (SELECT 1 FROM characters ch"
                    + " WHERE ch.account_id = a.id AND ch.realm = ?) ORDER BY a.id")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        missing.add(made(rs));
                    }
                }
            }
            for (Made a : missing) {
                make(c, a, realmId, defaults, keys);
            }
            return missing.size();
        });
    }

    private static Made made(ResultSet rs) throws SQLException {
        return new Made(rs.getLong(1), rs.getString(2), rs.getString(3), rs.getInt(4), rs.getLong(5), rs.getString(6));
    }

    private static long make(Connection c, Made a, short realm, RealmDefaults d, CacheKeys keys) throws SQLException {
        return CharacterRows.insert(c, a.id(), realm, registered(new NewCharacter(a.username(), a.password(), a.creationIp(), "0.0.0.0", a.rank(),
                d.x(), d.y(), a.createdAt(), 0, d.level(), d.xp())), 0, keys);
    }

    private static int[] ints(java.sql.Array a) throws SQLException {
        Integer[] boxed = (Integer[]) a.getArray();
        int[] out = new int[boxed.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = boxed[i];
        }
        return out;
    }

    private static Integer[] boxed(int[] values) {
        Integer[] out = new Integer[values.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = values[i];
        }
        return out;
    }

    /**
     * Inserts an account, owned by a user of its own made with it (a registration's, an import's, the tools' account
     * made alone: the user holds the password and the rank, as the account held them); {@link NameTaken} when the name
     * or its hash is held. Each character's session row is made when a claim or an account change first needs it.
     */
    public static long insertAccount(Connection c, String username, long hash, String password, int rank, long createdAt, String creationIp)
            throws SQLException {
        taken(c, username, hash);
        long user;
        try (PreparedStatement p = c.prepareStatement("INSERT INTO users (label, rank, password, created_ms) VALUES (?, ?, ?, ?) RETURNING id")) {
            p.setString(1, username);
            p.setInt(2, rank);
            p.setString(3, password == null ? "" : password);
            p.setLong(4, createdAt * 1000);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                user = rs.getLong(1);
            }
        }
        return insertAccount(c, user, username, hash, createdAt, creationIp);
    }

    /**
     * Inserts an account owned by the user {@code user}, which holds its password and rank; {@link NameTaken} when the
     * name or its hash is held.
     */
    public static long insertAccount(Connection c, long user, String username, long hash, long createdAt, String creationIp)
            throws SQLException {
        taken(c, username, hash);
        long account;
        try (PreparedStatement p = c.prepareStatement("INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip)"
                + " VALUES (?, ?, ?, ?, ?) RETURNING id")) {
            p.setString(1, username);
            p.setLong(2, hash);
            p.setLong(3, user);
            p.setLong(4, createdAt);
            p.setString(5, creationIp);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                account = rs.getLong(1);
            }
        } catch (SQLException e) {
            if ("23505".equals(e.getSQLState())) {
                throw new NameTaken(username);
            }
            throw e;
        }
        return account;
    }

    private static void taken(Connection c, String username, long hash) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?")) {
            p.setString(1, username);
            p.setLong(2, hash);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    throw new NameTaken(username);
                }
            }
        }
    }

    /** Writes {@code m} in {@code c}'s transaction when the bus is this database; else keeps it for after the commit. */
    private void post(Connection c, List<Message> after, Message m) {
        try {
            if (!node.endpoint().postWithin(c, m)) {
                after.add(m);
            }
        } catch (SQLException e) {
            throw new Database.DatabaseException(e);
        }
    }

    // ---- sessions ----

    /**
     * Claims the account's session for this world, once the login's password has checked, and reads the character
     * under it: the row a login goes on with, never older than the last save of the world that held it before, with the
     * account's state as the claim reads it. A first login here stores the character it loaded as. Empty while the
     * session is held by another world instance that is up and whose heartbeat is fresh, or by this one while it holds
     * the character: a second login of an account pending or joined here is refused,
     * deliberate deviations (design §2, U1, U2). Another instance up with a stale heartbeat is reaped first
     * ({@link #claimAfterReap}). Failed with {@link fastrsc.server.persist.OnlineLimitReached}, nothing written, while
     * the account's user has their online limit's other characters logged in ({@link #full}).
     *
     * <p>A session this instance holds with the character not held here is taken again: a claim whose commit landed
     * while its answer was lost, the login answered 0 and nothing loaded, or a release that failed. Held entries are put
     * only on this lane, and one leaves the map only once a final save's release has committed, its session is lost or
     * the world lets go a claim that never joined, so a character whose logout is still being written is held here and
     * its session refused; the world's online test has refused that login before it gets here. A claim that fails leaves
     * its account doubtful, its session released at the next beat that reaches the database unless a claim here has taken
     * it back first ({@link #settle}).
     */
    @Override
    public CompletableFuture<Optional<CharacterRow>> claim(CharacterRow loaded) {
        return claim(loaded, false);
    }

    /**
     * {@link #claim(CharacterRow)}, the session marked held for a map login or not ({@code game_sessions.via_map}); a
     * session another world holds for a map login fails the claim with {@link fastrsc.server.persist.HeldByMap}, nothing
     * written. A deliberate deviation (design §2, D-map-control).
     */
    @Override
    public CompletableFuture<Optional<CharacterRow>> claim(CharacterRow loaded, boolean viaMap) {
        long hash = hash(loaded.username());
        return login("claim", () -> {
            Seen s = seenBy(loaded);
            byte[] token = openedBy(loaded);
            // A claim that lost its answer leaves no entry.
            boolean retake = !held.containsKey(loaded.id());
            Held h;
            try {
                h = take(loaded, hash, s, retake, viaMap);
            } catch (fastrsc.server.persist.OnlineLimitReached | fastrsc.server.persist.HeldByMap e) {
                // Refused before any write: nothing to release.
                throw e;
            } catch (RuntimeException | Error e) {
                // Its commit may have landed with the answer lost: the session is released once the database answers.
                doubtful.add(loaded.username());
                throw e;
            }
            if (h == null) {
                return Optional.<CharacterRow>empty();
            }
            try {
                CharacterRow image = h.image;
                h.image = loginLine.autoCommit(c -> socialsNow(c, h.account, image));
            } catch (RuntimeException | Error e) {
                doubtful.add(loaded.username());
                throw e;
            }
            boolean opener = true;
            if (token != null) {
                h.token = token;
                try {
                    opener = loginLine.tx(c -> SessionTokenRows.claimed(c, token, h.account, realmId, h.epoch));
                } catch (Database.DatabaseException e) {
                    // A login whose opener is not recorded would outlive its token's revocation: refused.
                    doubtful.add(loaded.username());
                    throw e;
                }
            }
            held.put(h.image.id(), h);
            epochs.put(hash, h.epoch);
            epochMoved.accept(hash);
            if (!opener) {
                // Revoked or lapsed since the read: the session let go behind this claim on the login lane.
                h.token = null;
                var _ = release(h.image.id());
                throw new fastrsc.server.persist.SessionTokenRefused("the login token of " + loaded.username() + " no longer opens it");
            }
            return Optional.of(h.image);
        });
    }

    /**
     * {@code image} with its account's friends, ignores, four stored privacy settings and waiting delayed ignores as they
     * stand at the bus's head: the stored ones and every change to them on the bus after the place they hold, made in the
     * bus's order, all read in one snapshot, a deliberate deviation (design §2, D-socials-every-realm). The bus commits its
     * messages in the order of their ids, so the snapshot holds every change up to its head; those of a partition the
     * prune has dropped are in {@code bus_socials}, which the prune fills in the transaction that drops it.
     */
    private static CharacterRow socialsNow(Connection c, long account, CharacterRow image) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.socials_version, a.block_chat, a.block_private, a.block_trade,"
                + " a.block_duel, a.delayed_ignores, fr.h, fr.n, fr.f, ig.h, ig.f, h.last_id, m.body FROM accounts a"
                + " CROSS JOIN bus_head h " + CharacterRows.SOCIALS + " LEFT JOIN LATERAL (SELECT id, body FROM bus_messages WHERE kind = "
                + Wire.SOCIALS + " AND substring(body FROM 1 FOR 8) = int8send(a.username_hash) AND id > a.socials_version UNION ALL"
                + " SELECT id, body FROM bus_socials WHERE account_id = a.id AND id > a.socials_version) m ON true WHERE a.id = ?"
                + " ORDER BY m.id")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new IllegalStateException("no account " + account + " under its claim");
                }
                Map<String, Object> cache = new TreeMap<>(image.cache());
                if (rs.getLong(1) > 0) {
                    String kept = rs.getString(6);
                    if (kept.isEmpty()) {
                        cache.remove(fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT);
                    } else {
                        cache.put(fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT, kept);
                    }
                }
                CharacterRow.Settings t = image.settings();
                CharacterRow row = image.withSocials(CharacterRows.friends(rs, 7), CharacterRows.ignores(rs, 10),
                        new CharacterRow.Settings(rs.getInt(2), rs.getInt(3), rs.getInt(4), rs.getInt(5), t.cameraAuto(), t.oneMouse(),
                                t.soundOff()), cache, image.socials());
                fastrsc.server.persist.Socials now = fastrsc.server.persist.Socials.of(row);
                long head = rs.getLong(12);
                boolean changed = false;
                do {
                    byte[] body = rs.getBytes(13);
                    if (body == null) {
                        continue;
                    }
                    Wire.Social change;
                    try {
                        change = Wire.socials(body);
                    } catch (RuntimeException e) {
                        throw new IllegalStateException("a change to the socials of account " + account + " the bus holds: " + e, e);
                    }
                    // A delayed ignore due comes off as the player's join takes it.
                    now.apply(change.change(), Long.MIN_VALUE);
                    changed = true;
                } while (rs.next());
                // With no change on the bus, the stored lists in their stored order.
                return changed ? now.put(row, new fastrsc.server.persist.SocialsAt.At(head))
                        : row.withSocials(new fastrsc.server.persist.SocialsAt.At(head));
            }
        }
    }

    /** The token that opened the read of {@code loaded}, taken off with every one kept before it; null for none. */
    private byte[] openedBy(CharacterRow loaded) {
        for (java.util.Iterator<Opened> i = opened.iterator(); i.hasNext(); ) {
            if (i.next().row() == loaded) {
                Opened o;
                do {
                    o = opened.removeFirst();
                } while (o.row() != loaded);
                return o.token();
            }
        }
        return null;
    }

    /** The read that loaded {@code loaded}, taken off with every read before it; null for none kept. */
    private Seen seenBy(CharacterRow loaded) {
        for (java.util.Iterator<Seen> i = seen.iterator(); i.hasNext(); ) {
            if (i.next().row() == loaded) {
                Seen s;
                do {
                    s = seen.removeFirst();
                } while (s.row() != loaded);
                return s;
            }
        }
        return null;
    }

    /**
     * A claim that found the session held by another instance that is up with a heartbeat older than the expiry: not yet
     * reaped, so still able to write the characters it holds.
     */
    private static final class StaleHolder extends RuntimeException {
        private static final long serialVersionUID = 1L;
        final int world;
        final long instance;

        StaleHolder(int world, long instance) {
            super("world " + world + " instance " + instance + " is up with a stale heartbeat", null, false, false);
            this.world = world;
            this.instance = instance;
        }
    }

    /**
     * The claim again once the stale holder is reaped, by this claim or by a heartbeat meanwhile, so that none of the
     * holder's saves is written after it: a group of its, one member's session taken, commits no member. Refused should
     * the holder have beaten again, or another stale holder have taken the session.
     */
    private Held claimAfterReap(CharacterRow loaded, long hash, StaleHolder st, boolean retake, boolean viaMap) {
        if (node.deployment().reapStale(st.world, st.instance)) {
            node.logLine("a claim of " + loaded.username() + " reaped world " + st.world + " (instance " + st.instance
                    + "), its heartbeat older than the expiry");
        }
        try {
            return fullClaim(loaded, hash, retake, viaMap);
        } catch (StaleHolder again) {
            return null;
        }
    }

    /** The claim's statements, the stale holder reaped first: null when refused. */
    private Held take(CharacterRow loaded, long hash, Seen s, boolean retake, boolean viaMap) {
        try {
            return s != null && s.row() == loaded ? quickClaim(loaded, hash, s, retake, viaMap)
                    : fullClaim(loaded, hash, retake, viaMap);
        } catch (StaleHolder st) {
            return node.reaps() ? claimAfterReap(loaded, hash, st, retake, viaMap) : null;
        }
    }

    /**
     * After a beat that reached the database: the doubtful sessions settled on the login lane, serial with the claims, one
     * settling queued at a time. One the database fails is tried again at the next beat that reaches it.
     */
    private void settleDoubts() {
        if (doubtful.isEmpty() || !settling.compareAndSet(false, true)) {
            return;
        }
        try {
            login("settle", () -> {
                try {
                    settle();
                } finally {
                    settling.set(false);
                }
                return null;
            }).whenComplete((v, e) -> {
                if (e != null && !Outage.outOfReach(e)) {
                    node.logLine("could not release the sessions of lost claims, trying again at the next beat: " + e);
                }
            });
        } catch (java.util.concurrent.RejectedExecutionException closing) {
            settling.set(false);
        }
    }

    /**
     * After a beat that reached the database: each lane holding lazy commits not yet known durable reads the log's
     * positions, one reading queued a lane at a time ({@link Lane#readLog}). A reading the database fails leaves them for
     * the next beat.
     */
    private void readLogs() {
        for (Lane lane : lanes) {
            if (!lane.anyLazy || !lane.reading.compareAndSet(false, true)) {
                continue;
            }
            try {
                lane.submit(List.of(new Call<Void>("log", () -> {
                    try {
                        lane.readLog();
                    } finally {
                        lane.reading.set(false);
                    }
                    return null;
                })));
            } catch (java.util.concurrent.RejectedExecutionException closing) {
                lane.reading.set(false);
            }
        }
    }

    /**
     * Each doubtful account's session released where it still names this world's instance and the store holds no
     * character of it, in one transaction under the sessions' row locks, its characters' holder cleared where it is the
     * epoch the lock read: a claim whose answer was lost, or a release that failed, leaves no session held with nothing
     * behind it until a login takes it back. Every name looked at leaves the set: one claimed here again since, one held
     * by another world or none, and one released.
     */
    private void settle() {
        List<String> names = List.copyOf(doubtful);
        List<String> released = loginLine.tx(c -> {
            List<long[]> free = new ArrayList<>();
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, s.account_id, s.epoch, coalesce(ch.id, 0) FROM game_sessions s"
                    + " JOIN accounts a ON a.id = s.account_id LEFT JOIN characters ch ON ch.account_id = a.id AND ch.realm = s.realm"
                    + " WHERE s.realm = ? AND lower(a.username) IN (SELECT lower(n) FROM unnest(?::text[]) n) AND s.world = ?"
                    + " AND s.instance = ? ORDER BY s.account_id FOR UPDATE OF s")) {
                p.setShort(1, realmId);
                p.setArray(2, c.createArrayOf("text", names.toArray()));
                p.setInt(3, node.number());
                p.setLong(4, node.instance());
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        // Held entries are put only on this lane: one absent now stays absent to the commit.
                        if (!held.containsKey(rs.getLong(4))) {
                            free.add(new long[] {rs.getLong(2), rs.getLong(3)});
                            out.add(rs.getString(1) + " at epoch " + rs.getLong(3));
                        }
                    }
                }
            }
            if (!free.isEmpty()) {
                try (PreparedStatement p = c.prepareStatement(
                        "UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = ? AND realm = ? AND epoch = ?");
                        PreparedStatement q = c.prepareStatement("UPDATE characters SET holder = 0 WHERE account_id = ? AND realm = ? AND holder = ?")) {
                    for (long[] f : free) {
                        p.setLong(1, f[0]);
                        p.setShort(2, realmId);
                        p.setLong(3, f[1]);
                        p.addBatch();
                        q.setLong(1, f[0]);
                        q.setShort(2, realmId);
                        q.setLong(3, f[1]);
                        q.addBatch();
                    }
                    p.executeBatch();
                    q.executeBatch();
                }
            }
            return out;
        });
        doubtful.removeAll(names);
        for (String r : released) {
            node.logLine("released the session of " + r + ", held here with no character held: a claim's answer or a release was lost");
        }
    }

    private void tookBack(CharacterRow loaded, long epoch) {
        node.logLine("a claim of " + loaded.username() + " takes back its session, held here at epoch " + epoch
                + " with the character not held: a claim's answer or a release was lost");
    }

    /** What a claim's statement saw and did. */
    private record Claimed(long account, long epochBefore, boolean free, boolean held, boolean stale, int world, long instance,
            boolean up, long epoch, long seq, boolean full, boolean viaMap) {}

    /**
     * The claim of a character the login read just before, in one statement and its commit: the character's session in
     * this realm locked (one a realm, so a name plays once in each realm at once:
     * a deliberate deviation (design §2, D-session-per-realm)), its holder's liveness and this instance's tested, the next epoch taken and put on the character
     * as its holder, the account's characters in other realms and their sessions left as they are; then the account's
     * state read. A save of the character between that read and
     * this claim had to hold the session, so the read is current unless the session it saw was held or has moved since,
     * or the character's save sequence has; then the character is read again, under the claim now taken, which no other
     * world can write past.
     */
    private Held quickClaim(CharacterRow loaded, long hash, Seen s, boolean retake, boolean viaMap) {
        Claimed got = loginLine.autoCommit(c -> {
            try (PreparedStatement p = c.prepareStatement("WITH s AS (SELECT account_id, epoch, world, instance, via_map FROM game_sessions"
                    + " WHERE account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?)) AND realm = ? FOR UPDATE),"
                    + " k AS (SELECT s.*, (SELECT w.heartbeat > now() - make_interval(secs => ?) FROM worlds w"
                    + " WHERE w.number = s.world AND w.instance = s.instance AND w.up) AS fresh FROM s),"
                    + " v AS (SELECT k.account_id, k.epoch, k.world IS NULL AS free,"
                    + " CASE WHEN (k.world, k.instance) = (?, ?) THEN NOT ? ELSE coalesce(k.fresh, false) END AS held,"
                    + " NOT coalesce(k.fresh, true) AND (k.world, k.instance) <> (?, ?) AS stale, k.world, k.instance,"
                    + " EXISTS (SELECT 1 FROM worlds w WHERE w.number = ? AND w.instance = ? AND w.up) AS up, k.via_map FROM k),"
                    + " o AS (SELECT online_admits(v.account_id, ?, ?) AS admits FROM v WHERE NOT v.held AND NOT v.stale AND v.up),"
                    + " u AS (UPDATE game_sessions t SET epoch = v.epoch + 1, world = ?, instance = ?, claimed_at = now(), token_hash = NULL,"
                    + " via_map = ?"
                    + " FROM v, o"
                    + " WHERE t.account_id = v.account_id AND t.realm = ? AND o.admits RETURNING t.account_id, t.epoch),"
                    + " h AS (UPDATE characters ch SET holder = u.epoch FROM u"
                    + " WHERE ch.account_id = u.account_id AND ch.realm = ? RETURNING ch.save_seq)"
                    + " SELECT v.account_id, v.epoch, v.free, v.held, v.stale, v.world, v.instance, v.up, (SELECT epoch FROM u),"
                    + " (SELECT save_seq FROM h), coalesce((SELECT NOT admits FROM o), false), v.via_map FROM v")) {
                double expiry = node.deployment().expiry().toMillis() / 1000.0;
                int i = 1;
                p.setString(i++, loaded.username());
                p.setShort(i++, realmId);
                p.setDouble(i++, expiry);
                p.setInt(i++, node.number());
                p.setLong(i++, node.instance());
                p.setBoolean(i++, retake);
                p.setInt(i++, node.number());
                p.setLong(i++, node.instance());
                p.setInt(i++, node.number());
                p.setLong(i++, node.instance());
                p.setShort(i++, realmId);
                p.setDouble(i++, expiry);
                p.setInt(i++, node.number());
                p.setLong(i++, node.instance());
                p.setBoolean(i++, viaMap);
                p.setShort(i++, realmId);
                p.setShort(i, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    return new Claimed(rs.getLong(1), rs.getLong(2), rs.getBoolean(3), rs.getBoolean(4), rs.getBoolean(5), rs.getInt(6),
                            rs.getLong(7), rs.getBoolean(8), rs.getObject(9) == null ? -1 : rs.getLong(9),
                            rs.getObject(10) == null ? -1 : rs.getLong(10), rs.getBoolean(11), rs.getBoolean(12));
                }
            }
        });
        if (got == null) {
            return fullClaim(loaded, hash, retake, viaMap);
        }
        if (got.held()) {
            if (got.viaMap() && got.world() != node.number()) {
                throw new fastrsc.server.persist.HeldByMap(got.world());
            }
            return null;
        }
        if (got.stale()) {
            throw new StaleHolder(got.world(), got.instance());
        }
        if (!got.up()) {
            throw new Fenced(node.number());
        }
        if (got.full()) {
            throw full(loaded);
        }
        if (!got.free() && got.world() == node.number() && got.instance() == node.instance()) {
            tookBack(loaded, got.epochBefore());
        }
        boolean current = s.free() && got.free() && got.epochBefore() == s.epoch() && got.seq() == s.seq();
        if (current) {
            // The account read again: a change that held the session (a ban's kick) while the claim waited for it
            // committed after the claim's statement took its snapshot (docs/account-changes.md §4.4).
            CharacterRows.Account now = loginLine.autoCommit(c -> {
                try (PreparedStatement p = c.prepareStatement("SELECT " + CharacterRows.ACCOUNT_COLUMNS + " FROM " + CharacterRows.ACCOUNTS
                        + " WHERE a.id = ?")) {
                    p.setLong(1, got.account());
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        return CharacterRows.Account.read(c, rs, 1);
                    }
                }
            });
            return new Held(got.account(), hash, got.epoch(), stored(withAccount(loaded, now)), got.seq());
        }
        Read again = loginLine.autoCommit(c -> read(c, loaded.username()));
        return new Held(got.account(), hash, got.epoch(), stored(again.stored().row()), again.stored().seq());
    }

    /**
     * The claim as one transaction: the character's session row in this realm made if it is missing, locked, its holder's
     * liveness and this instance's tested, the next epoch taken and put on the character as its holder, and the character
     * read under the lock, or stored when this is its first login in this realm.
     */
    private Held fullClaim(CharacterRow loaded, long hash, boolean retake, boolean viaMap) {
        return loginLine.tx(c -> {
            long account;
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) = lower(?)")) {
                p.setString(1, loaded.username());
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        // A login read under a name a rename has since taken from the account.
                        throw new IllegalStateException("no account " + loaded.username());
                    }
                    account = rs.getLong(1);
                }
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm"
                    + " FROM characters WHERE account_id = ? AND realm = ? ON CONFLICT DO NOTHING")) {
                p.setLong(1, account);
                p.setShort(2, realmId);
                p.executeUpdate();
            }
            long epoch;
            Integer world = null;
            long instance = 0;
            boolean heldByMap;
            try (PreparedStatement p = c.prepareStatement("SELECT epoch, world, instance, via_map FROM game_sessions"
                    + " WHERE account_id = ? AND realm = ? FOR UPDATE")) {
                p.setLong(1, account);
                p.setShort(2, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        // Every account has its character in every realm whose store has booted (settleRealm).
                        throw new IllegalStateException("no character of " + loaded.username() + " in realm " + realm);
                    }
                    epoch = rs.getLong(1);
                    heldByMap = rs.getBoolean(4);
                    int w = rs.getInt(2);
                    if (!rs.wasNull()) {
                        world = w;
                        instance = rs.getLong(3);
                    }
                }
            }
            boolean ours = world != null && world == node.number() && instance == node.instance();
            if (ours ? !retake : world != null && alive(c, world, instance, true)) {
                if (heldByMap && world != node.number()) {
                    throw new fastrsc.server.persist.HeldByMap(world);
                }
                return null;
            }
            if (world != null && !ours && alive(c, world, instance, false)) {
                throw new StaleHolder(world, instance);
            }
            if (!alive(c, node.number(), node.instance(), false)) {
                throw new Fenced(node.number());
            }
            try (PreparedStatement p = c.prepareStatement("SELECT online_admits(?, ?, ?)")) {
                p.setLong(1, account);
                p.setShort(2, realmId);
                p.setDouble(3, node.deployment().expiry().toMillis() / 1000.0);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    if (!rs.getBoolean(1)) {
                        throw full(loaded);
                    }
                }
            }
            if (ours) {
                tookBack(loaded, epoch);
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE game_sessions SET epoch = ?, world = ?, instance = ?, claimed_at = now(),"
                    + " token_hash = NULL, via_map = ? WHERE account_id = ? AND realm = ?")) {
                p.setLong(1, epoch + 1);
                p.setInt(2, node.number());
                p.setLong(3, node.instance());
                p.setBoolean(4, viaMap);
                p.setLong(5, account);
                p.setShort(6, realmId);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE characters SET holder = ? WHERE account_id = ? AND realm = ?")) {
                p.setLong(1, epoch + 1);
                p.setLong(2, account);
                p.setShort(3, realmId);
                p.executeUpdate();
            }
            Read r = read(c, loaded.username());
            return new Held(account, hash, epoch + 1, stored(r.stored().row()), r.stored().seq());
        });
    }

    /**
     * A claim refused by the online limit: the account's user has as many of their other accounts' sessions in its realm
     * held by live world instances as their limit ({@code online_admits}, V31__online_limit_per_realm.sql), counted under
     * the user's advisory lock for the realm in the claim's own transaction after its session's row lock, so claims of
     * one user's accounts in a realm at once never pass it together. A deliberate deviation (design §2, D-online-limit).
     */
    private static fastrsc.server.persist.OnlineLimitReached full(CharacterRow loaded) {
        return new fastrsc.server.persist.OnlineLimitReached(loaded.username() + "'s user has their online limit's characters logged in");
    }

    /**
     * Whether the world instance is up; with {@code fresh}, also that its heartbeat is younger than the deployment's
     * expiry, which a session's holder must be.
     */
    private boolean alive(Connection c, int world, long instance, boolean fresh) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT up AND instance = ? AND (NOT ? OR heartbeat > now() - make_interval(secs => ?))"
                + " FROM worlds WHERE number = ?")) {
            p.setLong(1, instance);
            p.setBoolean(2, fresh);
            p.setDouble(3, node.deployment().expiry().toMillis() / 1000.0);
            p.setInt(4, world);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() && rs.getBoolean(1);
            }
        }
    }

    private SessionLost notHeld(long id) {
        return new SessionLost("world " + node.number() + " holds no session for character " + id);
    }

    private SessionLost lost(Held h) {
        return new SessionLost("world " + node.number() + " no longer holds the session of " + h.image.username() + " at epoch " + h.epoch);
    }

    private void drop(Held h) {
        if (held.remove(h.image.id(), h)) {
            epochs.remove(h.hash, h.epoch);
            epochMoved.accept(h.hash);
            // A character this world no longer holds is written by it no more: the rest of its cluster go on without it.
            for (long other : h.together) {
                Held o = held.get(other);
                if (o != null && o.together.contains(h.image.id())) {
                    Set<Long> left = new HashSet<>(o.together);
                    left.remove(h.image.id());
                    o.together = Set.copyOf(left);
                }
            }
            h.together = Set.of();
        }
    }

    @Override
    public CompletableFuture<Void> save(CharacterRow row) {
        return saveAll(List.of(new ToSave(row, false, false, 0, List.of(), 0))).saves().getFirst();
    }

    @Override
    public CompletableFuture<Void> saveAndRelease(CharacterRow row) {
        return saveAll(List.of(new ToSave(row, true, false, 0, List.of(), 0))).saves().getFirst();
    }

    /** Each lane's saves queued at once, so they commit together; a group's as a {@link Group} on the lowest lane among them. */
    @Override
    public Asked saveAll(List<ToSave> saves) {
        Map<Lane, List<Write>> byLane = new LinkedHashMap<>();
        Map<Integer, List<Write>> groups = new LinkedHashMap<>();
        List<CompletableFuture<Void>> out = new ArrayList<>(saves.size());
        List<CompletableFuture<Void>> durable = new ArrayList<>(saves.size());
        long flushed = audit.handed();
        for (ToSave s : saves) {
            CharacterRow row = s.row();
            Write w = new Write(s.release() ? "release" : s.periodic() ? "autosave" : "save", row.id(), was -> row, s.release());
            w.auditFlush = flushed;
            // A group's saves wait for the log's flush whatever asked for them: a lazy commit a crash of the database
            // lost would leave its members to be written again one at a time, each from its own image, so an item passed
            // between them could be held by both or neither (docs/item-integrity.md §3).
            // A save carrying staff edits waits for the log too: the edits and their marks are durable once it is answered.
            w.periodic = s.periodic() && !s.release() && s.group() == 0 && s.staffEdits().isEmpty();
            Held queuedBehind = held.get(row.id());
            w.after = queuedBehind == null ? null : queuedBehind.pending;
            w.hash = hash(row.username());
            w.handovers = s.handovers();
            w.joint = s.joint();
            w.staffEdits = s.staffEdits();
            w.hosted = s.hosted();
            if (s.group() == 0) {
                byLane.computeIfAbsent(lane(w.hash), k -> new ArrayList<>()).add(w);
            } else {
                groups.computeIfAbsent(s.group(), k -> new ArrayList<>()).add(w);
            }
            out.add(w.done);
            durable.add(w.durable);
        }
        // A call that throws queues nothing, so its caller may ask for each save again (docs/item-integrity.md §15.4):
        // a lane let go refuses here, before any of the pass is queued or a character's last commit moved.
        for (Lane l : lanes) {
            l.refuseIfClosed();
        }
        byLane.forEach(Lane::submit);
        groups.forEach((id, writes) -> {
            java.util.TreeSet<Integer> on = new java.util.TreeSet<>();
            for (Write w : writes) {
                on.add((int) Math.floorMod(w.hash, (long) lanes.length));
            }
            Group g = new Group(writes, null, null);
            for (Write w : writes) {
                Held h = held.get(w.id);
                if (h != null) {
                    // A character twice in the group (its save and its logout's in one pass) waits for an earlier group
                    // once: the second finds this group's own commit, which it must not wait for.
                    CompletableFuture<Void> earlier = h.pending;
                    if (earlier != null && earlier != g.committed && !earlier.isDone()) {
                        g.before.add(earlier);
                    }
                    h.pending = g.committed;
                }
            }
            List<Call<Void>> markers = new ArrayList<>();
            for (int i : on.tailSet(on.first(), false)) {
                markers.add(g.marker());
            }
            lanes[on.first()].submit(List.of(g));
            int k = 0;
            for (int i : on.tailSet(on.first(), false)) {
                lanes[i].submitNaming(List.of(markers.get(k++)), onLane(writes, i));
            }
        });
        return new Asked(out, durable);
    }

    /**
     * The hand-overs the saves carry, each a row in the transaction that writes its taker: stored exactly when the
     * taker's gain is, a deliberate deviation (design §2, D-handover-rows).
     */
    private void writeHandovers(Connection c, List<Change> changes, Outcome o) throws SQLException {
        PreparedStatement p = null;
        try {
            for (Change ch : changes) {
                if (o.lost.contains(ch.held.image.id())) {
                    continue;
                }
                // Those unanswered commits stored already, each once.
                long id = ch.held.image.id();
                List<fastrsc.server.persist.Handover> known = o.landed.containsKey(id) ? o.landed.get(id) : ch.held.unsureIfNot;
                List<fastrsc.server.persist.Handover> stored = new ArrayList<>(known);
                List<fastrsc.server.persist.Handover> written = new ArrayList<>();
                o.tried.put(id, new Tried(o.reread.containsKey(id) ? o.reread.get(id).seq() : ch.held.seq, known, written));
                for (Write w : ch.writes) {
                    for (fastrsc.server.persist.Handover h : w.handovers) {
                        if (stored.remove(h)) {
                            continue;
                        }
                        written.add(h);
                        if (p == null) {
                            p = c.prepareStatement("INSERT INTO handovers (realm, world, save_pass, pairing, giver, taker, item_id, noted,"
                                    + " amount, cause, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)");
                        }
                        p.setShort(1, realmId);
                        p.setInt(2, node.number());
                        p.setLong(3, h.pass());
                        p.setLong(4, h.pair());
                        p.setLong(5, h.giver());
                        p.setLong(6, h.taker());
                        p.setInt(7, h.item());
                        p.setBoolean(8, h.noted());
                        p.setLong(9, h.amount());
                        p.setString(10, h.cause());
                        p.setTimestamp(11, new java.sql.Timestamp(h.timeMs()));
                        p.addBatch();
                    }
                }
            }
            if (p != null) {
                p.executeBatch();
            }
        } finally {
            if (p != null) {
                p.close();
            }
        }
    }

    /**
     * The staff edits the written characters' saves carry, each marked made with its staff row while it is still pending at
     * the attempt this world was posted, in the transaction that writes the character as the edit left it; a character
     * whose session was lost writes none (docs/staff-edits.md §4).
     */
    private void writeStaffEdits(Connection c, List<Change> changes, Outcome o) throws SQLException {
        for (Change ch : changes) {
            if (o.lost.contains(ch.held.image.id())) {
                continue;
            }
            Set<String> seen = new HashSet<>();
            for (Write w : ch.writes) {
                for (fastrsc.server.persist.StaffEditDone d : w.staffEdits) {
                    if (seen.add(d.requestId())) {
                        var _ = StaffEditRows.made(c, node.number(), d.requestId(), d.before(), d.after(), d.line());
                    }
                }
            }
        }
    }

    /**
     * What of hosted bots' memory the written characters' saves carry, in the transaction that writes them: each store as
     * the latest save that changed it has it (docs/hosted-engine.md §10). A character whose session was lost writes none.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    private void writeHostedMemory(Connection c, List<Change> changes, Outcome o) throws SQLException {
        for (Change ch : changes) {
            if (o.lost.contains(ch.held.image.id())) {
                continue;
            }
            fastrsc.server.persist.HostedMemory.Saved last = null;
            for (Write w : ch.writes) {
                if (w.hosted == null) {
                    continue;
                }
                last = last == null ? w.hosted : new fastrsc.server.persist.HostedMemory.Saved(w.hosted.userId(), w.hosted.world(),
                        w.hosted.bot() != null ? w.hosted.bot() : last.bot(),
                        w.hosted.worldMemory() != null ? w.hosted.worldMemory() : last.worldMemory(),
                        w.hosted.user() != null ? w.hosted.user() : last.user());
            }
            if (last != null) {
                HostedMemoryRows.write(c, ch.held.image.id(), last);
            }
        }
    }

    @Override
    public CompletableFuture<fastrsc.server.persist.HostedMemory.Loaded> hostedMemory(long id, int world) {
        return login("hosted memory", () -> loginLine.autoCommit(c -> HostedMemoryRows.read(c, id, world)));
    }

    @Override
    public CompletableFuture<fastrsc.server.persist.HostedMemory.Loaded> hostedMemoryRows(long userId, long characterId, String character,
            int world) {
        return on("hosted memory", hash(characterId != 0 ? character : "u" + userId),
                () -> db.tx(c -> HostedMemoryRows.rows(c, userId, characterId, world)));
    }

    @Override
    public CompletableFuture<Boolean> hostedMemoryReplace(long userId, long characterId, String character, int world,
            fastrsc.server.persist.HostedMemory.Loaded was, fastrsc.server.persist.HostedMemory.Kept kept,
            fastrsc.server.persist.HostedMemory.User user) {
        // On the character's lane, so it lands in order with the character's saves.
        return on("hosted memory", hash(characterId != 0 ? character : "u" + userId),
                () -> db.tx(c -> HostedMemoryRows.replace(c, userId, characterId, world, was, kept, user)));
    }

    @Override
    public CompletableFuture<Void> staffEditNotMade(String requestId, int attempt, String line) {
        return on("staff edit", requestId.hashCode(), () -> db.tx(c -> StaffEditRows.notMade(c, requestId, attempt, line))).thenApply(x -> null);
    }

    @Override
    public CompletableFuture<Void> staffRefused(String request, String line) {
        return CompletableFuture.runAsync(() -> db.tx(c -> StaffAuctionRows.refused(c, request, line)), market);
    }

    /** The characters of {@code writes} on lane {@code lane}. */
    private List<Long> onLane(List<Write> writes, int lane) {
        List<Long> out = new ArrayList<>();
        for (Write w : writes) {
            if (Math.floorMod(w.hash, (long) lanes.length) == lane) {
                out.add(w.id);
            }
        }
        return out;
    }

    /**
     * One of a held character's writes alone, of the fields {@code alone} names, on its lane; refused at once when this
     * world holds no session for it. One still queued of the same kind takes it on ({@link Lane#push}).
     */
    private CompletableFuture<Void> write(String kind, String alone, long id,
            java.util.function.UnaryOperator<CharacterRow> change) {
        Held known = held.get(id);
        if (known == null) {
            return CompletableFuture.failedFuture(notHeld(id));
        }
        Write w = new Write(kind, id, change, false);
        w.alone = alone;
        w.after = known.pending;
        lane(known.hash).submit(List.of(w));
        return w.done;
    }

    /** A character's writes in one transaction: what they make of its image, and whether it is released. */
    private static final class Change {
        final Held held;
        final List<Write> writes = new ArrayList<>();
        CharacterRow next;
        boolean release;

        Change(Held held) {
            this.held = held;
            this.next = held.image;
        }
    }

    /** What a character's writes make of {@code image}, in the order they were made. */
    private static CharacterRow folded(Change ch, CharacterRow image) {
        CharacterRow next = image;
        for (Write w : ch.writes) {
            CharacterRow was = next;
            next = w.change.apply(was);
            if (next.presets() == null) {
                // A world without bank presets leaves the stored ones as they are.
                next = withPresets(next, was.presets());
            }
            if (next.expCaps() == null) {
                next = withExpCaps(next, was.expCaps());
            }
        }
        return next;
    }

    /**
     * A run of writes, on a lane: each character's in the order they were made, folded into what it becomes, then
     * all of them, and an auction house operation's rows, committed together ({@link #commit}).
     */
    private void write(Lane lane, List<Write> run, AuctionStore.Op op, CompletableFuture<AuctionStore.Answer> answer,
            CompletableFuture<Void> group) {
        long at = System.nanoTime();
        if (apart(run, op, answer, group != null, at)) {
            return;
        }
        Map<Long, Change> byId = new LinkedHashMap<>();
        for (Write w : run) {
            if (w.done.isDone()) {
                continue;
            }
            w.started(run.size(), at);
            Change ch = byId.get(w.id);
            if (ch == null) {
                Held h = held.get(w.id);
                if (h == null) {
                    w.fail(notHeld(w.id), true);
                    continue;
                }
                // A write alone queued behind a group of the character's on another lane waits for that group's commit; a
                // group's own writes wait as their group does (Group#before).
                if (group == null && w.after != null) {
                    w.after.join();
                }
                ch = new Change(h);
                byId.put(w.id, ch);
            } else if (ch.release) {
                w.fail(notHeld(w.id), true);
                continue;
            }
            ch.release |= w.release;
            ch.writes.add(w);
        }
        for (Change ch : byId.values()) {
            ch.next = folded(ch, ch.held.image);
        }
        if (op != null && !byId.containsKey(run.getFirst().id)) {
            // The player's write was refused before the transaction: the session is not this world's. The others' are not
            // written without it.
            for (Write w : run) {
                if (!w.done.isDone()) {
                    w.fail(notHeld(run.getFirst().id), false);
                }
            }
            answer.completeExceptionally(notHeld(run.getFirst().id));
            return;
        }
        if (!byId.isEmpty()) {
            commit(lane, new ArrayList<>(byId.values()), op, answer, group != null);
        }
    }

    /**
     * A cluster that met the database out of reach may have landed or not: none of its characters is written without the
     * rest of it until a transaction holding all of them commits, nor is any character written in a cluster with one of
     * them (docs/item-integrity.md §14.4). A write that would is failed here, before the transaction, as out of reach,
     * which the world asks again: a write alone, or every write of the cluster it is written with. Whether the whole run
     * was failed so: an auction house operation, whose writes are one cluster, with its answer.
     */
    @CheckResult
    private boolean apart(List<Write> run, AuctionStore.Op op, CompletableFuture<AuctionStore.Answer> answer, boolean grouped, long at) {
        boolean marked = false;
        for (Write w : run) {
            Held h = held.get(w.id);
            marked |= h != null && !h.together.isEmpty();
        }
        if (!marked) {
            return false;
        }
        // Written here: every character of the run but those refused, until no more is refused, since a refused one may
        // be another's mark.
        Set<Long> here = new HashSet<>();
        for (Write w : run) {
            here.add(w.id);
        }
        Set<Long> refused = new HashSet<>();
        for (boolean more = true; more;) {
            more = false;
            for (Write w : run) {
                Held h = held.get(w.id);
                if (h == null || h.together.isEmpty() || refused.contains(w.id) || grouped && here.containsAll(h.together)) {
                    continue;
                }
                for (Write x : run) {
                    if (x.id == w.id || grouped && w.joint != 0 && x.joint == w.joint) {
                        refused.add(x.id);
                        here.remove(x.id);
                    }
                }
                more = true;
            }
        }
        if (refused.isEmpty()) {
            return false;
        }
        boolean all = op != null;
        for (Write w : run) {
            if ((all || refused.contains(w.id)) && !w.done.isDone()) {
                w.started(run.size(), at);
                w.fail(new SQLException("character " + w.id + " is written only with the rest of its cluster, whose transaction met"
                        + " the database out of reach", "08000"), false);
            }
        }
        if (op != null) {
            answer.completeExceptionally(new SQLException("an auction house operation's cluster is written only with the rest of"
                    + " a cluster whose transaction met the database out of reach", "08000"));
            return true;
        }
        return here.isEmpty();
    }

    /**
     * A character's write in a transaction: the save sequence it wrote against, the hand-overs known stored then, and
     * those it wrote.
     */
    private record Tried(long against, List<fastrsc.server.persist.Handover> known, List<fastrsc.server.persist.Handover> written) {}

    /**
     * What a transaction of saves found: the characters whose session was lost, those read again, as stored, the
     * hand-overs unanswered commits stored before it, as the sequence read again tells, and what each character's write
     * was.
     */
    private static final class Outcome {
        final Map<Long, List<fastrsc.server.persist.Handover>> landed = new HashMap<>();
        final Map<Long, Tried> tried = new HashMap<>();
        final Set<Long> lost = new HashSet<>();
        /** The final saves an earlier commit of their own made, landed with its answer lost, the session kept. */
        final Set<Long> releasedBefore = new HashSet<>();
        final Map<Long, CharacterRows.Stored> reread = new HashMap<>();
        final Map<Long, CharacterRow> rereadNext = new HashMap<>();
        /** What the auction house operation wrote. */
        AuctionStore.Answer answer;
        /** Bus messages to post once the transaction has committed, for a bus outside the database. */
        final List<Message> after = new ArrayList<>();
    }

    /**
     * The characters' writes in one transaction: every character's row in one batch, each written only where its holder
     * is the epoch this world claimed and its save sequence the image's, a final save's with its holder cleared, then the
     * dependent rows of those written, the hand-overs and the auction house's rows. A character whose holder moved has
     * lost its session: left out, the others committed. A character whose save sequence moved (a commit whose outcome the
     * store did not know, a lazy commit lost in a crash of the database) is read again under its row lock and written
     * against what is stored, in the same transaction (docs/schema.md §2.3); so is a final save that an earlier commit of
     * its own made, landed with its answer lost ({@link #finalCommitLanded}). Once it commits, the final saves' sessions
     * are released ({@link #releaseSessions}). While the database is out of reach nothing is written and every write
     * fails as such, to be asked again together. Any other failure has the transaction written again one character at a
     * time, so it fails only what it is about: a group's save that cannot be written does not keep the others' from being
     * ({@code docs/item-integrity.md}).
     */
    private void commit(Lane lane, List<Change> changes, AuctionStore.Op op, CompletableFuture<AuctionStore.Answer> answer,
            boolean grouped) {
        Database.Own line = lane.line;
        // The audit log's lines of what the saves cover reach the operating system before the commit is sent
        // (CharacterStore.AuditBarrier).
        long flushed = 0;
        for (Change ch : changes) {
            for (Write w : ch.writes) {
                flushed = Math.max(flushed, w.auditFlush);
            }
        }
        audit.awaitWritten(flushed);
        StoreEvents.Batch event = new StoreEvents.Batch();
        event.begin();
        boolean lazy = lazyAutosaves && op == null
                && changes.stream().allMatch(ch -> ch.writes.stream().allMatch(w -> w.periodic));
        Outcome outcome;
        Outcome[] attempt = new Outcome[1];
        try {
            Set<String> named = new HashSet<>();
            for (Change ch : changes) {
                named.addAll(CharacterRows.Batch.keysOf(ch.next));
            }
            keys.add(named);
            outcome = line.tx(c -> {
                Outcome o = new Outcome();
                attempt[0] = o;
                if (!lazy) {
                    try (Statement s = c.createStatement()) {
                        s.execute("SET LOCAL synchronous_commit = on");
                    }
                }
                for (Change ch : changes) {
                    if (finalCommitLanded(c, ch)) {
                        o.releasedBefore.add(ch.held.image.id());
                    }
                }
                CharacterRows.Batch rows = new CharacterRows.Batch(keys);
                for (Change ch : changes) {
                    long id = ch.held.image.id();
                    if (!o.lost.contains(id) && !o.releasedBefore.contains(id)) {
                        rows.add(ch.held.account, ch.held.epoch, ch.held.seq, ch.release, ch.held.image, ch.next);
                    }
                }
                Set<Long> missed = new HashSet<>(rows.flushCharacters(c));
                missed.addAll(o.releasedBefore);
                if (!missed.isEmpty()) {
                    reread(c, changes, missed, o);
                }
                Set<Long> skip = new HashSet<>(o.lost);
                skip.addAll(missed);
                rows.flushDependents(c, skip);
                writeHandovers(c, changes, o);
                writeStaffEdits(c, changes, o);
                writeHostedMemory(c, changes, o);
                if (op != null) {
                    // The operation's player's session lost: nothing of the group is written, so its answer, the loss,
                    // is that of a transaction that wrote nothing.
                    if (o.lost.contains(changes.getFirst().held.image.id())) {
                        throw lost(changes.getFirst().held);
                    }
                    o.answer = auctions.apply(c, op, changes.getFirst().held.image.id(), o.after);
                }
                return o;
            });
        } catch (RuntimeException e) {
            // An auction house operation and its group commit together or not at all: never split.
            if (op == null && changes.size() > 1 && !Outage.outOfReach(e)) {
                for (Change ch : changes) {
                    commit(lane, List.of(ch), null, null, false);
                }
                return;
            }
            boolean unsure = Outage.outOfReach(e);
            if (unsure && grouped) {
                // Each cluster's characters are written afterwards only together, each joining the others' marks.
                Map<Long, Set<Long>> clusters = new HashMap<>();
                for (Change ch : changes) {
                    long joint = ch.writes.getFirst().joint;
                    if (joint != 0) {
                        clusters.computeIfAbsent(joint, k -> new HashSet<>()).add(ch.held.image.id());
                    }
                }
                for (Change ch : changes) {
                    Set<Long> cluster = clusters.get(ch.writes.getFirst().joint);
                    if (cluster != null && cluster.size() > 1) {
                        Set<Long> with = new HashSet<>(ch.held.together);
                        with.addAll(cluster);
                        with.remove(ch.held.image.id());
                        ch.held.together = Set.copyOf(with);
                    }
                }
            }
            for (Change ch : changes) {
                // A write that ran may have landed: what it would leave. One that never ran leaves what was known.
                Tried t = attempt[0] == null ? null : attempt[0].tried.get(ch.held.image.id());
                if (unsure && t != null) {
                    List<fastrsc.server.persist.Handover> ifLanded = new ArrayList<>(t.known());
                    ifLanded.addAll(t.written());
                    ch.held.unsureSeq = t.against() + 1;
                    if (ch.release) {
                        Set<Long> releases = new HashSet<>(ch.held.unsureReleases);
                        releases.add(ch.held.unsureSeq);
                        ch.held.unsureReleases = Set.copyOf(releases);
                    }
                    ch.held.unsureIfLanded = ifLanded;
                    ch.held.unsureIfNot = t.known();
                }
                ch.writes.forEach(w -> w.fail(e, false));
            }
            if (op != null && e instanceof SessionLost) {
                drop(changes.getFirst().held);
            }
            if (answer != null) {
                answer.completeExceptionally(e);
            }
            return;
        }
        int writes = 0;
        for (Change ch : changes) {
            writes += ch.writes.size();
        }
        event.writes = writes;
        event.characters = changes.size();
        event.lost = outcome.lost.size();
        event.commit();
        List<Write> committed = new ArrayList<>();
        List<Change> released = new ArrayList<>();
        for (Change ch : changes) {
            long id = ch.held.image.id();
            if (outcome.lost.contains(id)) {
                drop(ch.held);
                SessionLost e = lost(ch.held);
                ch.writes.forEach(w -> w.fail(e, true));
                continue;
            }
            ch.held.unsureSeq = -1;
            ch.held.unsureReleases = Set.of();
            ch.held.unsureIfLanded = List.of();
            ch.held.unsureIfNot = List.of();
            ch.held.together = Set.of();
            if (ch.release) {
                released.add(ch);
                continue;
            } else if (outcome.reread.containsKey(id)) {
                ch.held.image = stored(outcome.rereadNext.get(id));
                ch.held.seq = outcome.reread.get(id).seq() + 1;
            } else {
                ch.held.image = stored(ch.next);
                ch.held.seq++;
            }
            committed.addAll(ch.writes);
        }
        // On the connection the commit ran on, before the release's transaction may open another.
        if (lazy) {
            if (!committed.isEmpty()) {
                lane.committedLazily(committed);
            }
        } else if (outcome.lost.size() < changes.size()) {
            lane.committedDurably();
        }
        // Let go before the release, so that one which fails leaves a doubtful account the beat's settling finds held by no
        // character here, and releases.
        for (Change ch : released) {
            drop(ch.held);
        }
        if (!released.isEmpty()) {
            releaseSessions(line, released);
        }
        for (Write w : committed) {
            w.succeed(!lazy);
        }
        for (Change ch : released) {
            ch.writes.forEach(w -> w.succeed(true));
        }
        if (answer != null) {
            outcome.after.forEach(node.endpoint()::post);
            answer.complete(outcome.answer);
        }
    }

    /**
     * The sessions of final saves whose commit has been answered, released in a transaction of their own that waits for
     * the log: each where it is still this world's at the epoch it claimed. The final save's transaction cleared the
     * character's holder and kept the session, so until this world has its answer no other world's claim takes the
     * session, and no other world plays the character while this world may still change it: a final save whose answer
     * was lost is asked again and written first (docs/backbone.md, Sessions). A release that fails leaves its account
     * doubtful, its session released at the next beat that reaches the database ({@link #settle}); its save has
     * committed all the same.
     */
    private void releaseSessions(Database.Own line, List<Change> released) {
        try {
            line.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.execute("SET LOCAL synchronous_commit = on");
                }
                try (PreparedStatement p = c.prepareStatement("UPDATE game_sessions SET world = NULL, instance = NULL"
                        + " WHERE account_id = ? AND realm = ? AND epoch = ? AND world = ? AND instance = ?")) {
                    for (Change ch : released) {
                        p.setLong(1, ch.held.account);
                        p.setShort(2, realmId);
                        p.setLong(3, ch.held.epoch);
                        p.setInt(4, node.number());
                        p.setLong(5, node.instance());
                        p.addBatch();
                    }
                    p.executeBatch();
                }
                for (Change ch : released) {
                    if (ch.held.token != null) {
                        SessionTokenRows.loggedOut(c, ch.held.token);
                    }
                }
                return null;
            });
        } catch (RuntimeException | Error e) {
            for (Change ch : released) {
                doubtful.add(ch.held.image.username());
            }
            node.logLine("could not release the sessions of " + released.size() + " final saves, released at the next beat that"
                    + " reaches the database: " + e);
        }
    }

    /**
     * Whether {@code ch}, a final save, finds an earlier commit of its own landed with its answer lost: the session still
     * this world's at the epoch it claimed, and the character as that commit left it, its holder cleared and its save
     * sequence one that an unanswered final commit since the last answered one would have left, which only a write of
     * this world's moves it to. Both rows locked, the session's first, the claims' order. A session reaped or claimed
     * since is not this world's: the save is then a session lost, and writes nothing.
     */
    private boolean finalCommitLanded(Connection c, Change ch) throws SQLException {
        if (!ch.release || ch.held.unsureReleases.isEmpty()) {
            return false;
        }
        try (PreparedStatement p = c.prepareStatement("SELECT epoch = ? AND world = ? AND instance = ? FROM game_sessions"
                + " WHERE account_id = ? AND realm = ? FOR UPDATE")) {
            p.setLong(1, ch.held.epoch);
            p.setInt(2, node.number());
            p.setLong(3, node.instance());
            p.setLong(4, ch.held.account);
            p.setShort(5, realmId);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next() || !rs.getBoolean(1)) {
                    return false;
                }
            }
        }
        try (PreparedStatement p = c.prepareStatement("SELECT holder, save_seq FROM characters WHERE id = ? FOR UPDATE")) {
            p.setLong(1, ch.held.image.id());
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() && rs.getLong(1) == 0 && ch.held.unsureReleases.contains(rs.getLong(2));
            }
        }
    }

    /**
     * The characters whose row the batch did not write: under their row locks, a holder that moved is a session lost,
     * and a save sequence that moved an image to read again, written against what is stored.
     */
    private void reread(Connection c, List<Change> changes, Set<Long> missed, Outcome o) throws SQLException {
        Map<Long, long[]> found = new HashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, holder, save_seq FROM characters WHERE id = ANY (?) FOR UPDATE")) {
            p.setArray(1, c.createArrayOf("bigint", missed.toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    found.put(rs.getLong(1), new long[] {rs.getLong(2), rs.getLong(3)});
                }
            }
        }
        CharacterRows.Batch again = new CharacterRows.Batch(keys);
        for (Change ch : changes) {
            long id = ch.held.image.id();
            if (!missed.contains(id)) {
                continue;
            }
            long[] f = found.get(id);
            // A final save whose release an earlier commit of its own made finds the holder that commit cleared.
            long holder = o.releasedBefore.contains(id) ? 0 : ch.held.epoch;
            if (f == null || f[0] != holder) {
                o.lost.add(id);
                continue;
            }
            Read r = readById(c, id);
            if (r == null || r.stored() == null || r.stored().row().id() != id) {
                o.lost.add(id);
                continue;
            }
            CharacterRows.Stored stored = new CharacterRows.Stored(stored(r.stored().row()), r.stored().seq());
            if (ch.held.unsureSeq >= 0) {
                o.landed.put(id, stored.seq() == ch.held.unsureSeq ? ch.held.unsureIfLanded : ch.held.unsureIfNot);
            }
            CharacterRow next = folded(ch, stored.row());
            o.reread.put(id, stored);
            o.rereadNext.put(id, next);
            again.add(ch.held.account, holder, stored.seq(), ch.release, stored.row(), next);
        }
        if (again.any()) {
            if (!again.flushCharacters(c).isEmpty()) {
                throw new SQLException("a character read again under its row lock was not written");
            }
            again.flushDependents(c, o.lost);
        }
    }

    @Override
    public CompletableFuture<Void> release(long id) {
        Held known = held.get(id);
        if (known == null) {
            return CompletableFuture.completedFuture(null);
        }
        return login("release", () -> {
            Held h = held.get(id);
            if (h == null) {
                return null;
            }
            try {
                loginLine.tx(c -> {
                    try (PreparedStatement p = c.prepareStatement("WITH f AS (UPDATE game_sessions SET world = NULL, instance = NULL"
                            + " WHERE account_id = ? AND realm = ? AND epoch = ? AND world = ? AND instance = ? RETURNING account_id)"
                            + " UPDATE characters SET holder = 0 WHERE id = ? AND holder = ? AND EXISTS (SELECT 1 FROM f)")) {
                        p.setLong(1, h.account);
                        p.setShort(2, realmId);
                        p.setLong(3, h.epoch);
                        p.setInt(4, node.number());
                        p.setLong(5, node.instance());
                        p.setLong(6, h.image.id());
                        p.setLong(7, h.epoch);
                        p.executeUpdate();
                    }
                    if (h.token != null) {
                        SessionTokenRows.loggedOut(c, h.token);
                    }
                    return null;
                });
            } catch (RuntimeException | Error e) {
                // Its commit may have landed with the answer lost: the session is released once the database answers.
                doubtful.add(h.image.username());
                throw e;
            } finally {
                // The world let the claim go: a release that failed leaves the session this instance's, which the next
                // claim here takes back, or the next beat that reaches the database releases.
                drop(h);
            }
            return null;
        });
    }

    @Override
    public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
        return write("max", "max " + skill, id, r -> {
            int[] m = r.maxLevel().clone();
            if (skill >= 0 && skill < m.length) {
                m[skill] = max;
            }
            return withMax(r, m);
        });
    }

    /** Upstream's {@code login_date} and {@code login_ip} are the character's {@code last_login_ws} and {@code last_ip}. */
    @Override
    public CompletableFuture<Void> stampLogin(long id, long loginDateSec, String ip) {
        return write("stamp", "stamp", id, r -> withLogin(r, loginDateSec, ip));
    }

    @Override
    public CompletableFuture<Void> saveCache(long id, Map<String, Object> cache) {
        Map<String, Object> next = new TreeMap<>(cache);
        return write("cache", "cache", id, r -> withCache(r, next));
    }

    // ---- the image: a row as the next save compares with it ----

    /** {@code row} as a later read returns it: the image the next save is compared with. */
    private static CharacterRow stored(CharacterRow row) {
        Map<String, Object> cache = new TreeMap<>();
        for (Map.Entry<String, Object> e : row.cache().entrySet()) {
            Object v = e.getValue();
            cache.put(e.getKey(), CharacterRows.type(v) == 1 ? String.valueOf(v) : v);
        }
        return new CharacterRow(row.id(), row.username(), row.password(), row.groupId(), row.x(), row.y(), row.createdAt(),
                row.lastLogin(), row.lastIp(), row.fatigue(), row.combatStyle(), row.questPoints(), row.level().clone(),
                row.maxLevel().clone(), row.xp().clone(), List.copyOf(row.inventory()), List.copyOf(row.equipment()),
                List.copyOf(row.bank()), cache, new LinkedHashMap<>(row.quests()), new LinkedHashMap<>(row.kills()), row.appearance(),
                row.counts(), row.settings(), row.ironMan(), List.copyOf(row.friends()), List.copyOf(row.ignores()),
                row.presets() == null ? null : List.copyOf(row.presets()), row.expCaps() == null ? null : row.expCaps().clone(),
                row.accountVersion(), row.accountBanned(), row.userFlags(), row.recoveryChangeSet(), row.socials());
    }

    /** {@code r} with the account's state {@code a}: its rank, ban, version and its user's flags. */
    private static CharacterRow withAccount(CharacterRow r, CharacterRows.Account a) {
        return new CharacterRow(r.id(), r.username(), r.password(), a.rank(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), r.expCaps(), a.version(), a.banned(), a.flags(), r.recoveryChangeSet(), r.socials());
    }

    private static CharacterRow withLogin(CharacterRow r, long lastLogin, String lastIp) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), lastLogin, lastIp,
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    private static CharacterRow withPresets(CharacterRow r, List<CharacterRow.Preset> presets) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                presets, r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    private static CharacterRow withExpCaps(CharacterRow r, long[] expCaps) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets(), expCaps, r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    private static CharacterRow withCache(CharacterRow r, Map<String, Object> next) {
        Map<String, Object> cache = new TreeMap<>();
        for (Map.Entry<String, Object> e : next.entrySet()) {
            Object v = e.getValue();
            cache.put(e.getKey(), CharacterRows.type(v) == 1 ? String.valueOf(v) : v);
        }
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(),
                r.equipment(), r.bank(), cache, r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(),
                r.friends(), r.ignores(), r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    private static CharacterRow withMax(CharacterRow r, int[] max) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), max, r.xp(), r.inventory(), r.equipment(),
                r.bank(), r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(),
                r.ignores(), r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }

    /**
     * Everything of {@code row} as a new character of the account in the realm, in {@code c}'s transaction, and its id;
     * the account's friend and ignore entries too when {@code socials}, else they stay as the account has them.
     */
    public static long insertCharacter(Connection c, long account, short realm, CharacterRow row, boolean socials,
            CacheKeys keys) throws SQLException {
        long id = CharacterRows.insert(c, account, realm, row, 0, keys);
        if (socials) {
            CharacterRows.Batch b = new CharacterRows.Batch(keys);
            b.socials(id, account, List.of(), row.friends(), List.of(), row.ignores());
            b.flushDependents(c, Set.of());
        }
        return id;
    }

    /**
     * One character's save in {@code c}'s transaction as a lane's transaction makes it, for a bench of the store's
     * writes: its row where its holder and save sequence are {@code holder} and {@code seq}, then what differs from
     * {@code before}; false when its row was not written.
     */
    @CheckResult
    public static boolean saveOne(Connection c, long account, long holder, long seq, CharacterRow before, CharacterRow next, CacheKeys keys)
            throws SQLException {
        keys.add(CharacterRows.Batch.keysOf(next));
        CharacterRows.Batch b = new CharacterRows.Batch(keys);
        b.add(account, holder, seq, false, before, next);
        Set<Long> missed = b.flushCharacters(c);
        b.flushDependents(c, missed);
        return missed.isEmpty();
    }

    // ---- the auction house: the realm's, shared by its worlds (docs/auction-house.md) ----

    @Override
    public CompletableFuture<Tables> loadAuctions() {
        return CompletableFuture.supplyAsync(() -> db.idempotent(c -> {
            List<Auction> auctions = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT id, item_id, amount, amount_left, price, seller, seller_name, buyers,"
                    + " sold_out, cancelled, time_ws, version FROM auctions WHERE realm = ? ORDER BY id")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        auctions.add(AuctionOps.auction(rs));
                    }
                }
            }
            List<Claim> claims = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT id, character_id, item_id, amount, time_ws, claim_ws, claimed, explanation,"
                    + " version FROM auction_claims WHERE realm = ? ORDER BY id")) {
                p.setShort(1, realmId);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        claims.add(AuctionOps.claim(rs));
                    }
                }
            }
            return new Tables(auctions, claims);
        }), market);
    }

    /**
     * The operation with its rows as one {@link Group}, as a joint save is one (D-joint-saves): on the lowest of their
     * characters' lanes once each other lane has reached its marker, after each character's earlier writes, so the player
     * and the players its saves go with are written as the operation leaves them or not at all. With no rows, a
     * transaction of its own.
     */
    @Override
    public AuctionStore.Submitted auction(AuctionStore.Op op, List<ToSave> rows) {
        CompletableFuture<AuctionStore.Answer> answer = new CompletableFuture<>();
        if (rows.isEmpty()) {
            market.execute(() -> {
                try {
                    List<Message> after = new ArrayList<>();
                    AuctionStore.Answer a = db.tx(c -> {
                        try (Statement st = c.createStatement()) {
                            st.execute("SET LOCAL synchronous_commit = on");
                        }
                        after.clear();
                        return auctions.apply(c, op, -1, after);
                    });
                    after.forEach(node.endpoint()::post);
                    answer.complete(a);
                } catch (Throwable t) {
                    answer.completeExceptionally(t);
                }
            });
            return new AuctionStore.Submitted(answer, List.of());
        }
        long actor = rows.getFirst().row().id();
        if (held.get(actor) == null) {
            answer.completeExceptionally(notHeld(actor));
            List<CompletableFuture<Void>> none = new ArrayList<>();
            for (ToSave t : rows) {
                none.add(CompletableFuture.failedFuture(notHeld(actor)));
            }
            return new AuctionStore.Submitted(answer, none);
        }
        List<Write> writes = new ArrayList<>();
        java.util.TreeSet<Integer> on = new java.util.TreeSet<>();
        long flushed = audit.handed();
        for (ToSave t : rows) {
            CharacterRow row = t.row();
            Write w = new Write("auction", row.id(), was -> row, false);
            w.auditFlush = flushed;
            w.hash = hash(row.username());
            w.handovers = t.handovers();
            w.joint = t.joint();
            w.staffEdits = t.staffEdits();
            w.hosted = t.hosted();
            writes.add(w);
            on.add((int) Math.floorMod(w.hash, (long) lanes.length));
        }
        Group g = new Group(writes, op, answer);
        for (Write w : writes) {
            Held h = held.get(w.id);
            if (h != null) {
                CompletableFuture<Void> earlier = h.pending;
                if (earlier != null && earlier != g.committed && !earlier.isDone()) {
                    g.before.add(earlier);
                }
                h.pending = g.committed;
            }
        }
        List<Call<Void>> markers = new ArrayList<>();
        for (int i : on.tailSet(on.first(), false)) {
            markers.add(g.marker());
        }
        lanes[on.first()].submit(List.of(g));
        int k = 0;
        for (int i : on.tailSet(on.first(), false)) {
            lanes[i].submitNaming(List.of(markers.get(k++)), onLane(writes, i));
        }
        List<CompletableFuture<Void>> written = new ArrayList<>();
        for (Write w : writes) {
            written.add(w.done);
        }
        return new AuctionStore.Submitted(answer, written);
    }

    /**
     * Whether the operation landed: its mark, read under the character's row lock, so a commit still finishing is waited
     * for. On the character's lane, after its writes asked for before.
     */
    @Override
    public CompletableFuture<Boolean> auctionLanded(long characterId, long key) {
        Held known = held.get(characterId);
        if (known == null) {
            return CompletableFuture.failedFuture(notHeld(characterId));
        }
        Call<Boolean> call = new Call<>("auction landed", () -> db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM characters WHERE id = ? FOR UPDATE")) {
                p.setLong(1, characterId);
                p.executeQuery().close();
            }
            try (PreparedStatement p = c.prepareStatement("SELECT instance, op_key FROM auction_marks WHERE character_id = ?")) {
                p.setLong(1, characterId);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() && rs.getLong(1) == node.instance() && rs.getLong(2) == key;
                }
            }
        }));
        lane(known.hash).submit(List.of(call));
        return call.done;
    }

    /** How many tasks each character lane holds queued. */
    public List<Integer> laneDepths() {
        List<Integer> out = new ArrayList<>();
        for (Lane lane : lanes) {
            out.add(lane.depth());
        }
        return out;
    }

    /** Lets the lanes go once every call already asked for has run: the auction house writes behind. */
    @Override
    public void close() {
        stopped.countDown();
        stopSettling.run();
        for (Lane lane : lanes) {
            lane.close();
        }
        loginLane.close();
        accountLane.close();
        loginLine.close();
        synchronized (logLine) {
            logLine.close();
        }
        synchronized (historyLine) {
            historyLine.close();
        }
        market.close();
    }
}
