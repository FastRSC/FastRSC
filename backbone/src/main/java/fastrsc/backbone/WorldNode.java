package fastrsc.backbone;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;

/**
 * One booted world's place in its deployment: its number, name and realm, the instance this boot holds, and its
 * endpoint on the bus. Its heartbeat keeps the instance up; a heartbeat that finds the instance down (reaped while this
 * world could not reach the database, or replaced by a newer boot) fences the world, which must then stop without
 * saving anyone.
 *
 * <p>A live heartbeat reaps nobody for one expiry after its world boots, and again after each beat of its own that
 * comes late: a world that could not reach the database for a while cannot tell whether the others could, and after an
 * outage of the database itself every instance's heartbeat is stale at once. Each world back from it refreshes its own
 * before any judges another, so they all resume. A world cut off alone is still reaped by the others, whose beats
 * never stopped, and then finds itself fenced.
 *
 * <p>The heartbeat runs on a platform thread of its own and a connection of its own, outside the pool, opened again at the first beat after the server
 * ended it. Each world's first beat back then comes within a beat of the database answering again, which the grace
 * relies on: a pool hands out nothing until its own refill gets a connection, and HikariCP's backs off up to 5 s between
 * tries (HikariPool.java:763, 7.0.2), out of step with every other world's pool; its connections may all be taken by
 * other work besides.
 */
public final class WorldNode implements AutoCloseable {

    private final Deployment deployment;
    private final int number;
    private final String name;
    private final String realm;
    private final short realmId;
    private final long instance;
    private final Endpoint endpoint;
    /** The connection every beat runs on (the class's note). The heartbeat thread's, or the host's when stepped. */
    private final Database.Own beatLine;
    private volatile boolean fenced;
    private volatile boolean closed;
    private volatile Thread beating;
    private volatile Thread following;
    /** The count of the last live beat that reached the database, for the follow-up thread; under {@link #followLock}. */
    private long followDue;
    private final Object followLock = new Object();
    private int beats;
    private final Outage outage;
    /** The live heartbeat's interval; null while the world beats only when its host asks. */
    private volatile Duration every;
    /** When this world's last beat went through, on the monotonic clock. Heartbeat thread. */
    private long lastBeat;
    /** Before this, on the monotonic clock, a live heartbeat reaps nobody. Heartbeat thread. */
    private volatile long reapFrom;
    /** What the metrics read: written by the heartbeat thread. */
    private volatile boolean reaching = true;
    private volatile long lastBeatSeen = System.nanoTime();
    private volatile long reapedTotal;
    /** What runs after each beat that reached the database ({@link #afterEachBeat}). */
    private final java.util.List<Runnable> afterBeats = new java.util.concurrent.CopyOnWriteArrayList<>();
    private volatile long busLagMessages;
    private volatile double busLagSeconds;
    /** The world's wall clock (ms), once its store has booted: the days {@code game_log}'s partitions are of. */
    private volatile java.util.function.LongSupplier wallClock;
    /** {@code game_log_retention_days}; empty keeps every day. */
    private volatile java.util.OptionalInt gameLogRetention = java.util.OptionalInt.empty();
    /** {@code login_history_retention_days}; empty keeps every month. */
    private volatile java.util.OptionalInt loginHistoryRetention = java.util.OptionalInt.empty();
    /** Whether a pass of the partitions' upkeep is running, and whether another was asked for while it ran. */
    private final Object upkeepLock = new Object();
    private boolean upkeeping;
    private boolean upkeepAgain;
    /**
     * The wall clock's day the last pass began in, {@link Long#MIN_VALUE} for none or for a pass without the clock; again
     * {@link Long#MIN_VALUE} after one could not reach the database. This and the two above under {@link #upkeepLock}.
     */
    private long upkeptDay = Long.MIN_VALUE;

