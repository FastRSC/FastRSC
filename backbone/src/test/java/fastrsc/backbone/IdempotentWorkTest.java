package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.store.CacheKeys;
import java.sql.PreparedStatement;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

/**
 * {@link Database#idempotent}'s work runs again when the connection is lost after a statement that commits: each test
 * cuts the connection while a statement's trigger sleeps, the statement then commits on the server with its answer
 * lost, and the work runs again on a new connection.
 */
class IdempotentWorkTest {

    /** A plain insert, which is not idempotent: its row is there twice. */
    @Test
    void work_whose_answer_was_lost_runs_again() throws Exception {
        String url = Pg.fresh();
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort()); Database db = Pg.open(proxied(url, proxy), "idempotent plain")) {
            Pg.exec(url, "CREATE TABLE once (n integer)");
            stallFirstInsert(url, "once");
            AtomicInteger runs = new AtomicInteger();
            CompletableFuture<Void> done = CompletableFuture.runAsync(() -> db.idempotent(c -> {
                runs.incrementAndGet();
                try (PreparedStatement p = c.prepareStatement("INSERT INTO once VALUES (1)")) {
                    p.executeUpdate();
                }
                return null;
            }));
            cutWhileItSleeps(url, proxy);
            done.get(20, TimeUnit.SECONDS);
            assertTrue(runs.get() >= 2, "the work ran again: " + runs.get());
            // The first run's statement commits once its sleep ends, after the second run's.
            until(() -> Pg.one(url, "SELECT count(*) FROM once") == 2, "the insert, which committed, made again");
        }
    }

    /**
     * {@code CacheKeys.add}'s work, run twice so: the key is in the dictionary once, under the id this world holds. A
     * trigger before each insert counts the attempts, which the second run's conflict leaves uninserted.
     */
    @Test
    void a_cache_key_added_by_work_run_twice_is_there_once() throws Exception {
        String url = Pg.fresh();
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort()); Database db = Pg.open(proxied(url, proxy), "idempotent keys")) {
            Pg.exec(url, "CREATE SEQUENCE attempts");
            Pg.exec(url, "CREATE FUNCTION attempt() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM nextval('attempts');"
                    + " RETURN NEW; END $$");
            Pg.exec(url, "CREATE TRIGGER attempt BEFORE INSERT ON cache_keys FOR EACH ROW WHEN (NEW.name = 'rerun_key')"
                    + " EXECUTE FUNCTION attempt()");
            stallFirstInsert(url, "cache_keys");
            CacheKeys keys = new CacheKeys(db);
            CompletableFuture<Void> done = CompletableFuture.runAsync(() -> keys.add(List.of("rerun_key")));
            cutWhileItSleeps(url, proxy);
            done.get(20, TimeUnit.SECONDS);
            assertEquals(2, Pg.one(url, "SELECT last_value FROM attempts"), "the work ran twice");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM cache_keys WHERE name = 'rerun_key'"));
            assertEquals(Pg.one(url, "SELECT id FROM cache_keys WHERE name = 'rerun_key'"), keys.id("rerun_key"));
        }
    }

    private static String proxied(String url, TcpProxy proxy) {
        return Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1));
    }

    /** The first row inserted into {@code table} sleeps two seconds in its statement, before that statement commits. */
    private static void stallFirstInsert(String url, String table) {
        Pg.exec(url, "CREATE SEQUENCE stalls");
        Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                + " IF nextval('stalls') = 1 THEN PERFORM pg_sleep(2); END IF; RETURN NULL; END $$");
        Pg.exec(url, "CREATE TRIGGER stall AFTER INSERT ON " + table + " FOR EACH ROW EXECUTE FUNCTION stall()");
    }

    /** Every connection through the proxy closed while the statement sleeps, and new ones let through again. */
    private static void cutWhileItSleeps(String url, TcpProxy proxy) throws InterruptedException {
        until(() -> sleeping(url) > 0, "the statement sleeps");
        proxy.partition();
        proxy.heal();
    }

    private static long sleeping(String url) {
        return Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()");
    }

    private static void until(java.util.function.BooleanSupplier done, String what) throws InterruptedException {
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (!done.getAsBoolean()) {
            assertTrue(System.nanoTime() < deadline, what);
            Thread.sleep(20);
        }
    }
}
