package fastrsc.backbone;

import com.zaxxer.hikari.HikariConfig;
import com.zaxxer.hikari.HikariDataSource;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.SQLFeatureNotSupportedException;
import java.sql.SQLTransientConnectionException;
import java.sql.Statement;
import java.time.Duration;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.function.Consumer;
import java.util.logging.Logger;
import javax.sql.DataSource;

/**
 * A deployment's Postgres: a pool of connections with the driver's statement cache and batch rewriting, transactions
 * that retry on a deadlock or serialization failure, connections of their own for listeners, and the schema's
 * migrations. Every call blocks; callers run it off any game thread.
 */
public final class Database implements AutoCloseable {

    /** The migrations, in order: each runs once; those a boot finds missing run in one transaction. */
    static final List<String> MIGRATIONS = List.of("V1__schema", "V2__map_sessions", "V3__handovers_indexes",
            "V4__login_columns_tail", "V5__game_log_packed", "V6__login_history", "V7__staff_reads", "V8__game_log_party",
            "V9__website_sessions", "V10__filter_words", "V12__skill_xp_bigint", "V13__users", "V14__realm_new_character",
            "V15__login_tokens", "V16__online_limit", "V17__see_private", "V18__launcher",
            "V19__ip_sanction_list_for_good", "V20__realm_names", "V21__public_handles", "V22__character_list",
            "V23__identity_cleanup", "V24__operator_sessions", "V25__account_recovery",
            "V26__world_links", "V27__staff_sorts", "V28__staff_edits", "V29__staff_auction",
            "V30__session_per_realm", "V31__online_limit_per_realm", "V32__map_token_keys", "V33__view_as",
            "V34__map_control", "V35__hosted_tokens", "V36__hosted_memory", "V37__hosted_bots",
            "V38__hosted_migrations", "V39__hosted_bot_address", "V40__operator_session_label",
            "V41__hosted_owner_notify", "V42__hosted_bot_status", "V43__hosted_bot_updates", "V44__hosted_bot_idle",
            "V45__socials_versions", "V46__hosted_memory_kept", "V47__bus_partitions");
    /** The advisory lock key migrations take, so JVMs booting together migrate once. */
    static final long MIGRATION_LOCK = 0x6661_7374_7273_6331L;
    private static final int RETRIES = 3;

    /**
     * Where a deployment's database is and how its connections behave.
     *
     * @param poolSize the pool's connections
     * @param connectTimeout how long a connection is waited for, from the pool or the server
     * @param socketTimeout how long a statement's reply is waited for before the connection is given up; zero waits
     *     forever
     * @param poolWaitRetried whether a call that waited {@code connectTimeout} for one of the pool's connections, every
     *     one in use, waits again, as a lost connection's call runs again; false throws {@link PoolTimeout} at once
     */
    public record Config(String url, String user, String password, String applicationName, int poolSize,
            Duration connectTimeout, Duration socketTimeout, boolean poolWaitRetried) {

        public static Config of(String url, String user, String password, String applicationName) {
            return new Config(url, user, password, applicationName, 8, Duration.ofSeconds(5), Duration.ofSeconds(30), true);
        }

        public Config withPool(int size) {
            return new Config(url, user, password, applicationName, size, connectTimeout, socketTimeout, poolWaitRetried);
        }

        public Config withTimeouts(Duration connect, Duration socket) {
            return new Config(url, user, password, applicationName, poolSize, connect, socket, poolWaitRetried);
        }

        /** This config, a call that times out waiting for one of the pool's connections thrown at once. */
        public Config withPoolWaitOnce() {
            return new Config(url, user, password, applicationName, poolSize, connectTimeout, socketTimeout, false);
        }
    }

    private final Config config;
    private final Properties properties;
    private final HikariDataSource pool;
    /** Set by {@link #close}: no connection outside the pool is opened or used after it, as the pool gives none. */
    private volatile boolean closed;

    private Database(Config config) {
        this.config = config;
        this.properties = properties(config);
        HikariConfig h = new HikariConfig();
        h.setDataSource(new DriverSource(config.url(), properties));
        h.setPoolName(config.applicationName());
        h.setMaximumPoolSize(config.poolSize());
        h.setMinimumIdle(1);
        h.setAutoCommit(false);
        h.setConnectionTimeout(Math.max(250, config.connectTimeout().toMillis()));
        h.setValidationTimeout(Math.max(250, Math.min(config.connectTimeout().toMillis(), 5_000)));
        h.setInitializationFailTimeout(-1);
        this.pool = new HikariDataSource(h);
    }

