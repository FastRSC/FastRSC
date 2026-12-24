package fastrsc.backbone.bus;

import fastrsc.backbone.Database;
import java.nio.ByteBuffer;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.LongSupplier;
import org.postgresql.PGConnection;

/**
 * The bus in the deployment's Postgres (design §8): an outbox table read by id, {@code NOTIFY} only as a doorbell.
 *
 * <ul>
 *   <li>A write bumps {@code bus_head} in its transaction, so ids commit in id order: a reader that has seen id n has
 *       seen everything below it, and reads from its last position never skip a late commit.
 *   <li>A reader keeps its position in memory. A lost listener connection loses only doorbells: it reconnects and reads
 *       on from its position. Messages pruned while it was away make it start over from a snapshot.
 *   <li>The world applies what arrived at its tick boundaries only, so a live reader reads once a tick, shortly before
 *       the boundary it expects, and only when a doorbell rang or its poll ran out since its last read. One that slept
 *       through that window reads at once after the boundary, for the next.
 *   <li>Each write checks the sender's world instance is still up, under the same row lock the reaper takes, so a
 *       world declared down can never write again.
 * </ul>
 */
public final class PgBus implements Endpoint.Bus {

    static final String CHANNEL = "fastrsc_bus";
    private static final int FETCH = 1000;
    /**
     * A reader's batch after its position, with the bus head's prune mark in the same statement: one row with no message
     * when nothing is there.
     */
    private static final String READ = "SELECT h.pruned_below, m.id, m.from_world, m.instance, m.to_world, m.kind, m.body,"
            + " m.state_key, m.epoch, m.retire, m.state_scope FROM bus_head h LEFT JOIN LATERAL (SELECT id, from_world, instance,"
            + " to_world, kind, body, state_key, epoch, retire, state_scope FROM bus_messages WHERE id > ? AND (to_world = -1 OR (to_world = 0 OR"
            + " to_world = ?) AND from_world <> ?) ORDER BY id LIMIT " + FETCH + ") m ON true ORDER BY m.id";
    /** How long before the boundary it expects a live reader reads: its read's round trip and the reader's wake-up. */
    private static final long LEAD_NANOS = 30_000_000L;

    private final Database db;
    private final Endpoint.Mode mode;
    private final Duration poll;
    /** The clock a live reader paces its reads on and a boundary is timed by: {@link System#nanoTime}'s but in a test. */
    private final LongSupplier nanos;

    /**
     * @param poll how long a live reader waits for a doorbell before it reads anyway
     */
    public PgBus(Database db, Endpoint.Mode mode, Duration poll) {
        this(db, mode, poll, System::nanoTime);
    }

    /** A bus whose live readers pace their reads on {@code nanos}, a test's clock. */
    PgBus(Database db, Endpoint.Mode mode, Duration poll, LongSupplier nanos) {
        this.db = db;
        this.mode = mode;
        this.poll = poll;
        this.nanos = nanos;
    }

    @Override
    public Endpoint join(int world, long instance) {
        PgEndpoint e = new PgEndpoint(world, instance, db.snapshot(PgBus::snapshot));
        if (mode == Endpoint.Mode.LIVE) {
            e.startReader();
        }
        return e;
    }

