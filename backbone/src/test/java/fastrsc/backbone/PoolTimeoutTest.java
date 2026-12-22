package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.zaxxer.hikari.HikariDataSource;
import com.zaxxer.hikari.metrics.IMetricsTracker;
import fastrsc.embeddedpg.HeldPort;
import java.sql.Connection;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

/**
 * A call that times out waiting for one of the pool's connections, every one in use, is a {@link Database.PoolTimeout},
 * never a lost connection: under {@link Database.Config#withPoolWaitOnce} it is thrown after one wait, and otherwise
 * waited again as a lost connection's call runs again. A server out of reach is still a lost connection.
 */
class PoolTimeoutTest {

    private static final Duration WAIT = Duration.ofMillis(300);

    private static Database.Config oneConnection(String url) {
        return Database.Config.of(url, "postgres", null, "pool timeout").withPool(1).withTimeouts(WAIT, Duration.ofSeconds(10));
    }

    /** The failure of a call while the pool's only connection is held, and how many times it waited for one. */
    private static Database.DatabaseException busy(Database db, int[] waits) throws Exception {
        AtomicInteger timedOut = new AtomicInteger();
        var pool = Database.class.getDeclaredField("pool");
        pool.setAccessible(true);
        ((HikariDataSource) pool.get(db)).setMetricsTrackerFactory((name, stats) -> new IMetricsTracker() {
            @Override
            public void recordConnectionTimeout() {
                timedOut.incrementAndGet();
            }
        });
        try (Connection _ = db.connection()) {
            Database.DatabaseException e = assertThrows(Database.DatabaseException.class, () -> db.tx(c -> 1));
            waits[0] = timedOut.get();
            return e;
        }
    }

    @Test
    void a_pool_wait_once_timeout_is_thrown_after_one_wait_and_is_not_a_lost_connection() throws Exception {
        String url = Pg.fresh();
        try (Database db = Database.open(oneConnection(url).withPoolWaitOnce())) {
            int[] waits = {0};
            Database.DatabaseException e = busy(db, waits);

            Database.PoolTimeout timeout = assertInstanceOf(Database.PoolTimeout.class, e.sql());
            assertEquals(1, timeout.inUse());
            assertEquals(1, timeout.size());
            assertEquals(WAIT, timeout.waited());
            assertTrue(Database.poolTimeout(e));
            assertFalse(Database.connectionLost(e), "the server answers");
            assertEquals(1, waits[0], "one wait");
            assertEquals(1, (int) db.tx(c -> 1), "the pool serves again once a connection is free");
        }
    }

    @Test
    void a_pool_timeout_is_waited_again_by_default() throws Exception {
        String url = Pg.fresh();
        try (Database db = Database.open(oneConnection(url))) {
            int[] waits = {0};
            Database.DatabaseException e = busy(db, waits);

            assertInstanceOf(Database.PoolTimeout.class, e.sql());
            assertFalse(Database.connectionLost(e));
            assertEquals(3, waits[0], "three waits");
        }
    }

    @Test
    void a_server_out_of_reach_is_a_lost_connection_and_no_pool_timeout() throws Exception {
        int port = HeldPort.forTheJvm();
        try (Database db = Database.reader(oneConnection(Pg.url(port, "nowhere")).withPoolWaitOnce())) {
            Database.DatabaseException e = assertThrows(Database.DatabaseException.class, () -> db.tx(c -> 1));

            assertFalse(Database.poolTimeout(e), e.toString());
            assertTrue(Database.connectionLost(e), e.toString());
        }
    }
}