    /** Opens the pool and brings the schema up to date, each migration it runs and any wait for another's on standard out. */
    public static Database open(Config config) {
        return open(config, MIGRATIONS, System.out::println);
    }

    /**
     * A pool on {@code config}'s database that migrates nothing: for reads alone, from a replica, which takes no writes,
     * or as a pool of their own beside a deployment's, so heavy reads never wait for its connections.
     */
    public static Database reader(Config config) {
        return new Database(config);
    }

    /** {@link #open(Config)} with {@code migrations} for the schema's and {@code log} for its lines. */
    static Database open(Config config, List<String> migrations, Consumer<String> log) {
        Database db = new Database(config);
        try {
            db.migrate(migrations, log);
        } catch (RuntimeException e) {
            db.close();
            throw e;
        }
        return db;
    }

    public Config config() {
        return config;
    }

    private static Properties properties(Config c) {
        Properties p = new Properties();
        p.setProperty("user", c.user());
        if (c.password() != null) {
            p.setProperty("password", c.password());
        }
        p.setProperty("ApplicationName", c.applicationName());
        // A statement used three times is prepared on the server, and the driver keeps up to 512 per connection.
        p.setProperty("prepareThreshold", "3");
        p.setProperty("preparedStatementCacheQueries", "512");
        // A batch of inserts goes as one multi-row insert.
        p.setProperty("reWriteBatchedInserts", "true");
        p.setProperty("tcpKeepAlive", "true");
        p.setProperty("connectTimeout", Long.toString(Math.max(1, c.connectTimeout().toSeconds())));
        p.setProperty("socketTimeout", Long.toString(c.socketTimeout().toSeconds()));
        return p;
    }

    /**
     * A pooled connection, auto-commit off. Throws {@link PoolTimeout} when it waited the config's {@code connectTimeout}
     * with every connection in use, and the pool's last try at a new one did not fail.
     */
    public Connection connection() throws SQLException {
        try {
            return pool.getConnection();
        } catch (SQLTransientConnectionException e) {
            // Hikari's timeout carries the pool's last failure to connect as its cause; with none, the server answers
            // and the pool's connections are all in use.
            if (e.getCause() != null || e.getSQLState() != null) {
                throw e;
            }
            var bean = pool.getHikariPoolMXBean();
            throw bean == null
                    ? e
                    : new PoolTimeout(e, bean.getActiveConnections(), bean.getTotalConnections(),
                            bean.getThreadsAwaitingConnection(), config.connectTimeout());
        }
    }

    /**
     * A call that waited {@code waited} for one of the pool's connections, {@code inUse} of its {@code size} in use and
     * {@code waiting} others waiting, as the wait ended. Not a lost connection ({@link #connectionLost}): the server
     * answers.
     */
    public static final class PoolTimeout extends SQLTransientConnectionException {
        private final int inUse;
        private final int size;
        private final int waiting;
        private final Duration waited;

        PoolTimeout(SQLTransientConnectionException hikari, int inUse, int size, int waiting, Duration waited) {
            super(hikari.getMessage());
            setStackTrace(hikari.getStackTrace());
            this.inUse = inUse;
            this.size = size;
            this.waiting = waiting;
            this.waited = waited;
        }

        public int inUse() {
            return inUse;
        }

        public int size() {
            return size;
        }

        public int waiting() {
            return waiting;
        }

        public Duration waited() {
            return waited;
        }
    }

    /** A connection of its own, outside the pool and auto-committing, named {@code name} in {@code pg_stat_activity}. */
    public Connection dedicated(String name) throws SQLException {
        refuseClosed();
        Properties p = new Properties();
        p.putAll(properties);
        p.setProperty("ApplicationName", config.applicationName() + " " + name);
        // The driver directly: DriverManager looks drivers up by the caller's class loader, which in an embedded
        // server is the host's.
        Connection c = new org.postgresql.Driver().connect(config.url(), p);
        if (c == null) {
            throw new SQLException("not a Postgres URL: " + config.url());
        }
        return c;
    }

