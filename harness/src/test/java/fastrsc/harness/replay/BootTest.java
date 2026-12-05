package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.recording.Meta;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

class BootTest {

    private static final Boot.Place AMSTERDAM = new Boot.Place("Europe/Amsterdam", "en-US");
    private static final String CONNECTIONS = "mysql_host = localhost\n";
    private static final String BASE = "<server_name>default</server_name>\n";
    private static final String BASE_NAME = "/elsewhere/rsccoleslaw.conf";

    @TempDir
    Path dir;

    /** A uranium lease's META as the wallclock-meta recorder (ce5a5ce4c) wrote it. */
    @Test
    void confsSha256MatchesARecordedOne() {
        Map<String, String> overrides = new TreeMap<>();
        for (String kv : List.of("auto_create_accounts=true", "auto_create_group_id=1", "auto_create_x=122",
                "auto_create_y=647", "auto_save=86400000", "combat_exp_rate=25", "db_type=sqlite", "io_threads=1",
                "is_localhost_restricted=false", "lockstep=true", "max_connections_per_ip=100",
                "max_connections_per_second=100", "max_logins_per_second=1000", "max_logins_per_server_per_tick=1000",
                "server_name=embedded1", "server_port=0", "session_id_sender_timer=0", "skilling_exp_rate=25",
                "sqlite_in_memory=true", "want_feature_websockets=false", "want_packet_register=true")) {
            overrides.put(kv.substring(0, kv.indexOf('=')), kv.substring(kv.indexOf('=') + 1));
        }
        List<String> confs = List.of("a14ba1b12b08ca0be8bf4dfae25e73687b97f3d87a36bfefbfd98565bee94561",
                "40fccd1c8033b490eb1ad38600827a63f7303292b0251935d31cedb240a4889a");
        assertEquals("f34d420e29447cf6c07c6764590bf697af3f5ea169a2f188350e8996ed299cf9", Boot.confsSha256(confs, overrides));
        overrides.put("boot_seed", "7");
        overrides.put("server_port", "43594");
        assertEquals("f34d420e29447cf6c07c6764590bf697af3f5ea169a2f188350e8996ed299cf9", Boot.confsSha256(confs, overrides),
                "boot_seed, clock_origin and server_port are not hashed");
    }