    WorldNode(Deployment deployment, int number, String name, String realm, short realmId, long instance, Endpoint endpoint) {
        this.deployment = deployment;
        this.number = number;
        this.name = name;
        this.realm = realm;
        this.realmId = realmId;
        this.instance = instance;
        this.endpoint = endpoint;
        this.beatLine = deployment.db().own("heartbeat " + number);
        this.outage = new Outage("heartbeat of world " + number, System.err::println);
    }

    /** Where the world's backbone logs: standard error until the world has booted, then the world's log. */
    private volatile java.util.function.Consumer<String> log = System.err::println;

    /** A line for the world's log. */
    public void logLine(String line) {
        log.accept(line);
    }

    /** Where the heartbeat logs its failures: the world's log, once it has booted. */
    public void log(java.util.function.Consumer<String> log) {
        this.log = log;
        outage.log(log);
    }

    public Deployment deployment() {
        return deployment;
    }

    public Database db() {
        return deployment.db();
    }

    public int number() {
        return number;
    }

    public String name() {
        return name;
    }

    public String realm() {
        return realm;
    }

    /** The realm's id in the schema ({@code realms.id}). */
    public short realmId() {
        return realmId;
    }

    public long instance() {
        return instance;
    }

    public Endpoint endpoint() {
        return endpoint;
    }

    /**
     * The world's wall clock in ms, which the partitions' upkeep keeps {@code game_log}'s days by; given as its store
     * boots, when a live world's upkeep makes today's partition at once, before any line can be written.
     */
    public void wallClock(java.util.function.LongSupplier ms) {
        this.wallClock = ms;
        if (every != null) {
            upkeep(true);
        }
    }

    /** {@code game_log_retention_days}: how many days before today the partitions' upkeep keeps; empty keeps every day. */
    public void gameLogRetention(java.util.OptionalInt days) {
        this.gameLogRetention = days;
    }

    /** {@code login_history_retention_days}: how many days the login history keeps; empty keeps every month. */
    public void loginHistoryRetention(java.util.OptionalInt days) {
        this.loginHistoryRetention = days;
    }

    /** Whether this instance has been declared down: nothing it writes is accepted any more. */
    public boolean fenced() {
        return fenced || endpoint.fenced();
    }

    /**
     * One heartbeat: this instance's, then a sweep that reaps every other instance whose heartbeat has gone stale, and
     * every hundredth beat the bus's pruning. A live heartbeat sweeps only once its world has beaten on time for an
     * expiry (the class's note), and hands the rest to its follow-up thread ({@link #followUp}), which waits on other
     * connections and locks than the beat's.
     *
     * @return the worlds this beat reaped
     */
    public List<Integer> heartbeat() {
        boolean live = every != null;
        // Where this world's bus reader has read to, which holds back the prune's drops (PgBus.prune).
        long read = endpoint.readThrough();
        boolean up = beatLine.tx(c -> {
            // A beat lost to a crash of the database is a second older, against an expiry of many (docs/schema.md §5,
            // decision 5): it commits without waiting for the flush.
            try (java.sql.Statement s = c.createStatement()) {
                s.execute("SET LOCAL synchronous_commit = off");
            }
            try (PreparedStatement p = c.prepareStatement(
                    "UPDATE worlds SET heartbeat = now(), bus_read = ? WHERE number = ? AND instance = ? AND up")) {
                if (read < 0) {
                    p.setNull(1, java.sql.Types.BIGINT);
                } else {
                    p.setLong(1, read);
                }
                p.setInt(2, number);
                p.setLong(3, instance);
                return p.executeUpdate() == 1;
            }
        });
        if (!up) {
            fenced = true;
            return List.of();
        }
        if (!live) {
            afterBeats.forEach(Runnable::run);
        }
        Duration interval = every;
        long now = System.nanoTime();
        if (interval != null && now - lastBeat > interval.toNanos() * 3 / 2) {
            reapFrom = now + deployment.expiry().toNanos();
            outage.line("beat again after " + (now - lastBeat) / 1_000_000_000 + " s: reaping no world for the next "
                    + deployment.expiry().toSeconds() + " s, so that every world back from the same outage beats first");
        }
        lastBeat = now;
        List<Integer> reaped = interval == null || now - reapFrom >= 0 ? reap() : List.of();
        reapedTotal += reaped.size();
        ++beats;
        if (live) {
            synchronized (followLock) {
                followDue = beats;
                followLock.notifyAll();
            }
            return reaped;
        }
        if (beats % 100 == 0 && deployment.bus() instanceof PgBus) {
            beatLine.tx(c -> PgBus.prune(c, deployment.busRetention()));
        }
        return reaped;
    }