    /** Work inside one transaction. */
    @FunctionalInterface
    public interface Work<T> {
        T run(Connection c) throws SQLException;
    }

    /**
     * Runs {@code work} in a read-committed transaction and commits it; on a deadlock or a serialization failure, or a
     * connection lost before the commit was sent (so the server rolled it back), the whole transaction runs again, up to
     * three times. Any other failure rolls back and is thrown. Read committed is every connection's level already, so
     * nothing is sent to set it.
     */
    public <T> T tx(Work<T> work) {
        return transaction(work, false, false);
    }

    /**
     * Runs {@code work} in a read-only repeatable-read transaction: every statement sees one snapshot. The level is the
     * transaction's own, set by its first statement, so the connection's is never changed and changed back.
     */
    public <T> T snapshot(Work<T> work) {
        return transaction(work, true, false);
    }

    /**
     * Runs {@code work} with each statement committed as it runs, one round trip each and no commit after: for one
     * statement, which is a snapshot by itself.
     *
     * <p>{@code work} must be idempotent: on a deadlock, a serialization failure or a lost connection it runs again
     * from its start, up to three times, and every statement it ran before is committed by then, a write whose commit
     * landed with its answer lost included. So it writes only what a second run leaves as the first left it (an insert
     * {@code ON CONFLICT DO NOTHING} and the read of what is there, as {@code CacheKeys.add}), builds what it returns
     * afresh in each run, and outside the database sets nothing but what a second run sets to the same value: no count,
     * no list it appends to, no message posted. Work that must not run twice is a {@link #tx}, whose commit is never
     * asked again.
     */
    public <T> T idempotent(Work<T> work) {
        for (int attempt = 1; ; attempt++) {
            try (Connection c = connection()) {
                c.setAutoCommit(true);
                try {
                    return work.run(c);
                } finally {
                    c.setAutoCommit(false);
                }
            } catch (SQLException e) {
                if (attempt < RETRIES && (retryable(e) || connectionLost(e) || waitAgain(e))) {
                    continue;
                }
                throw new DatabaseException(e);
            }
        }
    }

    /**
     * @param unbounded the connection's network timeout lifted for the transaction, its commit included, and put back
     *     before the connection returns to the pool
     */
    private <T> T transaction(Work<T> work, boolean snapshot, boolean unbounded) {
        for (int attempt = 1; ; attempt++) {
            boolean committing = false;
            try (Connection c = connection()) {
                int timeout = unbounded ? c.getNetworkTimeout() : 0;
                if (unbounded) {
                    c.setNetworkTimeout(Runnable::run, 0);
                }
                try {
                    if (snapshot) {
                        try (Statement s = c.createStatement()) {
                            s.execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY");
                        }
                    }
                    T t = work.run(c);
                    committing = true;
                    c.commit();
                    return t;
                } catch (SQLException | RuntimeException e) {
                    rollback(c);
                    throw e;
                } finally {
                    if (unbounded && !c.isClosed()) {
                        c.setNetworkTimeout(Runnable::run, timeout);
                    }
                }
            } catch (SQLException e) {
                if (attempt < RETRIES && (retryable(e) || !committing && connectionLost(e) || waitAgain(e))) {
                    continue;
                }
                throw new DatabaseException(e);
            }
        }
    }

    private static void rollback(Connection c) {
        try {
            c.rollback();
        } catch (SQLException ignored) {
            // the failure that caused the rollback is the one reported
        }
    }

    /** A connection of its own for one thread's calls, named {@code name} in {@code pg_stat_activity}. */
    public Own own(String name) {
        return new Own(name, null);
    }

    /** {@link #own(String)}, each connection it opens first running {@code setting} ({@code SET …}, the session's). */
    public Own own(String name, String setting) {
        return new Own(name, setting);
    }

    /**
     * A connection of its own for one thread's calls, outside the pool, so no other work waits for it or takes it:
     * opened at its first use and again once the server ended it or it was lost, and checked before use after it has
     * been idle a while, as the pool checks its connections.
     */
    public final class Own implements AutoCloseable {
        private static final long IDLE_NANOS = 10_000_000_000L;
        private final String name;
        private final String setting;
        private Connection c;
        private long used;
        private long opens;

        private Own(String name, String setting) {
            this.name = name;
            this.setting = setting;
        }

