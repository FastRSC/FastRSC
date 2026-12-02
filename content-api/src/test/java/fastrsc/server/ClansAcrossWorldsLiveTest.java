package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two live Uranium worlds of one realm with clans and their content, over sockets: what a member on one world sees of a
 * player on the other, which upstream, one world, shows of a player beside it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ClansAcrossWorldsLiveTest {

    private static final String REALM = "authentic";
    private static final String CONF = "uranium.conf";
    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final int LOGOUT = 102;
    private static final String GREENS = "@whi@[@cla@Greens@whi@] ";

    /**
     * An admin's chosen icon ({@code ::set_icon}) is the one another world shows on its clan join line, its clan chat
     * and its global chat read as private messages, as upstream's lines take {@code getIcon} (Clan.java:155,
     * ActionSender.java:1318, Player.java:3519-3524).
     */
    @Test
    void anAdminsChosenIconReachesTheOtherWorld(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("clanicon");
        characters(database, dataRoot, Map.of("ann", USER, "admin1", ADMIN));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir))) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client ann = ContentLiveWorld.connect(one.port(), keys, "ann");
                    ContentLiveWorld.Client admin = ContentLiveWorld.connect(two.port(), keys, "admin1")) {
                ContentLiveWorld.waitFor(() -> here(one, "ann") && here(two, "admin1") && elsewhere(one, "admin1")
                        && elsewhere(two, "ann"), "each on its world, and seen from the other");
                clan(ann, 0, "Greens", "GRN");
                ContentLiveWorld.waitFor(() -> ann.text().contains("You have created clan: Greens"), "the clan made");
                admin.send(111, (byte) 11, (byte) 0);
                admin.command("set_icon 7");
                ContentLiveWorld.waitFor(() -> two.call(() -> player(two, "admin1").preferredIcon == 7
                        && Boolean.FALSE.equals(player(two, "admin1").cache.get("p_block_invites")), 10_000), "the icon chosen");
                clan(ann, 2, "admin1");
                ContentLiveWorld.waitFor(() -> admin.text().contains("has invited you to join clan"), "the invitation across");
                clan(admin, 3);
                String joined = GREENS + "admin1 has joined the clan!";
                ContentLiveWorld.waitFor(() -> ann.text().contains(joined), "the join seen on world One");
                assertEquals(7, iconBefore(ann.text(), joined), "the join line's icon");

                admin.command("c hello");
                ContentLiveWorld.waitFor(() -> ann.text().contains(GREENS + "@cya@"), "the clan line on world One");
                assertEquals(7, iconBefore(ann.text(), GREENS + "@cya@"), "the clan line's icon");

                one.call(() -> player(one, "ann").cache.put("private_message_global", true), 10_000);
                ByteArrayOutputStream line = new ByteArrayOutputStream();
                line.writeBytes("Global$\n".getBytes(StandardCharsets.ISO_8859_1));
                line.writeBytes(fastrsc.server.protocol.ChatCipher.encode("hi there"));
                admin.send(218, line.toByteArray());
                String global = "Global$admin1\nGlobal$admin1\n";
                ContentLiveWorld.waitFor(() -> ann.text().contains(global), "the global line on world One");
                int at = ann.text().indexOf(global) + global.length();
                assertEquals(7, intAt(ann.text(), at), "the global line's icon");
            }
        }
    }

    /**
     * An invitation from a player of another world who has logged out there and was then kicked from its clan while
     * offline joins that clan, as upstream's does: the logout leaves the inviter's {@code Player} its clan
     * (ClanManager.java:95-104), a kick of a member offline does not clear it (Clan.java:59-62), and {@code accept}
     * reads it (ClanInvite.java:99-108).
     */
    @Test
    void anInvitationFromAnotherWorldOutlivesItsInvitersLogoutAndKick(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("claninvite");
        characters(database, dataRoot, Map.of("cy", USER, "ann", USER, "bea", USER, "dan", USER));
        try (Worlds worlds = Worlds.boot(twoWorlds(database, dataRoot, dir)); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            try (ContentLiveWorld.Client cy = ContentLiveWorld.connect(one.port(), keys, "cy");
                    ContentLiveWorld.Client ann = ContentLiveWorld.connect(one.port(), keys, "ann");
                    ContentLiveWorld.Client bea = ContentLiveWorld.connect(two.port(), keys, "bea");
                    ContentLiveWorld.Client dan = ContentLiveWorld.connect(two.port(), keys, "dan")) {
                ContentLiveWorld.waitFor(() -> here(one, "cy") && here(one, "ann") && here(two, "bea") && here(two, "dan")
                        && elsewhere(one, "bea") && elsewhere(one, "dan") && elsewhere(two, "ann"), "each on its world, and seen from the other");
                for (ContentLiveWorld.Client c : List.of(ann, bea, dan)) {
                    c.send(111, (byte) 11, (byte) 0);
                }
                ContentLiveWorld.waitFor(() -> unblocked(one, "ann") && unblocked(two, "bea") && unblocked(two, "dan"), "invitations let in");
                clan(cy, 0, "Greens", "GRN");
                ContentLiveWorld.waitFor(() -> cy.text().contains("You have created clan: Greens"), "the clan made");
                clan(cy, 2, "ann");
                ContentLiveWorld.waitFor(() -> ann.text().contains("has invited you to join clan"), "ann invited");
                clan(ann, 3);
                ContentLiveWorld.waitFor(() -> cy.text().contains(GREENS + "ann has joined the clan!"), "ann in");
                clan(cy, 2, "dan");
                ContentLiveWorld.waitFor(() -> dan.text().contains("has invited you to join clan"), "dan invited across");
                clan(dan, 3);
                ContentLiveWorld.waitFor(() -> cy.text().contains(GREENS + "dan has joined the clan!"), "dan in");

                clan(ann, 2, "bea");
                ContentLiveWorld.waitFor(() -> bea.text().contains("ann has invited you to join clan"), "bea invited across");
                ContentLiveWorld.waitFor(() -> {
                    if (!here(one, "ann")) {
                        return true;
                    }
                    ann.send(LOGOUT);
                    Thread.sleep(500);
                    return false;
                }, "ann logged out");
                ContentLiveWorld.waitFor(() -> !elsewhere(two, "ann"), "world Two sees ann gone");
                clan(cy, 5, "ann");
                ContentLiveWorld.waitFor(() -> dan.text().contains(GREENS + "ann left Greens"), "the kick seen on world Two");

                clan(bea, 3);
                ContentLiveWorld.waitFor(() -> cy.text().contains(GREENS + "bea has joined the clan!"), "bea joins Greens");
                ContentLiveWorld.waitFor(() -> members(db).equals(List.of("cy", "dan", "bea")), "the record's members");
            }
        }
    }

    // ----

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
                for (Map.Entry<String, Integer> c : new TreeMap<>(groups).entrySet()) {
                    store.create(new NewCharacter(c.getKey(), hash, "127.0.0.1", "127.0.0.1", c.getValue(), 120, 648, 1_000, 1,
                            skills.minLevels().clone(), skills.newXp())).join();
                }
            }
        }
    }

    /** Clans on, and global chat without content's {@code ::globalrules}. */
    private static DeploymentConfig.World world(int number, String name, Path dataRoot, Path logs) {
        return new DeploymentConfig.World(number, name, REALM, dataRoot, CONF, Map.of("server_name", name, "server_port", "0",
                "session_id_sender_timer", "0", "want_clans", "true", "want_global_rules_agreement", "false"), false, 4, logs, true);
    }

    private static DeploymentConfig twoWorlds(Database.Config database, Path dataRoot, Path logs) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, "One", dataRoot, logs), world(2, "Two", dataRoot, logs)),
                Map.of(), "off");
    }

    private static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return LiveRoot.of(Path.of(root));
    }

    /** The world's logged-in player of that name; game thread only. */
    private static Player player(GameServer server, String name) {
        Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
        return p == null || !p.loggedIn ? null : p;
    }

    private static boolean here(GameServer server, String name) throws Exception {
        return server.call(() -> player(server, name) != null, 10_000);
    }

    /** Whether the world sees the player online on another world. */
    private static boolean elsewhere(GameServer server, String name) throws Exception {
        return server.call(() -> server.world().onlineElsewhere.test(Logins.usernameToHash(name)), 10_000);
    }

    private static boolean unblocked(GameServer server, String name) throws Exception {
        return server.call(() -> player(server, name) != null && Boolean.FALSE.equals(player(server, name).cache.get("p_block_invites")),
                10_000);
    }

    /** 199, option 11: the clan option and its fields. */
    private static void clan(ContentLiveWorld.Client c, int option, Object... fields) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(11);
        b.write(option);
        for (Object o : fields) {
            if (o instanceof String s) {
                b.writeBytes((s + "\n").getBytes(StandardCharsets.ISO_8859_1));
            } else {
                b.write((Integer) o);
            }
        }
        c.send(199, b.toByteArray());
    }

    /**
     * The icon of the first server message whose text begins with {@code text}: the custom client's server message is
     * its icon's four bytes, its type, its sender flag, then its text.
     */
    private static int iconBefore(String seen, String text) {
        int at = seen.indexOf(text);
        assertTrue(at >= 6, "no " + text);
        return intAt(seen, at - 6);
    }

    private static int intAt(String s, int at) {
        return (s.charAt(at) & 0xff) << 24 | (s.charAt(at + 1) & 0xff) << 16 | (s.charAt(at + 2) & 0xff) << 8 | s.charAt(at + 3) & 0xff;
    }

    /** The clan's members in the record, in order. */
    private static List<String> members(Database db) {
        return db.idempotent(c -> {
            List<String> out = new java.util.ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT m.username FROM clan_members m"
                    + " JOIN clans k ON k.id = m.clan_id WHERE k.name = 'Greens' AND NOT k.deleted ORDER BY m.ord")) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }
}
