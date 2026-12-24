package fastrsc.backbone.bus;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/** The bus's contract, the same in memory and in Postgres. */
class BusTest {

    private static Deployment deployment(String transport, String url) {
        return transport.equals("pg") ? Fixtures.pg(url, "bus test", Endpoint.Mode.STEPPED)
                : Fixtures.memory(url, "bus test", new MemoryBus(Endpoint.Mode.STEPPED));
    }

    private static Message text(int to, String s) {
        return Message.of(to, 7, s.getBytes(StandardCharsets.UTF_8));
    }

    /** What arrived, as text: each message by sender and body, each world-down and resync named. */
    private static List<String> arrived(Endpoint e) {
        List<String> out = new ArrayList<>();
        for (Endpoint.Delivery d : e.arrived()) {
            out.add(switch (d) {
                case Endpoint.Delivery.Received r -> r.message().from() + ":" + new String(r.message().body(), StandardCharsets.UTF_8);
                case Endpoint.Delivery.WorldDown w -> "down " + w.world();
                case Endpoint.Delivery.Resync s -> "resync";
            });
        }
        return out;
    }

    private static void step(List<WorldNode> worlds) {
        for (WorldNode w : worlds) {
            w.endpoint().flush().join();
        }
        for (WorldNode w : worlds) {
            w.endpoint().catchUp().join();
        }
    }

