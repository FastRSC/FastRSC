package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.social.Wire;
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
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Account commands whose target is online on another world, of the staff member's realm or another: two live Uranium
 * worlds of one realm and a third of another realm, over sockets. Upstream is one world, where such a target is
 * offline and takes the offline path's reply, or "Invalid name or player is not online" from a command that has no offline path. Here
 * each takes the online path: the staff member's lines once the change commits, the target's own lines on its world,
 * and the state in play there, a deliberate deviation (design §2, D-account-target-elsewhere). Needs
 * {@code -Dfastrsc.dataRoot}.
 *
 * <p>An offline command's write to a stored character is made only while no world holds it: one the world sees online
 * elsewhere takes the command's not-found line, a deliberate deviation (design §2, D-stored-writes-held).
 */
class AccountCommandsElsewhereLiveTest {

    private static final String RADIUM = "radium";
    /** A second realm on Uranium's conf too: one JVM holds one skill table. */
    private static final String SECOND = "second";
    private static final String URANIUM = "uranium.conf";
    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final int LOGOUT = 102;

    private record Made(String name, int group, String realm) {}

    /** Each account with its character in its realm, as the realm's first login would make it. */
    private static void characters(Database.Config database, Path dataRoot, List<Made> made) throws Exception {
        String hash = BCrypt.hashpw("password1", BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        Database db = Database.open(database);
        try (Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10))) {
            d.defineRealm(RADIUM);
            d.defineRealm(SECOND);
            int number = 90;
            for (String realm : List.of(RADIUM, SECOND)) {
                String conf = URANIUM;
                ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                        .read(dataRoot.resolve(conf)), dataRoot, conf);
                SkillTable skills = SkillTable.of(config);
                try (WorldNode node = d.register(number++, "Setup", realm, false);
                        PgCharacterStore store = new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(120, 648,
                                skills.minLevels().clone(), skills.newXp()), 2)) {
                    for (Made m : made) {
                        if (m.realm().equals(realm)) {
                            store.create(new NewCharacter(m.name(), hash, "127.0.0.1", "127.0.0.1", m.group(), 120, 648, 1_000, 1,
                                    skills.minLevels().clone(), skills.newXp())).join();
                        }
                    }
                }
            }
        }
    }

    private static DeploymentConfig.World world(int number, String name, String realm, Path dataRoot, Path logs, Map<String, String> extra) {
        Map<String, String> overrides = new java.util.LinkedHashMap<>(Map.of("server_name", name, "server_port", "0", "session_id_sender_timer", "0"));
        overrides.putAll(extra);
        return new DeploymentConfig.World(number, name, realm, dataRoot, URANIUM, overrides, false, 4, logs, true);
    }

    /** Worlds One and Two of the Radium realm and Three of the second, each with {@code extra} over its overrides. */
    private static DeploymentConfig threeWorlds(Database.Config database, Path dataRoot, Path logs, Map<String, String> extra) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(RADIUM, SECOND), List.of(world(1, "One", RADIUM, dataRoot, logs, extra),
                        world(2, "Two", RADIUM, dataRoot, logs, extra), world(3, "Three", SECOND, dataRoot, logs, extra)), Map.of(), "off");
    }

    private static Path dataRoot() {
        return LiveRoot.of(TestInputs.dataRoot());
    }

    /** What {@code read} makes of the world's logged-in player of that name, on its game thread; null for none. */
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

    /** The query of {@code column} of the user owning the account {@code username}. */
    private static String userColumn(String column, String username) {
        return "SELECT u." + column + " FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = '" + username + "'";
    }

    /** Waits until {@code client} has been told {@code line}; failing, names the last lines it was told. */
    private static void told(ContentLiveWorld.Client client, String line) throws Exception {
        long deadline = System.nanoTime() + Duration.ofSeconds(20).toNanos();
        while (!client.text().contains(line)) {
            if (System.nanoTime() > deadline) {
                List<String> lines = new ArrayList<>();
                java.util.regex.Matcher m = java.util.regex.Pattern.compile("[ -~]{12,}").matcher(client.text());
                while (m.find()) {
                    lines.add(m.group());
                }
                throw new AssertionError("never told \"" + line + "\"; last told: " + lines.subList(Math.max(0, lines.size() - 8), lines.size()));
            }
            Thread.sleep(100);
        }
    }

    /** Waits until {@code client} has been told {@code line} {@code times} times or more. */
    private static void toldTimes(ContentLiveWorld.Client client, String line, int times) throws Exception {
        ContentLiveWorld.waitFor(() -> client.text().split(java.util.regex.Pattern.quote(line), -1).length - 1 >= times,
                "told \"" + line + "\" " + times + " times");
    }

    /**
     * World {@code w}'s view of the players online on other worlds set to {@code view}, as a view a boundary behind the
     * sessions is; the view it had.
     */
    private static java.util.function.LongPredicate view(GameServer w, java.util.function.LongPredicate view) throws Exception {
        return w.call(() -> {
            java.util.function.LongPredicate had = w.world().onlineElsewhere;
            w.world().onlineElsewhere = view;
            return had;
        }, 10_000);
    }

    /** Logs the client out and waits for its world's final save to free the session. */
    private static void logOut(ContentLiveWorld.Client client, GameServer world, Database db, String name) throws Exception {
        ContentLiveWorld.waitFor(() -> {
            if (of(world, name, p -> p) == null) {
                return true;
            }
            client.send(LOGOUT);
            Thread.sleep(500);
            return false;
        }, name + " logged out");
        ContentLiveWorld.waitFor(() -> query(db, "SELECT 1 FROM game_sessions s JOIN accounts i ON i.id = s.account_id"
                + " WHERE lower(i.username) = lower('" + name + "') AND s.world IS NOT NULL").isEmpty(), name + "'s final save");
    }

    /**
     * An administrator on world One: {@code ::setgroup} of a player in the other realm (the user's case), in play there
     * at once with the line upstream gives the target, and of another administrator on world Two, refused on its stored
     * group, the rank kept through world Three's final save; {@code ::mute} of a player on world Two, told and in its
     * cache; {@code ::teleport} of a player on world Two refused, by the view and, the view a boundary behind, by the
     * store's session lock; {@code ::muteall} of an offline account whose linked accounts are on world Two, each muted
     * there as one online but the one of the issuer's rank, skipped as a greater one is,
     * a deliberate deviation (design §2, D-staff-rank-checks); {@code ::kick} of
     * the other realm's player, logged out there with upstream's later unregister scheduled, and of an account no world
     * holds, "not online", by the view and, the view a boundary behind, by the store; {@code ::setgroup} and
     * {@code ::kick} of a two-word name typed with an underscore; {@code ::copypassword} to a player on world Two,
     * refused as online; {@code ::ban} of the world Two player, logged out, the reply once it is made. Each staff log row
     * of a player elsewhere names it, with the character its world holds, of that world's realm, its tile and IP at the
     * columns' defaults; an offline linked account's names nobody, as upstream's.
     */
    @Test
    void accountCommandsReachAPlayerOnAnotherWorldOfAnyRealm(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("elsewhere");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("carol", USER, RADIUM),
                new Made("dave", ADMIN, RADIUM), new Made("erin", USER, RADIUM), new Made("frank", USER, RADIUM),
                new Made("big bob", USER, RADIUM), new Made("bob", USER, SECOND)));
        try (Database db = Database.open(database)) {
            // erin, frank and dave were made from one address: ::muteall's linked accounts (PlayerModerator.java:546-548).
            db.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.executeUpdate("UPDATE accounts SET creation_ip = '10.9.8.7' WHERE username IN ('erin', 'frank', 'dave')");
                }
                return null;
            });
        }
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            GameServer three = worlds.worlds().get(2).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client carol = ContentLiveWorld.connect(two.port(), keys, "carol");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "dave");
                    ContentLiveWorld.Client frank = ContentLiveWorld.connect(two.port(), keys, "frank");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "big bob");
                    ContentLiveWorld.Client bob = ContentLiveWorld.connect(three.port(), keys, "bob")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "carol", p -> p) != null
                        && of(two, "dave", p -> p) != null && of(two, "frank", p -> p) != null && of(two, "big bob", p -> p) != null
                        && of(three, "bob", p -> p) != null, "everyone in their worlds");
                ContentLiveWorld.waitFor(() -> one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("bob")), 10_000)
                        && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("carol")), 10_000), "world One sees them elsewhere");

                admin.command("setgroup bob 8");
                ContentLiveWorld.waitFor(() -> Integer.valueOf(8).equals(of(three, "bob", p -> p.groupId)), "bob's group in play on world Three");
                told(admin, "bob@whi@ to group ");
                told(bob, "@whi@ has set your group to ");
                assertEquals(List.of("8"), query(db, userColumn("rank", "bob")));

                admin.command("setgroup dave 8");
                told(admin, "You can't to set ");
                assertEquals(List.of("1"), query(db, userColumn("rank", "dave")), "refused on the stored group");
                assertEquals(1, (int) of(two, "dave", p -> p.groupId));

                admin.command("mute carol 10");
                told(admin, "You have given carol a 10 minute mute.");
                told(carol, "You have received a 10 minute mute.");
                ContentLiveWorld.waitFor(() -> of(two, "carol", p -> p.flags.muteExpires()) instanceof Long l && l > 0
                        && Boolean.FALSE.equals(of(two, "carol", p -> p.flags.shadowMute())), "the mute in carol's play, not shadowed");

                // A stored character's tile is written only while no world holds it: a deliberate deviation (design §2, D-stored-writes-held).
                String notOnline = "Invalid name or player is not online";
                admin.command("teleport carol 125 650");
                toldTimes(admin, notOnline, 1);
                java.util.function.LongPredicate seen = view(one, h -> false);
                admin.command("teleport carol 125 650");
                toldTimes(admin, notOnline, 2);
                view(one, seen);
                admin.command("teleport erin 125 650");
                told(admin, "You have teleported erin to");
                assertEquals(List.of("120"), query(db, "SELECT c.x FROM characters c JOIN accounts a ON a.id = c.account_id JOIN realms r ON r.id = c.realm"
                        + " WHERE a.username = 'carol' AND r.name = '" + RADIUM + "'"),
                        "carol's stored tile untouched");
                assertEquals(List.of("125"), query(db, "SELECT c.x FROM characters c JOIN accounts a ON a.id = c.account_id JOIN realms r ON r.id = c.realm"
                        + " WHERE a.username = 'erin' AND r.name = '" + RADIUM + "'"));

                admin.command("muteall erin 5");
                told(admin, "2 account(s) related to erin have been muted. (1 staff skipped)");
                told(frank, "You have received a 5 minute mute.");
                ContentLiveWorld.waitFor(() -> of(two, "frank", p -> p.flags.muteExpires()) instanceof Long l && l > 0,
                        "the mute in frank's play on world Two");
                assertFalse(of(two, "dave", p -> p.flags.muteExpires()) instanceof Long d && d > 0, "dave, of the issuer's rank, not muted");

                admin.command("copypassword erin carol");
                told(admin, "The player 'carol' is currently online, please try again later.");

                seen = view(one, h -> h == Logins.usernameToHash("erin"));
                admin.command("kick erin");
                toldTimes(admin, notOnline, 3);
                view(one, seen);
                admin.command("kick erin");
                toldTimes(admin, notOnline, 4);

                admin.command("setgroup big_bob 8");
                ContentLiveWorld.waitFor(() -> Integer.valueOf(8).equals(of(two, "big bob", p -> p.groupId)), "big bob's group in play on world Two");
                admin.command("kick big_bob");
                ContentLiveWorld.waitFor(() -> of(two, "big bob", p -> p) == null, "world Two logs big bob out");
                told(admin, "big bob has been kicked.");

                admin.command("kick bob");
                ContentLiveWorld.waitFor(() -> three.call(() -> three.world().events.tracked().stream()
                        .anyMatch(e -> "Manual Unregister Player".equals(e.name())), 10_000), "world Three's later unregister, as ::kick's here");
                ContentLiveWorld.waitFor(() -> of(three, "bob", p -> p) == null, "world Three logs bob out");
                told(admin, "bob has been kicked.");
                ContentLiveWorld.waitFor(() -> query(db, "SELECT 1 FROM game_sessions s JOIN accounts i ON i.id = s.account_id"
                        + " WHERE i.username = 'bob' AND s.world IS NOT NULL").isEmpty(), "bob's final save");
                assertEquals(List.of("8"), query(db, userColumn("rank", "bob")), "world Three's saves leave the rank");

                admin.command("ban carol 60");
                ContentLiveWorld.waitFor(() -> of(two, "carol", p -> p) == null, "world Two logs carol out");
                told(admin, "Carol has been banned for 60 minutes");
                assertFalse(query(db, userColumn("banned_until_ms", "carol")).contains("0"));

                String named = "SELECT s.action || ' ' || (s.detail->>'affected_player') || ' ' || a.username || ' ' || r.name || ' '"
                        + " || (s.detail->>'affected_x') || ',' || (s.detail->>'affected_y') || ',' || (s.detail->>'affected_ip')"
                        + " FROM staff_actions s JOIN accounts a ON a.id = s.account_id"
                        + " JOIN characters c ON c.id = (s.detail->>'affected_character')::bigint AND c.account_id = a.id"
                        + " JOIN realms r ON r.id = c.realm WHERE s.world = 1 AND s.action LIKE 'staff_log %'";
                ContentLiveWorld.waitFor(() -> query(db, named).size() == 5, "the staff log rows written");
                assertEquals(List.of("staff_log 0 carol carol radium 0,0,",
                        "staff_log 0 frank frank radium 0,0,", "staff_log 11 carol carol radium 0,0,",
                        "staff_log 6 big bob big bob radium 0,0,", "staff_log 6 bob bob second 0,0,"),
                        query(db, named).stream().sorted().toList());
                assertEquals(List.of("[]"), query(db, "SELECT '[' || (s.detail->>'affected_player') || ']' FROM staff_actions s"
                        + " WHERE s.world = 1 AND s.action = 'staff_log 0' AND s.detail->>'extra' LIKE 'erin %' AND s.account_id IS NULL"),
                        "the offline linked account's");
            }
        }
    }

    /**
     * {@code ::rename} on world One of a player on world Two waits for its logout there: the staff member and the target
     * are told as upstream's online path tells them, and the account keeps its name until world Two's final save; then
     * it is renamed, and a lister online on world One, and another in the other realm, follow in their friend lists in
     * memory, as upstream's world updates its own players (UsernameChange.java:46-73), and a lister's final save leaves it;
     * and the staff member on world One is told it was made, upstream's line to its command user (:79-81) carried from
     * the world that made it, a deliberate deviation (design §2, D-account-target-elsewhere). Before it, the same rename by a view a boundary behind, which takes the offline path, makes nothing while world Two
     * holds the player, as upstream's makes nothing of a player online (UsernameChange.java:37-41): no lister follows
     * and the staff member is not told it was made.
     */
    @Test
    void aRenameOfAPlayerOnAnotherWorldWaitsForItsLogoutAndListersEverywhereFollow(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("parked");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("gus", USER, RADIUM),
                new Made("lister1", USER, RADIUM), new Made("lister3", USER, SECOND)));
        try (Database setup = Database.open(database)) {
            setup.tx(c -> {
                for (String lister : List.of("lister1", "lister3")) {
                    try (Statement st = c.createStatement()) {
                        st.executeUpdate("INSERT INTO account_friends (account_id, hash, ord, name, former_name) SELECT id, "
                                + Logins.usernameToHash("gus") + ", 0, 'gus', '' FROM accounts WHERE username = '" + lister + "'");
                    }
                }
                return null;
            });
        }
        long gusHash = Logins.usernameToHash("gus");
        long gustavHash = Logins.usernameToHash("Gustav");
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            GameServer three = worlds.worlds().get(2).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client gus = ContentLiveWorld.connect(two.port(), keys, "gus");
                    ContentLiveWorld.Client lister1 = ContentLiveWorld.connect(one.port(), keys, "lister1");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(three.port(), keys, "lister3")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "gus", p -> p) != null
                        && of(one, "lister1", p -> p) != null && of(three, "lister3", p -> p) != null, "everyone in their worlds");
                ContentLiveWorld.waitFor(() -> one.call(() -> one.world().onlineElsewhere.test(gusHash), 10_000), "world One sees gus elsewhere");
                assertEquals(Boolean.TRUE, of(one, "lister1", p -> (Boolean) p.friends.containsKey(gusHash)));

                java.util.function.LongPredicate seen = view(one, h -> false);
                // Inappropriate, so the offline path takes a name logged in lately (Moderator.java:630-634).
                admin.command("rename gus Gusto yes lagging");
                told(admin, "gus has been renamed to Gusto.");
                view(one, seen);
                assertFalse(admin.text().contains("@whi@ was successfully renamed to @cya@Gusto"), "not made");
                assertEquals(List.of("gus"), query(db, "SELECT username FROM accounts WHERE lower(username) LIKE 'gus%'"));
                assertEquals(Boolean.TRUE, of(one, "lister1", p -> (Boolean) p.friends.containsKey(gusHash)), "lister1 still lists gus");

                admin.command("rename gus Gustav no test");
                told(admin, "@whi@Player @cya@gus@whi@ will be renamed to @cya@Gustav@whi@ next login.");
                told(gus, "@whi@You will be renamed from @cya@gus@whi@ to @cya@Gustav@whi@ next login!");
                assertEquals(List.of("gus"), query(db, "SELECT username FROM accounts WHERE lower(username) LIKE 'gus%'"), "not before its logout");

                ContentLiveWorld.waitFor(() -> {
                    if (of(two, "gus", p -> p) == null) {
                        return true;
                    }
                    gus.send(LOGOUT);
                    Thread.sleep(500);
                    return false;
                }, "gus logged out");
                ContentLiveWorld.waitFor(() -> query(db, "SELECT username FROM accounts WHERE username = 'Gustav'").size() == 1,
                        "renamed after world Two's final save");
                told(admin, "@red@gus@whi@ was successfully renamed to @cya@Gustav");
                for (GameServer w : List.of(one, three)) {
                    String lister = w == one ? "lister1" : "lister3";
                    ContentLiveWorld.waitFor(() -> Boolean.TRUE.equals(of(w, lister, p -> p.friends.containsKey(gustavHash)
                            && !p.friends.containsKey(gusHash))), lister + "'s list in memory follows");
                }
                logOut(lister1, one, db, "lister1");
                assertEquals(List.of("Gustav"), query(db, "SELECT f.name FROM account_friends f JOIN accounts a ON a.id = f.account_id"
                        + " WHERE a.username = 'lister1'"), "the lister's final save leaves the new name");
                assertEquals(List.of("gus"), query(db, "SELECT former_name FROM account_former_names"), "the old name among the former names");
            }
        }
    }

    /** The world's staff index entry of that name, its case aside, read on its game thread; null for none. */
    private static fastrsc.server.persist.StaffIndex.Entry indexed(GameServer server, String name) throws Exception {
        return server.call(() -> server.world().staffIndex.lowerEquals(name), 10_000);
    }

    /**
     * The connections of this test's database waiting on a lock that backend {@code pid} holds: only the changes held, as
     * the worlds' own writes wait on each other's locks too (the bus's head, a world's row).
     */
    private static List<Integer> blockedBy(Database db, int pid) {
        return query(db, "SELECT pid FROM pg_stat_activity WHERE datname = current_database() AND " + pid
                + " = ANY (pg_blocking_pids(pid))").stream().map(Integer::parseInt).toList();
    }

    private interface Issue {
        void run() throws Exception;
    }

    /**
     * {@code first}, then {@code second}, each a command whose account change meets {@code name}'s row held locked, as a
     * change's own transaction locks it: each waits behind the hold in the order it came, so they commit in that order
     * once the hold ends.
     */
    private static void inOrder(Database db, String name, Issue first, Issue second) throws Exception {
        java.util.concurrent.CountDownLatch held = new java.util.concurrent.CountDownLatch(1);
        java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
        int[] holder = {0};
        java.util.concurrent.CompletableFuture<Void> hold = java.util.concurrent.CompletableFuture.runAsync(() -> db.tx(c -> {
            try (Statement st = c.createStatement()) {
                st.executeQuery("SELECT 1 FROM accounts WHERE username = '" + name + "' FOR UPDATE").close();
                try (ResultSet rs = st.executeQuery("SELECT pg_backend_pid()")) {
                    rs.next();
                    holder[0] = rs.getInt(1);
                }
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
            first.run();
            ContentLiveWorld.waitFor(() -> !blockedBy(db, holder[0]).isEmpty(), "the first change waiting behind the hold");
            int firstPid = blockedBy(db, holder[0]).getFirst();
            second.run();
            ContentLiveWorld.waitFor(() -> !blockedBy(db, firstPid).isEmpty(), "the second change waiting behind the first");
        } finally {
            release.countDown();
        }
        hold.join();
    }

    /**
     * Waits until {@code name}'s stored ban meets {@code want} and the staff index of each of {@code worlds} holds the
     * stored ban; then that it still does a moment later, the changes' notifications all taken.
     */
    private static void settled(Database db, List<GameServer> worlds, String name, java.util.function.LongPredicate want) throws Exception {
        Issue check = () -> {
            long row = Long.parseLong(query(db, userColumn("banned_until_ms", name)).getFirst());
            assertTrue(want.test(row), "the row's ban " + row);
            for (GameServer w : worlds) {
                assertEquals(row, indexed(w, name).banned, w.config().game().serverName() + "'s staff index");
            }
        };
        AssertionError last = null;
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (true) {
            try {
                check.run();
                break;
            } catch (AssertionError e) {
                last = e;
            }
            assertTrue(System.nanoTime() < deadline, name + "'s ban settled on the row and every world: " + last.getMessage()
                    + "; its staff rows (version world action): " + query(db, "SELECT s.version || ' ' || s.world || ' ' || s.action"
                            + " FROM staff_actions s JOIN accounts a ON a.id = s.account_id WHERE a.username = '" + name + "' ORDER BY s.version"));
            Thread.sleep(50);
        }
        Thread.sleep(2_000);
        check.run();
    }

    /**
     * §6's ban and unban racing (docs/account-changes.md): issued for an account no world holds on world One and world Two
     * at once, each world's change waiting behind the account's row held, so they commit in the order issued, in both
     * orders. The row and each world's staff index end at the later commit, and each issuer has its own command's reply.
     */
    @Test
    void aBanAndAnUnbanOnTwoWorldsAtOnceSettleToTheLaterCommitEverywhere(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("racing");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("admin2", ADMIN, RADIUM),
                new Made("tom", USER, RADIUM)));
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client admin1 = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client admin2 = ContentLiveWorld.connect(two.port(), keys, "admin2")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "admin2", p -> p) != null
                        && indexed(one, "tom") != null && indexed(two, "tom") != null, "both staff members in, tom indexed");

                inOrder(db, "tom", () -> admin1.command("ban tom 60"), () -> admin2.command("unban tom"));
                told(admin1, "Tom has been banned for 60 minutes");
                told(admin2, "Tom has been unbanned.");
                settled(db, List.of(one, two), "tom", banned -> banned == 0);

                inOrder(db, "tom", () -> admin2.command("unban tom"), () -> admin1.command("ban tom 60"));
                toldTimes(admin2, "Tom has been unbanned.", 2);
                toldTimes(admin1, "Tom has been banned for 60 minutes", 2);
                settled(db, List.of(one, two), "tom", banned -> banned > 0);
            }
        }
    }

    /**
     * An offline removal of a player world Two holds, by a world One whose view is a boundary behind: the store refuses
     * each of {@code ::ritem}, {@code ::rbitem}, {@code ::wipeinventory} and {@code ::wipebank}'s removals, and the
     * command answers its not-found line once they are answered, nothing removed and no success told,
     * a deliberate deviation (design §2, D-stored-writes-held).
     */
    @Test
    void aRemovalTheStoreRefusesAnswersTheNotFoundLine(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("refused");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("carol", USER, RADIUM)));
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client carol = ContentLiveWorld.connect(two.port(), keys, "carol")) {
                ContentLiveWorld.waitFor(() -> of(two, "carol", p -> p) != null, "carol on world Two");
                of(two, "carol", p -> {
                    for (int id = 0; id < 3; id++) {
                        p.inventory.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                        p.bank.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                    }
                    return null;
                });
                logOut(carol, two, db, "carol");
            }
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "carol")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "carol", p -> p) != null, "both in");
                java.util.function.LongPredicate seen = view(one, h -> false);
                String notFound = "Could not find player; invalid name.";
                admin.command("ritem 0 1 carol");
                toldTimes(admin, notFound, 1);
                admin.command("rbitem 0 1 carol");
                toldTimes(admin, notFound, 2);
                admin.command("wipeinventory carol");
                toldTimes(admin, notFound, 3);
                admin.command("wipebank carol");
                toldTimes(admin, notFound, 4);
                view(one, seen);
                assertFalse(admin.text().contains("Successfully removed"), "no removal told");
                assertFalse(admin.text().contains("Wiped"), "no wipe told");
                assertEquals(3, (int) of(two, "carol", p -> p.inventory.size()), "carol's pack as it was");
                assertEquals(3, (int) of(two, "carol", p -> p.bank.size()), "carol's bank as it was");
            }
        }
    }

    /** The body of the latest staff order on the bus that kicked {@code name}. */
    private static byte[] kickOf(Database db, String name) {
        return db.idempotent(c -> {
            byte[] kick = null;
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT body FROM bus_messages WHERE kind = "
                    + fastrsc.backbone.social.Wire.STAFF + " ORDER BY id")) {
                while (rs.next()) {
                    if (fastrsc.backbone.social.Wire.staff(rs.getBytes(1)).order() instanceof fastrsc.server.social.StaffOrder.AccountChanged a
                            && a.kick() && a.state().username().equalsIgnoreCase(name)) {
                        kick = rs.getBytes(1);
                    }
                }
            }
            return kick;
        });
    }

    /**
     * §6's duplicate notification: a ban's notification of a player on world Two, delivered twice more to every world
     * after the account was unbanned and its player logged in again there, changes nothing: no kick of the new session, no
     * ban on the row or in world One's staff index, and the player not told its ban again.
     */
    @Test
    void aBansNotificationDeliveredAgainChangesNothing(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("twice");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("tom", USER, RADIUM)));
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1")) {
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "tom")) {
                    ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "tom", p -> p) != null
                            && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("tom")), 10_000), "both in, tom seen");
                    admin.command("ban tom 60");
                    ContentLiveWorld.waitFor(() -> of(two, "tom", p -> p) == null, "world Two logs tom out");
                    told(admin, "has been banned for 60 minutes");
                }
                byte[] ban = kickOf(db, "tom");
                assertTrue(ban != null, "the ban's notification on the bus");
                admin.command("unban tom");
                told(admin, "Tom has been unbanned.");
                ContentLiveWorld.waitFor(() -> query(db, userColumn("banned_until_ms", "tom")).equals(List.of("0"))
                        && query(db, "SELECT 1 FROM game_sessions s JOIN accounts i ON i.id = s.account_id WHERE i.username = 'tom'"
                                + " AND s.world IS NOT NULL").isEmpty(), "unbanned, tom's session free");
                try (ContentLiveWorld.Client tom = ContentLiveWorld.connect(two.port(), keys, "tom")) {
                    // The mute takes the online path only once world One sees tom elsewhere (Elsewhere.online).
                    ContentLiveWorld.waitFor(() -> of(two, "tom", p -> p) != null
                            && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("tom")), 10_000), "tom back on world Two, seen");
                    for (int i = 0; i < 2; i++) {
                        worlds.worlds().get(0).node().endpoint().post(fastrsc.backbone.bus.Message.of(fastrsc.backbone.bus.Message.ALL_WORLDS,
                                fastrsc.backbone.social.Wire.STAFF, ban));
                    }
                    // A change after them on the bus: once every world has it, each has taken the deliveries before it.
                    admin.command("mute tom 1");
                    told(tom, "You have received a 1 minute mute.");
                    ContentLiveWorld.waitFor(() -> indexed(one, "tom").muteExpires != null, "world One has the mute");
                    assertTrue(of(two, "tom", p -> p) != null, "tom still on world Two");
                    assertFalse(tom.text().contains("You have been banned"), "tom not told the ban again");
                    assertEquals(List.of("0"), query(db, userColumn("banned_until_ms", "tom")));
                    assertEquals(0, indexed(one, "tom").banned, "world One's staff index");
                }
            }
        }
    }

    /** {@code text} to global chat, the private message to {@code Global$} a custom client sends (custom opcode 218). */
    /**
     * A mute is the user's, so the user's other characters online are told its line too,
     * a deliberate deviation (design §2, D-user-state): carol and carl one user's, an administrator on world One mutes carl there and carol on world Two
     * is told; lifts carol's mute there and carl is told; with carl logged out, mutes him offline and carol is told the
     * online path's line, but not of a shadow mute.
     */
    @Test
    void aMutesLinesReachEveryCharacterOfTheUserOnline(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("user mute");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("carol", USER, RADIUM),
                new Made("carl", USER, RADIUM)));
        try (Database db = Database.open(database)) {
            db.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.executeUpdate("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE username = 'carol')"
                            + " WHERE username = 'carl'");
                }
                return null;
            });
        }
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of())); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client carol = ContentLiveWorld.connect(two.port(), keys, "carol")) {
                ContentLiveWorld.Client carl = ContentLiveWorld.connect(one.port(), keys, "carl");
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "carol", p -> p) != null
                        && of(one, "carl", p -> p) != null, "everyone in their worlds");
                ContentLiveWorld.waitFor(() -> one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("carol")), 10_000),
                        "world One sees carol elsewhere");

                admin.command("mute carl 10");
                told(admin, "You have given carl a 10 minute mute.");
                told(carl, "You have received a 10 minute mute.");
                told(carol, "You have received a 10 minute mute.");
                ContentLiveWorld.waitFor(() -> of(two, "carol", p -> p.flags.muteExpires()) instanceof Long l && l > 0,
                        "the mute in carol's play on world Two");

                admin.command("unmute carol");
                told(admin, "You have lifted the mute of carol.");
                told(carol, "mute has been lifted. Happy Classic Scaping!");
                told(carl, "mute has been lifted. Happy Classic Scaping!");

                logOut(carl, one, db, "carl");
                carl.close();
                admin.command("mute carl 5");
                told(admin, "You have given carl a 5 minute mute.");
                told(carol, "You have received a 5 minute mute.");
                admin.command("mute carl 7 true");
                told(admin, "You have given carl a 7 minute mute.");
                ContentLiveWorld.waitFor(() -> of(two, "carol", p -> p.flags.muteExpires()) instanceof Long l
                        && l > two.call(() -> two.world().wallTime(), 10_000) + 6 * 60_000L, "the 7 minute mute in carol's play");
                Thread.sleep(500);
                assertFalse(carol.text().contains("You have received a 7 minute mute."), "a shadow mute tells no one");
            }
        }
    }

    private static void global(ContentLiveWorld.Client client, String text) throws Exception {
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
        b.write("Global$\n".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1));
        b.write(fastrsc.server.protocol.ChatCipher.encode(text));
        client.send(218, b.toByteArray());
    }

    /**
     * Global chat across realms (design §8, docs/backbone.md, Global chat): a player of the second realm muted from global
     * chat by a staff member on world One of the first is refused on its own world, told upstream's line
     * (Player.java:4440-4446), and nothing reaches world One; with the mute lifted, its line reaches a player of the first
     * realm on world One, as upstream's world shows every player's (World.java:1081-1112).
     */
    @Test
    void globalChatFromTheOtherRealmIsRefusedWhileMutedAndReachesEveryRealmOtherwise(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("globalchat");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("carol", USER, RADIUM),
                new Made("bob", USER, SECOND)));
        try (Worlds worlds = Worlds.boot(threeWorlds(database, dataRoot, dir, Map.of("want_global_rules_agreement", "false")))) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer three = worlds.worlds().get(2).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client carol = ContentLiveWorld.connect(one.port(), keys, "carol");
                    ContentLiveWorld.Client bob = ContentLiveWorld.connect(three.port(), keys, "bob")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(one, "carol", p -> p) != null
                        && of(three, "bob", p -> p) != null
                        && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("bob")), 10_000), "everyone in, bob seen");

                admin.command("gmute bob 10");
                ContentLiveWorld.waitFor(() -> of(three, "bob", p -> p.flags.globalMute()) instanceof Long g && g > 0,
                        "bob's global mute in play on world Three");
                global(bob, "muted words");
                told(bob, "minutes from global chat.");

                // Upstream's online lift sets the key to now (PlayerModerator.java:319-328, Player.java:1363-1365).
                admin.command("ungmute bob");
                told(bob, "global chat mute has been lifted.");
                ContentLiveWorld.waitFor(() -> of(three, "bob", p -> p.flags.globalMute()) instanceof Long g
                        && g <= three.call(() -> three.world().wallTime(), 10_000), "bob's global mute lifted on world Three");
                global(bob, "free words");
                told(carol, "@gre@bob@ora@]: @cya@Free words");
                assertFalse(carol.text().contains("Muted words"), "the muted line reached no one");
            }
        }
    }

    /** Worlds One and Two of the Radium realm. */
    private static DeploymentConfig twoWorlds(Database.Config database, Path dataRoot, Path logs) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(RADIUM), List.of(world(1, "One", RADIUM, dataRoot, logs, Map.of()),
                        world(2, "Two", RADIUM, dataRoot, logs, Map.of())), Map.of(), "off");
    }

    /**
     * A world's place on the bus as a world on an older jar reads it: a staff order of a kind in {@code unknown}, which a
     * newer jar sends and the older one has no reader for, arrives under a tag no order has, so its backbone passes it
     * over.
     */
    private record OlderJar(Endpoint endpoint, java.util.Set<Class<?>> unknown) implements Endpoint {

        @Override
        public List<Delivery> arrived() {
            List<Delivery> out = new ArrayList<>();
            for (Delivery d : endpoint.arrived()) {
                if (d instanceof Delivery.Received(Message m) && m.kind() == Wire.STAFF
                        && unknown.contains(Wire.staff(m.body()).order().getClass())) {
                    byte[] b = m.body().clone();
                    // The order's tag follows the realm, a length and its bytes.
                    b[2 + (((b[0] & 0xff) << 8) | (b[1] & 0xff))] = 99;
                    out.add(new Delivery.Received(new Message(m.id(), m.from(), m.instance(), m.to(), m.kind(), b, m.key())));
                } else {
                    out.add(d);
                }
            }
            return out;
        }

        @Override
        public int world() {
            return endpoint.world();
        }

        @Override
        public long instance() {
            return endpoint.instance();
        }

        @Override
        public Mode mode() {
            return endpoint.mode();
        }

        @Override
        public Snapshot joined() {
            return endpoint.joined();
        }

        @Override
        public void post(Message m) {
            endpoint.post(m);
        }

        @Override
        public boolean postWithin(java.sql.Connection c, Message m) throws java.sql.SQLException {
            return endpoint.postWithin(c, m);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> flush() {
            return endpoint.flush();
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> catchUp() {
            return endpoint.catchUp();
        }

        @Override
        public boolean fenced() {
            return endpoint.fenced();
        }

        @Override
        public void log(java.util.function.Consumer<String> log) {
            endpoint.log(log);
        }

        @Override
        public long readThrough() {
            return endpoint.readThrough();
        }

        @Override
        public void close() {
            endpoint.close();
        }
    }

    /**
     * World Two stopped by a restart's countdown and booted again by its host as a world on an older jar that has no
     * reader for the orders in {@code unknown}: a rolling upgrade's two versions side by side. The new world Two.
     */
    private static GameServer olderTwo(Worlds worlds, java.util.Set<Class<?>> unknown) throws Exception {
        GameServer was = worlds.worlds().get(1).server();
        worlds.deployment().wrapEndpoints(e -> e.world() == 2 ? new OlderJar(e, unknown) : e);
        assertTrue(was.restart(1), "world Two's restart");
        ContentLiveWorld.waitFor(() -> worlds.worlds().get(1).server() != was, "world Two booted again");
        return worlds.worlds().get(1).server();
    }

    /** What world Two logs of the first staff order it has no reader for, from world One. */
    private static final String PASSED_OVER = "the bus: a message of kind " + Wire.STAFF + " from world 1 is not one this jar knows";

    /**
     * §6's rolling upgrade (docs/account-changes.md): world Two on an older jar, which has no reader for an account
     * change's order, passes over the {@code ::setgroup} and the {@code ::mute} that world One makes of its player,
     * logging it once, and its player plays on as it was, told nothing. The store holds both through world Two's final
     * save, and the player's next login there takes them.
     */
    @Test
    void aWorldOnAnOlderJarPassesOverAnAccountChangeWhichHoldsAtItsPlayersNextLoginThere(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("olderchange");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("tom", USER, RADIUM),
                new Made("pat", USER, RADIUM)));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            worlds.watch(() -> {});
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = olderTwo(worlds, java.util.Set.of(fastrsc.server.social.StaffOrder.AccountChanged.class));
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client tom = ContentLiveWorld.connect(two.port(), keys, "tom")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "tom", p -> p) != null
                        && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("tom")), 10_000), "both in, tom seen");
                admin.command("setgroup tom 8");
                told(admin, "tom@whi@ to group ");
                admin.command("mute tom 10");
                told(admin, "You have given tom a 10 minute mute.");
                // A login after both changes on the bus: once world Two has it, it has taken both orders.
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connect(one.port(), keys, "pat")) {
                    ContentLiveWorld.waitFor(() -> two.call(() -> two.world().onlineElsewhere.test(Logins.usernameToHash("pat")), 10_000),
                            "world Two sees pat");
                }
                // The server log's own thread writes the line a moment after the call.
                ContentLiveWorld.waitFor(() -> Files.readString(dir.resolve("two.log")).contains(PASSED_OVER), "world Two logs the pass-over");
                String log = Files.readString(dir.resolve("two.log"));
                assertEquals(1, log.split(java.util.regex.Pattern.quote(PASSED_OVER), -1).length - 1, "passed over, logged once");
                assertEquals(10, (int) of(two, "tom", p -> p.groupId), "tom's group in play as it was");
                assertEquals(Boolean.FALSE, of(two, "tom", p -> (p.flags.muteExpires() != null)), "no mute in tom's play");
                assertFalse(tom.text().contains("has set your group to") || tom.text().contains("You have received"), "tom told nothing");
                logOut(tom, two, db, "tom");
            }
            assertEquals(List.of("8"), query(db, userColumn("rank", "tom")), "world Two's final save leaves the rank");
            try (ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "tom")) {
                ContentLiveWorld.waitFor(() -> of(two, "tom", p -> p) != null, "tom back on world Two");
                assertEquals(8, (int) of(two, "tom", p -> p.groupId), "the group at tom's next login there");
                long now = two.call(() -> two.world().wallTime(), 10_000);
                assertTrue(of(two, "tom", p -> p.flags.muteExpires()) instanceof Long end && end > now, "the mute at tom's next login there");
            }
        }
    }

    /**
     * A rename parked with a world on an older jar, which has no reader for the order (docs/account-changes.md §4.9,
     * docs/backbone.md): world Two passes it over, so its player is not told, its logout renames nothing and the staff
     * member hears nothing more, as a world's crash loses the rename. The account keeps its name, and its player logs in
     * under it again.
     */
    @Test
    void aWorldOnAnOlderJarDropsAParkedRenameAsACrashWould(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("olderrename");
        characters(database, dataRoot, List.of(new Made("admin1", ADMIN, RADIUM), new Made("gus", USER, RADIUM)));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            worlds.watch(() -> {});
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = olderTwo(worlds, java.util.Set.of(fastrsc.server.social.StaffOrder.RenameParked.class));
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1")) {
                try (ContentLiveWorld.Client gus = ContentLiveWorld.connect(two.port(), keys, "gus")) {
                    ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "gus", p -> p) != null
                            && one.call(() -> one.world().onlineElsewhere.test(Logins.usernameToHash("gus")), 10_000), "both in, gus seen");
                    admin.command("rename gus Gustav no test");
                    told(admin, "@whi@Player @cya@gus@whi@ will be renamed to @cya@Gustav@whi@ next login.");
                    ContentLiveWorld.waitFor(() -> Files.readString(dir.resolve("two.log")).contains(PASSED_OVER), "world Two passes it over");
                    logOut(gus, two, db, "gus");
                    assertFalse(gus.text().contains("You will be renamed"), "gus told nothing");
                }
                // Where world Two had the order, it would rename gus once his final save committed.
                Thread.sleep(2_000);
                assertEquals(List.of("gus"), query(db, "SELECT username FROM accounts WHERE lower(username) LIKE 'gus%'"), "not renamed");
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "gus")) {
                    ContentLiveWorld.waitFor(() -> of(two, "gus", p -> p) != null, "gus logs in under his name again");
                }
                assertFalse(admin.text().contains("was successfully renamed"), "the staff member hears nothing more");
            }
        }
    }
}
