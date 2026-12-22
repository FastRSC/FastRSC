package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;

/**
 * Every carrier of the JVM's virtual threads held for two expiries, as a realm's network threads can hold them, beside
 * a world of another JVM's deployment that reaps: the held JVM's world beats on, from its platform thread, and is neither
 * reaped nor fenced.
 */
class CarriersHeldTest {

    private static final Duration EXPIRY = Duration.ofSeconds(3);
    private static final Duration BEAT = Duration.ofMillis(500);

    private static Deployment deployment(String url, String name) {
        Database db = Database.open(Database.Config.of(url, "postgres", null, name).withPool(3)
                .withTimeouts(Duration.ofSeconds(1), Duration.ofSeconds(5)));
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), EXPIRY, Duration.ofMinutes(10));
        d.defineRealm(Fixtures.RADIUM);
        return d;
    }

    /** How long the test waits for what must come before it calls the run hung: no claim on how fast anything is. */
    private static final long HANG_SECONDS = 60;

    /** World One's last heartbeat, microseconds of the epoch. */
    private static long heartbeat(String url) {
        return Pg.one(url, "SELECT (extract(epoch FROM heartbeat) * 1000000)::bigint FROM worlds WHERE number = 1");
    }

    private static void until(BooleanSupplier done, String what) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(HANG_SECONDS);
        while (!done.getAsBoolean()) {
            assertTrue(System.nanoTime() < end, what + ": not within " + HANG_SECONDS + " s");
            Thread.sleep(10);
        }
    }

    @Test
    void a_world_beats_on_while_every_carrier_is_held() throws Exception {
        String url = Pg.fresh();
        try (Deployment held = deployment(url, "held"); Deployment reaper = deployment(url, "reaper")) {
            WorldNode one = held.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = reaper.register(2, "Two", Fixtures.RADIUM, false);
            one.startHeartbeat(BEAT);
            two.startHeartbeat(BEAT);
            // Past the reaper's first expiry, when it reaps any world gone stale.
            until(two::reaps, "the reaper armed");

            // More spinners than carriers, the scheduler's spare carriers too: none yields until the hold ends, at least
            // two expiries and two of world One's beats from when every carrier is taken.
            int carriers = Integer.getInteger("jdk.virtualThreadScheduler.parallelism", Runtime.getRuntime().availableProcessors());
            AtomicInteger spinning = new AtomicInteger();
            AtomicBoolean hold = new AtomicBoolean(true);
            List<Thread> spinners = new ArrayList<>();
            for (int i = 0; i < 2 * carriers + 4; i++) {
                spinners.add(Thread.ofVirtual().start(() -> {
                    spinning.incrementAndGet();
                    while (hold.get()) {
                        Thread.onSpinWait();
                    }
                }));
            }
            until(() -> spinning.get() >= carriers, "every carrier held");
            long holdStart = System.nanoTime();
            long last = heartbeat(url);
            int beats = 0;
            while (beats < 2 || System.nanoTime() - holdStart < EXPIRY.multipliedBy(2).toNanos()) {
                assertTrue(System.nanoTime() - holdStart < TimeUnit.SECONDS.toNanos(HANG_SECONDS),
                        "world One beat " + beats + " times in " + HANG_SECONDS + " s with every carrier held");
                Thread.sleep(200);
                long beat = heartbeat(url);
                if (beat != last) {
                    beats++;
                    last = beat;
                }
            }
            hold.set(false);
            for (Thread t : spinners) {
                t.join();
            }
            Thread.sleep(2 * BEAT.toMillis());

            assertEquals(1, Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 1 AND up"), "world One was not reaped");
            assertFalse(one.fenced(), "world One is not fenced");
            one.close();
            two.close();
        }
    }
}
