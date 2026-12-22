package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.RestartablePostgres;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.Unreachable;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletionException;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Postgres itself stopped for three expiries under the worlds of three JVMs' deployments, then started again
 * (docs/backbone.md, Outages): every instance's heartbeat is stale once it is back, yet the worlds whose heartbeats beat
 * on resume, none reaped, their sessions and epochs as they were, a save that met the outage written once the database
 * answers, and the bus carrying what a world posted during it. The third world died with the outage: its heartbeat
 * never comes back, and it is reaped an expiry after the others resumed, freeing its player's session.
 */
class OutageResumeTest {

    private static final Duration EXPIRY = Duration.ofSeconds(3);
    private static final Duration BEAT = Duration.ofMillis(500);

    private static Deployment deployment(String url, String name) {
        Database db = Database.open(Database.Config.of(url, "postgres", null, name).withPool(3)
                .withTimeouts(Duration.ofSeconds(1), Duration.ofSeconds(5)));
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), EXPIRY, Duration.ofMinutes(10));
        d.defineRealm(Fixtures.RADIUM);
        return d;
    }

    private static void await(BooleanSupplier done, Duration within, String what) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (!done.getAsBoolean()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("not within " + within + ": " + what);
            }
            Thread.sleep(50);
        }
    }

    private static boolean beatSince(String url, int world, double seconds) {
        try {
            return Pg.one(url, "SELECT count(*) FROM worlds WHERE number = " + world + " AND up AND heartbeat > now() - make_interval(secs => "
                    + seconds + ")") == 1;
        } catch (IllegalStateException e) {
            return false;
        }
    }

    private static List<String> bodies(Endpoint e) {
        List<String> out = new ArrayList<>();
        for (Endpoint.Delivery d : e.arrived()) {
            if (d instanceof Endpoint.Delivery.Received r && r.message().kind() == 9) {
                out.add(r.message().from() + ":" + new String(r.message().body(), StandardCharsets.UTF_8));
            }
        }
        return out;
    }

    @Test
    void every_world_rides_out_an_outage_of_postgres_and_resumes(@TempDir Path dir) throws Exception {
        try (RestartablePostgres pg = new RestartablePostgres(dir.resolve("pg"))) {
            String url = pg.fresh("outage");
            Deployment a = deployment(url, "a");
            Deployment b = deployment(url, "b");
            Deployment c = deployment(url, "c");
            WorldNode one = a.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = b.register(2, "Two", Fixtures.RADIUM, false);
            WorldNode three = c.register(3, "Three", Fixtures.RADIUM, false);
            List<String> logged = java.util.Collections.synchronizedList(new ArrayList<>());
            one.log(logged::add);
            PgCharacterStore s1 = new PgCharacterStore(one, Fixtures.defaults(), 2);
            PgCharacterStore s2 = new PgCharacterStore(two, Fixtures.defaults(), 2);
            PgCharacterStore s3 = new PgCharacterStore(three, Fixtures.defaults(), 2);
            CharacterRow alice = s1.claim(s1.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
            CharacterRow bob = s2.claim(s2.create(Fixtures.registration("Bob", "pw")).join()).join().orElseThrow();
            s3.claim(s3.create(Fixtures.registration("Carol", "pw")).join()).join().orElseThrow();
            long aliceEpoch = s1.epochOf(Logins.usernameToHash("Alice"));
            one.startHeartbeat(BEAT);
            two.startHeartbeat(BEAT);
            three.startHeartbeat(BEAT);
            one.endpoint().post(Message.of(Message.EVERY_WORLD, 9, "before".getBytes(StandardCharsets.UTF_8)));
            List<String> atTwo = new ArrayList<>();
            await(() -> {
                atTwo.addAll(bodies(two.endpoint()));
                return atTwo.contains("1:before");
            }, Duration.ofSeconds(10), "the bus before");

            // World Three's JVM dies with the outage: its pool goes, so its heartbeat never beats again.
            c.db().close();
            long stopped = System.nanoTime();
            pg.stop();
            CompletionException met = org.junit.jupiter.api.Assertions.assertThrows(CompletionException.class,
                    () -> s1.save(Fixtures.played(alice, 1)).join());
            assertTrue(Unreachable.is(met), "a save in the outage meets the database out of reach: " + met);
            one.endpoint().post(Message.of(Message.EVERY_WORLD, 9, "during".getBytes(StandardCharsets.UTF_8)));
            // Each world's first beat back, before it sets when it may reap from: no beat reaches the database before then.
            java.util.concurrent.atomic.AtomicLong firstBack = new java.util.concurrent.atomic.AtomicLong(Long.MAX_VALUE);
            for (WorldNode w : List.of(one, two)) {
                w.afterEachBeat(() -> firstBack.accumulateAndGet(System.nanoTime(), Math::min));
            }
            Thread.sleep(3 * EXPIRY.toMillis());
            pg.start();
            long outage = System.nanoTime() - stopped;
            assertTrue(outage > 2 * EXPIRY.toNanos(), "the outage outlasted the expiry twice over");

            await(() -> beatSince(url, 1, 2) && beatSince(url, 2, 2), Duration.ofSeconds(20), "worlds One and Two beat again");
            assertFalse(one.fenced());
            assertFalse(two.fenced());
            assertTrue(logged.stream().anyMatch(l -> l.contains("beat again after")), String.join("\n", logged));

            // World Three never beats: it is reaped once One or Two has beaten on time for an expiry, and not before.
            await(() -> Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 3 AND up") == 0, Duration.ofSeconds(60), "world Three reaped");
            assertTrue(System.nanoTime() - firstBack.get() >= EXPIRY.toNanos(), "nobody reaped within an expiry of the first beat back");
            assertEquals(2, Pg.one(url, "SELECT count(*) FROM worlds WHERE up"));
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts i ON i.id = s.account_id"
                    + " WHERE i.username = 'Carol' AND s.world IS NOT NULL"), "the dead world's session is free");
            assertFalse(one.fenced());
            assertFalse(two.fenced());

            // The sessions are as they were: the saves go through on the same epoch, the bus carries what was posted.
            s1.save(Fixtures.played(alice, 2)).join();
            s2.save(Fixtures.played(bob, 2)).join();
            assertEquals(aliceEpoch, s1.epochOf(Logins.usernameToHash("Alice")));
            assertEquals(2, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"));
            await(() -> {
                atTwo.addAll(bodies(two.endpoint()));
                return atTwo.contains("1:during");
            }, Duration.ofSeconds(10), "the bus after");
            CharacterRow carol = s2.claim(s2.load("Carol").join().orElseThrow()).join().orElseThrow();
            assertEquals("Carol", carol.username());

            s1.close();
            s2.close();
            one.close();
            two.close();
            a.close();
            b.close();
            c.bus().close();
        }
    }

    /**
     * A world's heartbeat beats while its pool has no connection to give it. After an outage a pool hands out none
     * until its refill's next try, which HikariCP backs off up to 5 s, out of step with every other world's pool; here
     * the pool's connections are all taken instead. A beat that waited for one would let the world's heartbeat go stale
     * and another world, past its grace, reap it.
     */
    @Test
    void a_world_beats_while_its_pool_has_no_connection_to_give() throws Exception {
        String url = Pg.fresh();
        Deployment a = deployment(url, "a");
        Deployment b = deployment(url, "b");
        WorldNode one = a.register(1, "One", Fixtures.RADIUM, false);
        WorldNode two = b.register(2, "Two", Fixtures.RADIUM, false);
        one.startHeartbeat(BEAT);
        two.startHeartbeat(BEAT);
        await(two::reaps, EXPIRY.multipliedBy(2), "world Two past its boot's grace");
        await(() -> beatSince(url, 1, 1), Duration.ofSeconds(10), "world One beats");
        List<Connection> taken = new ArrayList<>();
        try {
            for (int i = 0; i < 3; i++) {
                taken.add(a.db().connection());
            }
            // Two expiries with the pool taken, and world One's beats reaching the database all through them.
            java.util.concurrent.atomic.AtomicInteger beats = new java.util.concurrent.atomic.AtomicInteger();
            Runnable stop = one.afterEachBeat(beats::incrementAndGet);
            Thread.sleep(2 * EXPIRY.toMillis());
            await(() -> beats.get() >= 2, Duration.ofSeconds(60), "world One beats with its pool taken");
            stop.run();
        } finally {
            for (Connection c : taken) {
                c.close();
            }
        }
        assertFalse(one.fenced());
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM worlds WHERE up"), "nobody reaped");
        one.close();
        two.close();
        a.close();
        b.close();
    }
}
