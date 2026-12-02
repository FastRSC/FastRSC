package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.backbone.importer.UpstreamFixture;
import fastrsc.backbone.importer.UpstreamMysql;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.rng.Streams;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.Writer;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Properties;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A character from upstream's MySQL schema, brought over by the command line's MySQL path on a deployment config, logs
 * in to a Uranium world of the deployment over a real socket and plays: its inventory and skills are what upstream held,
 * it walks, and its logout saves where it went. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ImportedCharacterTest {

    private static final String NAME = "Importee";

    @Test
    void a_character_imported_from_mysql_logs_in_and_plays(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);

        UpstreamMysql my = UpstreamMysql.create();
        String hash = BCrypt.hashpw(Deployed.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        UpstreamFixture.account(my, 1, NAME, ", x, y, login_date, login_ip, combatstyle, quest_points", ", 120, 648, 1700000000, '1.2.3.4',"
                + " 2, 3",
                "UPDATE players SET pass = '" + hash + "' WHERE id = 1",
                "UPDATE curstats SET attack = 40, hits = 33 WHERE playerID = 1",
                "UPDATE maxstats SET attack = 41, hits = 35 WHERE playerID = 1",
                "UPDATE experience SET attack = 150000, hits = 90000 WHERE playerID = 1",
                // Coins, and a bronze dagger wielded: an authentic world keeps worn items in the inventory (no equipment tab).
                "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (5000000001, 10, 25000, 0, 0),"
                        + " (5000000002, 62, 1, 0, 1), (5000000003, 20, 7, 0, 0)",
                "INSERT INTO invitems (playerID, itemID, slot) VALUES (1, 5000000002, 1), (1, 5000000001, 0)",
                "INSERT INTO bank (playerID, itemID, slot) VALUES (1, 5000000003, 0)",
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES (1, 2, 'setting_block_global_friend', 'false')");

        Properties props = Deployed.properties(url, root, dir, 1);
        props.setProperty("import.uranium", "authentic");
        Path config = dir.resolve("deployment.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            props.store(w, "the deployment the import goes into");
        }
        Path password = dir.resolve("upstream.password");
        Files.writeString(password, "");
        PrintStream out = System.out;
        ByteArrayOutputStream shown = new ByteArrayOutputStream();
        try {
            System.setOut(new PrintStream(shown, true, StandardCharsets.UTF_8));
            ImportCli.main(new String[] {"--old-names", config.toString(), "mysql", my.url(), "root", password.toString(), "", "Uranium"});
        } finally {
            System.setOut(out);
        }
        String report = shown.toString(StandardCharsets.UTF_8);
        assertTrue(report.contains("Uranium#1 " + NAME + ": imported into authentic"), report);

        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            int port = worlds.worlds().getFirst().server().port();
            try (Client c = Client.connect(port, NAME)) {
                c.sendLogin(Deployed.PASSWORD, keys);
                int answer = c.answer();
                assertEquals(0x40, answer & 0x40, "the login: " + answer);

                Client.Frame inventory = c.await(f -> f.opcode() == 53, Duration.ofSeconds(10));
                assertNotNull(inventory, "the inventory");
                ByteBuffer b = ByteBuffer.wrap(inventory.payload());
                assertEquals(2, b.get());
                // Coins, a stack: its amount follows; the dagger, worn, has none (SEND_INVENTORY).
                assertEquals(10, b.getShort());
                assertEquals(0, b.get());
                assertEquals(0, b.get());
                assertEquals(25_000, b.getInt());
                assertEquals(62, b.getShort());
                assertEquals(1, b.get(), "the dagger is worn");
                assertEquals(0, b.get());
                assertEquals(0, b.remaining());

                Client.Frame stats = c.await(f -> f.opcode() == 156, Duration.ofSeconds(10));
                assertNotNull(stats, "the skills");
                ByteBuffer s = ByteBuffer.wrap(stats.payload());
                assertEquals(18 * 2 + 18 * 4 + 1, s.remaining());
                assertEquals(40, s.get(0), "attack");
                assertEquals(33, s.get(3), "hits");
                assertEquals(41, s.get(18), "attack's maximum");
                assertEquals(150_000, s.getInt(36), "attack's experience");
                assertEquals(3, s.get(18 * 2 + 18 * 4), "quest points");

                // A walk two tiles east, then the logout's save.
                c.send(187, (byte) 0, (byte) 122, (byte) 2, (byte) 136);
                c.await(f -> false, Duration.ofSeconds(4));
                assertTrue(c.logOut(Duration.ofSeconds(20)), "logged out");
            }
        }
        assertEquals(122, Pg.one(url, "SELECT c.x FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = '"
                + NAME + "'"), "saved where it walked");
        assertEquals(648, Pg.one(url, "SELECT c.y FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = '"
                + NAME + "'"));
        assertTrue(Pg.one(url, "SELECT c.last_login_ws FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = '"
                + NAME + "'") > 1_700_000_000L, "its login saved");
        assertEquals(7, Pg.one(url, "SELECT b.amount[1] FROM character_banks b JOIN characters c ON c.id = b.character_id JOIN accounts a"
                + " ON a.id = c.account_id WHERE a.username = '" + NAME + "'"), "the bank kept");
    }
}
