package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.AdminApi;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The example deployment in {@code deploy/} (docs/deploy.md): each realm's JVM file boots its five worlds on the realm's
 * conf, the deployment's world numbers (1 to 5 and 1001 to 1005), each world named and {@code world_number}ed by its number, both
 * ports unique across the deployment, none turning the auction house off (every world of a realm serves its conf's), a
 * metrics port each; each realm's conf upstream's for it (Uranium's, Coleslaw's); and the importer's file mapping
 * the four source servers onto the two realms with a world of each to shape them, with the tools' keys.
 */
class DeployExamplesTest {

    private static final Path DEPLOY = Path.of("..", "deploy");
    private static final String PASSWORD_FILE = "/etc/fastrsc/database-password";

    @TempDir
    Path dir;

    /** The file as the deployment reads it, its password file one of the test's: the config reads it as it is read. */
    private DeploymentConfig read(String name) throws Exception {
        Path password = dir.resolve("database-password");
        Files.writeString(password, "secret\n");
        String text = Files.readString(DEPLOY.resolve(name));
        assertTrue(text.contains("database.password_file = " + PASSWORD_FILE), name);
        Path copy = dir.resolve(name);
        Files.writeString(copy, text.replace(PASSWORD_FILE, password.toString()));
        DeploymentConfig c = DeploymentConfig.read(copy);
        assertEquals("secret", c.database().password());
        return c;
    }

    @Test
    void the_two_realms_boot_ten_worlds_without_a_clash() throws Exception {
        Set<Integer> numbers = new HashSet<>();
        Set<String> ports = new HashSet<>();
        for (String realm : List.of("radium", "kimchi")) {
            DeploymentConfig c = read(realm + ".properties");
            assertEquals(List.of("radium", "kimchi"), c.realms());
            assertFalse(c.memoryBus(), "two JVMs share the deployment through Postgres's bus");
            assertEquals(java.util.OptionalInt.of(180), c.gameLogRetentionDays(), realm);
            assertEquals(java.util.OptionalInt.of(365), c.loginHistoryRetentionDays(), realm);
            assertEquals(5, c.worlds().size(), realm);
            Set<String> endpoints = new HashSet<>();
            for (DeploymentConfig.World w : c.worlds()) {
                assertEquals(realm, w.realm());
                assertEquals("/etc/fastrsc/" + realm + ".conf", w.conf());
                assertEquals(Path.of("/srv/fastrsc/server"), w.dataRoot());
                assertFalse(w.overrides().containsKey("max_players_per_ip"), "the realm's, not world " + w.number() + "'s");
                assertTrue(numbers.add(w.number()), "world " + w.number() + " twice");
                Map<String, String> o = w.overrides();
                assertEquals(String.valueOf(w.number()), o.get("world_number"), "world " + w.number());
                assertEquals(String.valueOf(w.number()), w.name(), "a world's name is its number");
                assertEquals(w.name(), o.get("server_name"));
                assertTrue(ports.add(o.get("server_port")), "port " + o.get("server_port") + " twice");
                assertFalse(o.containsKey("ws_server_port"), "no WebSocket port of world " + w.number() + "'s own");
                assertEquals(realm + "-1", o.get("fastrsc_websocket_name"), "the JVM's endpoint, every world's");
                endpoints.add(o.get("fastrsc_websocket_port"));
                assertFalse(o.containsKey("spawn_auction_npcs"), "the realm's house is every world's, not world " + w.number() + "'s");
                assertEquals(Path.of("/var/log/fastrsc"), w.logDir());
                assertFalse(w.takeOver());
            }
            assertEquals(1, endpoints.size(), realm + ": one WebSocket port, the JVM's: " + endpoints);
            assertTrue(ports.add(endpoints.iterator().next()), "port " + endpoints + " twice");
            assertTrue(ports.add(c.metricsListen()), "metrics " + c.metricsListen() + " twice");
            assertTrue(c.metricsListen().startsWith("127.0.0.1:"), "the metrics endpoint is on the loopback address");
        }
        assertEquals(Set.of(1, 2, 3, 4, 5, 1001, 1002, 1003, 1004, 1005), numbers);
    }

    /** A world numbered 0, or past what a 235 client's private message carries, is refused; the bounds themselves boot. */
    @Test
    void a_world_number_past_its_bounds_is_refused() throws Exception {
        for (int n : new int[] {0, -1, DeploymentConfig.MAX_WORLD_NUMBER + 1, 1, DeploymentConfig.MAX_WORLD_NUMBER}) {
            Properties p = new Properties();
            p.setProperty("database.url", "jdbc:postgresql://localhost/fastrsc");
            p.setProperty("database.user", "fastrsc");
            p.setProperty("realms", "radium");
            p.setProperty("realm.radium.data_root", "/srv/fastrsc/server");
            p.setProperty("realm.radium.conf", "/etc/fastrsc/radium.conf");
            p.setProperty("world." + n + ".name", String.valueOf(n));
            p.setProperty("world." + n + ".realm", "radium");
            if (n >= 1 && n <= DeploymentConfig.MAX_WORLD_NUMBER) {
                assertEquals(n, DeploymentConfig.of(p, dir).worlds().getFirst().number());
            } else {
                IllegalArgumentException e = org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                        () -> DeploymentConfig.of(p, dir));
                assertTrue(e.getMessage().startsWith("world " + n + ": a world's number is 1 to 65535"), e.getMessage());
            }
        }
    }

    /**
     * {@code want_experience_cap} is the realm's: a world's own override of it is refused at boot, since a world holding
     * experience otherwise would save a count past an unsigned int's as that int's top. It keeps the realm's one value:
     * a deliberate deviation (design §2, D-uncapped-experience).
     */
    @Test
    void a_worlds_own_experience_cap_is_refused() throws Exception {
        Properties p = new Properties();
        p.setProperty("database.url", "jdbc:postgresql://localhost/fastrsc");
        p.setProperty("database.user", "fastrsc");
        p.setProperty("realms", "radium");
        p.setProperty("realm.radium.data_root", "/srv/fastrsc/server");
        p.setProperty("realm.radium.conf", "/etc/fastrsc/radium.conf");
        p.setProperty("realm.radium.overrides", "want_experience_cap=false");
        p.setProperty("world.1.name", "One");
        p.setProperty("world.1.realm", "radium");
        assertEquals("false", DeploymentConfig.of(p, dir).worlds().getFirst().overrides().get("want_experience_cap"));
        p.setProperty("world.1.overrides", "want_experience_cap=true");
        IllegalArgumentException e = org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                () -> DeploymentConfig.of(p, dir));
        assertTrue(e.getMessage().contains("want_experience_cap, which is the realm's"), e.getMessage());
    }

    /**
     * An expiry under three heartbeats is refused at boot (docs/backbone.md, Heartbeat and expiry), and a heartbeat of none;
     * three exactly boots, as {@code deploy/}'s realms do at six ({@link #the_two_realms_boot_ten_worlds_without_a_clash}).
     */
    @Test
    void an_expiry_under_three_heartbeats_is_refused() throws Exception {
        Properties p = new Properties();
        p.setProperty("database.url", "jdbc:postgresql://localhost/fastrsc");
        p.setProperty("database.user", "fastrsc");
        p.setProperty("realms", "radium");
        p.setProperty("realm.radium.data_root", "/srv/fastrsc/server");
        p.setProperty("realm.radium.conf", "/etc/fastrsc/radium.conf");
        p.setProperty("world.1.name", "One");
        p.setProperty("world.1.realm", "radium");
        p.setProperty("heartbeat_seconds", "5");
        p.setProperty("expiry_seconds", "15");
        assertEquals(java.time.Duration.ofSeconds(15), DeploymentConfig.of(p, dir).expiry());
        p.setProperty("expiry_seconds", "14");
        IllegalArgumentException e = org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                () -> DeploymentConfig.of(p, dir));
        assertEquals("expiry_seconds is at least 3 times heartbeat_seconds (5), 15, not 14: a world back from an outage, or one"
                + " that misses a beat, would be reaped while it still beats", e.getMessage());
        p.setProperty("heartbeat_seconds", "0");
        IllegalArgumentException none = org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                () -> DeploymentConfig.of(p, dir));
        assertEquals("heartbeat_seconds is more than 0, not 0", none.getMessage());
    }

    /** What every world sets in the properties file, and what nothing reads. */
    private static final Set<String> LEFT_OUT = Set.of("db_name", "server_name", "server_port", "ws_server_port", "world_number",
            "milliseconds_between_spells", "timed_events_interval");
    /** fastrsc's own settings, in the realm confs' last section. */
    private static final Map<String, String> ADDED = Map.ofEntries(Map.entry("stop_countdown_seconds", "60"),
            Map.entry("game_logs", "all"), Map.entry("not_built", "contain"), Map.entry("rock_respawn_percent", "100"),
            Map.entry("respawn_population", "1000"), Map.entry("item_respawn_percent", "100"),
            Map.entry("auction_max_listings_per_item", "5"),
            Map.entry("public_clients_only", "true"), Map.entry("fastrsc_websocket", "true"),
            Map.entry("upstream_websocket", "false"), Map.entry("password_changes", "false"), Map.entry("password_logins", "true"),
            Map.entry("account_recovery", "false"), Map.entry("sessions_per_character", "4"));
    /** Upstream's settings both realms change (their confs' headers, docs/deploy.md). */
    private static final Map<String, String> CHANGED = Map.of("max_logins_per_server_per_tick", "12");

    /**
     * Each realm's conf reads, with {@code connections.conf} before it, as upstream's conf of the realm reads (a copy at
     * 273e630b6 in the test resources), but for the lines its header names: the per-world keys and the two nothing reads
     * left out, Discord off, the password logins a tick, the Kimchi realm's welcome text, and fastrsc's own settings added. So every setting a player can observe is upstream's: Uranium's
     * for the Radium realm, Coleslaw's for the Kimchi realm.
     */
    @Test
    void each_realms_conf_is_its_upstream_conf() throws Exception {
        Path upstream = dir.resolve("upstream");
        Files.createDirectories(upstream);
        for (String f : List.of("connections.conf", "uranium.conf", "rsccoleslaw.conf")) {
            try (var in = DeployExamplesTest.class.getResourceAsStream("upstream/" + f)) {
                Files.copy(in, upstream.resolve(f));
            }
        }
        Files.writeString(upstream.resolve("globalrules.txt"), "");
        for (String[] r : new String[][] {{"radium", "uranium.conf"}, {"kimchi", "rsccoleslaw.conf"}}) {
            ConfSettings connections = ConfSettings.empty().read(upstream.resolve("connections.conf"));
            Map<String, String> expected = new java.util.TreeMap<>(connections.read(upstream.resolve(r[1])).values());
            ConfSettings ours = connections.read(DEPLOY.resolve(r[0] + ".conf"));
            Map<String, String> actual = new java.util.TreeMap<>(ours.values());
            expected.keySet().removeAll(LEFT_OUT);
            expected.replaceAll((k, v) -> k.startsWith("want_discord_") ? "false" : v);
            expected.putAll(CHANGED);
            if (r[0].equals("kimchi")) {
                expected.put("welcome_text", "Enjoy botting on this coleslaw-like world!");
                expected.put("want_experience_cap", "false");
            }
            ADDED.forEach((k, v) -> assertEquals(v, actual.remove(k), r[0] + ": " + k));
            assertEquals("on", actual.remove(fastrsc.server.staff.StaffCommands.AUCTION_DELETE), r[0]);
            for (String item : fastrsc.server.staff.StaffCommands.ITEMS) {
                assertEquals("on", actual.remove(fastrsc.server.staff.StaffCommands.ITEM_PREFIX + item), r[0] + ": staff item " + item);
            }
            java.util.Set<String> staff = new java.util.LinkedHashSet<>();
            actual.keySet().removeIf(k -> k.startsWith(fastrsc.server.staff.StaffCommands.PREFIX)
                    && staff.add(k.substring(fastrsc.server.staff.StaffCommands.PREFIX.length())));
            assertEquals(new java.util.TreeSet<>(fastrsc.server.staff.StaffCommands.KEYS), new java.util.TreeSet<>(staff),
                    r[0] + ": every staff command set explicitly");
            assertEquals(expected, actual, r[0] + ".conf against upstream's " + r[1]);
            ServerConfig config = ConfigParser.parse(ours, upstream, r[0] + ".conf");
            fastrsc.server.Settings settings = fastrsc.server.Settings.read(ours, config.game().gameTick(), true);
            assertEquals(60, settings.stopCountdownSeconds());
            assertTrue(settings.clientAddresses().publicOnly(), r[0] + ": every session a public address");
            assertTrue(settings.botTransport().enabled(), r[0] + ": the fastrsc link served");
            assertFalse(settings.botTransport().upstreamWebSocket(), r[0] + ": upstream's game WebSocket refused");
            assertFalse(settings.passwordChanges(), r[0] + ": no game password changed in game");
            assertTrue(settings.passwordLogins(), r[0] + ": a game password still logs in");
            assertEquals(staffCommandsOff(), settings.staffCommands().offKeys(), r[0] + ": the staff commands off are those the register lists");
            assertFalse(settings.testCapability());
            assertFalse(config.game().wantPcapLogging(), r[0]);
        }
    }

    /** The commands {@code D-staff-commands}'s row says our deployment turns off: its {@code ::name}s after "turn off". */
    private static Set<String> staffCommandsOff() throws java.io.IOException {
        for (String line : Files.readAllLines(TestInputs.file("fastrsc.docs", "deviations.tsv"))) {
            if (line.startsWith("D-staff-commands\t")) {
                String cell = line.split("\t")[3];
                java.util.regex.Matcher m = java.util.regex.Pattern.compile("`::([a-z0-9_]+)`")
                        .matcher(cell.substring(cell.indexOf("and turn off ")));
                Set<String> out = new java.util.TreeSet<>();
                while (m.find()) {
                    out.add(m.group(1));
                }
                return out;
            }
        }
        throw new AssertionError("no D-staff-commands row");
    }

    @Test
    void the_importer_maps_the_four_sources_and_shapes_both_realms() throws Exception {
        DeploymentConfig c = read("import.properties");
        assertEquals(Map.of("preservation", "radium", "uranium", "radium", "cabbage", "kimchi", "coleslaw", "kimchi"), c.imports());
        Set<String> shaped = new HashSet<>();
        for (DeploymentConfig.World w : c.worlds()) {
            shaped.add(w.realm());
        }
        assertEquals(Set.of("radium", "kimchi"), shaped);
    }

    /**
     * The tools' keys in the same file: the import policy (design §9: staff as players, the auction house carried
     * over), and the admin API on the loopback address behind a secret it will not start without.
     */
    @Test
    void the_tools_read_their_keys_from_the_importers_file() throws Exception {
        DeploymentConfig c = read("import.properties");
        Properties p = ImportCli.properties(DEPLOY.resolve("import.properties"));
        ImportPolicy policy = ImportPolicy.configured(c.imports(), p);
        ImportPolicy.Candidate who = new ImportPolicy.Candidate("Uranium", 1, "x", 0);
        assertEquals(new ImportPolicy.GroupDecision.Demote(), policy.group(who, 1));
        assertEquals(new ImportPolicy.MarketDecision.Carry(), policy.market(who, 1, 0));
        assertEquals("/etc/fastrsc/admin-secret", p.getProperty("admin.secret_file"));
        Path secret = dir.resolve("admin-secret");
        Files.writeString(secret, "a".repeat(64) + "\n");
        p.setProperty("admin.secret_file", secret.toString());
        AdminApi.Settings s = AdminApi.Settings.of(p, dir);
        assertTrue(s.bind().getAddress().isLoopbackAddress());
        assertEquals(43480, s.bind().getPort());
        assertEquals(Path.of("/var/lib/fastrsc/admin"), s.scratch());
    }
}
