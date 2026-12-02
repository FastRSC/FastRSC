package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfigException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live boot refuses a world with the test capability or {@code not_built=stop}, read from its confs and overrides, and
 * one whose data root holds a login RSA pair that is public: the reference's committed pair, or OpenRSC's own key.
 */
class LiveCheckTest {

    @TempDir
    Path root;

    @BeforeEach
    void dataRoot() throws Exception {
        Files.writeString(root.resolve("connections.conf"), "db_type: sqlite\n");
        Files.writeString(root.resolve("live.conf"), "game:\n\tgame_tick: 430\n\tserver_name: Live\n");
        fastrsc.server.login.RsaKeyTool.generate(root, fastrsc.server.login.RsaKeyTool.BITS, new java.security.SecureRandom());
    }

    private Settings check(Map<String, String> overrides, boolean hostedStore) throws Exception {
        return LiveCheck.check("world 1 (Live)", root, "live.conf", overrides, hostedStore);
    }

    @Test
    void a_live_world_passes_and_contains() throws Exception {
        Settings s = check(Map.of(), true);
        assertFalse(s.testCapability());
        assertEquals(NotBuilt.Mode.CONTAIN, s.notBuilt());
        assertEquals(430, s.durationTick());
        assertEquals(NotBuilt.Mode.CONTAIN, check(Map.of("not_built", "contain"), true).notBuilt());
        assertEquals(NotBuilt.Mode.CONTAIN, check(Map.of("store_host", "localhost:5432", "store_database", "live"), false).notBuilt());
    }

