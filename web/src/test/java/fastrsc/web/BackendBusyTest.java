package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Operator;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.SQLException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The website's calls with every connection of its pool in use ({@link Backend.Busy}): each fails alone, after one wait
 * on the pool, and the next call runs, while a busy pool is logged at most a line a second with the pool's state and its
 * longest call. A database out of reach still fails the calls after it at once for {@link Backend#RETRY_NANOS}.
 */
class BackendBusyTest {

    private static final Duration WAIT = Duration.ofMillis(300);

    @TempDir
    Path dir;

    private WebFixture f;
    private Operator op;
    private final ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor();
    private final List<Thread> holders = new ArrayList<>();
    private final CountDownLatch release = new CountDownLatch(1);

    @AfterEach
    void down() throws Exception {
        release.countDown();
        for (Thread t : holders) {
            t.join();
        }
        timer.shutdownNow();
        if (op != null) {
            op.close();
        }
        if (f != null) {
            f.close();
        }
    }

    /** A backend over the fixture's database (a pool of 2), a pool's wait thrown after {@link #WAIT}. */
    private Backend backend(List<String> busy, AtomicLong clock) throws Exception {
        f = new WebFixture(dir);
        op = Operator.open(f.operatorProperties, Files.createDirectories(dir.resolve("backend-scratch")), WAIT);
        Backend b = new Backend(() -> op, o -> {}, line -> {}, busy::add, clock::get);
        b.start(timer);
        return b;
    }

    /** Holds one of the pool's connections on a thread named {@code name} until the test ends. */
    private void hold(Backend b, String name, CountDownLatch held) {
        holders.add(Thread.ofPlatform().name(name).start(() -> b.call(o -> o.deployment().db().tx(c -> {
            held.countDown();
            try {
                release.await();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            return null;
        }))));
    }

    @Test
    void aCallOnABusyPoolFailsAloneAfterOneWaitAndIsLoggedAtMostOnceASecond() throws Exception {
        List<String> busy = new CopyOnWriteArrayList<>();
        AtomicLong clock = new AtomicLong(0);
        Backend b = backend(busy, clock);
        CountDownLatch held = new CountDownLatch(2);
        hold(b, "holder-1", held);
        hold(b, "holder-2", held);
        assertTrue(held.await(10, TimeUnit.SECONDS));

        long t0 = System.nanoTime();
        Backend.Busy first = assertThrows(Backend.Busy.class, () -> b.call(o -> o.deployment().db().tx(c -> 1)));
        long tookMs = (System.nanoTime() - t0) / 1_000_000;
        assertTrue(tookMs < 2 * WAIT.toMillis(), "one wait on the pool, no retries: " + tookMs + " ms");
        assertInstanceOf(Backend.Unavailable.class, first, "answered as the database unavailable: a 503");
        assertTrue(b.available(), "no window of calls failing at once");
        assertEquals(1, busy.size(), busy.toString());
        assertTrue(busy.getFirst().matches("database pool busy: 2 of 2 in use, \\d+ waiting; "
                        + Pattern.quote(Thread.currentThread().getName())
                        + " gave up after 300 ms; longest call \\d+ ms, holder-[12]"),
                busy.getFirst());

        assertThrows(Backend.Busy.class, () -> b.call(o -> o.deployment().db().tx(c -> 1)));
        assertEquals(1, busy.size(), "within the second: not logged");
        clock.addAndGet(Backend.BUSY_LINE_NANOS);
        assertThrows(Backend.Busy.class, () -> b.call(o -> o.deployment().db().tx(c -> 1)));
        assertEquals(2, busy.size(), busy.toString());
        assertTrue(busy.get(1).endsWith("; 1 more since the last line"), busy.get(1));

        release.countDown();
        for (Thread t : holders) {
            t.join();
        }
        assertEquals(1, (int) b.call(o -> o.deployment().db().tx(c -> 1)), "the next call runs at once");
    }

    @Test
    void aLostConnectionStillFailsTheCallsAfterItAtOnce() throws Exception {
        List<String> busy = new CopyOnWriteArrayList<>();
        AtomicLong clock = new AtomicLong(0);
        Backend b = backend(busy, clock);

        Backend.Unavailable lost = assertThrows(Backend.Unavailable.class, () -> b.call(o -> {
            throw new Database.DatabaseException(new SQLException("the server closed the connection", "08006"));
        }));
        assertFalse(lost instanceof Backend.Busy);
        assertFalse(b.available(), "calls fail at once for a while");
        assertThrows(Backend.Unavailable.class, () -> b.call(o -> 1));
        clock.addAndGet(Backend.RETRY_NANOS);
        assertEquals(1, (int) b.call(o -> o.deployment().db().tx(c -> 1)), "tried again after the window");
        assertEquals(List.of(), busy);
    }
}
