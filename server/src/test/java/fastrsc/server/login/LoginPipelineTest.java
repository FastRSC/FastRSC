package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.Handoff;
import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.net.PacketFilter;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.NewCharacter;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executors;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * The lane's logins read ahead of their turns live (Logins.prefetch): each run of the same requests against the same
 * accounts gives the same answers in the same order, the same joins in the same order, and the same claims and writes,
 * read one at a time or ahead, whatever the store's latencies. The store is the deployment's on a scratch database,
 * each of its answers held back a random while; the game thread is the test's, draining the world's inbox as a live
 * world does. Needs {@code -Dfastrsc.dataRoot}.
 */
class LoginPipelineTest {

    private static final Map<String, String> CONF = Map.of("max_logins_per_server_per_tick", "12", "max_logins_per_second", "1000",
            "want_packet_register", "true", "registration_limit_count", "1000", "max_password_guesses_per_five_minutes", "1000");
    private static final int ACCOUNTS = 48;
    /** Names whose reads the store fails, and those whose claims it fails. */
    private static final Set<String> READ_FAILS = Set.of("pipe007", "pipe031");
    private static final Set<String> CLAIM_FAILS = Set.of("pipe012");

    private static RsaKeys rsa;
    private static ScheduledExecutorService later;

    @BeforeAll
    static void keys() throws Exception {
        TestWorld.dataRoot();
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        var pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        later = Executors.newScheduledThreadPool(4, Thread.ofPlatform().daemon().name("store reply ", 0).factory());
    }

    @AfterAll
    static void stop() {
        if (later != null) {
            later.shutdownNow();
        }
    }

    /** A request as the test hands it over: a login or a registration, from a host, with a password. */
    private record Ask(boolean register, String name, String password, String ip) {}

    /**
     * The requests: every account once, some twice (one in another case), a wrong password, names with no account, the
     * former names of a renamed and a released account beside their names now, reads and a claim the store fails, a
     * registration of a name a login of the batch also asks for, and one host past its players. With auto-create, the
     * names with no account are made by the first of their logins.
     */
    private static List<Ask> asks() {
        List<Ask> out = new ArrayList<>();
        for (int i = 0; i < ACCOUNTS; i++) {
            out.add(new Ask(false, name(i), password(i), "10.1.0." + i));
        }
        for (int i : new int[] {3, 9, 17, 25, 40}) {
            out.add(new Ask(false, name(i), password(i), "10.2.0." + i));
        }
        out.add(new Ask(false, name(5).toUpperCase(), password(5), "10.2.1.5"));
        out.add(new Ask(false, name(20), password(20), "10.2.1.20"));
        for (int i : new int[] {2, 30, 44}) {
            out.add(new Ask(false, name(i), "wrongpass", "10.3.0." + i));
        }
        for (int i = 0; i < 4; i++) {
            out.add(new Ask(false, "nobody" + i, "whatever", "10.4.0." + i));
            out.add(new Ask(false, "nobody" + i, "whatever", "10.4.1." + i));
        }
        out.add(new Ask(false, "old one", "oldpass1", "10.5.0.1"));
        out.add(new Ask(false, "new one", "oldpass1", "10.5.0.2"));
        out.add(new Ask(false, "gone one", "keptpass", "10.5.0.3"));
        out.add(new Ask(false, "kept one", "keptpass", "10.5.0.4"));
        out.add(new Ask(false, "gone one", "takerpass", "10.5.0.5"));
        for (int i = 0; i < 6; i++) {
            out.add(new Ask(true, "fresh" + i, "freshpass" + i, "10.6.0." + i));
            out.add(new Ask(false, "fresh" + i, "freshpass" + i, "10.6.1." + i));
        }
        out.add(new Ask(true, name(11), "takenpass", "10.6.2.1"));
        for (int i = 0; i < 12; i++) {
            out.add(new Ask(false, "crowd" + i, "crowdpass", "10.7.0.1"));
        }
        return out;
    }

    private static String name(int i) {
        return String.format("pipe%03d", i);
    }

    private static String password(int i) {
        return "pass" + i;
    }

    /** What a run gave: the answers in the order written, the joins in the order taken, the store's writes in order. */
    private record Outcome(List<String> answers, List<String> joins, List<String> writes, List<String> calls) {}

