package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.SocketTimeoutException;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * A boot's migration is not bound by the pool's socket timeout, neither its scripts nor its wait for another JVM's
 * migration lock, and every other statement on the pool still is.
 */
class MigrationTimeoutTest {

    /** The schema's migrations and a test one that sleeps two seconds (db/T1__sleeps_two_seconds.sql). */
    private static final List<String> SLOW = Stream.concat(Database.MIGRATIONS.stream(), Stream.of("T1__sleeps_two_seconds")).toList();

    private static Database.Config oneSecond(String url, String name) {
        return Database.Config.of(url, "postgres", null, name).withPool(1)
                .withTimeouts(Duration.ofSeconds(2), Duration.ofSeconds(1));
    }

    @Test
    void a_migration_longer_than_the_socket_timeout_runs() {
        String url = Pg.fresh();
        Pg.open(url, "first").close();
        List<String> log = new CopyOnWriteArrayList<>();

        Database.open(oneSecond(url, "slow"), SLOW, log::add).close();

        assertEquals(1, Pg.one(url, "SELECT count(*) FROM schema_migrations WHERE name = 'T1__sleeps_two_seconds'"));
        assertEquals("migrating T1__sleeps_two_seconds", log.get(0), log.toString());
        assertTrue(log.get(1).matches("migrated T1__sleeps_two_seconds in \\d+\\.\\d s") && seconds(log.get(1)) >= 2.0,
                "the script's two seconds, past the socket timeout's one: " + log);
        assertEquals(2, log.size(), log.toString());
    }

    @Test
    void a_boot_waits_past_the_socket_timeout_for_another_sessions_migration_lock() throws Exception {
        String url = Pg.fresh();
        Pg.open(url, "first").close();
        Properties p = new Properties();
        p.setProperty("user", "postgres");
        p.setProperty("ApplicationName", "holder");
        List<String> log = new CopyOnWriteArrayList<>();
        CountDownLatch waiting = new CountDownLatch(1);
        long hang = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
        try (Connection holder = new org.postgresql.Driver().connect(url, p); Statement s = holder.createStatement()) {
            holder.setAutoCommit(false);
            s.execute("SELECT pg_advisory_xact_lock(" + Database.MIGRATION_LOCK + ")");
            CompletableFuture<Void> boot = CompletableFuture.runAsync(() -> Database.open(oneSecond(url, "second"), Database.MIGRATIONS,
                    line -> {
                        log.add(line);
                        if (line.startsWith("waiting")) {
                            waiting.countDown();
                        }
                    }).close());
            assertTrue(waiting.await(10, TimeUnit.SECONDS), log.toString());
            while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE application_name = 'second' AND wait_event_type = 'Lock'") == 0) {
                assertTrue(System.nanoTime() < hang, "the boot never waited on the lock: " + log);
                Thread.sleep(10);
            }
            // Its wait timed from before it asked for the lock: held past the socket timeout from here.
            Thread.sleep(2_000);
            assertFalse(boot.isDone(), "the boot still waits, its socket timeout past");
            holder.commit();
            boot.get(10, TimeUnit.SECONDS);
        }

        assertTrue(log.get(0).matches("waiting for the schema migration lock, which holder \\(pid \\d+\\) holds"), log.toString());
        assertTrue(log.get(1).matches("took the schema migration lock after \\d+\\.\\d s") && seconds(log.get(1)) >= 2.0, log.toString());
        assertEquals(2, log.size(), log.toString());
    }

    /** The seconds a log line ends with, {@code "… 2.0 s"}. */
    private static double seconds(String line) {
        String[] w = line.split(" ");
        return Double.parseDouble(w[w.length - 2]);
    }

    @Test
    void the_pool_keeps_its_socket_timeout_after_a_migration() throws SQLException {
        String url = Pg.fresh();
        Pg.open(url, "first").close();

        try (Database db = Database.open(oneSecond(url, "slow"), SLOW, line -> {});
                Connection c = db.connection(); Statement s = c.createStatement()) {
            assertEquals(1_000, c.getNetworkTimeout());
            SQLException timedOut = assertThrows(SQLException.class, () -> s.execute("SELECT pg_sleep(2)"));
            assertTrue(timedOut.getCause() instanceof SocketTimeoutException, timedOut.toString());
        }
    }
}