    @Test
    void the_test_capability_is_refused_from_the_conf_or_an_override() throws Exception {
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(Map.of("test_capability", "true"), true));
        assertTrue(r.getMessage().startsWith("world 1 (Live): "), r.getMessage());
        assertTrue(r.getMessage().contains("test_capability"), r.getMessage());
        Files.writeString(root.resolve("live.conf"), "game:\n\ttest_capability: true\n", java.nio.file.StandardOpenOption.APPEND);
        assertThrows(LiveCheck.Refused.class, () -> check(Map.of(), true));
        assertThrows(LiveCheck.Refused.class, () -> check(Map.of("test_capability", "true", "lockstep", "true", "boot_seed", "1"), true));
        assertFalse(check(Map.of("test_capability", "false"), true).testCapability());
    }

    @Test
    void not_built_stop_is_refused() {
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(Map.of("not_built", "stop"), true));
        assertTrue(r.getMessage().contains("not_built"), r.getMessage());
        assertThrows(LiveCheck.Refused.class, () -> check(Map.of("not_built", "STOP"), true));
    }

    /** Each setting this server does not support is refused by its key, before any world boots. */
    @Test
    void each_unsupported_setting_is_refused_by_name() throws Exception {
        for (Map.Entry<Map<String, String>, String> e : Map.of(
                Map.of("want_reset_event", "true"), "want_reset_event: true is unsupported",
                Map.of("want_experience_elixirs", "true"), "want_experience_elixirs: true is unsupported",
                Map.of("want_improved_pathfinding", "true"), "want_improved_pathfinding: true is unsupported",
                Map.of("skip_tutorial_gives_items", "true"), "skip_tutorial_gives_items: true is unsupported",
                Map.of("custom_sprites", "true", "form_fitting_chainmail", "true"),
                "form_fitting_chainmail: true with custom_sprites and without want_equipment_tab is unsupported",
                Map.of("custom_sprites", "true"), "custom_sprites: true without want_custom_quests or want_openpk_points is unsupported",
                Map.of("max_walking_speed", "2"), "max_walking_speed: 2 is unsupported").entrySet()) {
            LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(e.getKey(), true), e.getValue());
            assertTrue(r.getMessage().startsWith("world 1 (Live): " + e.getValue()), r.getMessage());
        }
        check(Map.of("custom_sprites", "true", "form_fitting_chainmail", "true", "want_equipment_tab", "true", "want_custom_quests", "true"), true);
        check(Map.of("custom_sprites", "true", "want_openpk_points", "true"), true);
        check(Map.of("form_fitting_chainmail", "true"), true);
        check(Map.of("max_walking_speed", "1", "want_reset_event", "false"), true);
    }

    /** The Discord bot is refused where upstream would start it: wanted, with a channel and its token file in the data root. */
    @Test
    void the_discord_bot_is_refused_with_its_token_file() throws Exception {
        Map<String, String> bot = Map.of("want_discord_bot", "true", "cross_chat_channel", "1");
        check(bot, true);
        Files.writeString(root.resolve("Live.tok"), "token");
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(bot, true));
        assertEquals("world 1 (Live): want_discord_bot: true with the token file Live.tok is unsupported: this server runs no Discord bot",
                r.getMessage());
        check(Map.of(), true);
    }

    /** Several at once are all named. */
    @Test
    void every_unsupported_setting_of_a_conf_is_named() {
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class,
                () -> check(Map.of("want_reset_event", "true", "max_walking_speed", "3"), true));
        assertTrue(r.getMessage().contains("want_reset_event: true is unsupported") && r.getMessage().contains("max_walking_speed: 3 is unsupported"),
                r.getMessage());
    }

    @Test
    void the_references_committed_pair_is_refused() throws Exception {
        for (String f : new String[] {"client.pem", "server.pem"}) {
            try (var in = LiveCheckTest.class.getResourceAsStream("login/dev-keys/" + f)) {
                Files.copy(in, root.resolve(f), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            }
        }
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(Map.of(), true));
        assertTrue(r.getMessage().startsWith("world 1 (Live): the data root's login RSA pair is the reference's committed dev-keys"),
                r.getMessage());
    }

    /** Only the public half of OpenRSC's key is known: a client.pem with its modulus is refused whatever server.pem holds. */
    @Test
    void openrscs_own_key_is_refused() throws Exception {
        java.math.BigInteger modulus = new java.math.BigInteger("71128662755979681565500074891636857375282675847799596177599015830418647870784778766890034225090993538050151777036707153807108948924606371365820663516"
                + "59813");
        var pub = java.security.KeyFactory.getInstance("RSA").generatePublic(new java.security.spec.RSAPublicKeySpec(modulus,
                java.math.BigInteger.valueOf(65537)));
        Files.writeString(root.resolve("client.pem"), "-----BEGIN PUBLIC KEY-----\n"
                + java.util.Base64.getMimeEncoder(64, new byte[] {'\n'}).encodeToString(pub.getEncoded()) + "\n-----END PUBLIC KEY-----\n");
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> check(Map.of(), true));
        assertTrue(r.getMessage().contains("OpenRSC's own live key"), r.getMessage());
    }

    @Test
    void a_data_root_without_a_pair_cannot_be_read() throws Exception {
        Files.delete(root.resolve("server.pem"));
        assertThrows(java.io.IOException.class, () -> check(Map.of(), true));
    }

    @Test
    void a_setting_the_boot_refuses_is_refused_here_too() {
        assertThrows(ConfigException.class, () -> check(Map.of("lockstep", "true"), true));
        assertThrows(ConfigException.class, () -> check(Map.of(), false));
        assertThrows(ConfigException.class, () -> check(Map.of("store_host", "localhost:5432"), true));
    }

    /** A manifest of the data root's pair, {@code connections.conf} and two files under {@code conf/}, from the corpora's reference. */
    private void manifest(String source) throws Exception {
        Files.createDirectories(root.resolve("conf/server/defs"));
        Files.writeString(root.resolve("conf/server/defs/NpcDefs.json"), "[]");
        Files.writeString(root.resolve("conf/server/defs/ItemDefs.json"), "[]");
        java.util.TreeMap<String, String> files = new java.util.TreeMap<>();
        for (String f : java.util.List.of("client.pem", "server.pem", "connections.conf", "conf/server/defs/NpcDefs.json",
                "conf/server/defs/ItemDefs.json")) {
            files.put(f, DataRootManifest.sha256(root.resolve(f)));
        }
        new DataRootManifest(source, DataRootManifest.JAR, files).write(root);
    }

    /** A deliberate deviation (design §2, D-data-root-manifest): each file that differs is named, in path order. */
    @Test
    void a_data_root_that_differs_from_its_manifest_is_refused_naming_each_file() throws Exception {
        manifest(DataRootManifest.SOURCE);
        LiveCheck.dataRoot(root);
        Files.writeString(root.resolve("conf/server/defs/NpcDefs.json"), "[{}]");
        Files.delete(root.resolve("connections.conf"));
        Files.createDirectories(root.resolve("conf/server/data/sleepwords"));
        Files.writeString(root.resolve("conf/server/data/sleepwords/sleep_word.png"), "png");
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> LiveCheck.dataRoot(root));
        assertEquals(root + ": the data root differs from its manifest: not listed conf/server/data/sleepwords/sleep_word.png,"
                + " changed conf/server/defs/NpcDefs.json, missing connections.conf; assemble it again with"
                + " fastrsc.server.DataRootTool (docs/deploy.md)", r.getMessage());
    }

    /** A deliberate deviation (design §2, D-data-root-manifest): past twenty, the rest are counted. */
    @Test
    void a_long_list_of_differences_is_cut_at_twenty() throws Exception {
        manifest(DataRootManifest.SOURCE);
        for (int i = 0; i < 25; i++) {
            Files.writeString(root.resolve("conf/server/extra" + (char) ('a' + i) + ".txt"), "x");
        }
        LiveCheck.Refused r = assertThrows(LiveCheck.Refused.class, () -> LiveCheck.dataRoot(root));
        assertTrue(r.getMessage().contains("not listed conf/server/extrat.txt, and 5 more;"), r.getMessage());
        assertFalse(r.getMessage().contains("extrau"), r.getMessage());
    }

    /**
     * The files at the top of the data root that the manifest does not list change in place, and are not checked: the IP
     * files an operator edits, the word files staff rewrite, a conf, a world on its own's logs.
     */
    @Test
    void the_files_the_deployment_edits_in_place_are_not_checked() throws Exception {
        manifest(DataRootManifest.SOURCE);
        for (String f : java.util.List.of("ipbans.txt", "ipmutes.txt", "badwords.txt", "goodwords.txt", "alertwords.txt")) {
            Files.writeString(root.resolve(f), "edited\n");
        }
        Files.writeString(root.resolve("live.conf"), "game:\n\tgame_tick: 640\n");
        Files.createDirectories(root.resolve("logs"));
        Files.writeString(root.resolve("logs/Live.log"), "line\n");
        LiveCheck.dataRoot(root);
    }

    /** A deliberate deviation (design §2, D-data-root-manifest): no manifest, or one from another reference, is refused. */
    @Test
    void a_data_root_without_a_manifest_or_from_another_reference_is_refused() throws Exception {
        LiveCheck.Refused none = assertThrows(LiveCheck.Refused.class, () -> LiveCheck.dataRoot(root));
        assertEquals(root + ": no fastrsc-data-root.manifest; assemble the data root with fastrsc.server.DataRootTool (docs/deploy.md)",
                none.getMessage());
        manifest("e3d94fbab0c90092b13daf38c1268b3af65339c0");
        LiveCheck.Refused other = assertThrows(LiveCheck.Refused.class, () -> LiveCheck.dataRoot(root));
        assertTrue(other.getMessage().startsWith(root + ": the data root is the reference's at e3d94fbab0c90092b13daf38c1268b3af65339c0"),
                other.getMessage());
        Files.writeString(root.resolve(DataRootManifest.FILE), "source\t" + DataRootManifest.SOURCE + "\njar\t" + DataRootManifest.JAR
                + "\nfile\tabc\tconnections.conf\n");
        LiveCheck.Refused bad = assertThrows(LiveCheck.Refused.class, () -> LiveCheck.dataRoot(root));
        assertEquals(root + ": fastrsc-data-root.manifest line 3: not a SHA-256: abc", bad.getMessage());
    }
}
