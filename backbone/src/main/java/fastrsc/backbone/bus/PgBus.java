package fastrsc.backbone.bus;

import fastrsc.backbone.Database;
import java.nio.ByteBuffer;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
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
     * The most a live endpoint holds unwritten, in {@link Pending#size}'s bytes, before a post waits for the writer: what
     * is posted is never dropped, and the world that posts faster than the database takes it slows to its pace.
     */
    static final long BACKLOG = 32L << 20;
    /**
     * The most a write's transaction takes, in messages and in {@link Pending#size}'s bytes: it holds the sender's row
     * of {@code worlds}, which its heartbeat beats on, only as long as one such batch takes.
     */
    static final int WRITE_MESSAGES = 1000;
    static final long WRITE_BYTES = 4L << 20;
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
     * The ids a partition of {@code bus_messages} holds: partition k, {@code bus_messages_<k>}, holds those from k times
     * this (V47__bus_partitions.sql).
     */
    public static final long PARTITION_IDS = 1L << 32;
    /** The advisory lock a prune holds in each of its transactions, so that one runs at a time across the deployment. */
    static final long PRUNE_LOCK = 0x6661_7374_7273_6362L;
    /** How long a prune waits for the bus's table to drop and make partitions before it leaves them to the next prune. */
    private static final String PRUNE_LOCK_TIMEOUT = "2s";
    /** Postgres's lock_not_available. */
    private static final String LOCK_NOT_AVAILABLE = "55P03";

    /** The partitions of {@code bus_messages} by number, in order. */
    private static List<Long> partitions(Connection c) throws SQLException {
        List<Long> out = new ArrayList<>();
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT c.relname FROM pg_inherits i JOIN pg_class c ON"
                + " c.oid = i.inhrelid WHERE i.inhparent = 'bus_messages'::regclass ORDER BY length(c.relname), c.relname")) {
            while (rs.next()) {
                String name = rs.getString(1);
                if (name.matches("bus_messages_[0-9]+")) {
                    out.add(Long.parseLong(name.substring("bus_messages_".length())));
                }
            }
        }
        return out;
    }

    /**
     * The prune, every hundred beats of a world, in two transactions on {@code c}, whose open one it commits first; it
     * drops whole partitions and deletes no message.
     *
     * <ul>
     *   <li>The first, under the head's row lock: when the next partition is made and the first message of the one written
     *       now was posted more than a quarter of {@code keep} ago, the head moves to the id before the next partition's
     *       first, so the writes that follow go there. Then, from the oldest, each partition before the one written now
     *       whose last message was posted longer than {@code keep} ago is to be dropped, unless a world up has yet to read
     *       through it ({@code worlds.bus_read}, which each beat reports) and that message is not twice {@code keep} old;
     *       and the head's prune mark moves past its last message: a reader behind it starts over from a snapshot, before
     *       the partition goes. So every message stays {@code keep} at least, and a world that falls further behind loses
     *       none for another {@code keep}.
     *   <li>The second keeps what a dropped partition holds of a change to a name's socials that its account's stored ones
     *       do not hold, which a login of the name makes on top of them, under the account in {@code bus_socials} (a
     *       deliberate deviation, design §2, D-socials-every-realm), drops the partitions, and makes the one after the one
     *       written now. Its locks wait {@link #PRUNE_LOCK_TIMEOUT} for the bus's readers and writers, which wait for it in
     *       turn; past that, the drops wait for the next prune. It ends by deleting what {@code bus_socials} keeps that a
     *       save has stored since.
     * </ul>
     *
     * @return the messages dropped, those kept in {@code bus_socials} not counted
     */
    public static int prune(Connection c, Duration keep) throws SQLException {
        String lock = "SELECT pg_try_advisory_xact_lock(" + PRUNE_LOCK + ")";
        double keepSeconds = keep.toMillis() / 1000.0;
        if (!locked(c, lock)) {
            return 0;
        }
        long last;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT last_id FROM bus_head FOR UPDATE")) {
            rs.next();
            last = rs.getLong(1);
        }
        List<Long> have = partitions(c);
        long now = (last + 1) / PARTITION_IDS;
        long head = last;
        if (have.contains(now + 1)) {
            try (PreparedStatement p = c.prepareStatement("SELECT posted_at < now() - make_interval(secs => ?) FROM bus_messages"
                    + " WHERE id >= ? AND id < ? ORDER BY id LIMIT 1")) {
                p.setDouble(1, keepSeconds / 4.0);
                p.setLong(2, now * PARTITION_IDS);
                p.setLong(3, (now + 1) * PARTITION_IDS);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next() && rs.getBoolean(1)) {
                        now++;
                        head = now * PARTITION_IDS - 1;
                    }
                }
            }
        }
        long mark = 0;
        List<Long> dropped = new ArrayList<>();
        for (long k : have) {
            if (k >= now) {
                break;
            }
            try (PreparedStatement p = c.prepareStatement("SELECT id, posted_at < now() - make_interval(secs => ?) AND (posted_at < now()"
                    + " - make_interval(secs => ?) OR NOT EXISTS (SELECT 1 FROM worlds w WHERE w.up AND w.bus_read < m.id)) FROM bus_messages m"
                    + " WHERE id >= ? AND id < ? ORDER BY id DESC LIMIT 1")) {
                p.setDouble(1, keepSeconds);
                p.setDouble(2, keepSeconds * 2.0);
                p.setLong(3, k * PARTITION_IDS);
                p.setLong(4, (k + 1) * PARTITION_IDS);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next()) {
                        if (!rs.getBoolean(2)) {
                            break;
                        }
                        mark = rs.getLong(1) + 1;
                    }
                }
            }
            dropped.add(k);
        }
        if (head != last || mark > 0) {
            try (PreparedStatement p = c.prepareStatement("UPDATE bus_head SET last_id = ?, pruned_below = greatest(pruned_below, ?)")) {
                p.setLong(1, head);
                p.setLong(2, mark);
                p.executeUpdate();
            }
        }
        c.commit();
        if (!locked(c, lock)) {
            return 0;
        }
        have = partitions(c);
        dropped.retainAll(have);
        int pruned = 0;
        try (Statement s = c.createStatement()) {
            for (long k : dropped) {
                int kept = s.executeUpdate("INSERT INTO bus_socials (account_id, id, body) SELECT a.id, m.id, m.body FROM bus_messages_" + k
                        + " m JOIN accounts a ON int8send(a.username_hash) = substring(m.body FROM 1 FOR 8) AND a.socials_version < m.id"
                        + " WHERE m.kind = 15 ON CONFLICT DO NOTHING");
                try (ResultSet rs = s.executeQuery("SELECT count(*) FROM bus_messages_" + k)) {
                    rs.next();
                    pruned += rs.getInt(1) - kept;
                }
            }
            boolean make = !have.contains(now + 1);
            if (!dropped.isEmpty() || make) {
                s.execute("SET LOCAL lock_timeout = '" + PRUNE_LOCK_TIMEOUT + "'");
                try {
                    s.execute("LOCK TABLE bus_messages IN ACCESS EXCLUSIVE MODE");
                } catch (SQLException e) {
                    if (!LOCK_NOT_AVAILABLE.equals(e.getSQLState())) {
                        throw e;
                    }
                    c.rollback();
                    return 0;
                }
                if (!dropped.isEmpty()) {
                    s.execute("DROP TABLE " + String.join(", ", dropped.stream().map(k -> "bus_messages_" + k).toList()));
                }
                if (make) {
                    s.execute("CREATE TABLE bus_messages_" + (now + 1) + " PARTITION OF bus_messages FOR VALUES FROM ("
                            + (now + 1) * PARTITION_IDS + ") TO (" + (now + 2) * PARTITION_IDS + ")");
                }
            }
            s.executeUpdate("DELETE FROM bus_socials s USING accounts a WHERE a.id = s.account_id AND a.socials_version >= s.id");
        }
        return pruned;
    }

    /** Whether {@code lock}, a try of an advisory lock, took it. */
    private static boolean locked(Connection c, String lock) throws SQLException {
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery(lock)) {
            rs.next();
            return rs.getBoolean(1);
        }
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

    /**
     * What was posted and not yet written: the queue the writer takes, in order, and the messages held behind it, each
     * under its kind, key and scope. {@code bytes} counts both and the batch the writer took until it is written. Under
     * its own lock.
     */
    static final class Pending {
        private ArrayDeque<Message> queue = new ArrayDeque<>();
        private final List<Message> held = new ArrayList<>();
        private final Map<HeldKey, Integer> heldAt = new HashMap<>();
        long bytes;

        private record HeldKey(int kind, long key, int scope) {}

        /** A message's share of the backlog: its body and what holds it. */
        static long size(Message m) {
            return m.body().length + 64;
        }

        void post(Message m) {
            release();
            aheadOfHeld(m);
        }

        void aheadOfHeld(Message m) {
            bytes += size(m);
            queue.add(m);
        }

        /**
         * {@code m} held: in the place of the one held under its key at its epoch, else after everything held, what was
         * held under its key at another epoch queued first.
         */
        void hold(Message m) {
            Message.Key k = m.key();
            HeldKey at = new HeldKey(m.kind(), k.key(), k.scope());
            Integer i = heldAt.get(at);
            if (i != null) {
                Message.Key h = held.get(i).key();
                if (h.epoch() == k.epoch() && !h.retire() && !k.retire()) {
                    bytes += size(m) - size(held.get(i));
                    held.set(i, m);
                    return;
                }
                release();
            }
            bytes += size(m);
            heldAt.put(at, held.size());
            held.add(m);
        }

        /** What is held, queued in its order; whether there was any. */
        boolean release() {
            if (held.isEmpty()) {
                return false;
            }
            queue.addAll(held);
            held.clear();
            heldAt.clear();
            return true;
        }

        /**
         * The queue's first {@link #WRITE_MESSAGES} messages and {@link #WRITE_BYTES} bytes, one at least, for the
         * writer, their bytes counted until {@link #written}. A queue taken whole is left a new one, so a spike's
         * capacity goes with it.
         */
        List<Message> take() {
            List<Message> batch = new ArrayList<>();
            long bytes = 0;
            for (Message m : queue) {
                if (batch.size() == WRITE_MESSAGES || !batch.isEmpty() && bytes + size(m) > WRITE_BYTES) {
                    break;
                }
                batch.add(m);
                bytes += size(m);
            }
            if (batch.size() == queue.size()) {
                queue = new ArrayDeque<>();
            } else {
                for (int i = 0; i < batch.size(); i++) {
                    queue.poll();
                }
            }
            return batch;
        }

        void written(List<Message> batch) {
            for (Message m : batch) {
                bytes -= size(m);
            }
        }
    }

    private final class PgEndpoint implements Endpoint {
        private final int world;
        private final long instance;
        private final Snapshot joined;
        private Pending pending = new Pending();
        /** {@link #pending}'s lock, which a post waiting for room in the backlog waits on. */
        private final Object pendingLock = new Object();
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
            if (queue(p -> {
                p.post(m);
                return true;
            })) {
                schedule();
            }
        }

        @Override
        public void hold(Message m) {
            if (mode == Mode.STEPPED) {
                post(m);
                return;
            }
            queue(p -> {
                p.hold(m);
                return false;
            });
        }

        @Override
        public void postAheadOfHeld(Message m) {
            if (queue(p -> {
                p.aheadOfHeld(m);
                return true;
            })) {
                schedule();
            }
        }

        @Override
        public void release() {
            if (queue(Pending::release)) {
                schedule();
            }
        }

        @Override
        public long backlog() {
            synchronized (pendingLock) {
                return pending.bytes;
            }
        }

        /**
         * {@code queue} run on what is pending, live once the backlog has room; nothing once this endpoint can write no
         * more. Whether it queued anything for the writer.
         */
        private boolean queue(java.util.function.Predicate<Pending> queue) {
            if (fenced || closed) {
                return false;
            }
            synchronized (pendingLock) {
                while (mode == Mode.LIVE && pending.bytes >= BACKLOG && !fenced && !closed) {
                    try {
                        pendingLock.wait(100);
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                        break;
                    }
                }
                return queue.test(pending);
            }
        }

        /** Live: the writer woken for what was queued, unless it is already due to run. */
        private void schedule() {
            if (mode == Mode.LIVE && scheduled.compareAndSet(false, true)) {
                writer.execute(() -> {
                    scheduled.set(false);
                    writeLive();
                });
            }
        }

        /** {@code batch} is off the backlog: written, or dropped as the database refused it. */
        private void written(List<Message> batch) {
            synchronized (pendingLock) {
                pending.written(batch);
                pendingLock.notifyAll();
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
                        written(unwritten);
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
         * Writes the failed batch, or else the next of what is pending ({@link Pending#take}), in one transaction; false
         * when there was nothing. The batch's number goes to the sender's row in the same transaction, under the row lock
         * the reaper takes: asked again after a commit whose answer was lost, a batch whose number is there landed, and is
         * not written twice.
         */
        private boolean writeOnce() {
            if (unwritten.isEmpty()) {
                List<Message> batch;
                synchronized (pendingLock) {
                    batch = pending.take();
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
                synchronized (pendingLock) {
                    pending = new Pending();
                    pendingLock.notifyAll();
                }
            } else {
                written(batch);
            }
            return true;
        }

        @Override
        public CompletableFuture<Void> flush() {
            synchronized (pendingLock) {
                pending.release();
            }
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
            synchronized (pendingLock) {
                pendingLock.notifyAll();
            }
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