    /**
     * Every world sees one order: each sender's posts in the order it made them, a broadcast everywhere but at its
     * sender, a message to one world only there; nothing moves until the step.
     */
    @ParameterizedTest
    @ValueSource(strings = {"memory", "pg"})
    void one_order_for_every_world(String transport) {
        try (Deployment d = deployment(transport, Pg.fresh())) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            WorldNode three = d.register(3, "Three", Fixtures.KIMCHI, false);
            List<WorldNode> all = List.of(one, two, three);
            one.endpoint().post(text(Message.EVERY_WORLD, "a1"));
            two.endpoint().post(text(Message.EVERY_WORLD, "b1"));
            one.endpoint().post(text(3, "a2 to three"));
            two.endpoint().post(text(1, "b2 to one"));
            one.endpoint().post(text(Message.EVERY_WORLD, "a3"));
            three.endpoint().catchUp().join();
            assertEquals(List.of(), arrived(three.endpoint()));
            step(all);
            assertEquals(List.of("2:b1", "2:b2 to one"), arrived(one.endpoint()));
            assertEquals(List.of("1:a1", "1:a3"), arrived(two.endpoint()));
            assertEquals(List.of("1:a1", "1:a2 to three", "1:a3", "2:b1"), arrived(three.endpoint()));
            assertEquals(List.of(), arrived(three.endpoint()));
            for (WorldNode w : all) {
                w.close();
            }
        }
    }

    /**
     * What no world sends (an import) reaches every world, in the bus's order among the worlds' own: on Postgres inside the
     * sender's transaction, so a rolled-back one never arrives; in memory after it.
     */
    @ParameterizedTest
    @ValueSource(strings = {"memory", "pg"})
    void a_message_from_no_world_reaches_every_world(String transport) {
        try (Deployment d = deployment(transport, Pg.fresh())) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.KIMCHI, false);
            List<WorldNode> all = List.of(one, two);
            one.endpoint().post(text(Message.EVERY_WORLD, "a1"));
            step(all);
            assertEquals(List.of(), arrived(one.endpoint()));
            assertEquals(List.of("1:a1"), arrived(two.endpoint()));
            announce(d, text(Message.EVERY_WORLD, "imported"));
            try {
                d.db().tx(c -> {
                    if (!d.bus().announceWithin(c, text(Message.EVERY_WORLD, "rolled back"))) {
                        throw new IllegalStateException("memory: never posted");
                    }
                    throw new IllegalStateException("rolled back");
                });
            } catch (IllegalStateException expected) {
                // the transaction's message goes with it
            }
            two.endpoint().post(text(Message.EVERY_WORLD, "b1"));
            step(all);
            assertEquals(List.of("0:imported", "2:b1"), arrived(one.endpoint()));
            assertEquals(List.of("0:imported"), arrived(two.endpoint()));
            one.close();
            two.close();
        }
    }

    /** As the importer posts: inside its transaction where the bus is that database, else after the commit. */
    private static void announce(Deployment d, Message m) {
        boolean within = d.db().tx(c -> d.bus().announceWithin(c, m));
        if (!within) {
            d.bus().announce(m);
        }
    }

    /**
     * A keyed message is kept for worlds that join later: the latest epoch wins whatever order they came in, a key's
     * scopes are kept apart (a name's presence in each realm), a retire removes it, and a world-down removes what the instance kept and reaches every other world, the reaper included.
     */
    @ParameterizedTest
    @ValueSource(strings = {"memory", "pg"})
    void keyed_state_and_world_down(String transport) {
        String url = Pg.fresh();
        try (Deployment d = deployment(transport, url)) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            one.endpoint().post(text(Message.EVERY_WORLD, "k5 epoch 2").keyed(5, 0, 2, false));
            two.endpoint().post(text(Message.EVERY_WORLD, "k5 epoch 1").keyed(5, 0, 1, false));
            one.endpoint().post(text(Message.EVERY_WORLD, "k6").keyed(6, 0, 1, false));
            two.endpoint().post(text(Message.EVERY_WORLD, "k7").keyed(7, 0, 1, false));
            two.endpoint().post(text(Message.EVERY_WORLD, "k7 retired").keyed(7, 0, 1, true));
            two.endpoint().post(text(Message.EVERY_WORLD, "k5 scope 2").keyed(5, 2, 1, false));
            step(List.of(one, two));
            assertEquals(List.of("1:k5 epoch 2", "1:k6"), arrived(two.endpoint()));
            assertEquals(List.of("2:k5 epoch 1", "2:k7", "2:k7 retired", "2:k5 scope 2"), arrived(one.endpoint()));
            WorldNode three = d.register(3, "Three", Fixtures.RADIUM, false);
            Function<Endpoint, List<String>> kept = e -> e.joined().state().stream()
                    .map(m -> m.key().key() + "/" + m.key().scope() + "@" + m.key().epoch() + ":" + new String(m.body(), StandardCharsets.UTF_8))
                    .toList();
            assertEquals(List.of("5/0@2:k5 epoch 2", "5/2@1:k5 scope 2", "6/0@1:k6"), kept.apply(three.endpoint()));
            Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
            assertEquals(List.of(1), two.heartbeat());
            step(List.of(one, two, three));
            assertEquals(List.of("down 1"), arrived(two.endpoint()));
            assertEquals(List.of("down 1"), arrived(three.endpoint()));
            WorldNode four = d.register(4, "Four", Fixtures.RADIUM, false);
            assertEquals(List.of("5/2@1:k5 scope 2"), kept.apply(four.endpoint()));
            one.endpoint().post(text(Message.EVERY_WORLD, "from the grave"));
            step(List.of(one, two, three, four));
            assertTrue(one.endpoint().fenced());
            assertEquals(List.of(), arrived(four.endpoint()));
            for (WorldNode w : List.of(one, two, three, four)) {
                w.close();
            }
        }
    }

    /**
     * Live: a reader whose listener connection is cut loses only doorbells. It reconnects and reads on from its
     * position, so every message arrives once, in order.
     */
    @org.junit.jupiter.api.Test
    void a_live_reader_resumes_after_its_connection_is_cut() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "bus live", Endpoint.Mode.LIVE)) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            List<String> got = new ArrayList<>();
            one.endpoint().post(text(2, "m1"));
            await(two.endpoint(), got, 1);
            for (int round = 0; round < 3; round++) {
                long cut = Pg.one(url, "SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity"
                        + " WHERE application_name = 'bus live bus listener 2'");
                assertEquals(1, cut);
                for (int i = 0; i < 5; i++) {
                    one.endpoint().post(text(2, "r" + round + "m" + i));
                }
                await(two.endpoint(), got, 1 + 5 * (round + 1));
            }
            List<String> expected = new ArrayList<>(List.of("1:m1"));
            for (int round = 0; round < 3; round++) {
                for (int i = 0; i < 5; i++) {
                    expected.add("1:r" + round + "m" + i);
                }
            }
            assertEquals(expected, got);
            one.close();
            two.close();
        }
    }

    /**
     * Live, on the bus's clock, which the test moves: a world takes what arrived every 200 ms, and its reader reads once
     * between two boundaries. A reader awake in its window, from 30 ms before the boundary it expects, reads before the
     * boundary, and what it read arrives there; one that sleeps through the window reads at once after the boundary, and
     * what it read arrives at the next. Every message arrives once, in order.
     */
    @org.junit.jupiter.api.Test
    void a_live_reader_reads_once_a_tick() throws Exception {
        String url = Pg.fresh();
        Object lock = new Object();
        long[] clock = {1_000_000_000L};
        fastrsc.backbone.Database db = Pg.open(url, "bus paced");
        PgBus bus = new PgBus(db, Endpoint.Mode.LIVE, java.time.Duration.ofMillis(200), () -> {
            synchronized (lock) {
                return clock[0];
            }
        });
        try (Deployment d = new Deployment(db, bus, Fixtures.EXPIRY, java.time.Duration.ofMinutes(10))) {
            d.defineRealm(Fixtures.RADIUM);
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            Endpoint e = two.endpoint();
            awaitRead(e, clock[0]);
            long readsBefore = PgBus.reads(e);
            // Two boundaries teach the reader the interval.
            assertEquals(List.of(), boundary(lock, clock, 0, e));
            assertEquals(List.of(), boundary(lock, clock, 200, e));
            // Each tick's messages are written before the clock moves; W: the reader wakes in its window, S: it sleeps
            // through it.
            String ticks = "WSSWSWWSSSWWSW";
            List<String> carried = List.of();
            for (int t = 0; t < ticks.length(); t++) {
                List<String> batch = new ArrayList<>();
                for (int i = 0; i < 10; i++) {
                    one.endpoint().post(text(2, "t" + t + "m" + i));
                    batch.add("1:t" + t + "m" + i);
                }
                one.endpoint().flush().join();
                List<String> expected = new ArrayList<>(carried);
                List<String> got;
                if (ticks.charAt(t) == 'W') {
                    synchronized (lock) {
                        clock[0] += 180_000_000L;
                    }
                    awaitRead(e, clock[0]);
                    got = boundary(lock, clock, 20, e);
                    expected.addAll(batch);
                    carried = List.of();
                } else {
                    got = boundary(lock, clock, 200, e);
                    awaitRead(e, clock[0]);
                    carried = batch;
                }
                assertEquals(expected, got, "tick " + t + " (" + ticks.charAt(t) + ")");
                assertEquals(t + 1, PgBus.reads(e) - readsBefore, "one read a tick, through tick " + t);
            }
            one.close();
            two.close();
        }
    }

    /** A boundary of {@code e}'s world {@code millis} after the last: the clock moved and what arrived taken, as one. */
    private static List<String> boundary(Object lock, long[] clock, long millis, Endpoint e) {
        synchronized (lock) {
            clock[0] += millis * 1_000_000L;
            return arrived(e);
        }
    }

    /** Waits for {@code e}'s reader to have read at {@code nanos} on the bus's clock. */
    private static void awaitRead(Endpoint e, long nanos) throws InterruptedException {
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (PgBus.lastRead(e) != nanos && System.nanoTime() < deadline) {
            Thread.sleep(1);
        }
        assertEquals(nanos, PgBus.lastRead(e), "a read at the clock's " + nanos);
    }

    /**
     * Live: a batch the database refuses for any reason but an outage would be refused again. The writer drops it, logs
     * what it held, and writes on.
     */
    @org.junit.jupiter.api.Test
    void a_live_writer_drops_a_batch_the_database_refuses_and_writes_on() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "bus refused", Endpoint.Mode.LIVE)) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            Pg.exec(url, "CREATE FUNCTION refuse_kind_99() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.kind = 99 THEN"
                    + " RAISE EXCEPTION 'kind 99 refused' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$");
            Pg.exec(url, "CREATE TRIGGER refuse_kind_99 BEFORE INSERT ON bus_messages FOR EACH ROW EXECUTE FUNCTION refuse_kind_99()");
            List<String> logged = new java.util.concurrent.CopyOnWriteArrayList<>();
            one.endpoint().log(logged::add);
            one.endpoint().post(Message.of(2, 99, "refused".getBytes(StandardCharsets.UTF_8)));
            long deadline = System.nanoTime() + 20_000_000_000L;
            while (logged.isEmpty() && System.nanoTime() < deadline) {
                Thread.sleep(20);
            }
            one.endpoint().post(text(2, "after"));
            List<String> got = new ArrayList<>();
            await(two.endpoint(), got, 1);
            assertEquals(List.of("1:after"), got);
            assertEquals(1, logged.size(), logged.toString());
            assertTrue(logged.get(0).startsWith("bus writer of world 1: the database refused a batch of 1 (kind to world: 99>2), dropped: "),
                    logged.get(0));
            one.close();
            two.close();
        }
    }

    /**
     * Live: a batch whose commit lands while its answer is lost (the writer's link cut as the commit is held at its end)
     * is not written again when the writer, told the database is out of reach, asks again: the receiver gets it once, and
     * what is posted after it arrives behind it.
     */
    @org.junit.jupiter.api.Test
    void a_batch_whose_commit_answer_was_lost_arrives_once() throws Exception {
        String url = Pg.fresh();
        try (fastrsc.backbone.TcpProxy proxy = new fastrsc.backbone.TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1)), "bus far", Endpoint.Mode.LIVE);
                Deployment near = Fixtures.pg(url, "bus near", Endpoint.Mode.LIVE)) {
            WorldNode one = far.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = near.register(2, "Two", Fixtures.RADIUM, false);
            // World 1's first transaction that writes a message sleeps at its commit.
            Pg.exec(url, "CREATE SEQUENCE stalls");
            Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF NEW.from_world = 1 AND coalesce(current_setting('stall.slept', true), '') = '' THEN"
                    + " PERFORM set_config('stall.slept', '1', true); IF nextval('stalls') = 1 THEN PERFORM pg_sleep(2); END IF;"
                    + " END IF; RETURN NULL; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON bus_messages DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION stall()");
            one.endpoint().post(text(2, "hello"));
            until(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()") > 0,
                    "the commit sleeps");
            proxy.partition();
            until(() -> Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()") == 0,
                    "the commit lands");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM bus_messages WHERE from_world = 1"));
            proxy.heal();
            one.endpoint().post(text(2, "after"));
            List<String> got = new ArrayList<>();
            await(two.endpoint(), got, 2);
            Thread.sleep(1_000);
            got.addAll(arrived(two.endpoint()));
            assertEquals(List.of("1:hello", "1:after"), got);
            one.close();
            two.close();
        }
    }

    private static void until(java.util.function.BooleanSupplier done, String what) throws InterruptedException {
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (!done.getAsBoolean()) {
            assertTrue(System.nanoTime() < deadline, what);
            Thread.sleep(20);
        }
    }

    private static void await(Endpoint e, List<String> got, int count) throws InterruptedException {
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (got.size() < count && System.nanoTime() < deadline) {
            got.addAll(arrived(e));
            Thread.sleep(20);
        }
        got.addAll(arrived(e));
        assertEquals(count, got.size(), "arrived: " + got);
    }

    /** A reader behind messages the bus has pruned starts over from a snapshot of what is kept. */
    @org.junit.jupiter.api.Test
    void a_reader_behind_the_pruning_resyncs() throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "bus prune", Endpoint.Mode.STEPPED)) {
            WorldNode one = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode two = d.register(2, "Two", Fixtures.RADIUM, false);
            one.endpoint().post(text(Message.EVERY_WORLD, "kept").keyed(9, 0, 1, false));
            one.endpoint().post(text(Message.EVERY_WORLD, "old"));
            one.endpoint().flush().join();
            Pg.exec(url, "UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
            try (var c = d.db().connection()) {
                assertEquals(2, PgBus.prune(c, java.time.Duration.ofMinutes(10)));
                c.commit();
            }
            one.endpoint().post(text(Message.EVERY_WORLD, "new"));
            one.endpoint().flush().join();
            two.endpoint().catchUp().join();
            List<Endpoint.Delivery> got = two.endpoint().arrived();
            assertEquals(2, got.size());
            Endpoint.Delivery.Resync r = assertInstanceOf(Endpoint.Delivery.Resync.class, got.get(0));
            assertEquals(List.of("kept"), r.snapshot().state().stream().map(m -> new String(m.body(), StandardCharsets.UTF_8)).toList());
            assertEquals("new", new String(((Endpoint.Delivery.Received) got.get(1)).message().body(), StandardCharsets.UTF_8));
            assertFalse(two.endpoint().fenced());
            one.close();
            two.close();
        }
    }
}
