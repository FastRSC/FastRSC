package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.backbone.testing.LiveRoot;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Live Uranium worlds of one deployment with their content, over sockets, each booted as its own JVM would boot it, and
 * an admin's {@code ::ipban}, {@code ::ipmute} and {@code ::clearipbans} on world One. Upstream's IP bans and mutes are
 * one world's, in its memory and two files of its working directory (RSCPacketFilter.java:94-140, :198-323); here they
 * are the deployment's, a deliberate deviation (design §2, D-ip-sanctions-shared): world Two answers the banned host as
 * world One does at once and after it boots again, a ban for a while holds on Two after its boot and on a world Three
 * booted after it, a login on Two from the muted host is muted, a lift lifts both on both, and the worlds' lists agree.
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class IpSanctionsAcrossWorldsLiveTest {

    private static final String REALM = "authentic";
    private static final String CONF = "uranium.conf";
    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final String BANNED = "127.0.0.9";
    private static final String MUTED = "127.0.0.8";
    private static final String A_WHILE = "127.0.0.7";
    /** In the data root's own file as world Two boots again: taken into the store once. */
    private static final String FILED = "127.0.0.6";

    private static void characters(Database.Config database, Path dataRoot, Map<String, Integer> groups) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(CONF)),
                dataRoot, CONF);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw("password1", BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        Database db = Database.open(database);
        try (Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10))) {
            d.defineRealm(REALM);
            try (WorldNode node = d.register(90, "Setup", REALM, false);
                    PgCharacterStore store = new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(120, 648,
                            skills.minLevels().clone(), skills.newXp()), 2)) {
                for (Map.Entry<String, Integer> c : groups.entrySet()) {
                    store.create(new NewCharacter(c.getKey(), hash, "127.0.0.1", "127.0.0.1", c.getValue(), 120, 648, 1_000, 1,
                            skills.minLevels().clone(), skills.newXp())).join();
                }
            }
        }
    }

    /** One world of the deployment, booted by a host of its own. */
    private static DeploymentConfig world(Database.Config database, int number, String name, Path dataRoot, Path logs) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(REALM), List.of(new DeploymentConfig.World(number, name, REALM, dataRoot, CONF,
                        Map.of("server_name", name, "server_port", "0", "session_id_sender_timer", "0"), false, 4, logs, true)),
                Map.of(), "off");
    }

    private static <T> T of(GameServer server, String name, Function<Player, T> read) throws Exception {
        return server.call(() -> {
            Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            return p == null || !p.loggedIn ? null : read.apply(p);
        }, 10_000);
    }

    private static List<String> query(Database db, String sql) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(sql)) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }

    /** The world's game time less the wall clock, read together in the world's next tick. */
    private static long inATick(GameServer server) throws Exception {
        CompletableFuture<Long> off = new CompletableFuture<>();
        server.call(() -> {
            server.world().events.add(new fastrsc.server.event.WorldEvent("clock probe", 0,
                    () -> off.complete(server.world().wallTime() - System.currentTimeMillis())));
            return null;
        }, 10_000);
        return off.get(10, java.util.concurrent.TimeUnit.SECONDS);
    }

    private static Map<String, Long> bans(GameServer server) throws Exception {
        return server.call(() -> new HashMap<>(server.world().packetFilter.ipBans()), 10_000);
    }

    private static Map<String, Long> mutes(GameServer server) throws Exception {
        return server.call(() -> new HashMap<>(server.world().packetFilter.ipMutes()), 10_000);
    }

    private static boolean banned(GameServer server, String host) throws Exception {
        return server.call(() -> server.world().packetFilter.isHostIpBanned(host), 10_000);
    }

    private static boolean muted(GameServer server, String host) throws Exception {
        return server.call(() -> server.world().packetFilter.isHostIpMuted(host), 10_000);
    }

    private static boolean loggedIn(int answer) {
        return answer >= 0 && (answer & 0x40) != 0;
    }

    @Test
    void anIpBanAndAnIpMuteMadeOnOneWorldHoldOnTheOtherAtOnceAndAfterItBootsAgain(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("ipsanctions");
        characters(database, dataRoot, Map.of("admin1", ADMIN, "bob", USER, "carol", USER));
        // The JVM's live root, which a world on its own in another test of this JVM may have made its files in.
        Map<Path, byte[]> held = new HashMap<>();
        for (String name : List.of("ipbans.txt", "ipmutes.txt")) {
            Path file = dataRoot.resolve(name);
            if (Files.exists(file)) {
                held.put(file, Files.readAllBytes(file));
                Files.delete(file);
            }
        }
        Worlds first = Worlds.boot(world(database, 1, "One", dataRoot, dir));
        Worlds second = Worlds.boot(world(database, 2, "Two", dataRoot, dir));
        try (Database db = Database.open(database)) {
            GameServer one = first.worlds().get(0).server();
            GameServer two = second.worlds().get(0).server();
            assertFalse(Files.exists(dataRoot.resolve("ipbans.txt")), "a deployment's world makes no file");
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null, "the admin in world One");
                assertTrue(loggedIn(ContentLiveWorld.loginAnswerOn(two.port(), keys, "bob", BANNED)), "bob's host is welcome");
                ContentLiveWorld.waitFor(() -> of(two, "bob", p -> p) == null, "bob out again");

                admin.command("ipban " + BANNED + " -1");
                ContentLiveWorld.waitFor(() -> banned(two, BANNED), "world Two has the ban");
                assertTrue(admin.text().contains("IP " + BANNED + " has been banned permanently"), admin.text());
                int refusal = ContentLiveWorld.loginAnswerOn(one.port(), keys, "bob", BANNED);
                assertFalse(loggedIn(refusal), "world One refuses the host: " + refusal);
                assertEquals(refusal, ContentLiveWorld.loginAnswerOn(two.port(), keys, "bob", BANNED), "world Two answers as world One does");
                assertEquals(List.of(BANNED), query(db, "SELECT host FROM ip_sanctions WHERE kind = 'ban'"));

                admin.command("ipmute " + MUTED + " -1");
                ContentLiveWorld.waitFor(() -> muted(two, MUTED), "world Two has the mute");
                admin.command("ipban " + A_WHILE + " 30");
                ContentLiveWorld.waitFor(() -> banned(two, A_WHILE), "world Two has the ban for a while");
                long end = bans(one).get(A_WHILE);
                long left = two.call(() -> two.world().packetFilter.ipBans().get(A_WHILE) - two.world().wallTime(), 10_000);
                assertTrue(left > 29 * 60_000 && left <= 30 * 60_000, "thirty minutes on world Two's wall clock: " + left);
                assertEquals(bans(one), bans(two), "one end on both worlds");
                assertEquals(mutes(one), mutes(two));
                assertEquals(List.of("ban " + BANNED, "mute " + MUTED), query(db, "SELECT kind || ' ' || host FROM ip_sanction_list ORDER BY 1"),
                        "the list kept for good, upstream's file, has no ban for a while");
                assertEquals(List.of(A_WHILE + " " + end), query(db, "SELECT host || ' ' || expires_ms FROM ip_sanctions WHERE expires_ms IS NOT NULL"),
                        "the store holds the ban for a while to its end");

                // World Two boots again, on a data root that now holds an upstream world's file: what the store holds, the
                // ban for a while to its end, and the file's host.
                second.close();
                Files.writeString(dataRoot.resolve("ipbans.txt"), FILED + "\n");
                second = Worlds.boot(world(database, 2, "Two", dataRoot, dir));
                GameServer again = second.worlds().get(0).server();
                assertEquals(java.util.Set.of(BANNED, FILED, A_WHILE), bans(again).keySet());
                assertEquals(-1L, bans(again).get(BANNED));
                assertEquals(end, bans(again).get(A_WHILE), "the ban for a while holds to its end after the boot");
                ContentLiveWorld.waitFor(() -> banned(one, FILED), "world One, running, is told of the file's host");
                assertEquals(Map.of(MUTED, -1L), mutes(again));
                assertEquals(refusal, ContentLiveWorld.loginAnswerOn(again.port(), keys, "bob", BANNED), "refused from its first tick");
                assertEquals(refusal, ContentLiveWorld.loginAnswerOn(again.port(), keys, "bob", A_WHILE), "and for a while");

                // A world booted after the ban for a while holds it too, to its end.
                try (Worlds third = Worlds.boot(world(database, 3, "Three", dataRoot, dir))) {
                    GameServer three = third.worlds().get(0).server();
                    // Booted at three times, the worlds read one clock: within a tick, the wall clock as the tick started, at
                    // most the tick's length behind it while the tick runs.
                    long tick = three.config().game().gameTick();
                    for (GameServer w : List.of(one, again, three)) {
                        long off = inATick(w);
                        assertTrue(off <= 0 && off >= -tick, "a world's game time is the wall clock as its tick started: " + off);
                    }
                    assertEquals(bans(again).keySet(), bans(three).keySet());
                    assertEquals(end, bans(three).get(A_WHILE), "world Three holds the same end");
                    assertEquals(Map.of(MUTED, -1L), mutes(three));
                    assertEquals(refusal, ContentLiveWorld.loginAnswerOn(three.port(), keys, "bob", A_WHILE), "world Three refuses the host");
                }
                assertEquals(FILED + "\n", Files.readString(dataRoot.resolve("ipbans.txt")), "the operator's file is left as it is");
                assertEquals(List.of(FILED), query(db, "SELECT host FROM ip_sanction_imports WHERE kind = 'ban'"));

                // A login from the muted host on world Two takes the IP's mute (LoginRequest.java:150-156).
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connectFrom(again.port(), keys, "carol", MUTED)) {
                    ContentLiveWorld.waitFor(() -> of(again, "carol", p -> p) != null, "carol in world Two");
                    assertEquals(Long.valueOf(-1), IpSanctionsAcrossWorldsLiveTest.<Object>of(again, "carol", p -> p.cache.get("mute_expires")));

                    // The lifts, made on world One: both worlds, the store, and the IP's player on world Two.
                    admin.command("ipmute " + MUTED + " 0");
                    ContentLiveWorld.waitFor(() -> !muted(again, MUTED), "world Two lifts the mute");
                    ContentLiveWorld.waitFor(() -> Long.valueOf(0).equals(of(again, "carol", p -> p.cache.get("mute_expires")))
                            && Long.valueOf(0).equals(of(again, "carol", p -> p.cache.get("global_mute"))), "carol unmuted on world Two");
                }
                admin.command("ipban " + BANNED + " 0");
                ContentLiveWorld.waitFor(() -> !banned(again, BANNED), "world Two lifts the ban");
                assertFalse(banned(one, BANNED));
                assertEquals(List.of(), query(db, "SELECT host FROM ip_sanctions WHERE host IN ('" + BANNED + "', '" + MUTED + "')"));
                assertEquals(List.of(), query(db, "SELECT host FROM ip_sanction_list WHERE host IN ('" + BANNED + "', '" + MUTED + "')"));
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connectFrom(again.port(), keys, "bob", BANNED)) {
                    ContentLiveWorld.waitFor(() -> of(again, "bob", p -> p) != null, "bob plays on world Two again");
                }

                // ::clearipbans forgets every world's bans in memory and leaves the list (RSCPacketFilter.java:716-727); the
                // store holds none, so a world that boots holds none either.
                admin.command("clearipbans");
                ContentLiveWorld.waitFor(() -> bans(again).isEmpty(), "world Two's bans cleared");
                assertEquals(Map.of(), bans(one));
                ContentLiveWorld.waitFor(() -> query(db, "SELECT host FROM ip_sanctions WHERE kind = 'ban'").isEmpty(), "the store's bans cleared");
                assertEquals(List.of(FILED), query(db, "SELECT host FROM ip_sanction_list WHERE kind = 'ban'"));
            }
        } finally {
            second.close();
            first.close();
            Files.deleteIfExists(dataRoot.resolve("ipbans.txt"));
            for (Map.Entry<Path, byte[]> file : held.entrySet()) {
                Files.write(file.getKey(), file.getValue());
            }
        }
    }

    /** The connections of this test's database waiting on a lock. */
    private static int lockWaits(Database db) {
        return Integer.parseInt(query(db, "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database()"
                + " AND wait_event_type = 'Lock'").getFirst());
    }

    private interface Issue {
        void run() throws Exception;
    }

    /**
     * {@code first}, then {@code second}, each a world's command whose change meets the ban kind's version row held
     * locked, as each change's own transaction locks it: each waits behind the hold in the order it came, so they commit,
     * and take their versions, in that order once the hold ends.
     */
    private static void inOrder(Database db, Issue first, Issue second) throws Exception {
        java.util.concurrent.CountDownLatch held = new java.util.concurrent.CountDownLatch(1);
        java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
        CompletableFuture<Void> hold = CompletableFuture.runAsync(() -> db.tx(c -> {
            try (Statement st = c.createStatement()) {
                st.executeQuery("SELECT version FROM ip_sanction_versions WHERE kind = 'ban' FOR UPDATE").close();
            }
            held.countDown();
            try {
                release.await();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            return null;
        }));
        held.await();
        try {
            int waits = lockWaits(db);
            first.run();
            ContentLiveWorld.waitFor(() -> lockWaits(db) > waits, "the first change waiting behind the hold");
            second.run();
            ContentLiveWorld.waitFor(() -> lockWaits(db) > waits + 1, "the second change waiting behind the first");
        } finally {
            release.countDown();
        }
        hold.join();
    }

    /**
     * Waits until the store and every one of {@code worlds} hold the bans {@code want} says, each world the store's ends;
     * then that they still do a moment later, every change's order taken.
     */
    private static void settled(Database db, List<GameServer> worlds, java.util.function.Predicate<Map<String, Long>> want, String what)
            throws Exception {
        Issue check = () -> {
            Map<String, Long> stored = new HashMap<>();
            for (String row : query(db, "SELECT host || ' ' || coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = 'ban'")) {
                stored.put(row.substring(0, row.indexOf(' ')), Long.parseLong(row.substring(row.indexOf(' ') + 1)));
            }
            assertTrue(want.test(stored), "the store's bans " + stored);
            for (GameServer w : worlds) {
                assertEquals(stored, bans(w), w.config().game().serverName() + "'s bans");
            }
        };
        ContentLiveWorld.waitFor(() -> {
            try {
                check.run();
                return true;
            } catch (AssertionError e) {
                return false;
            }
        }, what);
        Thread.sleep(2_000);
        check.run();
    }

    /**
     * A ban and a lift of one host on worlds One and Two at nearly once, and a clear racing a ban, each pair committed in
     * a known order by holding the ban kind's version row from the test: every world, and the store, end at the later
     * change, whichever world made it and whichever order reached a world first. Upstream's one world makes them one after
     * another; here every change of a kind takes the kind's next version as it commits, and a world applies only the later
     * ones, its own among them, a deliberate deviation (design §2, D-ip-sanctions-shared).
     */
    @Test
    void anIpBanAndAnIpLiftOrAClearOnTwoWorldsAtOnceEndEveryWorldAtTheLaterChange(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("ipracing");
        characters(database, dataRoot, Map.of("admin1", ADMIN, "admin2", ADMIN));
        String host = "127.0.0.21";
        String later = "127.0.0.22";
        String cleared = "127.0.0.23";
        try (Worlds first = Worlds.boot(world(database, 1, "One", dataRoot, dir));
                Worlds second = Worlds.boot(world(database, 2, "Two", dataRoot, dir));
                Database db = Database.open(database)) {
            GameServer one = first.worlds().get(0).server();
            GameServer two = second.worlds().get(0).server();
            List<GameServer> both = List.of(one, two);
            try (ContentLiveWorld.Client admin1 = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client admin2 = ContentLiveWorld.connect(two.port(), keys, "admin2")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "admin2", p -> p) != null, "both admins in");

                inOrder(db, () -> admin1.command("ipban " + host + " 30"), () -> admin2.command("ipban " + host + " 0"));
                settled(db, both, Map::isEmpty, "a ban, then a lift: lifted everywhere");

                inOrder(db, () -> admin2.command("ipban " + host + " 0"), () -> admin1.command("ipban " + host + " 30"));
                settled(db, both, b -> b.keySet().equals(java.util.Set.of(host)), "a lift, then a ban: banned everywhere, to one end");

                inOrder(db, () -> admin1.command("clearipbans"), () -> admin2.command("ipban " + later + " 30"));
                settled(db, both, b -> b.keySet().equals(java.util.Set.of(later)), "a clear, then a ban: the ban alone everywhere");

                inOrder(db, () -> admin2.command("ipban " + cleared + " 30"), () -> admin1.command("clearipbans"));
                settled(db, both, Map::isEmpty, "a ban, then a clear: nothing banned anywhere");
            }
        }
    }

    /**
     * A Super Moderator's {@code ::ipban} or {@code ::ipmute} of a host the store holds for good is refused before this
     * world is told of the hold: the reach is read in the store, a deliberate deviation (design §2, D-sanction-reach).
     */
    @Test
    void aHostHeldForGoodInTheStoreIsNotShortenedBeforeTheWorldIsTold(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("ipreach");
        characters(database, dataRoot, Map.of("smod1", 2));
        String host = "10.9.8.7";
        try (Worlds first = Worlds.boot(world(database, 1, "One", dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = first.worlds().get(0).server();
            try (ContentLiveWorld.Client smod = ContentLiveWorld.connect(one.port(), keys, "smod1")) {
                ContentLiveWorld.waitFor(() -> of(one, "smod1", p -> p) != null, "the Super Moderator in world One");
                db.idempotent(c -> {
                    try (Statement st = c.createStatement()) {
                        st.execute("INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES ('ban', '" + host + "', NULL), ('mute', '" + host + "', NULL)");
                    }
                    return null;
                });
                assertFalse(banned(one, host), "the world is not told");
                smod.command("ipban " + host + " 60");
                ContentLiveWorld.waitFor(() -> smod.text().contains("IP " + host + " has a longer ban in force."), "::ipban refused");
                smod.command("ipmute " + host + " 60");
                ContentLiveWorld.waitFor(() -> smod.text().contains("IP " + host + " has a longer mute in force."), "::ipmute refused");
                assertEquals(List.of("-1", "-1"), query(db, "SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE host = '" + host + "' ORDER BY kind"));
            }
        }
    }

    /**
     * The store's read for an IP command's reach runs off the game thread: while the store holds it the tick goes on and the
     * command waits unanswered; a read that fails refuses the command, which changes nothing, a deliberate deviation (design §2, D-sanction-reach).
     */
    @Test
    void aSlowStoreHoldsNoTickAndOneThatFailsRefuses(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("ipslow");
        characters(database, dataRoot, Map.of("smod1", 2));
        String host = "10.9.8.6";
        try (Worlds first = Worlds.boot(world(database, 1, "One", dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = first.worlds().get(0).server();
            try (ContentLiveWorld.Client smod = ContentLiveWorld.connect(one.port(), keys, "smod1")) {
                ContentLiveWorld.waitFor(() -> of(one, "smod1", p -> p) != null, "the Super Moderator in world One");
                java.util.concurrent.CountDownLatch locked = new java.util.concurrent.CountDownLatch(1);
                java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
                CompletableFuture<Void> holder = CompletableFuture.runAsync(() -> db.tx(c -> {
                    try (Statement st = c.createStatement()) {
                        st.execute("LOCK TABLE ip_sanctions IN ACCESS EXCLUSIVE MODE");
                    }
                    locked.countDown();
                    try {
                        release.await();
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                    }
                    return null;
                }));
                try {
                    locked.await();
                    smod.command("ipban " + host + " 60");
                    String waiting = " FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND query LIKE 'SELECT coalesce(expires_ms, -1) FROM ip_sanctions%'";
                    ContentLiveWorld.waitFor(() -> query(db, "SELECT count(*)" + waiting).equals(List.of("1")), "the read waiting on the store");
                    long tick = one.call(() -> one.world().tick(), 10_000);
                    ContentLiveWorld.waitFor(() -> one.call(() -> one.world().tick(), 10_000) >= tick + 10, "ten ticks");
                    assertFalse(smod.text().contains(host), smod.text());
                    assertEquals(List.of("1"), query(db, "SELECT count(pg_cancel_backend(pid))" + waiting));
                } finally {
                    release.countDown();
                    holder.join();
                }
                ContentLiveWorld.waitFor(() -> smod.text().contains("The database is out of reach: nothing was changed."), "::ipban refused");
                assertFalse(smod.text().contains("has been banned"), smod.text());
                assertFalse(banned(one, host));
                assertEquals(List.of(), query(db, "SELECT host FROM ip_sanctions WHERE host = '" + host + "'"));
            }
        }
    }

    /**
     * A hold the world takes while an IP command's read waits, as another world's ban for good reaches it, is tested again as
     * the command finishes: a Super Moderator's ban of an hour no longer shortens it, a deliberate deviation (design §2, D-sanction-reach).
     */
    @Test
    void aHoldTheWorldTakesWhileTheReadWaitsIsTestedAtTheFinish(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("iprecheck");
        characters(database, dataRoot, Map.of("smod1", 2));
        String host = "10.9.8.5";
        try (Worlds first = Worlds.boot(world(database, 1, "One", dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = first.worlds().get(0).server();
            try (ContentLiveWorld.Client smod = ContentLiveWorld.connect(one.port(), keys, "smod1")) {
                ContentLiveWorld.waitFor(() -> of(one, "smod1", p -> p) != null, "the Super Moderator in world One");
                java.util.concurrent.CountDownLatch locked = new java.util.concurrent.CountDownLatch(1);
                java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
                CompletableFuture<Void> holder = CompletableFuture.runAsync(() -> db.tx(c -> {
                    try (Statement st = c.createStatement()) {
                        st.execute("LOCK TABLE ip_sanctions IN ACCESS EXCLUSIVE MODE");
                    }
                    locked.countDown();
                    try {
                        release.await();
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                    }
                    return null;
                }));
                try {
                    locked.await();
                    smod.command("ipban " + host + " 60");
                    ContentLiveWorld.waitFor(() -> query(db, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock'"
                            + " AND query LIKE 'SELECT coalesce(expires_ms, -1) FROM ip_sanctions%'").equals(List.of("1")), "the read waiting on the store");
                    one.call(() -> one.world().packetFilter.sanctionedElsewhere(
                            new fastrsc.server.social.StaffOrder.IpSanctioned(false, host, -1, fastrsc.server.social.StaffOrder.Listed.ADDED, 0, 2)), 10_000);
                } finally {
                    release.countDown();
                    holder.join();
                }
                ContentLiveWorld.waitFor(() -> smod.text().contains("IP " + host + " has a longer ban in force."), "::ipban refused at the finish");
                assertEquals(-1L, (long) bans(one).get(host));
            }
        }
    }
}