    /**
     * Read one at a time and read ahead, under other latencies, with and without auto-create: the same answers, joins and
     * writes. The runs between them meet every outcome the requests are there for, so an equality of runs that all failed
     * alike is told apart.
     */
    @Test
    void reading_ahead_answers_joins_and_writes_as_reading_at_each_turn() throws Exception {
        Map<String, Integer> codes = new HashMap<>();
        Set<String> joined = new HashSet<>();
        long registeredJoins = 0;
        long madeJoins = 0;
        for (long seed : new long[] {1, 2, 3, 4, 5, 6}) {
            boolean autoCreate = seed % 2 == 0;
            Outcome serial = run(false, seed, seed, autoCreate);
            Outcome ahead = run(true, seed, seed * 31 + 7, autoCreate);
            assertEquals(serial.answers(), ahead.answers(), "seed " + seed + ": the answers in their order");
            assertEquals(serial.joins(), ahead.joins(), "seed " + seed + ": the joins in their order, the indexes they take");
            assertEquals(serial.writes(), ahead.writes(), "seed " + seed + ": the claims and writes in their order");
            int firstClaim = ahead.calls().indexOf(ahead.calls().stream().filter(c -> c.startsWith("claim")).findFirst().orElseThrow());
            assertTrue(ahead.calls().subList(0, firstClaim).stream().filter(c -> c.startsWith("loadForLogin")).count() > 6,
                    "reads go ahead of the first claim: " + ahead.calls().subList(0, firstClaim));
            for (String a : ahead.answers()) {
                codes.merge(a.substring(a.lastIndexOf(' ') + 1), 1, Integer::sum);
            }
            joined.addAll(ahead.joins());
            long fresh = ahead.joins().stream().filter(n -> n.toLowerCase().startsWith("fresh")).count();
            long nobody = ahead.joins().stream().filter(n -> n.toLowerCase().startsWith("nobody")).count();
            if (autoCreate) {
                madeJoins += nobody;
            } else {
                registeredJoins += fresh;
                assertEquals(0, nobody, "without auto-create no unknown name joins");
            }
        }
        assertTrue(codes.getOrDefault("04", 0) >= 8, "the logins of an account already in or joining: " + codes);
        assertTrue(codes.getOrDefault("03", 0) >= 7, "wrong passwords and unknown names: " + codes);
        assertTrue(codes.getOrDefault("00", 0) >= 3, "the reads and the claim the store failed, the registrations made: " + codes);
        assertTrue(codes.getOrDefault("06", 0) >= 1, "a host past its players: " + codes);
        assertTrue(joined.contains("New one"), "the former name's login joins as the account renamed: " + joined);
        assertTrue(joined.contains("Kept one"), "the released name's old password joins as its old account: " + joined);
        assertTrue(registeredJoins >= 1, "a login after the registration of its name in the lane joins");
        assertTrue(madeJoins >= 4, "auto-create makes each unknown name once, its second login refused: " + madeJoins);
    }

    /**
     * A login's cost once read ahead: N logins' reads all out at once, one store round trip, and a hop each for the claim,
     * against N reads one after another and a hop each for the read and the claim. Each read's answer is held until the
     * test lets it go; the game thread's hops through the inbox are counted.
     */
    @Test
    void logins_read_ahead_cost_one_round_trip_and_a_hop_each() throws Exception {
        int n = 30;
        assertEquals(2 * n, cost(false, n), "one at a time, a hop for the read and one for the claim");
        assertEquals(n + 1, cost(true, n), "ahead, a hop for each claim and one for the first login's read, not in at its turn");
    }

