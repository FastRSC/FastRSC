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
import fastrsc.server.player.WordFilter.Kind;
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
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Live Uranium worlds of one deployment with their content, over sockets, each booted as its own JVM would boot it, and
 * a moderator's word commands on world One and world Two. Upstream's chat filter lists are one world's, in its memory and
 * three files of its working directory, which a word command rewrites (MessageFilter.java:27-126, :406-431); here they
 * are the deployment's, a deliberate deviation (design §2, D-filter-words-shared): a bad word put on on world One filters
 * on world Two at its next tick boundary, a removal and an alert word reach it alike, {@code ::syncgoodwordsbadwords}
 * reads the store's lists again, every change is a staff row, and a data root's file is taken into the store once as a
 * world boots and left as it is. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class FilterWordsAcrossWorldsLiveTest {

    private static final String REALM = "authentic";
    private static final String CONF = "uranium.conf";
    private static final int MOD = 3;
    private static final int USER = 10;
    private static final List<String> FILES = List.of("badwords.txt", "goodwords.txt", "alertwords.txt");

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

    private static DeploymentConfig world(Database.Config database, int number, String name, Path dataRoot, Path logs) {
        return new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(REALM), List.of(new DeploymentConfig.World(number, name, REALM, dataRoot, CONF,
                        Map.of("server_name", name, "server_port", "0", "session_id_sender_timer", "0", "server_sided_word_filtering", "true"),
                        false, 4, logs, true)),
                Map.of(), "off");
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

    private static List<String> words(GameServer server, Kind kind) throws Exception {
        return server.call(() -> server.world().wordFilter.words(kind), 10_000);
    }

    /** What {@code name}, online on {@code server}, saying {@code line} in public chat is filtered to there. */
    private static String said(GameServer server, String name, String line) throws Exception {
        return server.call(() -> {
            Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            return server.world().wordFilter.filter(p, line, "chat");
        }, 10_000);
    }

    private static boolean online(GameServer server, String name) throws Exception {
        return server.call(() -> {
            Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            return p != null && p.loggedIn;
        }, 10_000);
    }

    @Test
    void aWordPutOnOnOneWorldFiltersOnTheOtherAtItsNextBoundaryAndAfterItBootsAgain(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = LiveRoot.of(Path.of(root));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Database.Config database = TestPostgres.scratch("filterwords");
        characters(database, dataRoot, Map.of("mod1", MOD, "mod2", MOD, "bob", USER));
        // The JVM's live root, which a world on its own in another test of this JVM may have made its files in.
        Map<Path, byte[]> held = new HashMap<>();
        for (String name : FILES) {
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
            try (ContentLiveWorld.Client mod1 = ContentLiveWorld.connect(one.port(), keys, "mod1");
                    ContentLiveWorld.Client _ = ContentLiveWorld.connect(two.port(), keys, "bob")) {
                ContentLiveWorld.waitFor(() -> online(one, "mod1") && online(two, "bob"), "mod1 on One, bob on Two");
                assertEquals("zorkmid", said(two, "bob", "zorkmid"));

                mod1.command("addbadword Zorkmid");
                ContentLiveWorld.waitFor(() -> words(two, Kind.BAD).contains("zorkmid"), "world Two has the bad word");
                ContentLiveWorld.waitFor(() -> mod1.text().contains("Added @red@Zorkmid@whi@ to the badwords list."), "the moderator told");
                assertTrue(mod1.text().contains("Loaded 0 goodwords, 0 badwords, and 0 alertwords from disk."), mod1.text());
                assertEquals("*******", said(two, "bob", "zorkmid"), "filtered on world Two");
                assertEquals(List.of("zorkmid"), query(db, "SELECT word FROM filter_words WHERE kind = 'bad'"));
                for (String name : FILES) {
                    assertFalse(Files.exists(dataRoot.resolve(name)), "a deployment's world writes no " + name);
                }
                assertEquals(List.of("1 mod1 t {\"list\": \"bad\", \"added\": [\"zorkmid\"], \"removed\": []}"), query(db,
                        "SELECT s.world || ' ' || s.issuer || ' ' || (s.issuer_id = a.id)::text::char || ' ' || s.detail::text FROM staff_actions s"
                                + " JOIN accounts a ON lower(a.username) = 'mod1' WHERE s.action = 'filter_words'"), "the staff row, by the moderator");

                mod1.command("addalertword wumpus");
                ContentLiveWorld.waitFor(() -> words(two, Kind.ALERT).contains("wumpus"), "world Two has the alert word");
                mod1.command("addgoodword zorkmids");
                ContentLiveWorld.waitFor(() -> words(two, Kind.GOOD).contains("zorkmids"), "world Two has the good word");
                assertEquals("zorkmids", said(two, "bob", "zorkmids"), "a good word holds its letters aside on world Two");
                mod1.command("removebadword zorkmid");
                ContentLiveWorld.waitFor(() -> !words(two, Kind.BAD).contains("zorkmid"), "world Two takes the bad word off");
                assertEquals("zorkmid", said(two, "bob", "zorkmid"));
                assertEquals(words(one, Kind.BAD), words(two, Kind.BAD));
                assertEquals(words(one, Kind.ALERT), words(two, Kind.ALERT));
                assertEquals(words(one, Kind.GOOD), words(two, Kind.GOOD));

                // ::syncgoodwordsbadwords on world Two reads the store's lists again, a word put on in memory alone gone.
                mod1.command("addbadword grue");
                ContentLiveWorld.waitFor(() -> words(two, Kind.BAD).contains("grue"), "world Two has grue");
                two.call(() -> two.world().wordFilter.add(Kind.BAD, "ephemeral"), 10_000);
                try (ContentLiveWorld.Client mod2 = ContentLiveWorld.connect(two.port(), keys, "mod2")) {
                    ContentLiveWorld.waitFor(() -> online(two, "mod2"), "mod2 on Two");
                    mod2.command("syncgoodwordsbadwords");
                    ContentLiveWorld.waitFor(() -> mod2.text().contains("Loaded 1 goodwords, 1 badwords, and 1 alertwords from disk."),
                            "the reload's counts, the store's");
                }
                assertEquals(List.of("grue"), words(two, Kind.BAD));
            }

            // World Two boots again, on a data root that now holds an upstream world's bad words file: what the store holds,
            // and the file's words, taken once; world One, running, is told of them.
            second.close();
            Files.writeString(dataRoot.resolve("badwords.txt"), "Plugh\ngrue\n");
            second = Worlds.boot(world(database, 2, "Two", dataRoot, dir));
            GameServer again = second.worlds().get(0).server();
            assertEquals(List.of("plugh", "grue"), words(again, Kind.BAD), "the store's, and the file's new word, sorted as a load sorts");
            assertEquals(List.of("wumpus"), words(again, Kind.ALERT));
            ContentLiveWorld.waitFor(() -> words(one, Kind.BAD).contains("plugh"), "world One is told of the file's word");
            assertEquals("Plugh\ngrue\n", Files.readString(dataRoot.resolve("badwords.txt")), "the operator's file is left as it is");
            try (Stream<Path> logs = Files.walk(dir)) {
                List<String> lines = new ArrayList<>();
                for (Path p : logs.filter(Files::isRegularFile).toList()) {
                    Files.readAllLines(p).stream().filter(l -> l.contains("Took the 2 badwords of ")).forEach(lines::add);
                }
                assertEquals(1, lines.size(), lines.toString());
                assertTrue(lines.getFirst().endsWith("not taken before into the deployment's store, putting 1 line on its list; the file is left as it is"),
                        lines.getFirst());
            }

            // A boot on the same file takes nothing again: a word taken off since stays off.
            try (ContentLiveWorld.Client mod1 = ContentLiveWorld.connect(one.port(), keys, "mod1")) {
                ContentLiveWorld.waitFor(() -> online(one, "mod1"), "mod1 on One again");
                mod1.command("removebadword plugh");
                ContentLiveWorld.waitFor(() -> !words(again, Kind.BAD).contains("plugh"), "world Two takes plugh off");
            }
            second.close();
            second = Worlds.boot(world(database, 2, "Two", dataRoot, dir));
            assertEquals(List.of("grue"), words(second.worlds().get(0).server(), Kind.BAD));
            assertEquals(List.of("bad grue", "bad plugh"), query(db, "SELECT kind || ' ' || word FROM filter_word_imports ORDER BY word"));
        } finally {
            second.close();
            first.close();
            for (String name : FILES) {
                Files.deleteIfExists(dataRoot.resolve(name));
            }
            for (Map.Entry<Path, byte[]> file : held.entrySet()) {
                Files.write(file.getKey(), file.getValue());
            }
        }
    }
}