        /** {@code work} in one read-committed transaction, as {@link Database#tx} runs it. */
        public <T> T tx(Work<T> work) {
            return run(work, false);
        }

        /**
         * {@code work} with each statement committed as it runs, one round trip each: for one statement, which is a
         * snapshot by itself and its own transaction. On a deadlock or a serialization failure it runs again from its
         * start, the statements before the one that failed committed, so work of more than one statement must be
         * idempotent, as {@link Database#idempotent}'s; a lost connection is thrown, never run again.
         */
        public <T> T autoCommit(Work<T> work) {
            return run(work, true);
        }

        private Connection open() throws SQLException {
            if (closed) {
                if (c != null) {
                    closeQuietly();
                }
                refuseClosed();
            }
            if (c != null && (c.isClosed() || System.nanoTime() - used > IDLE_NANOS && !c.isValid(5))) {
                closeQuietly();
            }
            if (c == null) {
                opens++;
                c = dedicated(name);
                if (setting != null) {
                    try (Statement s = c.createStatement()) {
                        s.execute(setting);
                    }
                }
                c.setAutoCommit(false);
            }
            return c;
        }

        private <T> T run(Work<T> work, boolean autoCommit) {
            for (int attempt = 1; ; attempt++) {
                boolean committing = false;
                try {
                    Connection at = open();
                    at.setAutoCommit(autoCommit);
                    try {
                        T t = work.run(at);
                        if (!autoCommit) {
                            committing = true;
                            at.commit();
                        }
                        return t;
                    } catch (SQLException | RuntimeException e) {
                        if (!autoCommit && !at.isClosed()) {
                            rollback(at);
                        }
                        throw e;
                    } finally {
                        used = System.nanoTime();
                        if (at.isClosed()) {
                            closeQuietly();
                        }
                    }
                } catch (SQLException e) {
                    if (attempt < RETRIES && (retryable(e) || !autoCommit && !committing && connectionLost(e))) {
                        continue;
                    }
                    throw new DatabaseException(e);
                }
            }
        }

        /**
         * How many connections this has opened. Read on the thread that runs its calls: unchanged across two of them, they
         * ran on one connection, so on one run of the server, which a crash of it would have ended.
         */
        public long opened() {
            return opens;
        }

        private void closeQuietly() {
            try {
                c.close();
            } catch (SQLException ignored) {
                // a connection given up on
            }
            c = null;
        }

        @Override
        public void close() {
            if (c != null) {
                closeQuietly();
            }
        }
    }

    /** 40001 serialization failure, 40P01 deadlock detected. */
    private static boolean retryable(SQLException e) {
        String state = e.getSQLState();
        return "40001".equals(state) || "40P01".equals(state);
    }

    /** Whether {@code e} is a {@link PoolTimeout} this pool waits again after. */
    private boolean waitAgain(SQLException e) {
        return e instanceof PoolTimeout && config.poolWaitRetried();
    }

