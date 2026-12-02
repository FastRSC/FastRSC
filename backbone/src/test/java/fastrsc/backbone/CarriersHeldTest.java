package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * Every carrier of the JVM's virtual threads held for three expiries, as a realm's network threads can hold them, beside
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
        d.defineRealm(Fixtures.AUTHENTIC);
        return d;
    }

    @Test
    void a_world_beats_on_while_every_carrier_is_held() throws Exception {
        String url = Pg.fresh();
        try (Deployment held = deployment(url, "held"); Deployment reaper = deployment(url, "reaper")) {
            WorldNode one = held.register(1, "One", Fixtures.AUTHENTIC, false);
            WorldNode two = reaper.register(2, "Two", Fixtures.AUTHENTIC, false);
            one.startHeartbeat(BEAT);
            two.startHeartbeat(BEAT);
            // Past the reaper's first expiry, when it reaps any world gone stale.
            Thread.sleep(EXPIRY.toMillis() + BEAT.toMillis());
            assertTrue(two.reaps(), "the reaper is armed");

            // More spinners than carriers, the scheduler's spare carriers too: none yields until the hold ends.
            int carriers = Integer.getInteger("jdk.virtualThreadScheduler.parallelism", Runtime.getRuntime().availableProcessors());
            long until = System.nanoTime() + EXPIRY.multipliedBy(3).toNanos();
            List<Thread> spinners = new ArrayList<>();
            for (int i = 0; i < 2 * carriers + 4; i++) {
                spinners.add(Thread.ofVirtual().start(() -> {
                    while (System.nanoTime() < until) {
                        Thread.onSpinWait();
                    }
                }));
            }
            double stalest = 0;
            while (System.nanoTime() < until) {
                stalest = Math.max(stalest, Pg.one(url, "SELECT (extract(epoch FROM now() - heartbeat) * 1000)::bigint FROM worlds WHERE number = 1")
                        / 1000.0);
                Thread.sleep(200);
            }
            for (Thread t : spinners) {
                t.join();
            }
            Thread.sleep(2 * BEAT.toMillis());

            assertTrue(stalest < EXPIRY.toMillis() / 1000.0 / 2, "world One beat through the hold; its stalest heartbeat was " + stalest + " s old");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 1 AND up"), "world One was not reaped");
            assertFalse(one.fenced(), "world One is not fenced");
            one.close();
            two.close();
        }
    }
}