    /**
     * Live: what the beats after {@code done} up to {@code beats} start, on the follow-up thread's own connection: what
     * runs after each beat, the bus's pruning if one of them was a hundredth, a pass of the partitions' upkeep
     * ({@link Partitions}) if one was the first of a hundred or the wall clock's day has changed, and the bus's lag. A
     * beat while this runs is followed up after it, with every other beat since.
     */
    private void followUp(Database.Own line, long done, long beats) {
        java.util.function.LongPredicate any = rem -> java.util.stream.LongStream.rangeClosed(done + 1, beats)
                .anyMatch(b -> b % 100 == rem);
        afterBeats.forEach(Runnable::run);
        boolean pg = deployment.bus() instanceof PgBus;
        if (pg && any.test(0)) {
            line.tx(c -> PgBus.prune(c, deployment.busRetention()));
        }
        upkeep(any.test(1));
        if (pg) {
            busLag(line);
        }
    }

    /** Live: follows the beats up until the node closes or the world is fenced, an outage left to the beats to log. */
    private void followLive(Database.Own line) {
        long done = 0;
        while (true) {
            long due;
            synchronized (followLock) {
                while (followDue == done && !closed && !fenced) {
                    try {
                        followLock.wait();
                    } catch (InterruptedException e) {
                        return;
                    }
                }
                if (closed || fenced) {
                    return;
                }
                due = followDue;
            }
            try {
                followUp(line, done, due);
            } catch (RuntimeException e) {
                if (!Outage.outOfReach(e)) {
                    outage.line("a beat's follow-up failed: " + e);
                }
            }
            done = due;
        }
    }

    /**
     * A pass of the partitions' upkeep on a thread of its own, so a closed day's index, which reads the whole day, never
     * holds up a beat: when {@code due}, or when the wall clock's day has changed since the last pass began. One asked
     * for while one runs follows it.
     */
    private void upkeep(boolean due) {
        Long seconds = wallSeconds();
        synchronized (upkeepLock) {
            if (!due && (seconds == null ? Long.MIN_VALUE : Math.floorDiv(seconds, Partitions.DAY)) == upkeptDay) {
                return;
            }
            if (upkeeping) {
                upkeepAgain = true;
                return;
            }
            upkeeping = true;
        }
        Thread.ofVirtual().name("partitions " + number).start(this::upkeepPasses);
    }

    private void upkeepPasses() {
        while (true) {
            Long seconds;
            java.util.OptionalInt retention;
            java.util.OptionalInt loginRetention;
            synchronized (upkeepLock) {
                seconds = wallSeconds();
                upkeptDay = seconds == null ? Long.MIN_VALUE : Math.floorDiv(seconds, Partitions.DAY);
                upkeepAgain = false;
                retention = gameLogRetention;
                loginRetention = loginHistoryRetention;
            }
            try {
                Partitions.Pass p = Partitions.upkeep(db(), seconds, retention, loginRetention, log);
                if (!p.made().isEmpty() || !p.indexed().isEmpty() || !p.dropped().isEmpty() || p.closed() > 0) {
                    log.accept("partitions: made " + p.made() + ", indexed " + p.indexed() + ", dropped " + p.dropped()
                            + (p.closed() > 0 ? ", closed " + p.closed() + " login sessions of instances down" : ""));
                }
            } catch (java.sql.SQLException | RuntimeException e) {
                if (Outage.outOfReach(e)) {
                    // The heartbeat logs the outage; the first beat that reaches the database again passes again.
                    synchronized (upkeepLock) {
                        upkeptDay = Long.MIN_VALUE;
                    }
                } else {
                    log.accept("partitions: a pass failed, trying again at a later beat: " + e);
                }
            }
            synchronized (upkeepLock) {
                if (!upkeepAgain) {
                    upkeeping = false;
                    return;
                }
            }
        }
    }

