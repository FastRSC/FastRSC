package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.postgresql.PGConnection;

/**
 * The website's side of the staff edits' doorbell ({@code fastrsc_staff_edits}, V28__staff_edits.sql): an edit's outcome
 * wakes whoever waits for it; a session that moved while an edit of its account is open has that account's edits picked
 * again at once; and at its start and every {@link #SWEEP_MS} the open edits due a look are picked again
 * ({@link StaffEdits#sweep}) and the staff channel is posted what it is owed. The auction house's staff requests ring
 * it too (V29__staff_auction.sql), and are looked at again with the edits ({@link StaffAuctions#sweep}). A lost connection
 * is listened on again; a waiter reads the row again when its wait runs out, so a ring missed costs only time.
 */
public final class StaffEditBell implements AutoCloseable {

    static final String CHANNEL = "fastrsc_staff_edits";
    static final long SWEEP_MS = 2_000;

    private final StaffEdits edits;
    private final StaffAuctions auctions;
    private final Database db;
    private final Consumer<StaffEdits.Posted> post;
    private final Consumer<String> log;
    private final Map<String, List<CompletableFuture<Void>>> waiting = new ConcurrentHashMap<>();
    private final Thread thread;
    private volatile boolean closed;

    public StaffEditBell(StaffEdits edits, StaffAuctions auctions, Consumer<StaffEdits.Posted> post, Consumer<String> log) {
        this.edits = edits;
        this.auctions = auctions;
        this.db = edits.database();
        this.post = post;
        this.log = log;
        this.thread = Thread.ofPlatform().daemon().name("staff edits").unstarted(this::run);
    }

    public StaffEditBell start() {
        thread.start();
        return this;
    }

    /** The edit {@code requestId} once it is made or refused, or as it stands after {@code max}. */
    public StaffEdits.Outcome await(StaffActor staff, String requestId, Duration max) {
        return await(requestId, max, id -> edits.outcome(staff, id), StaffEdits.Outcome::done);
    }

    /** The auction house request {@code requestId} once it is made or refused, or as it stands after {@code max}. */
    public StaffAuctions.Outcome awaitAuction(StaffActor staff, String requestId, Duration max) {
        return await(requestId, max, id -> auctions.outcome(staff, id), StaffAuctions.Outcome::done);
    }

    /** The row {@code read} reads of {@code requestId} once it is {@code done}, or as it stands after {@code max}. */
    private <T> T await(String requestId, Duration max, java.util.function.Function<String, T> read, java.util.function.Predicate<T> done) {
        String id = StaffEdits.uuid(requestId);
        long deadline = System.nanoTime() + max.toNanos();
        while (true) {
            CompletableFuture<Void> rung = new CompletableFuture<>();
            waiting.computeIfAbsent(id, k -> new CopyOnWriteArrayList<>()).add(rung);
            try {
                T o = read.apply(id);
                long left = deadline - System.nanoTime();
                if (o == null || done.test(o) || left <= 0) {
                    return o;
                }
                try {
                    rung.get(Math.min(left, TimeUnit.MILLISECONDS.toNanos(500)), TimeUnit.NANOSECONDS);
                } catch (java.util.concurrent.TimeoutException e) {
                    // Read again: a ring may have come while no connection listened.
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return read.apply(id);
                } catch (java.util.concurrent.ExecutionException e) {
                    throw new IllegalStateException(e);
                }
            } finally {
                List<CompletableFuture<Void>> l = waiting.get(id);
                if (l != null) {
                    l.remove(rung);
                    waiting.remove(id, List.of());
                }
            }
        }
    }

    private void run() {
        long backoff = 100;
        long nextSweep = 0;
        while (!closed) {
            try (Connection c = db.dedicated("staff edits")) {
                try (Statement s = c.createStatement()) {
                    s.execute("LISTEN " + CHANNEL);
                }
                PGConnection pg = c.unwrap(PGConnection.class);
                backoff = 100;
                while (!closed) {
                    long now = System.currentTimeMillis();
                    if (now >= nextSweep) {
                        sweep(null);
                        nextSweep = now + SWEEP_MS;
                    }
                    var rung = pg.getNotifications((int) Math.max(1, nextSweep - System.currentTimeMillis()));
                    if (rung == null) {
                        continue;
                    }
                    for (var n : rung) {
                        String p = n.getParameter();
                        if (p.startsWith("r:")) {
                            List<CompletableFuture<Void>> l = waiting.get(p.substring(2));
                            if (l != null) {
                                l.forEach(f -> f.complete(null));
                            }
                        } else if (p.startsWith("s:")) {
                            sweep(Long.parseLong(p.substring(2)));
                        }
                    }
                }
            } catch (SQLException | RuntimeException e) {
                if (closed) {
                    return;
                }
                log.accept("staff edits: listening again after " + e);
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException ie) {
                    return;
                }
                backoff = Math.min(5_000, backoff * 2);
            }
        }
    }

    /**
     * The open edits due a look picked again, of {@code account} or all, each on its own ({@link StaffEdits#sweep}); then,
     * whatever became of those, the staff channel's lines. A lost connection is thrown once both have been tried, to be
     * listened on again.
     */
    private void sweep(Long account) {
        RuntimeException lost = null;
        try {
            edits.sweep(account, log);
        } catch (RuntimeException e) {
            if (Database.connectionLost(e)) {
                lost = e;
            } else {
                log.accept("staff edits: a sweep failed: " + e);
            }
        }
        if (account == null) {
            try {
                auctions.sweep(log);
            } catch (RuntimeException e) {
                if (Database.connectionLost(e)) {
                    lost = lost == null ? e : lost;
                } else {
                    log.accept("staff auction: a sweep failed: " + e);
                }
            }
        }
        try {
            for (StaffEdits.Posted p : edits.owed()) {
                try {
                    post.accept(p);
                } catch (RuntimeException e) {
                    log.accept("staff edits: a line to the staff channel failed: " + e);
                }
            }
        } catch (RuntimeException e) {
            if (Database.connectionLost(e)) {
                lost = lost == null ? e : lost;
            } else {
                log.accept("staff edits: the staff channel's lines failed: " + e);
            }
        }
        if (lost != null) {
            throw lost;
        }
    }

    @Override
    public void close() {
        closed = true;
        thread.interrupt();
    }
}