    private Path dataRoot(String connections) throws IOException {
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), connections);
        return root;
    }

    private static String sha(String text) {
        return DataRoots.sha256Hex(text.getBytes(StandardCharsets.UTF_8));
    }

    /** A META with both confs, whose base conf text is {@code baseText} (hashed as {@code BASE}). */
    private static Meta meta(String baseText) {
        ObjectNode m = Meta.JSON.createObjectNode();
        m.putObject("conf").put("base", BASE_NAME).put("sha256", sha(BASE));
        ArrayNode confs = m.putArray("confs");
        confs.addObject().put("name", "connections.conf").put("path", "/rec/root/connections.conf")
                .put("sha256", sha(CONNECTIONS)).put("text", CONNECTIONS);
        confs.addObject().put("name", BASE_NAME).put("path", BASE_NAME).put("sha256", sha(BASE)).put("text", baseText);
        Map<String, String> overrides = Map.of("lockstep", "true", "server_name", "embedded7", "server_port", "0");
        ObjectNode o = m.putObject("overrides");
        new TreeMap<>(overrides).forEach(o::put);
        m.put("confsSha256", Boot.confsSha256(List.of(sha(CONNECTIONS), sha(BASE)), overrides));
        m.putObject("settings").put("lockstep", "true").put("server_name", "embedded7").put("member_world", "true");
        m.put("bootSeed", 7L).put("clockOrigin", 1_794_618_000_000L);
        m.put("zone", "Europe/Amsterdam").put("locale", "en-US");
        return Meta.parse(m.toString());
    }

    @Test
    void bootsTheBaseConfMetaCarriesUnderItsOverrides() throws IOException {
        Boot b = Boot.plan(meta(BASE), dataRoot(CONNECTIONS), dir.resolve("confs"), true, AMSTERDAM);
        assertNull(b.refusal());
        assertTrue(b.covered());
        assertEquals(dir.resolve("confs/rsccoleslaw.conf").toAbsolutePath().toString(), b.conf());
        assertEquals(BASE, Files.readString(Path.of(b.conf())));
        assertEquals(Map.of("lockstep", "true", "server_name", "embedded7", "server_port", "0", "boot_seed", "7",
                "clock_origin", "1794618000000"), b.overrides(), "META's overrides, not its settings");
        assertEquals(List.of(), b.notes());
    }

    @Test
    void anEditedConfTextIsRefused() throws IOException {
        Boot b = Boot.plan(meta(BASE.replace("default", "edited")), dataRoot(CONNECTIONS), dir.resolve("confs"), true, AMSTERDAM);
        assertTrue(b.refusal() != null && b.refusal().contains("hashes to"), String.valueOf(b.refusal()));
        assertFalse(Files.exists(dir.resolve("confs/rsccoleslaw.conf")));
    }

    @Test
    void aDataRootConnectionsConfThatDiffersIsRefusedOrNoted() throws IOException {
        Path root = dataRoot("mysql_host = elsewhere\n");
        Boot strict = Boot.plan(meta(BASE), root, dir.resolve("confs"), true, AMSTERDAM);
        assertTrue(strict.refusal() != null && strict.refusal().contains("connections.conf"), String.valueOf(strict.refusal()));
        Boot loose = Boot.plan(meta(BASE), root, dir.resolve("confs"), false, AMSTERDAM);
        assertNull(loose.refusal());
        assertTrue(loose.notes().stream().anyMatch(n -> n.contains("connections.conf")), loose.notes().toString());
        assertTrue(loose.notes().stream().anyMatch(n -> n.contains("confsSha256")), loose.notes().toString());
    }

    @Test
    void aRecordingWithoutConfsBootsConfBaseUnderItsSettings() throws IOException {
        ObjectNode m = Meta.JSON.createObjectNode();
        m.putObject("conf").put("base", "uranium.conf");
        m.putObject("settings").put("lockstep", "false").put("member_world", "true");
        m.put("bootSeed", 7L).put("clockOrigin", 0L);
        Boot b = Boot.plan(Meta.parse(m.toString()), dataRoot(CONNECTIONS), dir.resolve("confs"), true, AMSTERDAM);
        assertNull(b.refusal());
        assertFalse(b.covered());
        assertEquals("uranium.conf", b.conf());
        assertEquals(Map.of("lockstep", "true", "member_world", "true", "server_port", "0", "boot_seed", "7", "clock_origin", "0"),
                b.overrides());
        assertTrue(b.notes().stream().anyMatch(n -> n.contains("not covered")), b.notes().toString());
    }

    /**
     * A recording of a reference commit boots fastrsc with {@code account_recovery} as that reference recovers: false
     * for one carrying the lockstep no-recovery patch, true for any other; set whatever the default, unhashed, and not
     * over an override META recorded. A recording of no reference commit gets none.
     */
    @Test
    void aReplayStartsWithAccountRecoveryAsItsReferenceRecovers() throws IOException {
        Path root = dataRoot(CONNECTIONS);
        ObjectNode patched = meta(BASE).json().deepCopy();
        patched.putObject("reference").put("git", "d66c9ff28cde77183a515ad7b2adaa3fedd9056c");
        Boot off = Boot.plan(Meta.parse(patched.toString()), root, dir.resolve("off"), true, AMSTERDAM);
        assertEquals("false", off.started().get("account_recovery"));
        assertFalse(off.overrides().containsKey("account_recovery"), "not hashed");
        assertTrue(off.covered());
        ObjectNode upstream = meta(BASE).json().deepCopy();
        upstream.putObject("reference").put("git", "b62470c935c6b81cbc29c6248a42463ac88f528a");
        assertEquals("true", Boot.plan(Meta.parse(upstream.toString()), root, dir.resolve("on"), true, AMSTERDAM).started()
                .get("account_recovery"));
        ObjectNode deployment = meta(BASE).json().deepCopy();
        deployment.putObject("reference").put("git", "fastrsc-deployment");
        assertNull(Boot.plan(Meta.parse(deployment.toString()), root, dir.resolve("own"), true, AMSTERDAM).started()
                .get("account_recovery"));
        assertNull(Boot.plan(meta(BASE), root, dir.resolve("none"), true, AMSTERDAM).started().get("account_recovery"));
    }

    @Test
    void aReplayStartsWithTheOnlineMonitorOffAndItsConfStillCovered() throws IOException {
        Boot b = Boot.plan(meta(BASE), dataRoot(CONNECTIONS), dir.resolve("confs"), true, AMSTERDAM);
        Map<String, String> started = b.started();
        assertEquals("false", started.get("monitor_online"));
        Map<String, String> rest = new TreeMap<>(started);
        rest.remove("monitor_online");
        assertEquals(b.overrides(), rest, "nothing else changes");
        assertFalse(b.overrides().containsKey("monitor_online"), "the conf check is on what META recorded");
        assertTrue(b.covered());
    }

    @Test
    void bootsShareALoadOnlyWhenTheirConfsAndOverridesAgree() throws IOException {
        Path root = dataRoot(CONNECTIONS);
        Boot a = Boot.plan(meta(BASE), root, dir.resolve("a"), true, AMSTERDAM);
        Boot b = Boot.plan(meta(BASE), root, dir.resolve("b"), true, AMSTERDAM);
        assertEquals(a.loadKey(), b.loadKey());

        String other = "<server_name>default</server_name>\nwant_runecraft: true\n";
        ObjectNode m = Meta.JSON.createObjectNode();
        m.putObject("conf").put("base", BASE_NAME).put("sha256", sha(other));
        ArrayNode confs = m.putArray("confs");
        confs.addObject().put("name", "connections.conf").put("path", "/rec/root/connections.conf")
                .put("sha256", sha(CONNECTIONS)).put("text", CONNECTIONS);
        confs.addObject().put("name", BASE_NAME).put("path", BASE_NAME).put("sha256", sha(other)).put("text", other);
        Map<String, String> overrides = Map.of("lockstep", "true", "server_name", "embedded7", "server_port", "0");
        ObjectNode o = m.putObject("overrides");
        new TreeMap<>(overrides).forEach(o::put);
        m.put("confsSha256", Boot.confsSha256(List.of(sha(CONNECTIONS), sha(other)), overrides));
        m.put("bootSeed", 8L).put("clockOrigin", 1_794_618_000_000L);
        m.put("zone", "Europe/Amsterdam").put("locale", "en-US");
        Boot c = Boot.plan(Meta.parse(m.toString()), root, dir.resolve("c"), true, AMSTERDAM);
        assertNull(c.refusal());
        assertFalse(a.loadKey().equals(c.loadKey()), "another base conf on the same data root loads apart");

        ObjectNode n = Meta.JSON.createObjectNode();
        n.putObject("conf").put("base", "uranium.conf");
        n.putObject("settings").put("lockstep", "false").put("want_harvesting", "true");
        n.put("bootSeed", 7L).put("clockOrigin", 0L);
        Boot d = Boot.plan(Meta.parse(n.toString()), root, dir.resolve("d"), true, AMSTERDAM);
        n.put("bootSeed", 9L);
        Boot e = Boot.plan(Meta.parse(n.toString()), root, dir.resolve("e"), true, AMSTERDAM);
        ((ObjectNode) n.get("settings")).put("want_harvesting", "false");
        Boot f = Boot.plan(Meta.parse(n.toString()), root, dir.resolve("f"), true, AMSTERDAM);
        assertEquals(d.loadKey(), e.loadKey(), "a seed is each start's own");
        assertFalse(d.loadKey().equals(f.loadKey()), "uncovered boots differ by their settings");
    }

    @Test
    void anotherZoneOrLocaleIsRefusedWithTheFlagsToRunIn() throws IOException {
        Path root = dataRoot(CONNECTIONS);
        Boot zone = Boot.plan(meta(BASE), root, dir.resolve("confs"), true, new Boot.Place("UTC", "en-US"));
        assertTrue(zone.refusal().contains("-Duser.timezone=Europe/Amsterdam"), zone.refusal());
        Boot locale = Boot.plan(meta(BASE), root, dir.resolve("confs"), true, new Boot.Place("Europe/Amsterdam", "de-DE"));
        assertTrue(locale.refusal().contains("-Duser.language=en -Duser.country=US"), locale.refusal());
    }

    /** A conf META names under a home that is not here is booted from the same path under this JVM's home. */
    @Test
    void a_conf_under_another_home_is_found_under_this_one(@TempDir Path home) throws IOException {
        Path conf = home.resolve("projects/openrsc/server/rsccoleslaw.conf");
        Files.createDirectories(conf.getParent());
        Files.writeString(conf, "x");
        String recorded = "/home/nobody-recorded-here/projects/openrsc/server/rsccoleslaw.conf";
        String was = System.getProperty("user.home");
        System.setProperty("user.home", home.toString());
        try {
            assertEquals(conf.toString(), Boot.underThisHome(recorded));
            assertEquals("/home/nobody-recorded-here/projects/none.conf", Boot.underThisHome("/home/nobody-recorded-here/projects/none.conf"));
            assertEquals("conf.base", Boot.underThisHome("conf.base"));
            assertEquals(conf.toString(), Boot.underThisHome(conf.toString()));
        } finally {
            System.setProperty("user.home", was);
        }
    }
}