    /** The world's wall clock in seconds, null before its store has booted. */
    private Long wallSeconds() {
        java.util.function.LongSupplier clock = wallClock;
        return clock == null ? null : Math.floorDiv(clock.getAsLong(), 1000L);
    }

    /** The messages for this world past what its bus reader has read: how many, and how long the oldest has waited. */
    private void busLag(Database.Own line) {
        long through = endpoint.readThrough();
        if (through < 0) {
            return;
        }
        double[] lag = line.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT count(*), coalesce(extract(epoch FROM now() - min(posted_at)), 0)"
                    + " FROM bus_messages WHERE id > ? AND (to_world = -1 OR (to_world = 0 OR to_world = ?) AND from_world <> ?)")) {
                p.setLong(1, through);
                p.setInt(2, number);
                p.setInt(3, number);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return new double[] {rs.getLong(1), rs.getDouble(2)};
                }
            }
        });
        busLagMessages = (long) lag[0];
        busLagSeconds = lag[1];
    }

    /** What the metrics endpoint shows of this world's place in the deployment, while its heartbeat beats live. */
    private final fastrsc.server.ops.Metrics.Source metrics = this::writeMetrics;

    private void writeMetrics(fastrsc.server.ops.Exposition out) {
        String[] l = fastrsc.server.ops.Exposition.labels("world", Integer.toString(number), "realm", realm);
        out.gauge("fastrsc_database_up", "Whether the world's last heartbeat reached the database.", l, reaching ? 1 : 0);
        out.gauge("fastrsc_heartbeat_age_seconds", "Seconds since the world's last heartbeat went through.", l,
                (System.nanoTime() - lastBeatSeen) / 1e9);
        out.gauge("fastrsc_fenced", "Whether the world was declared down and may write nothing more.", l, fenced() ? 1 : 0);
        out.counter("fastrsc_worlds_reaped_total", "Other worlds' instances this world's heartbeat declared down.", l, reapedTotal);
        out.gauge("fastrsc_bus_lag_messages", "Messages for the world on the bus past what its reader has read, at its last heartbeat.",
                l, busLagMessages);
        out.gauge("fastrsc_bus_lag_seconds", "How long the oldest of them had waited, at its last heartbeat.", l, busLagSeconds);
        out.gauge("fastrsc_bus_backlog_bytes", "Bytes the world has posted to the bus that its writer has not written yet.", l,
                endpoint.backlog());
    }

    /**
     * Whether this world may reap another now: stepped, always; live, once it has beaten on time for an expiry since it
     * booted or came back from an outage, so a world back from the same outage beats before it is reaped.
     */
    public boolean reaps() {
        return every == null || System.nanoTime() - reapFrom >= 0;
    }

    /** Marks down every instance whose heartbeat is older than the deployment's expiry. */
    private List<Integer> reap() {
        List<long[]> dead = beatLine.tx(c -> {
            List<long[]> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT number, instance FROM worlds WHERE up"
                    + " AND heartbeat < now() - make_interval(secs => ?) ORDER BY number FOR UPDATE SKIP LOCKED")) {
                p.setDouble(1, Deployment.seconds(deployment.expiry()));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new long[] {rs.getInt(1), rs.getLong(2)});
                    }
                }
            }
            for (long[] d : out) {
                deployment.down(c, (int) d[0], d[1]);
            }
            return out;
        });
        List<Integer> numbers = new ArrayList<>();
        for (long[] d : dead) {
            deployment.downAfterCommit((int) d[0], d[1]);
            numbers.add((int) d[0]);
        }
        return numbers;
    }

    /**
     * {@code then} after each beat that reached the database, until the returned stop runs: for work that waits for the
     * database to answer again. A live heartbeat runs it on its follow-up thread, so it never holds up a beat.
     */
    public Runnable afterEachBeat(Runnable then) {
        afterBeats.add(then);
        return () -> afterBeats.remove(then);
    }

    /** Live: a heartbeat every {@code every} on a thread of its own, until close; no world reaped for an expiry first. */
    public void startHeartbeat(Duration every) {
        lastBeat = System.nanoTime();
        reapFrom = lastBeat + deployment.expiry().toNanos();
        this.every = every;
        fastrsc.server.ops.Metrics.add(metrics);
        // A platform thread: a virtual one needs a free carrier and a poller to wake it, and the JVM's network threads
        // share those. Carriers all held for an expiry then stop every beat while the ticks run on, and another world
        // declares this one down.
        beating = Thread.ofPlatform().daemon().name("heartbeat " + number).start(() -> {
            try {
                beatLive(every);
            } finally {
                beatLine.close();
                synchronized (followLock) {
                    followLock.notifyAll();
                }
            }
        });
        Database.Own line = deployment.db().own("heartbeat follow-up " + number);
        following = Thread.ofPlatform().daemon().name("beat follow-up " + number).start(() -> {
            try {
                followLive(line);
            } finally {
                line.close();
            }
        });
    }

    /**
     * Beats every {@code every} until the thread is interrupted or the world is fenced, each beat due an interval after
     * the one before began, however long that one's sweep and upkeep took.
     */
    private void beatLive(Duration every) {
        while (!Thread.currentThread().isInterrupted() && !fenced) {
            long began = System.nanoTime();
            try {
                heartbeat();
                outage.reached();
                reaching = true;
                lastBeatSeen = System.nanoTime();
            } catch (RuntimeException e) {
                // Out of reach, the instance stays up until its heartbeat expires; a beat that fails otherwise is
                // beaten again, each failure logged.
                if (!outage.waitOut(e)) {
                    outage.line("a beat failed: " + e);
                } else {
                    reaching = false;
                }
            }
            long left = every.toNanos() - (System.nanoTime() - began);
            try {
                if (left > 0) {
                    Thread.sleep(Duration.ofNanos(left));
                }
            } catch (InterruptedException e) {
                return;
            }
        }
    }

    /**
     * A clean stop, after the world's final saves: the instance marked down, so its sessions are free and every
     * world sees its players go.
     */
    @Override
    public void close() {
        if (closed) {
            return;
        }
        closed = true;
        fastrsc.server.ops.Metrics.remove(metrics);
        Thread t = beating;
        if (t != null) {
            // The thread closes its connection as it ends.
            t.interrupt();
        } else {
            beatLine.close();
        }
        Thread f = following;
        if (f != null) {
            f.interrupt();
        }
        if (!fenced()) {
            try {
                db().tx(c -> {
                    try (PreparedStatement p = c.prepareStatement(
                            "SELECT 1 FROM worlds WHERE number = ? AND instance = ? AND up FOR UPDATE")) {
                        p.setInt(1, number);
                        p.setLong(2, instance);
                        try (ResultSet rs = p.executeQuery()) {
                            if (!rs.next()) {
                                return null;
                            }
                        }
                    }
                    deployment.down(c, number, instance);
                    return null;
                });
                deployment.downAfterCommit(number, instance);
            } catch (RuntimeException e) {
                // The heartbeat expires and another world reaps the instance.
                outage.line("could not mark the instance down at its stop: " + e);
            }
        }
        endpoint.close();
    }
}
