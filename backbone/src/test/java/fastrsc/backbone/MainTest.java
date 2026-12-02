package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The deployment's live boot refuses a config with a world under the test capability, {@code not_built=stop} or a public
 * login RSA pair, or a data root without its manifest, before it opens the database or boots any world: the child JVM names no reachable database, and exits 2 with the world named.
 */
class MainTest {

    private static String boot(Path dir, String secondWorldOverrides, int expectedExit) throws Exception {
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "db_type: sqlite\n");
        Files.writeString(root.resolve("live.conf"), "game:\n\tgame_tick: 640\n");
        if (!Files.exists(root.resolve("client.pem"))) {
            fastrsc.server.login.RsaKeyTool.generate(root, fastrsc.server.login.RsaKeyTool.BITS, new java.security.SecureRandom());
        }
        Path props = dir.resolve("realm.properties");
        Files.writeString(props, String.join("\n",
                "database.url = jdbc:postgresql://127.0.0.1:1/none",
                "database.user = none",
                "realms = authentic",
                "world.1.name = One",
                "world.1.realm = authentic",
                "world.1.data_root = root",
                "world.1.conf = live.conf",
                "world.2.name = Two",
                "world.2.realm = authentic",
                "world.2.data_root = root",
                "world.2.conf = live.conf",
                "world.2.overrides = " + secondWorldOverrides,
                ""));
        Path err = dir.resolve("main.err");
        Process child = new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx128m", "-cp",
                System.getProperty("java.class.path"), "fastrsc.backbone.Main", props.toString())
                .redirectError(err.toFile()).redirectOutput(ProcessBuilder.Redirect.DISCARD).start();
        if (!child.waitFor(60, TimeUnit.SECONDS)) {
            child.destroyForcibly();
            throw new AssertionError("the deployment's Main did not exit");
        }
        String text = Files.readString(err, StandardCharsets.UTF_8);
        assertEquals(expectedExit, child.exitValue(), text);
        // The JVM's own notices (a JAVA_TOOL_OPTIONS in the environment, say) come first.
        return text.lines().filter(l -> !l.startsWith("Picked up ")).collect(java.util.stream.Collectors.joining("\n"));
    }

    @Test
    void a_world_under_the_test_capability_is_refused_before_the_database_is_opened(@TempDir Path dir) throws Exception {
        String err = boot(dir, "test_capability=true", 2);
        assertTrue(err.startsWith("world 2 (Two): a live world boots without test_capability"), err);
    }

    @Test
    void not_built_stop_is_refused(@TempDir Path dir) throws Exception {
        String err = boot(dir, "not_built=stop", 2);
        assertTrue(err.startsWith("world 2 (Two): a live world boots with not_built=contain"), err);
    }

    @Test
    void the_references_committed_rsa_pair_is_refused(@TempDir Path dir) throws Exception {
        Path root = Files.createDirectories(dir.resolve("root"));
        for (String f : new String[] {"client.pem", "server.pem"}) {
            try (var in = MainTest.class.getResourceAsStream("/fastrsc/server/login/dev-keys/" + f)) {
                Files.copy(in, root.resolve(f));
            }
        }
        String err = boot(dir, "", 2);
        assertTrue(err.startsWith("world 1 (One): the data root's login RSA pair is the reference's committed dev-keys pair"), err);
    }

    /** A deliberate deviation (design §2, D-data-root-manifest): checked once for the two worlds that share it. */
    @Test
    void a_data_root_without_its_manifest_is_refused_once_its_worlds_pass(@TempDir Path dir) throws Exception {
        String err = boot(dir, "", 2);
        assertEquals(dir.resolve("root") + ": no fastrsc-data-root.manifest; assemble the data root with fastrsc.server.DataRootTool"
                + " (docs/deploy.md)", err);
    }

    @Test
    void a_setting_the_boot_refuses_exits_2_with_its_message(@TempDir Path dir) throws Exception {
        String err = boot(dir, "boot_seed=1", 2);
        assertTrue(err.startsWith("lockstep, boot_seed, clock_origin and duration_tick need test_capability"), err);
    }
}