    /** The head and every kept message, in one snapshot. */
    static Endpoint.Snapshot snapshot(Connection c) throws SQLException {
        long head;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT last_id FROM bus_head")) {
            rs.next();
            head = rs.getLong(1);
        }
        List<Message> state = new ArrayList<>();
        try (Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT kind, key, from_world, instance, epoch, message_id, body, scope FROM bus_state"
                        + " ORDER BY kind, key, scope")) {
            while (rs.next()) {
                state.add(new Message(rs.getLong(6), rs.getInt(3), rs.getLong(4), Message.EVERY_WORLD, rs.getInt(1),
                        rs.getBytes(7), new Message.Key(rs.getLong(2), rs.getInt(8), rs.getLong(5), false)));
            }
        }
        return new Endpoint.Snapshot(head, state);
    }

    /** Writes {@code batch} as {@code from}'s, inside {@code c}'s open transaction, and rings the doorbell. */
    static void write(Connection c, int from, long instance, List<Message> batch) throws SQLException {
        if (batch.isEmpty()) {
            return;
        }
        long last;
        try (PreparedStatement p = c.prepareStatement("UPDATE bus_head SET last_id = last_id + ? RETURNING last_id")) {
            p.setInt(1, batch.size());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                last = rs.getLong(1);
            }
        }
        long id = last - batch.size();
        try (PreparedStatement p = c.prepareStatement("INSERT INTO bus_messages (id, from_world, instance, to_world, kind, body,"
                + " state_key, epoch, retire, state_scope) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
            for (Message m : batch) {
                p.setLong(1, ++id);
                p.setInt(2, from);
                p.setLong(3, instance);
                p.setInt(4, m.to());
                p.setInt(5, m.kind());
                p.setBytes(6, m.body());
                if (m.key() != null) {
                    p.setLong(7, m.key().key());
                    p.setLong(8, m.key().epoch());
                    p.setBoolean(9, m.key().retire());
                    p.setShort(10, (short) m.key().scope());
                } else {
                    p.setNull(7, java.sql.Types.BIGINT);
                    p.setNull(8, java.sql.Types.BIGINT);
                    p.setNull(9, java.sql.Types.BOOLEAN);
                    p.setNull(10, java.sql.Types.SMALLINT);
                }
                p.addBatch();
            }
            p.executeBatch();
        }
        id = last - batch.size();
        for (Message m : batch) {
            id++;
            if (m.key() != null) {
                keep(c, m.sent(id, from, instance));
            }
        }
        try (Statement s = c.createStatement()) {
            s.execute("NOTIFY " + CHANNEL);
        }
    }

    private static void keep(Connection c, Message m) throws SQLException {
        Message.Key k = m.key();
        if (k.retire()) {
            try (PreparedStatement p = c.prepareStatement("DELETE FROM bus_state WHERE kind = ? AND key = ? AND scope = ? AND epoch <= ?")) {
                p.setInt(1, m.kind());
                p.setLong(2, k.key());
                p.setShort(3, (short) k.scope());
                p.setLong(4, k.epoch());
                p.executeUpdate();
            }
            return;
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO bus_state (kind, key, from_world, instance, epoch, message_id, body, scope)"
                + " VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (kind, key, scope) DO UPDATE SET from_world = EXCLUDED.from_world,"
                + " instance = EXCLUDED.instance, epoch = EXCLUDED.epoch, message_id = EXCLUDED.message_id, body = EXCLUDED.body"
                + " WHERE bus_state.epoch <= EXCLUDED.epoch")) {
            p.setInt(1, m.kind());
            p.setLong(2, k.key());
            p.setInt(3, m.from());
            p.setLong(4, m.instance());
            p.setLong(5, k.epoch());
            p.setLong(6, m.id());
            p.setBytes(7, m.body());
            p.setShort(8, (short) k.scope());
            p.executeUpdate();
        }
    }

    /**
     * Prunes every message posted longer than {@code keep} ago. A reader still behind them starts over from a snapshot.
     *
     * @return the messages pruned
     */
    public static int prune(Connection c, Duration keep) throws SQLException {
        long cut;
        try (PreparedStatement p = c.prepareStatement(
                "SELECT coalesce(max(id), 0) FROM bus_messages WHERE posted_at < now() - make_interval(secs => ?)")) {
            p.setDouble(1, keep.toMillis() / 1000.0);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                cut = rs.getLong(1);
            }
        }
        if (cut == 0) {
            return 0;
        }
        int n;
        try (PreparedStatement p = c.prepareStatement("DELETE FROM bus_messages WHERE id <= ?")) {
            p.setLong(1, cut);
            n = p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE bus_head SET pruned_below = greatest(pruned_below, ?)")) {
            p.setLong(1, cut + 1);
            p.executeUpdate();
        }
        return n;
    }

    /**
     * Inside {@code c}'s transaction: every world told that {@code world}'s instance {@code instance} is down, and what
     * the bus kept for it gone. The message goes as the dead instance's own, so it reaches every other world, the
     * reaper among them.
     */
    public static void worldDown(Connection c, int world, long instance) throws SQLException {
        byte[] body = ByteBuffer.allocate(12).putInt(world).putLong(instance).array();
        write(c, world, instance, List.of(new Message(0, 0, 0, Message.EVERY_WORLD, Message.WORLD_DOWN, body, null)));
        try (PreparedStatement p = c.prepareStatement("DELETE FROM bus_state WHERE from_world = ? AND instance = ?")) {
            p.setInt(1, world);
            p.setLong(2, instance);
            p.executeUpdate();
        }
    }

    @Override
    public boolean announceWithin(Connection c, Message m) throws SQLException {
        write(c, 0, 0, List.of(m));
        return true;
    }

    @Override
    public void announce(Message m) {
        db.tx(c -> announceWithin(c, m));
    }

    @Override
    public void close() {}

    /** How many reads of the bus a Postgres endpoint has made; -1 for another endpoint. */
    static long reads(Endpoint e) {
        return e instanceof PgEndpoint p ? p.readCount.get() : -1;
    }

    /** When a live reader's last read ended, on the bus's clock; 0 before its first. */
    static long lastRead(Endpoint e) {
        return e instanceof PgEndpoint p ? p.lastRead : -1;
    }

    private final class PgEndpoint implements Endpoint {
        private final int world;
        private final long instance;
        private final Snapshot joined;
        private final ConcurrentLinkedQueue<Message> pending = new ConcurrentLinkedQueue<>();
        /** A batch that failed to write, written again before anything after it. Writer thread only. */
        private List<Message> unwritten = List.of();
        /** {@link #unwritten}'s number, and the last number given: the writer's batches, from 1. Writer thread only. */
        private long unwrittenNumber;
        private long batches;
        private final ConcurrentLinkedQueue<Delivery> arrived = new ConcurrentLinkedQueue<>();
        private final ExecutorService writer;
        private final ExecutorService reader;
        private final AtomicBoolean scheduled = new AtomicBoolean();
        private final Object fetchLock = new Object();
        /** The last id read. Under {@code fetchLock}. */
        private long position;
        /** {@code position} as the last fetch left it, for the heartbeat's measure of the lag. */
        private volatile long readThrough;
        /** After a resync, the snapshot's head: keyed messages up to it are in the snapshot. Under {@code fetchLock}. */
        private long keyedThrough;
        private volatile boolean fenced;
        private volatile boolean closed;
        private volatile Connection listener;
        /** When the game thread last took what arrived (on the bus's clock), 0 before it first did, and the interval between. */
        private volatile long lastBoundary;
        private volatile long boundaryInterval;
        /** When the live reader's last read ended, on the bus's clock. */
        private volatile long lastRead;
        /** When the window before {@code lastBoundary} opened, as the two boundaries before it foretold; 0 if they could not. */
        private volatile long window;
        /** How many reads of the bus this endpoint has made. */
        private final java.util.concurrent.atomic.AtomicLong readCount = new java.util.concurrent.atomic.AtomicLong();
        private final fastrsc.backbone.Outage writes;
        private final fastrsc.backbone.Outage reads;

        PgEndpoint(int world, long instance, Snapshot joined) {
            this.world = world;
            this.instance = instance;
            this.joined = joined;
            this.writes = new fastrsc.backbone.Outage("bus writer of world " + world, System.err::println);
            this.reads = new fastrsc.backbone.Outage("bus reader of world " + world, System.err::println);
            this.position = joined.head();
            this.readThrough = position;
            this.writer = Executors.newSingleThreadExecutor(Thread.ofVirtual().name("bus writer " + world).factory());
            this.reader = Executors.newSingleThreadExecutor(Thread.ofVirtual().name("bus reader " + world).factory());
        }

        @Override
        public int world() {
            return world;
        }

        @Override
        public long instance() {
            return instance;
        }

        @Override
        public Mode mode() {
            return mode;
        }

        @Override
        public Snapshot joined() {
            return joined;
        }

        @Override
        public void post(Message m) {
            if (fenced || closed) {
                return;
            }
            pending.add(m);
            if (mode == Mode.LIVE && scheduled.compareAndSet(false, true)) {
                writer.execute(() -> {
                    scheduled.set(false);
                    writeLive();
                });
            }
        }

        @Override
        public boolean postWithin(Connection c, Message m) throws SQLException {
            write(c, world, instance, List.of(m));
            return true;
        }

        @Override
        public void log(java.util.function.Consumer<String> log) {
            writes.log(log);
            reads.log(log);
        }

        /**
         * Live: writes until everything pending is on the bus, waiting out an outage. A batch the database refuses for any
         * other reason would be refused again: it is dropped, and the drop logged with what it held.
         */
        private void writeLive() {
            long backoff = 50;
            while (!closed && !fenced) {
                try {
                    if (!writeOnce()) {
                        return;
                    }
                    writes.reached();
                    backoff = 50;
                } catch (RuntimeException e) {
                    if (!writes.waitOut(e)) {
                        writes.line("the database refused " + describe(unwritten) + ", dropped: " + e);
                        unwritten = List.of();
                        continue;
                    }
                    try {
                        Thread.sleep(backoff);
                    } catch (InterruptedException ie) {
                        return;
                    }
                    backoff = Math.min(2_000, backoff * 2);
                }
            }
        }

        private static String describe(List<Message> batch) {
            StringBuilder b = new StringBuilder("a batch of ").append(batch.size()).append(" (kind to world:");
            for (Message m : batch) {
                b.append(' ').append(m.kind()).append('>').append(m.to());
            }
            return b.append(')').toString();
        }

        /**
         * Writes the failed batch, or else everything pending, in one transaction; false when there was nothing. The
         * batch's number goes to the sender's row in the same transaction, under the row lock the reaper takes: asked again
         * after a commit whose answer was lost, a batch whose number is there landed, and is not written twice.
         */
        private boolean writeOnce() {
            if (unwritten.isEmpty()) {
                List<Message> batch = new ArrayList<>();
                for (Message m; (m = pending.poll()) != null; ) {
                    batch.add(m);
                }
                unwritten = batch;
                if (!batch.isEmpty()) {
                    unwrittenNumber = ++batches;
                }
            }
            if (unwritten.isEmpty()) {
                return false;
            }
            List<Message> batch = unwritten;
            long number = unwrittenNumber;
            boolean up = db.tx(c -> {
                try (PreparedStatement p = c.prepareStatement(
                        "UPDATE worlds SET bus_batch = ? WHERE number = ? AND instance = ? AND up AND bus_batch < ?")) {
                    p.setLong(1, number);
                    p.setInt(2, world);
                    p.setLong(3, instance);
                    p.setLong(4, number);
                    if (p.executeUpdate() == 1) {
                        write(c, world, instance, batch);
                        return true;
                    }
                }
                // Not written: this instance is down, or the batch landed already.
                try (PreparedStatement p = c.prepareStatement("SELECT up AND instance = ? FROM worlds WHERE number = ?")) {
                    p.setLong(1, instance);
                    p.setInt(2, world);
                    try (ResultSet rs = p.executeQuery()) {
                        return rs.next() && rs.getBoolean(1);
                    }
                }
            });
            unwritten = List.of();
            if (!up) {
                fenced = true;
                pending.clear();
            }
            return true;
        }

        @Override
        public CompletableFuture<Void> flush() {
            return CompletableFuture.runAsync(() -> {
                if (mode == Mode.LIVE) {
                    writeLive();
                } else {
                    while (!fenced && writeOnce()) {
                        // everything pending, one transaction each pass
                    }
                }
            }, writer);
        }

        @Override
        public CompletableFuture<Void> catchUp() {
            return CompletableFuture.runAsync(() -> {
                try (Connection c = db.connection()) {
                    c.setAutoCommit(true);
                    try (PreparedStatement read = c.prepareStatement(READ)) {
                        fetch(read);
                    } finally {
                        c.setAutoCommit(false);
                    }
                } catch (SQLException e) {
                    throw new Database.DatabaseException(e);
                }
            }, r -> Thread.ofVirtual().name("bus catch-up " + world).start(r));
        }

        /**
         * Reads everything after the position, in batches, resyncing first when what it needs was pruned, as the first
         * batch's prune mark shows.
         */
        private void fetch(PreparedStatement read) throws SQLException {
            readCount.incrementAndGet();
            synchronized (fetchLock) {
                boolean first = true;
                while (true) {
                    read.setLong(1, position);
                    read.setInt(2, world);
                    read.setInt(3, world);
                    List<Message> batch = new ArrayList<>();
                    long prunedBelow = 0;
                    try (ResultSet rs = read.executeQuery()) {
                        while (rs.next()) {
                            prunedBelow = rs.getLong(1);
                            long id = rs.getLong(2);
                            if (rs.wasNull()) {
                                continue;
                            }
                            long key = rs.getLong(8);
                            Message.Key k = rs.wasNull() ? null : new Message.Key(key, rs.getInt(11), rs.getLong(9), rs.getBoolean(10));
                            batch.add(new Message(id, rs.getInt(3), rs.getLong(4), rs.getInt(5), rs.getInt(6), rs.getBytes(7), k));
                        }
                    }
                    if (first && position + 1 < prunedBelow) {
                        // What was pruned is lost: start over from what is kept, then read on from the oldest message
                        // still there, past the keyed ones the snapshot already holds.
                        Snapshot s = db.snapshot(PgBus::snapshot);
                        arrived.add(new Delivery.Resync(s));
                        position = prunedBelow - 1;
                        keyedThrough = s.head();
                        first = false;
                        continue;
                    }
                    first = false;
                    for (Message m : batch) {
                        position = m.id();
                        if (m.key() != null && m.id() <= keyedThrough) {
                            continue;
                        }
                        if (m.kind() == Message.WORLD_DOWN) {
                            ByteBuffer b = ByteBuffer.wrap(m.body());
                            arrived.add(new Delivery.WorldDown(b.getInt(), b.getLong()));
                        } else {
                            arrived.add(new Delivery.Received(m));
                        }
                    }
                    if (batch.size() < FETCH) {
                        break;
                    }
                }
                readThrough = position;
            }
        }

        @Override
        public long readThrough() {
            return readThrough;
        }

        void startReader() {
            reader.execute(this::readLoop);
        }

        /**
         * Live: listens for the doorbell and reads once a tick, reconnecting whenever the connection goes: shortly before
         * the boundary it expects from the game thread's last two, once a doorbell rang or the poll ran out since its last
         * read; before the game thread's first boundaries, on each ring or poll. A read has nothing to give up, so it is
         * tried again whatever failed: an outage is logged as it starts and ends, and any other failure each time it recurs.
         */
        private void readLoop() {
            long backoff = 50;
            long pollNanos = poll.toNanos();
            while (!closed) {
                try (Connection c = db.dedicated("bus listener " + world)) {
                    listener = c;
                    try (Statement s = c.createStatement()) {
                        s.execute("LISTEN " + CHANNEL);
                    }
                    PGConnection pg = c.unwrap(PGConnection.class);
                    backoff = 50;
                    try (PreparedStatement read = c.prepareStatement(READ)) {
                        while (!closed) {
                            fetch(read);
                            reads.reached();
                            long readAt = nanos.getAsLong();
                            lastRead = readAt;
                            boolean rang = false;
                            while (!closed) {
                                long now = nanos.getAsLong();
                                long due = nextRead(readAt);
                                long polled = readAt + pollNanos;
                                if (now >= due && (rang || now >= polled)) {
                                    break;
                                }
                                long wait = (now >= due ? polled : due) - now;
                                var rung = pg.getNotifications((int) Math.max(1, wait / 1_000_000));
                                rang |= rung != null && rung.length > 0;
                            }
                        }
                    }
                } catch (SQLException | RuntimeException e) {
                    if (closed) {
                        return;
                    }
                    RuntimeException r = e instanceof SQLException s ? new Database.DatabaseException(s) : (RuntimeException) e;
                    if (!reads.waitOut(r)) {
                        reads.line("could not read the bus, reading again: " + e);
                    }
                    try {
                        Thread.sleep(backoff);
                    } catch (InterruptedException ie) {
                        return;
                    }
                    backoff = Math.min(2_000, backoff * 2);
                } finally {
                    listener = null;
                }
            }
        }

        /**
         * The soonest to read again after a read at {@code readAt}: shortly before the first boundary expected after it; at
         * once while the boundaries are not yet known, or when the reader slept through the window before the last
         * boundary, for the next one.
         */
        private long nextRead(long readAt) {
            long at = lastBoundary;
            long interval = boundaryInterval;
            if (at == 0 || interval == 0) {
                return readAt;
            }
            // Each boundary moves the boundary expected next, so a reader woken after one would otherwise aim at the next
            // window, and the next, and never read.
            long opened = window;
            if (opened != 0 && opened <= at && readAt < opened) {
                return opened;
            }
            long boundary = at + interval;
            while (boundary - LEAD_NANOS <= readAt) {
                boundary += interval;
            }
            return boundary - LEAD_NANOS;
        }

        @Override
        public List<Delivery> arrived() {
            long now = nanos.getAsLong();
            long last = lastBoundary;
            long interval = boundaryInterval;
            // Written before the boundary: a reader that sees the boundary sees its window.
            window = last != 0 && interval != 0 ? last + interval - LEAD_NANOS : 0;
            if (last != 0) {
                // A tick's length, kept within bounds against a stall or boundaries run back to back.
                boundaryInterval = Math.clamp(now - last, 50_000_000L, 2_000_000_000L);
            }
            lastBoundary = now;
            List<Delivery> out = new ArrayList<>();
            for (Delivery d; (d = arrived.poll()) != null; ) {
                out.add(d);
            }
            return out;
        }

        @Override
        public boolean fenced() {
            return fenced;
        }

        @Override
        public void close() {
            closed = true;
            Connection l = listener;
            if (l != null) {
                try {
                    l.close();
                } catch (SQLException ignored) {
                    // closing anyway
                }
            }
            writer.shutdown();
            reader.shutdownNow();
        }
    }
}