    /** Whether {@code e} is, or was caused by, a {@link PoolTimeout}. */
    public static boolean poolTimeout(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof PoolTimeout) {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether {@code e} is the connection failing rather than the statement: SQL state class 08, or no state; never a
     * {@link PoolTimeout}.
     */
    public static boolean connectionLost(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof PoolTimeout) {
                return false;
            }
            if (t instanceof SQLException s) {
                String state = s.getSQLState();
                if (state == null || state.startsWith("08")) {
                    return true;
                }
            }
        }
        return false;
    }

    /** A database call that failed; its cause is the driver's exception. */
    public static final class DatabaseException extends RuntimeException {
        public DatabaseException(SQLException cause) {
            super(cause.getMessage(), cause);
        }

        public SQLException sql() {
            return (SQLException) getCause();
        }
    }

    // ---- migrations ----

    /**
     * Migrates in one transaction free of the socket timeout: a migration rewriting a large table, and the wait for
     * another JVM's, take as long as they take.
     */
    private void migrate(List<String> migrations, Consumer<String> log) {
        transaction(c -> {
            migrate(c, migrations, log);
            return null;
        }, false, true);
    }

    /**
     * Brings the schema in {@code c}'s database up to date, inside {@code c}'s transaction. Each migration is recorded
     * with the SHA-256 of its text; one recorded without (by a jar from before the column) takes this jar's.
     *
     * @throws SchemaMismatch when the schema holds a migration this jar does not have, or one whose text differs from
     *     this jar's; nothing is changed
     */
    private static void migrate(Connection c, List<String> migrations, Consumer<String> log) throws SQLException {
        Map<String, String> applied = new HashMap<>();
        try (Statement s = c.createStatement()) {
            lock(s, log);
            s.execute("CREATE TABLE IF NOT EXISTS schema_migrations (name text PRIMARY KEY,"
                    + " applied_at timestamptz NOT NULL DEFAULT now(), checksum text)");
            s.execute("ALTER TABLE schema_migrations ADD COLUMN IF NOT EXISTS checksum text");
            try (ResultSet rs = s.executeQuery("SELECT name, checksum FROM schema_migrations")) {
                while (rs.next()) {
                    applied.put(rs.getString(1), rs.getString(2));
                }
            }
        }
        List<String> unknown = applied.keySet().stream().filter(name -> !migrations.contains(name)).sorted().toList();
        if (!unknown.isEmpty()) {
            throw new SchemaMismatch("the database's schema holds " + String.join(", ", unknown) + ", which this jar does not"
                    + " have (its last is " + migrations.getLast() + "): a newer jar migrated this database, and this one"
                    + " would read and write its rows wrongly. Run the newer jar, or restore the database from before it.");
        }
        for (String name : migrations) {
            String checksum = checksum(script(name));
            if (!applied.containsKey(name)) {
                log.accept("migrating " + name);
                long start = System.nanoTime();
                try (Statement s = c.createStatement()) {
                    s.execute(script(name));
                }
                try (PreparedStatement p = c.prepareStatement("INSERT INTO schema_migrations (name, checksum) VALUES (?, ?)")) {
                    p.setString(1, name);
                    p.setString(2, checksum);
                    p.executeUpdate();
                }
                log.accept("migrated " + name + " in " + seconds(start));
            } else if (applied.get(name) == null) {
                try (PreparedStatement p = c.prepareStatement("UPDATE schema_migrations SET checksum = ? WHERE name = ?")) {
                    p.setString(1, checksum);
                    p.setString(2, name);
                    p.executeUpdate();
                }
            } else if (!applied.get(name).equals(checksum)) {
                throw new SchemaMismatch("migration " + name + " was applied to the database with another text than this"
                        + " jar's (SHA-256 " + applied.get(name) + " there, " + checksum + " here): the schema is not the"
                        + " one this jar expects. A migration that has run is never edited; a change is a new migration.");
            }
        }
    }

    /** Takes the migration lock for {@code s}'s transaction, saying so when another session holds it. */
    private static void lock(Statement s, Consumer<String> log) throws SQLException {
        try (ResultSet rs = s.executeQuery("SELECT pg_try_advisory_xact_lock(" + MIGRATION_LOCK + ")")) {
            rs.next();
            if (rs.getBoolean(1)) {
                return;
            }
        }
        // A bigint advisory key is in pg_locks as its high half in classid, its low half in objid and objsubid 1.
        String holder = "";
        try (ResultSet rs = s.executeQuery("SELECT a.application_name, a.pid FROM pg_locks l JOIN pg_stat_activity a"
                + " ON a.pid = l.pid WHERE l.locktype = 'advisory' AND l.granted"
                + " AND l.database = (SELECT oid FROM pg_database WHERE datname = current_database())"
                + " AND l.classid = " + (MIGRATION_LOCK >>> 32) + " AND l.objid = " + (MIGRATION_LOCK & 0xFFFF_FFFFL)
                + " AND l.objsubid = 1")) {
            if (rs.next()) {
                holder = ", which " + rs.getString(1) + " (pid " + rs.getInt(2) + ") holds";
            }
        }
        log.accept("waiting for the schema migration lock" + holder);
        long start = System.nanoTime();
        s.execute("SELECT pg_advisory_xact_lock(" + MIGRATION_LOCK + ")");
        log.accept("took the schema migration lock after " + seconds(start));
    }

    private static String seconds(long startNanos) {
        return String.format(java.util.Locale.ROOT, "%.1f s", (System.nanoTime() - startNanos) / 1e9);
    }

    /** The database's schema is not one this jar can run on. */
    public static final class SchemaMismatch extends RuntimeException {
        public SchemaMismatch(String message) {
            super(message);
        }
    }

    /** The SHA-256 of {@code script} in hex, its line ends read as line feeds so a checkout's line ends do not change it. */
    static String checksum(String script) {
        try {
            return java.util.HexFormat.of().formatHex(java.security.MessageDigest.getInstance("SHA-256")
                    .digest(script.replace("\r\n", "\n").getBytes(StandardCharsets.UTF_8)));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    // ---- scratch databases: tests and replays ----

    /**
     * A new database on {@code server} (a connection to any of its databases, usually {@code postgres}) holding the
     * schema as it stands and nothing else: a clone of the schema's template, which the first call on that server makes
     * and later calls share. Every sequence starts afresh, so a scratch database gives ids as a new deployment does.
     *
     * @param prefix the new database's name begins with it: lower-case letters, digits and underscores
     * @return the new database, as {@code server} with its database replaced
     */
    public static Config scratch(Config server, String prefix) {
        if (!prefix.matches("[a-z][a-z0-9_]{0,30}")) {
            throw new IllegalArgumentException("not a database name prefix: " + prefix);
        }
        String template = templateName();
        String name = prefix + "_" + ProcessHandle.current().pid() + "_" + Long.toHexString(SCRATCH.nextLong() & 0xFFFF_FFFF_FFFFL);
        try (Connection c = connect(server)) {
            c.setAutoCommit(true);
            try (Statement s = c.createStatement()) {
                s.execute("SELECT pg_advisory_lock(" + TEMPLATE_LOCK + ")");
                try {
                    if (!exists(c, template)) {
                        makeTemplate(c, server, template);
                    }
                } finally {
                    s.execute("SELECT pg_advisory_unlock(" + TEMPLATE_LOCK + ")");
                }
            }
            whileInUse(c, "CREATE DATABASE " + name + " TEMPLATE " + template + " STRATEGY " + CLONE_STRATEGY);
        } catch (SQLException e) {
            throw new DatabaseException(e);
        }
        return new Config(onDatabase(server.url(), name), server.user(), server.password(), server.applicationName(),
                server.poolSize(), server.connectTimeout(), server.socketTimeout(), server.poolWaitRetried());
    }

    /** Drops {@code scratch}, a database {@link #scratch} made on {@code server}, ending any connection it still has. */
    public static void dropScratch(Config server, Config scratch) {
        String name = databaseOf(scratch.url());
        try (Connection c = connect(server); Statement s = c.createStatement()) {
            c.setAutoCommit(true);
            s.execute("DROP DATABASE IF EXISTS " + name + " WITH (FORCE)");
        } catch (SQLException e) {
            throw new DatabaseException(e);
        }
    }

    /**
     * How a scratch database is copied from its template. {@code FILE_COPY} copies the template's files and checkpoints
     * around the copy; {@code WAL_LOG} writes every block of the copy to the log.
     */
    private static final String CLONE_STRATEGY = "FILE_COPY";
    /** The advisory lock key the template's making takes, in the server's maintenance database. */
    private static final long TEMPLATE_LOCK = 0x6661_7374_7273_6332L;
    private static final java.security.SecureRandom SCRATCH = new java.security.SecureRandom();

    /** The schema's template: named by the migrations' text, so a schema with other migrations has a template of its own. */
    static String templateName() {
        try {
            java.security.MessageDigest sha = java.security.MessageDigest.getInstance("SHA-256");
            for (String name : MIGRATIONS) {
                sha.update(name.getBytes(StandardCharsets.UTF_8));
                sha.update((byte) 0);
                sha.update(script(name).getBytes(StandardCharsets.UTF_8));
                sha.update((byte) 0);
            }
            return "fastrsc_template_" + java.util.HexFormat.of().formatHex(sha.digest(), 0, 6);
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * Makes the template under another name and renames it once migrated, so a template that exists is whole; it then
     * takes no connections, which would stop a clone.
     */
    private static void makeTemplate(Connection c, Config server, String template) throws SQLException {
        String building = template + "_building";
        try (Statement s = c.createStatement()) {
            s.execute("DROP DATABASE IF EXISTS " + building + " WITH (FORCE)");
            s.execute("CREATE DATABASE " + building);
        }
        Config b = new Config(onDatabase(server.url(), building), server.user(), server.password(), server.applicationName(), 1,
                server.connectTimeout(), Duration.ZERO, server.poolWaitRetried());
        try (Connection m = connect(b)) {
            m.setAutoCommit(false);
            migrate(m, MIGRATIONS, line -> {});
            m.commit();
        }
        whileInUse(c, "ALTER DATABASE " + building + " RENAME TO " + template);
        try (Statement s = c.createStatement()) {
            s.execute("ALTER DATABASE " + template + " WITH IS_TEMPLATE true ALLOW_CONNECTIONS false");
        }
    }

    private static boolean exists(Connection c, String database) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM pg_database WHERE datname = ?")) {
            p.setString(1, database);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next();
            }
        }
    }

    /**
     * Runs {@code sql}, again while it fails because its database has a connection (55006): a backend whose client
     * has closed takes a moment to exit.
     */
    private static void whileInUse(Connection c, String sql) throws SQLException {
        for (int attempt = 1; ; attempt++) {
            try (Statement s = c.createStatement()) {
                s.execute(sql);
                return;
            } catch (SQLException e) {
                if (!"55006".equals(e.getSQLState()) || attempt == 100) {
                    throw e;
                }
            }
            try {
                Thread.sleep(50);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new SQLException("interrupted waiting for a database to be free", e);
            }
        }
    }

    /** A connection of its own to {@code config}'s database, outside any pool. */
    private static Connection connect(Config config) throws SQLException {
        Connection c = new org.postgresql.Driver().connect(config.url(), properties(config));
        if (c == null) {
            throw new SQLException("not a Postgres URL: " + config.url());
        }
        return c;
    }

    private static final java.util.regex.Pattern URL = java.util.regex.Pattern.compile("(jdbc:postgresql://[^/?]*/)([^?]*)(.*)");

    /** {@code url} with its database replaced by {@code database}. */
    static String onDatabase(String url, String database) {
        java.util.regex.Matcher m = URL.matcher(url);
        if (!m.matches()) {
            throw new IllegalArgumentException("not a jdbc:postgresql://host/database URL: " + url);
        }
        return m.group(1) + database + m.group(3);
    }

    static String databaseOf(String url) {
        java.util.regex.Matcher m = URL.matcher(url);
        if (!m.matches()) {
            throw new IllegalArgumentException("not a jdbc:postgresql://host/database URL: " + url);
        }
        return m.group(2);
    }

    private static String script(String name) {
        String path = "db/" + name + ".sql";
        try (InputStream in = Database.class.getResourceAsStream(path)) {
            if (in == null) {
                throw new IllegalStateException("migration " + path + " is not on the class path");
            }
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException("could not read migration " + path, e);
        }
    }

    @Override
    public void close() {
        closed = true;
        pool.close();
    }

    /**
     * Throws once the database is closed, as the closed pool does: with no SQL state, so the work that meets it takes the
     * database as out of reach ({@link fastrsc.server.persist.Unreachable}).
     */
    private void refuseClosed() throws SQLException {
        if (closed) {
            throw new SQLException(config.applicationName() + " - the database has been closed");
        }
    }

    /** The pool's source of new connections: the driver called directly, as {@link #dedicated} does. */
    private static final class DriverSource implements DataSource {
        private final String url;
        private final Properties properties;
        private final org.postgresql.Driver driver = new org.postgresql.Driver();

        DriverSource(String url, Properties properties) {
            this.url = url;
            this.properties = properties;
        }

        @Override
        public Connection getConnection() throws SQLException {
            Connection c = driver.connect(url, properties);
            if (c == null) {
                throw new SQLException("not a Postgres URL: " + url);
            }
            return c;
        }

        @Override
        public Connection getConnection(String user, String password) throws SQLException {
            return getConnection();
        }

        @Override
        public PrintWriter getLogWriter() {
            return null;
        }

        @Override
        public void setLogWriter(PrintWriter out) {}

        @Override
        public void setLoginTimeout(int seconds) {}

        @Override
        public int getLoginTimeout() {
            return 0;
        }

        @Override
        public Logger getParentLogger() throws SQLFeatureNotSupportedException {
            throw new SQLFeatureNotSupportedException();
        }

        @Override
        public <T> T unwrap(Class<T> iface) throws SQLException {
            throw new SQLException("not a wrapper");
        }

        @Override
        public boolean isWrapperFor(Class<?> iface) {
            return false;
        }
    }
}