    /**
     * A save of the account asked after the login's read was asked ahead: the read may not hold what the save wrote, so the
     * login's turn reads the account again, and goes on with that read.
     */
    @Test
    void a_read_ahead_is_read_again_once_a_save_of_its_account_was_asked_since() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", CONF);
        try (OneWorld.Offline db = OneWorld.offline(TestPostgres.scratch("pipesave"))) {
            seed(world, db.store(), 1, "save");
            int[] reads = {0};
            Harness h = new Harness(world, db.store(), true, false, m -> m.equals("loadForLogin") && reads[0]++ == 0 ? HELD : 0);
            h.submit(new Ask(false, "save0", password(0), "10.9.1.1"));
            h.inboxDrained();
            h.logins.runBetweenTicks();
            assertEquals(List.of("loadForLogin save0"), h.calls, "the read is asked as the login enters the lane");
            h.logins.queueSave(TestWorld.player(world, "save0", 1, 216, 451), false);
            h.logins.runBetweenTicks();
            h.heldAnswer().run();
            h.hopsUntilAnswered(1);
            assertEquals(List.of("loadForLogin save0", "saveAll save0", "loadForLogin save0", "claim save0"),
                    h.calls.stream().map(c -> c.startsWith("saveAll") ? "saveAll save0" : c).toList(),
                    "read again after the save, and claimed with that read");
        }
    }

    /**
     * Under public_clients_only an operator-local login stands by the account it finds: a former name on the allow-list
     * that leads to an account not on it ("old one", renamed "New one"; "gone one"'s old password, released to "Kept one")
     * is refused from loopback, answered 8, as the account's own name would be, while the account now named "Gone one",
     * on the list, plays; and no name, on the list or not, is auto-created from an address not public.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void an_operator_local_login_stands_by_the_account_it_finds() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", CONF);
        try (OneWorld.Offline db = OneWorld.offline(TestPostgres.scratch("pipelocal"))) {
            seed(world, db.store(), ACCOUNTS, "pipe");
            Harness h = new Harness(world, db.store(), true, true, m -> 0);
            h.logins.addresses = fastrsc.server.net.ClientAddresses.of("", "", "off", true, "Old* Gone* Nobody*");
            List<Ask> asks = List.of(new Ask(false, "old one", "oldpass1", "127.0.0.1"),
                    new Ask(false, "gone one", "keptpass", "127.0.0.1"), new Ask(false, "gone one", "takerpass", "127.0.0.1"),
                    new Ask(false, "nobody9", "whatever", "127.0.0.1"));
            for (Ask a : asks) {
                h.submit(a);
            }
            h.inboxDrained();
            long deadline = System.nanoTime() + 30_000_000_000L;
            while (h.answered() < asks.size()) {
                assertTrue(System.nanoTime() < deadline, h.answers.toString());
                h.logins.runBetweenTicks();
                Runnable r = h.inbox.poll(5, TimeUnit.MILLISECONDS);
                if (r != null) {
                    r.run();
                }
            }
            h.tick();
            Map<String, String> answers = new HashMap<>();
            for (String a : h.answers) {
                answers.merge(a.substring(0, a.lastIndexOf(' ')), a.substring(a.lastIndexOf(' ') + 1), (x, y) -> x + "," + y);
            }
            assertEquals("08", answers.get("old one@127.0.0.1"), "a former name on the list, its account not: " + h.answers);
            assertEquals(List.of("Gone one"), h.joins, "the released name's new account, on the list, plays: " + h.answers);
            assertTrue(answers.get("gone one@127.0.0.1").contains("08"), "the released name's old password, as Kept one: " + h.answers);
            assertTrue(db.store().load("nobody9").join().isEmpty(), "no account auto-created from loopback");
        }
    }

    /**
     * The guesses refuse a password login before its password is checked, no bcrypt run for it: a host past its guesses,
     * answered 7.
     * A deliberate deviation (design §2, D-guesses-first).
     * And an account past ten wrong passwords in five minutes, from any hosts, answered 7 from a host it never logged in
     * from, its last login's host let in.
     * A deliberate deviation (design §2, D-account-guesses).
     * With the bcrypt threads full, a login is answered 16, to try again.
     * A deliberate deviation (design §2, D-bcrypt-queue).
     */
    @Test
    void the_guesses_refuse_a_login_before_its_password_is_checked() throws Exception {
        Map<String, String> conf = new HashMap<>(CONF);
        conf.put("max_password_guesses_per_five_minutes", "3");
        GameWorld world = TestWorld.of("uranium.conf", conf);
        try (OneWorld.Offline db = OneWorld.offline(TestPostgres.scratch("pipeguess"))) {
            SkillTable skills = SkillTable.of(world.config);
            db.store().create(new NewCharacter("guess0", password(0), "10.0.0.1", "10.9.9.9", 10, 216, 451, 1_000, 1_000,
                    skills.minLevels().clone(), skills.newXp())).join();
            Harness h = new Harness(world, db.store(), true, false, m -> 0);
            for (int i = 0; i < 3; i++) {
                assertEquals("03", answer(h, new Ask(false, "guess0", "wrong" + i, "10.9.2.1")), "guess " + i);
            }
            long ran = Hashing.ran();
            assertEquals("07", answer(h, new Ask(false, "guess0", password(0), "10.9.2.1")), "the host past its guesses");
            assertEquals(ran, Hashing.ran(), "no password checked for it");
            for (int i = 0; i < 7; i++) {
                assertEquals("03", answer(h, new Ask(false, "guess0", "wrong" + i, "10.9.3." + i)), "the account's guess " + (i + 4));
            }
            ran = Hashing.ran();
            assertEquals("07", answer(h, new Ask(false, "guess0", password(0), "10.9.4.1")), "the account past ten wrong passwords");
            assertEquals(ran, Hashing.ran(), "no password checked for it");

            java.util.concurrent.CountDownLatch go = new java.util.concurrent.CountDownLatch(1);
            List<CompletableFuture<Boolean>> full = new ArrayList<>();
            try {
                for (int i = 0; i < Hashing.MOST; i++) {
                    full.add(Hashing.run(() -> {
                        try {
                            return go.await(HANG_SECONDS, TimeUnit.SECONDS);
                        } catch (InterruptedException e) {
                            throw new IllegalStateException(e);
                        }
                    }));
                }
                assertEquals("10", answer(h, new Ask(false, "guess0", password(0), "10.9.9.9")), "the bcrypt threads full");
            } finally {
                go.countDown();
                full.forEach(CompletableFuture::join);
            }
            String home = answer(h, new Ask(false, "guess0", password(0), "10.9.9.9"));
            assertTrue(!home.equals("03") && !home.equals("07") && !home.equals("10"), "its last login's host let in: " + h.answers);
        }
    }

    /** {@code a} submitted and run to its answer, ticking as a live world does: the code it was answered, in hex. */
    private static String answer(Harness h, Ask a) throws Exception {
        int before = h.answered();
        h.submit(a);
        h.inboxDrained();
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(HANG_SECONDS);
        while (h.answered() == before) {
            assertTrue(System.nanoTime() < deadline, "answered in time: " + h.calls);
            h.logins.runBetweenTicks();
            Runnable r = h.inbox.poll(2, TimeUnit.MILLISECONDS);
            if (r != null) {
                r.run();
            }
        }
        h.tick();
        String last = h.answers.get(h.answers.size() - 1);
        return last.substring(last.lastIndexOf(' ') + 1, last.lastIndexOf(' ') + 3);
    }

    /**
     * The game thread's hops to answer {@code n} logins, every read's answer held until the test lets it go. Ahead, all
     * {@code n} reads are out before any comes back, and come back before the second login's turn; one at a time, each
     * read is asked once the login before it is answered.
     */
    private int cost(boolean prefetch, int n) throws Exception {
        Map<String, String> conf = new HashMap<>(CONF);
        conf.put("max_logins_per_server_per_tick", String.valueOf(n));
        GameWorld world = TestWorld.of("uranium.conf", conf);
        try (OneWorld.Offline db = OneWorld.offline(TestPostgres.scratch("pipecost"))) {
            seed(world, db.store(), n, "cost");
            Harness h = new Harness(world, db.store(), prefetch, false, m -> m.equals("loadForLogin") ? HELD : 0);
            for (int i = 0; i < n; i++) {
                h.submit(new Ask(false, "cost" + i, password(i), "10.9.0." + i));
            }
            h.inboxDrained();
            h.logins.runBetweenTicks();
            int hops = 0;
            if (prefetch) {
                assertEquals(n, h.reads(), "every login's read asked as the lane takes it: " + h.calls);
                assertEquals(0, h.answered(), "no login answered while the reads are out");
                for (int i = 0; i < n; i++) {
                    h.heldAnswer().run();
                }
                passwordChecksDone();
                hops = h.hopsUntilAnswered(n);
            } else {
                for (int i = 0; i < n; i++) {
                    assertEquals(i + 1, h.reads(), "the next read asked only once the login before it is answered: " + h.calls);
                    h.heldAnswer().run();
                    hops += h.hopsUntilAnswered(i + 1);
                }
            }
            assertEquals(n, h.reads(), "each account read once: " + h.calls);
            return hops;
        }
    }

    /**
     * Returns once every password check handed to the bcrypt threads so far has run: each of the threads taken at once
     * by a task of the test's, queued behind them.
     */
    private static void passwordChecksDone() throws Exception {
        var field = Hashing.class.getDeclaredField("THREADS");
        field.setAccessible(true);
        int threads = ((java.util.concurrent.ThreadPoolExecutor) field.get(null)).getMaximumPoolSize();
        java.util.concurrent.CountDownLatch all = new java.util.concurrent.CountDownLatch(threads);
        List<CompletableFuture<Boolean>> barrier = new ArrayList<>();
        for (int i = 0; i < threads; i++) {
            barrier.add(Hashing.run(() -> {
                all.countDown();
                try {
                    return all.await(HANG_SECONDS, TimeUnit.SECONDS);
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
            }));
        }
        for (CompletableFuture<Boolean> b : barrier) {
            assertTrue(b.join(), "the bcrypt threads, all taken by the barrier");
        }
    }

    /**
     * One run: a fresh world and a fresh database seeded alike, the requests handed over at once in an order of
     * {@code order}'s, then passes and ticks; the store's answers held back by draws of {@code latency}'s.
     */
    private Outcome run(boolean prefetch, long order, long seed, boolean autoCreate) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", CONF);
        try (OneWorld.Offline db = OneWorld.offline(TestPostgres.scratch("pipeline"))) {
            seed(world, db.store(), ACCOUNTS, "pipe");
            Random latency = new Random(seed);
            Harness h = new Harness(world, db.store(), prefetch, autoCreate, m -> latency.nextInt(12));
            List<Ask> asks = new ArrayList<>(asks());
            java.util.Collections.shuffle(asks, new Random(order));
            for (Ask a : asks) {
                h.submit(a);
            }
            h.inboxDrained();
            long nextPass = 0;
            long nextTick = System.nanoTime() + 40_000_000L;
            long deadline = System.nanoTime() + 60_000_000_000L;
            while (h.answered() < asks.size()) {
                if (System.nanoTime() > deadline) {
                    throw new AssertionError(h.answered() + " of " + asks.size() + " answered in 60 s");
                }
                if (System.nanoTime() >= nextPass) {
                    h.logins.runBetweenTicks();
                    nextPass = System.nanoTime() + 10_000_000L;
                }
                if (System.nanoTime() >= nextTick) {
                    h.tick();
                    nextTick = System.nanoTime() + 40_000_000L;
                }
                Runnable r = h.inbox.poll(2, TimeUnit.MILLISECONDS);
                if (r != null) {
                    r.run();
                }
            }
            h.tick();
            return new Outcome(h.answers, h.joins, h.writes, h.calls);
        }
    }

    /**
     * The accounts every run starts with: {@code n} named {@code prefix} and a number, their passwords stored plain as an
     * auto-created account's are, but the first {@link #HASHED}'s hashed with bcrypt; with the full set of {@code pipe}, "old
     * one" renamed "new one" as inappropriate, and "gone one" renamed "kept one" with its name released, then taken by a
     * new account, and a crowd of accounts for one host.
     */
    private static void seed(GameWorld world, CharacterStore store, int n, String prefix) {
        SkillTable skills = SkillTable.of(world.config);
        java.util.function.BiFunction<String, String, CharacterRow> make = (name, pass) -> store.create(new NewCharacter(name, pass,
                "10.0.0.1", "0.0.0.0", 10, 216, 451, 1_000, 1_000, skills.minLevels().clone(), skills.newXp())).join();
        for (int i = 0; i < n; i++) {
            make.apply(prefix.equals("pipe") ? name(i) : prefix + i, prefix.equals("pipe") && i < HASHED.size() ? HASHED.get(i) : password(i));
        }
        if (!prefix.equals("pipe")) {
            return;
        }
        CharacterRow old = make.apply("Old one", "oldpass1");
        store.rename(new CharacterStore.Rename(old.id(), "Old one", "New one", "Old one", Logins.usernameToHash("old one"), 1, 2_000,
                "staff", ""), CharacterStore.Renaming.offline(), null).join();
        CharacterRow gone = make.apply("Gone one", "keptpass");
        store.rename(new CharacterStore.Rename(gone.id(), "Gone one", "Kept one", "$Gone one", Logins.usernameToHash("gone one"), 3,
                2_000, "staff", ""), CharacterStore.Renaming.offline(), null).join();
        make.apply("Gone one", "takerpass");
        for (int i = 0; i < 12; i++) {
            make.apply("Crowd" + i, "crowdpass");
        }
    }

    /** The first accounts' passwords as bcrypt stores them, at the work factor a registration hashes with. */
    private static final List<String> HASHED = java.util.stream.IntStream.range(0, 4)
            .mapToObj(i -> Logins.hashPassword(password(i), "", BCrypt.gensalt(10, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", i))))
            .toList();

    /** A store call's delay that holds its answer until the test lets it go ({@link Harness#heldAnswer}). */
    private static final int HELD = -1;

    /** How long the test waits for what must come before it calls the run hung: no claim on how fast anything is. */
    private static final int HANG_SECONDS = 60;

    /** A world's logins on the test's thread as its game thread, over the store with its answers held back. */
    private static final class Harness {
        final LinkedBlockingQueue<Runnable> inbox = new LinkedBlockingQueue<>();
        /** The answers held, each handing its call's answer to the logins when run. */
        final LinkedBlockingQueue<Runnable> held = new LinkedBlockingQueue<>();
        final Logins logins;
        final List<String> answers = new ArrayList<>();
        final List<String> joins = new ArrayList<>();
        final List<String> writes = new ArrayList<>();
        final List<String> calls = java.util.Collections.synchronizedList(new ArrayList<>());
        final Set<Long> online = new HashSet<>();
        final List<Wire> wires = new ArrayList<>();
        long arrivals;

        Harness(GameWorld world, CharacterStore real, boolean prefetch, boolean autoCreate,
                java.util.function.ToIntFunction<String> delayMs) {
            CharacterStore store = (CharacterStore) Proxy.newProxyInstance(CharacterStore.class.getClassLoader(),
                    new Class<?>[] {CharacterStore.class}, (proxy, method, args) -> {
                        String m = method.getName();
                        String key = args == null || args.length == 0 ? "" : args[0] instanceof CharacterRow row ? row.username()
                                : args[0] instanceof NewCharacter c ? c.username() : String.valueOf(args[0]);
                        calls.add(m + " " + key);
                        if (Set.of("claim", "create", "release", "insertLoginAttempt", "saveAll", "save", "saveAndRelease",
                                "stampLogin", "saveCache", "changePassword").contains(m)) {
                            writes.add(m + " " + key);
                        }
                        Object out;
                        if (m.equals("loadForLogin") && READ_FAILS.contains(key.toLowerCase())) {
                            out = CompletableFuture.failedFuture(new IllegalStateException("the read failed"));
                        } else if (m.equals("claim") && CLAIM_FAILS.contains(key.toLowerCase())) {
                            out = CompletableFuture.failedFuture(new IllegalStateException("the claim failed"));
                        } else {
                            try {
                                out = method.invoke(real, args);
                            } catch (InvocationTargetException e) {
                                throw e.getCause();
                            }
                        }
                        if (!(out instanceof CompletableFuture<?> f)) {
                            return out;
                        }
                        int ms = delayMs.applyAsInt(m);
                        CompletableFuture<Object> answer = new CompletableFuture<>();
                        f.whenComplete((v, e) -> {
                            Runnable give = () -> {
                                if (e != null) {
                                    answer.completeExceptionally(e);
                                } else {
                                    answer.complete(v);
                                }
                            };
                            if (ms == HELD) {
                                held.add(give);
                            } else {
                                later.schedule(give, ms, TimeUnit.MILLISECONDS);
                            }
                        });
                        return answer;
                    });
            logins = new Logins(world, store, Handoff.queued(inbox::add, Runnable::run), SkillTable.of(world.config), autoCreate, 10, 216, 451,
                    new Logins.OnlineCheck() {
                        @Override
                        public boolean online(long usernameHash) {
                            return online.contains(usernameHash);
                        }

                        @Override
                        public int count() {
                            return online.size();
                        }

                        @Override
                        public boolean atIndex(int index) {
                            return false;
                        }
                    });
            logins.prefetch = prefetch;
            logins.filter = new PacketFilter(world.config, world::gameTime, world::wallTime, line -> {});
            logins.playersOnIp = ip -> logins.filter.playersCount(ip);
        }

        void submit(Ask a) throws IOException {
            Wire w = new Wire(a.name(), a.ip(), answers);
            wires.add(w);
            Session s = new Session(w);
            s.loginFrame = a.register() ? new Frame(Logins.REGISTER_ACCOUNT, register(a), 0, false)
                    : new Frame(Logins.LOGIN, login(a), 0, false);
            logins.submit(s, rsa);
        }

        /** The submissions' reads handed back: each login in the executor's queue. */
        void inboxDrained() {
            for (Runnable r; (r = inbox.poll()) != null; ) {
                r.run();
            }
        }

        void tick() {
            for (Logins.Join j : logins.takeJoins()) {
                online.add(j.player().usernameHash);
                joins.add(j.player().username);
            }
            logins.tickDone();
        }

        /** The next held answer, once the store has given it. */
        Runnable heldAnswer() throws InterruptedException {
            Runnable r = held.poll(HANG_SECONDS, TimeUnit.SECONDS);
            if (r == null) {
                throw new AssertionError("no held answer: " + calls);
            }
            return r;
        }

        /** Runs the inbox's hops until {@code n} requests are answered; how many it took. */
        int hopsUntilAnswered(int n) throws InterruptedException {
            int hops = 0;
            while (answered() < n) {
                Runnable r = inbox.poll(HANG_SECONDS, TimeUnit.SECONDS);
                if (r == null) {
                    throw new AssertionError(answered() + " of " + n + " answered, no hop came: " + calls);
                }
                r.run();
                hops++;
            }
            return hops;
        }

        /** The account reads asked for logins. */
        long reads() {
            return calls.stream().filter(c -> c.startsWith("loadForLogin")).count();
        }

        int answered() {
            int n = 0;
            for (Wire w : wires) {
                if (w.written.size() > 0) {
                    n++;
                }
            }
            return n;
        }
    }

    /** The custom client's login with its password in the clear (LoginPacketHandler.java:476-535), then the uid. */
    private static byte[] login(Ask a) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(10010);
        d.write((a.name() + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(0);
        d.write(String.format("%-20s\n", a.password()).getBytes(StandardCharsets.ISO_8859_1));
        d.writeLong(7);
        return b.toByteArray();
    }

    /** The custom client's registration: the name, the password and the email, each up to a newline. */
    private static byte[] register(Ask a) {
        return (a.name() + "\n" + a.password() + "\n" + "pipe@example.com\n").getBytes(StandardCharsets.ISO_8859_1);
    }

    /** A custom client's connection that keeps what is written to it, each first write told as the request's answer. */
    private static final class Wire implements Connection {
        final String name;
        final String ip;
        final List<String> answers;
        final ByteArrayOutputStream written = new ByteArrayOutputStream();
        boolean closed;

        Wire(String name, String ip, List<String> answers) {
            this.name = name;
            this.ip = ip;
            this.answers = answers;
        }

        @Override
        public FrameDecoder.Client client() {
            return FrameDecoder.Client.CUSTOM;
        }

        @Override
        public int ordinal() {
            return 0;
        }

        @Override
        public int clientPort() {
            return 40000;
        }

        @Override
        public String hostAddress() {
            return ip;
        }

        @Override
        public long acceptedNanos() {
            return 0;
        }

        @Override
        public long bytesHandled() {
            return 0;
        }

        @Override
        public boolean closed() {
            return closed;
        }

        @Override
        public void write(byte[] bytes) {
            if (written.size() == 0) {
                answers.add(name + "@" + ip + " " + HexFormat.of().formatHex(bytes));
            }
            written.writeBytes(bytes);
        }

        @Override
        public long bytesWritten() {
            return written.size();
        }

        @Override
        public boolean closing() {
            return closed;
        }

        @Override
        public void close() {
            closed = true;
        }

        @Override
        public void closeAfterWrites() {
            closed = true;
        }

        @Override
        public void joined(boolean joined) {}

        @Override
        public void authentic(fastrsc.server.protocol.Isaac in, fastrsc.server.net.FrameReader.OpcodeCheck check) {}

        @Override
        public void plain(fastrsc.server.net.FrameReader.Framing framing) {}
    }
}
