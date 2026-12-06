package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The headless {@code tunnel} updating at its start (docs/launcher-tunnel.md §10): a newer launcher in the signed release
 * installed and run in its place before anything else; with {@code --no-update} only reported; {@code --update} refused.
 * A release on a local server, signed with a key of the test's own; this launcher is version 0, older than every release,
 * unless a test makes it a source build. A sign-in that fails ends the tunnel here, where it would wait and try again.
 */
class HeadlessUpdateTest {

    @TempDir
    Path dir;

    private HttpServer server;
    private final List<String> asked = new CopyOnWriteArrayList<>();
    private final AtomicInteger handedOver = new AtomicInteger();
    private final ByteArrayOutputStream out = new ByteArrayOutputStream();
    private final ByteArrayOutputStream err = new ByteArrayOutputStream();
    private PrintStream stdout;
    private PrintStream stderr;
    private byte[] key;
    private Path downloads;
    private Places places;
    private String version = "0";

    @BeforeEach
    void release() throws Exception {
        key = ReleaseTool.keygen(dir.resolve("release.ed25519"));
        Files.writeString(dir.resolve("fastrsc-launcher.jar"), "a newer launcher");
        Path spec = dir.resolve("spec.json");
        Files.writeString(spec, "{\"tag\": \"v2\", \"launcher\": {\"version\": \"2.0.0\", \"file\": \"fastrsc-launcher.jar\"}, \"clients\": []}");
        downloads = dir.resolve("downloads");
        ReleaseTool.publish(dir.resolve("release.ed25519"), spec, downloads, 1);
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        server.createContext("/", x -> {
            asked.add(x.getRequestURI().getPath());
            Path f = downloads.resolve(x.getRequestURI().getPath().substring(1));
            byte[] body = x.getRequestURI().getPath().startsWith("/api/") || !Files.isRegularFile(f) ? null : Files.readAllBytes(f);
            x.sendResponseHeaders(body == null ? 404 : 200, body == null ? -1 : body.length);
            if (body != null) {
                x.getResponseBody().write(body);
            }
            x.close();
        });
        server.start();
        places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        stdout = System.out;
        stderr = System.err;
        System.setOut(new PrintStream(out, true, StandardCharsets.UTF_8));
        System.setErr(new PrintStream(err, true, StandardCharsets.UTF_8));
    }

    @AfterEach
    void stop() {
        System.setOut(stdout);
        System.setErr(stderr);
        server.stop(0);
    }

    private int tunnel(String... words) throws Exception {
        URI at = URI.create("http://127.0.0.1:" + server.getAddress().getPort() + "/");
        MachineToken token = MachineToken.load(dir.resolve(".token"));
        Headless h = new Headless(new SiteApi(at, at), places, List.of(key), token, "Linux launcher (headless)", version, () -> {
            handedOver.incrementAndGet();
            return OptionalInt.of(7);
        }).signInWait(ms -> {
            throw new InterruptedException();
        });
        return h.run("tunnel", List.of(words));
    }

    private boolean signInTried() {
        return asked.stream().anyMatch(p -> p.startsWith("/api/"));
    }

    @Test
    void a_start_installs_the_newer_launcher_and_runs_it_in_this_ones_place() throws Exception {
        assertEquals(7, tunnel(), "the exit status of the launcher run in its place");
        assertEquals(1, handedOver.get());
        assertTrue(out.toString(StandardCharsets.UTF_8).contains("Launcher 2.0.0 is out (this is 0): updating."), out.toString());
        assertFalse(signInTried(), "nothing of the tunnel's own before the hand-over");
        List<String> next = Updater.handOver(places, "0", List.of(key), Path.of("/j/bin/java"), new String[] {"tunnel"});
        assertNotNull(next, "the installed launcher is the one a start hands over to");
        assertEquals("tunnel", next.getLast());
    }

    @Test
    void no_update_only_says_a_newer_launcher_is_out() throws Exception {
        assertEquals(1, tunnel("--no-update"), "on to the sign-in, which this site refuses");
        assertEquals(0, handedOver.get());
        assertTrue(out.toString(StandardCharsets.UTF_8).lines().anyMatch("Launcher 2.0.0 is out (this is 0)."::equals), out.toString());
        assertFalse(Files.exists(places.data().resolve("launcher/next.properties")), "nothing installed");
        assertTrue(signInTried());
    }

    @Test
    void a_failed_install_is_said_and_this_launcher_runs_on() throws Exception {
        Files.delete(downloads.resolve("fastrsc-launcher.jar"));
        assertEquals(1, tunnel(), "on to the sign-in, which this site refuses");
        assertEquals(0, handedOver.get());
        assertTrue(err.toString(StandardCharsets.UTF_8).contains("Launcher 2.0.0 could not be installed"), err.toString());
        assertTrue(signInTried());
    }

    @Test
    void a_failed_check_is_said_and_this_launcher_runs_on() throws Exception {
        key = ReleaseTool.keygen(dir.resolve("other.ed25519"));
        assertEquals(1, tunnel(), "on to the sign-in, which this site refuses");
        assertEquals(0, handedOver.get());
        assertTrue(err.toString(StandardCharsets.UTF_8).startsWith("No release checked: "), err.toString());
        assertTrue(signInTried());
    }

    @Test
    void a_source_build_only_says_the_latest_release_and_runs_itself() throws Exception {
        version = Main.SOURCE;
        assertEquals(1, tunnel(), "on to the sign-in, which this site refuses");
        assertEquals(0, handedOver.get(), "nothing run in its place");
        assertEquals(List.of("Source build; the latest release is 2.0.0."), out.toString(StandardCharsets.UTF_8).lines().toList());
        assertFalse(Files.exists(places.data().resolve("launcher/next.properties")), "nothing installed");
        assertFalse(Files.exists(places.data().resolve("launcher/2.0.0")), "nothing downloaded");
        assertTrue(signInTried());
    }

    @Test
    void a_source_build_never_hands_over_to_a_newer_launcher_installed() throws Exception {
        assertEquals(7, tunnel(), "a release's launcher installs 2.0.0");
        assertNotNull(Updater.handOver(places, "0", List.of(key), Path.of("/j/bin/java"), new String[] {"tunnel"}));
        assertNull(Updater.handOver(places, Main.SOURCE, List.of(key), Path.of("/j/bin/java"), new String[] {"tunnel"}),
                "the start of a source build runs itself");
        assertNull(Updater.restart(places, Main.SOURCE, List.of(key), Path.of("/j/bin/java"), new String[] {"tunnel"}, Map.of()),
                "nor restarts into it");
    }

    @Test
    void update_is_refused() throws Exception {
        Main.Line line = Main.line(new String[] {"tunnel", "--update", "--home", "/h"});
        assertEquals(List.of("--update"), line.words(), "a word of the command's, not an option taking a value");
        assertArrayEquals(new String[] {"--home", "/h"}, line.options());
        assertEquals(2, tunnel("--update"));
        assertTrue(err.toString(StandardCharsets.UTF_8).startsWith("unknown option --update"), err.toString());
        assertEquals(List.of(), asked, "nothing checked or run");
        assertEquals(0, handedOver.get());
    }
}
