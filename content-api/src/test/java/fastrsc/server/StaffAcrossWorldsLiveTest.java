package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.AccountsCli;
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
import fastrsc.server.persist.StaffIndex;
import fastrsc.server.rng.Streams;
import fastrsc.server.social.Backbone;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two live Uranium worlds of one realm with their content, over sockets, and staff commands for a player who is on the
 * other world. Upstream is one world, where the player would be online: {@code ::ban} logs it out there and then
 * (GameDatabase.java:464-469), and {@code ::mute} sets its cache (PlayerModerator.java:321-347, Player.java:1358-1366),
 * which its saves then write. Here an admin on world One bans a player on world Two, who is logged out by world Two;
 * and mutes another, whose cache on world Two takes the mute, so it binds there at once and world Two's logout save
 * writes what world One wrote. A staff member of the commanding one's rank or above is refused a ban and a mute wherever
 * it is. And what a world's staff commands look up, its account index and its staff index, follows the other worlds:
 * a character made there, a rename made there, a rename by the account tools. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class StaffAcrossWorldsLiveTest {

    private static final String REALM = "authentic";
    private static final String CONF = "uranium.conf";
    private static final int ADMIN = 1;
    private static final int SUPER_MODERATOR = 2;
    private static final int USER = 10;
    private static final int LOGOUT = 102;

    /** The account's mute keys ({@code mute_expires}, {@code global_mute}) stored, by name, those of {@code value} alone when given. */
    private static String mutes(String username, String value) {
        return "SELECT k.name FROM accounts a JOIN users w ON w.id = a.user_id, unnest(w.cache_key, w.cache_value) u (id, v)"
                + " JOIN cache_keys k ON k.id = u.id"
                + " WHERE a.username = '" + username + "' AND k.name IN ('mute_expires', 'global_mute')"
                + (value == null ? "" : " AND u.v = '" + value + "'") + " ORDER BY k.name";
    }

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

    private static DeploymentConfig.World world(int number, String name, Path dataRoot, Path logs) {
        return new DeploymentConfig.World(number, name, REALM, dataRoot, CONF,
                Map.of("server_name", name, "server_port", "0", "session_id_sender_timer", "0"), false, 4, logs, true);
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

    private static DeploymentConfig twoWorlds(Database.Config database, Path dataRoot, Path logs) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, "One", dataRoot, logs), world(2, "Two", dataRoot, logs)), Map.of(), "off");
    }

    private static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return LiveRoot.of(Path.of(root));
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int at = text.indexOf(line); at >= 0; at = text.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }

    /** The world's staff index entry of that name, its case aside, read on its game thread; null for none. */
    private static StaffIndex.Entry indexed(GameServer server, String name) throws Exception {
        return server.call(() -> server.world().staffIndex.lowerEquals(name), 10_000);
    }

    /** The account tools' command line on the deployment, which must succeed. */
    private static void tools(Path config, String... args) throws Exception {
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        String[] all = new String[args.length + 1];
        all[0] = config.toString();
        System.arraycopy(args, 0, all, 1, args.length);
        int code = AccountsCli.run(all, new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8),
                new PrintStream(err, true, StandardCharsets.UTF_8));
        assertEquals(0, code, String.join(" ", args) + ": " + err.toString(StandardCharsets.UTF_8));
    }

    @Test
    void aBanLogsOutAndAMuteHoldsForAPlayerOnAnotherWorld(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("staff");
        characters(database, dataRoot, Map.of("admin1", ADMIN, "bob", USER, "carol", USER));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "bob");
                    ContentLiveWorld.Client carol = ContentLiveWorld.connect(two.port(), keys, "carol")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null && of(two, "bob", p -> p) != null
                        && of(two, "carol", p -> p) != null, "everyone in their worlds");

                admin.command("ban bob -1");
                ContentLiveWorld.waitFor(() -> of(two, "bob", p -> p) == null, "world Two logs bob out");
                assertEquals(List.of("-1"), query(db, "SELECT u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'bob'"));
                assertNotNull(of(two, "carol", p -> p), "the ban is bob's alone");

                admin.command("mute carol -1");
                ContentLiveWorld.waitFor(() -> Long.valueOf(-1).equals(of(two, "carol", p -> p.cache.get("mute_expires")))
                        && Long.valueOf(-1).equals(of(two, "carol", p -> p.cache.get("global_mute"))), "the mute in carol's cache on world Two");
                // World Two's logout save, which writes no account state.
                ContentLiveWorld.waitFor(() -> {
                    if (of(two, "carol", p -> p) == null) {
                        return true;
                    }
                    carol.send(LOGOUT);
                    Thread.sleep(500);
                    return false;
                }, "carol logged out");
                ContentLiveWorld.waitFor(() -> query(db, "SELECT 1 FROM sessions s JOIN accounts i ON i.id = s.account_id"
                        + " WHERE i.username = 'carol' AND s.world IS NULL").size() == 1, "world Two's final save released carol");
                assertEquals(List.of("global_mute", "mute_expires"), query(db, mutes("carol", "-1")), "world Two's save kept the mute");
            }
        }
    }

    /**
     * A super moderator on world One and three administrators, one beside it, one on world Two, one offline: each ban,
     * mute, IP ban and IP mute naming one of them is refused before anything is written, where upstream refuses only the
     * one its world holds (Moderator.java:1241-1245, PlayerModerator.java:408-411, SuperModerator.java:555-558,
     * :657-660), a deliberate deviation (design §2, U165). A player's ban and mute after them go through.
     */
    @Test
    void aStaffMemberOfEqualOrGreaterRankIsRefusedOnlineHereElsewhereOrOffline(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("rank");
        characters(database, dataRoot, Map.of("smod", SUPER_MODERATOR, "adminhere", ADMIN, "adminthere", ADMIN, "adminaway", ADMIN,
                "pat", USER));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client smod = ContentLiveWorld.connect(one.port(), keys, "smod");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(one.port(), keys, "adminhere");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "adminthere")) {
                ContentLiveWorld.waitFor(() -> of(one, "smod", p -> p) != null && of(one, "adminhere", p -> p) != null
                        && of(two, "adminthere", p -> p) != null, "everyone in their worlds");
                List<String> admins = List.of("adminhere", "adminthere", "adminaway");
                for (String admin : admins) {
                    for (String command : List.of("ban", "mute", "ipban", "ipmute")) {
                        smod.command(command + " " + admin + " 60");
                        Thread.sleep(700);
                    }
                }
                smod.command("ban pat 60");
                Thread.sleep(700);
                smod.command("mute pat 60");
                ContentLiveWorld.waitFor(() -> {
                    StaffIndex.Entry pat = indexed(one, "pat");
                    return pat.banned != 0 && pat.muteExpires != null;
                }, "pat banned and muted, after every command before");
                ContentLiveWorld.waitFor(() -> query(db, "SELECT 1 FROM accounts a JOIN users u ON u.id = a.user_id"
                        + " WHERE a.username = 'pat' AND u.banned_until_ms <> 0").size() == 1
                        && query(db, mutes("pat", null)).contains("mute_expires"), "pat's ban and mute in the store");
                // A live world's game time is the wall clock, so an end made on world One is the one stored and the one world
                // Two reads.
                long end = indexed(one, "pat").banned;
                long left = end - one.call(() -> one.world().wallTime(), 10_000);
                assertTrue(left > 59 * 60_000 && left <= 60 * 60_000, "an hour from world One's now: " + left);
                long wall = end - System.currentTimeMillis();
                assertTrue(wall > 59 * 60_000 && wall <= 60 * 60_000, "an hour from now by the wall clock, as the tools read it: " + wall);
                assertEquals(List.of(String.valueOf(end)), query(db, "SELECT u.banned_until_ms FROM accounts a"
                        + " JOIN users u ON u.id = a.user_id WHERE a.username = 'pat'"));
                StaffIndex.CacheValue muted = indexed(one, "pat").muteExpires;
                assertTrue(query(db, mutes("pat", muted.value())).contains("mute_expires"), "the mute's end as made");
                // Upstream writes the offline mute's two keys one after the other, each its own end (PlayerModerator.java:302-308):
                // the global mute's is the regular one's, or a tick later where the game time moved on between them.
                ContentLiveWorld.waitFor(() -> query(db, mutes("pat", null)).size() == 2, "both of pat's mute keys in the store");
                long global = Long.parseLong(query(db, "SELECT u.v FROM accounts a JOIN users w ON w.id = a.user_id,"
                        + " unnest(w.cache_key, w.cache_value) u (id, v)"
                        + " JOIN cache_keys k ON k.id = u.id WHERE a.username = 'pat' AND k.name = 'global_mute'").getFirst());
                long apart = global - Long.parseLong(muted.value());
                assertTrue(apart >= 0 && apart <= one.config().game().gameTick(), "the global mute's end a tick at most after: " + apart);
                ContentLiveWorld.waitFor(() -> indexed(two, "pat").banned == end && muted.equals(indexed(two, "pat").muteExpires),
                        "world Two holds the same ends");
                long leftTwo = end - two.call(() -> two.world().wallTime(), 10_000);
                assertTrue(leftTwo > 59 * 60_000 && leftTwo <= 60 * 60_000, "and the same hour from world Two's now: " + leftTwo);

                String told = smod.text();
                assertEquals(6, count(told, "You can not ban a staff member of equal or greater rank."), told);
                assertEquals(6, count(told, "You can not mute a staff member of equal or greater rank."), told);
                for (String admin : admins) {
                    StaffIndex.Entry e = indexed(one, admin);
                    assertEquals(0, e.banned, admin);
                    assertNull(e.muteExpires, admin);
                    assertNull(e.globalMute, admin);
                }
                assertEquals(List.of(), query(db, "SELECT a.username FROM accounts a JOIN users u ON u.id = a.user_id"
                        + " WHERE a.username LIKE 'admin%' AND u.banned_until_ms <> 0"));
                for (String admin : admins) {
                    assertEquals(List.of(), query(db, mutes(admin, null)), admin);
                }
                assertNotNull(of(two, "adminthere", p -> p), "still playing on world Two");
                assertNull(of(two, "adminthere", p -> p.cache.get("mute_expires")), "and not muted there");
            }
        }
    }

    /**
     * What staff commands look up follows the other worlds, as upstream's one database shows its one world: a character
     * made on world Two after the boot is in world One's staff index, so {@code ::ban} there names it and logs it out;
     * {@code ::rename} on world One takes the old name out of world Two's account and staff indexes
     * (MySqlGameDatabase.java:179-221); and the account tools' rename takes it out of every world's staff index.
     */
    @Test
    void aCharacterMadeAndANameChangedElsewhereReachEveryWorldsIndexes(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("indexes");
        characters(database, dataRoot, Map.of("admin1", ADMIN, "erin", USER, "fay", USER));
        Properties props = new Properties();
        props.setProperty("database.url", database.url());
        props.setProperty("database.user", TestPostgres.USER);
        props.setProperty("bus", "postgres");
        props.setProperty("realms", REALM);
        props.setProperty("world.1.name", "One");
        props.setProperty("world.1.realm", REALM);
        props.setProperty("world.1.data_root", dataRoot.toString());
        props.setProperty("world.1.conf", CONF);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            props.store(w, "the deployment the tools change");
        }
        Path password = dir.resolve("password");
        Files.writeString(password, "password1\n");
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            Backbone accountsOfTwo = worlds.worlds().get(1).host().backbone();
            try (ContentLiveWorld.Client admin = ContentLiveWorld.connect(one.port(), keys, "admin1")) {
                ContentLiveWorld.waitFor(() -> of(one, "admin1", p -> p) != null, "the admin in world One");

                // A character made on world Two after both booted.
                tools(config, "create", "Newcomer", "--password-file", password.toString());
                ContentLiveWorld.waitFor(() -> indexed(one, "newcomer") != null, "world One's staff index has the newcomer's character");
                try (ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "Newcomer")) {
                    ContentLiveWorld.waitFor(() -> of(two, "Newcomer", p -> p) != null, "the newcomer in world Two");
                    admin.command("ban Newcomer 60");
                    ContentLiveWorld.waitFor(() -> of(two, "Newcomer", p -> p) == null, "world Two logs the newcomer out");
                    assertEquals(1, query(db, "SELECT 1 FROM accounts a JOIN users u ON u.id = a.user_id"
                            + " WHERE a.username = 'Newcomer' AND u.banned_until_ms <> 0").size());
                }

                // ::rename on world One of an account offline.
                assertNotNull(two.call(() -> accountsOfTwo.account("erin"), 10_000));
                admin.command("rename erin Erina yes test");
                ContentLiveWorld.waitFor(() -> two.call(() -> accountsOfTwo.account("Erina"), 10_000) != null,
                        "world Two's account index has the new name");
                assertNull(two.call(() -> accountsOfTwo.account("erin"), 10_000), "and not the old one");
                ContentLiveWorld.waitFor(() -> indexed(two, "Erina") != null, "world Two's staff index has the new name");
                assertNull(indexed(two, "erin"));

                // The account tools' rename.
                tools(config, "rename", "fay", "Faye");
                for (GameServer world : List.of(one, two)) {
                    ContentLiveWorld.waitFor(() -> indexed(world, "Faye") != null, "the staff index has the tools' new name");
                    assertNull(indexed(world, "fay"));
                }
            }
        }
    }
}
