package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Predicate;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The window's tunnel, the native fastrsc-cli as its child (docs/launcher-tunnel.md §10.2), against a stand-in website:
 * its state from the start (the website read, the ports bound, the sign-in's code) to signed in and out, the ports bound
 * again, the control port's refusals, a crashed child started again and told of, and a stop. A headless tunnel already
 * running in the data folder (§10.3) attached to, left running, and taken over from once it stops; a stale record
 * ignored; a second tunnel refused.
 */
class CliTunnelTest {

    @TempDir
    Path dir;

    private HttpServer site;
    private final AtomicBoolean approved = new AtomicBoolean();
    private final AtomicInteger signOuts = new AtomicInteger();
    private final List<CliTunnel.State> states = new CopyOnWriteArrayList<>();
    private final List<String> ends = new CopyOnWriteArrayList<>();
    private CliTunnel tunnel;
    private Path settings;
    private Path program;
    private Process headless;

    @BeforeEach
    void start() throws Exception {
        site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        answer("/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},
                           {"realm":"radium","label":"Radium","authenticClients":true}]}""");
        answer("/api/worlds", """
                [{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false},
                 {"world":2,"realm":"radium","name":"2","live":true,"players":5,"full":true}]""");
        answer("/api/launcher/device", """
                {"deviceCode":"device-1","userCode":"WXYZ-1234","interval":1,"expiresIn":600}""");
        answer("/api/launcher/label", "{\"label\":\"pc\"}");
        site.createContext("/api/launcher/token", e -> {
            e.getRequestBody().readAllBytes();
            boolean ok = approved.get();
            reply(e, ok ? 200 : 400, ok ? "{\"token\":\"session-token\",\"session\":{\"id\":1,\"kind\":\"launcher\",\"label\":\"pc\"}}"
                    : "{\"error\":\"authorization_pending\",\"message\":\"not yet\"}");
        });
        site.createContext("/api/launcher/signout", e -> {
            e.getRequestBody().readAllBytes();
            signOuts.incrementAndGet();
            approved.set(false);
            reply(e, 200, "{}");
        });
        site.createContext("/api/launcher/me", e -> {
            boolean in = "Bearer session-token".equals(e.getRequestHeaders().getFirst("Authorization"));
            reply(e, in ? 200 : 401, in ? """
                    {"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},
                     "characters":[{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                                   {"id":2,"account":"Wren","realm":"radium","combatLevel":3,"totalLevel":32,"online":2}],
                     "worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"ws://127.0.0.1:9/ws/k"},
                               {"world":2,"realm":"radium","players":5,"full":true,"link":"ws://127.0.0.1:9/ws/r"}]}"""
                    : "{\"error\":\"session\",\"message\":\"no such session\"}");
        });
        site.start();
        settings = dir.resolve("config/settings.properties");
        Files.createDirectories(settings.getParent());
        ports(freePort(), freePort());
        program = Path.of(System.getProperty("fastrsc.nativeCli", "fastrsc.nativeCli is not set")).toAbsolutePath();
        tunnel = new CliTunnel(program, List.of("--site", siteUrl(), "--home", dir.toString()), dir.resolve("data"),
                dir.resolve("logs/fastrsc-cli.log"), new CliTunnel.Listener() {
                    @Override
                    public void state(CliTunnel.State s) {
                        states.add(s);
                    }

                    @Override
                    public void ended(String why) {
                        ends.add(why);
                    }
                });
    }

    @AfterEach
    void stop() throws InterruptedException {
        tunnel.stop();
        if (headless != null) {
            headless.destroy();
            headless.waitFor(10, TimeUnit.SECONDS);
        }
        site.stop(0);
    }

    @Test
    void the_start_reads_the_website_binds_the_ports_and_shows_the_code_then_signed_in_the_users_characters() throws Exception {
        tunnel.start();
        CliTunnel.State s = tunnel.awaitStart(-1, Duration.ofSeconds(30));
        assertNotNull(s, "a first state: " + ends);
        assertTrue(s.started());
        assertFalse(s.signedIn());
        assertEquals("WXYZ-1234", await(x -> x.code() != null).code());
        assertEquals(List.of("kimchi", "radium"), s.directory().realmKeys());
        assertNull(s.directory().me());
        assertEquals(2, s.ports().size(), "both realms' ports bound while signed out: " + s.portFailures());

        approved.set(true);
        CliTunnel.State in = await(CliTunnel.State::signedIn);
        assertNull(in.code());
        in = await(x -> x.signedIn() && x.directory().me() != null);
        assertEquals("Wren", in.directory().me().user());
        assertEquals(2, in.directory().online("wren", "RADIUM"), "online in the realm it is in");
        assertNull(in.directory().online("Wren", "kimchi"));
        assertEquals("default", new Characters(dir.resolve("FastRSC")).read("Wren", "radium"), "each character given its file");
        assertEquals(0, in.games());

        tunnel.signOut();
        CliTunnel.State out = await(x -> !x.signedIn() && x.code() != null);
        assertNull(out.directory().me(), "the user's characters forgotten");
        assertEquals(1, signOuts.get(), "the session ended on the website");
        assertFalse(Files.exists(dir.resolve("config/launcher.properties")), "the sign-in's file cleared");
    }

    @Test
    void the_ports_are_bound_again_from_the_settings_and_one_another_program_holds_is_said_plainly() throws Exception {
        tunnel.start();
        assertNotNull(tunnel.awaitStart(-1, Duration.ofSeconds(30)));
        int kimchi = freePort();
        try (ServerSocket taken = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            ports(kimchi, taken.getLocalPort());
            CliTunnel.State s = tunnel.rebind();
            assertEquals(kimchi, tunnel.state().port("kimchi"));
            assertEquals(List.of("radium"), List.copyOf(s.portFailures().keySet()), s.portFailures().toString());
            assertEquals("Port " + taken.getLocalPort() + " is in use, perhaps by another FastRSC launcher. Stop it, or change it in Settings.", s.portFailure());
        }
    }

    @Test
    void the_control_port_takes_its_secret_alone_from_this_machine_and_no_web_page() throws Exception {
        tunnel.start();
        assertNotNull(tunnel.awaitStart(-1, Duration.ofSeconds(30)));
        int port = tunnel.control().getPort();
        assertEquals(401, status(port, "GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\n\r\n"));
        assertEquals(401, status(port, "GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:" + port
                + "\r\nAuthorization: Bearer abcdefghij0123456789\r\n\r\n"), "the machine token is not its secret");
        assertEquals(403, status(port, "GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\nOrigin: http://x\r\n\r\n"));
        assertEquals(421, status(port, "GET /control/state HTTP/1.1\r\nHost: evil.example:" + port + "\r\n\r\n"));
    }

    @Test
    void a_child_that_ends_unasked_is_told_of_and_started_again() throws Exception {
        tunnel.start();
        CliTunnel.State first = tunnel.awaitStart(-1, Duration.ofSeconds(30));
        assertNotNull(first);
        int port = tunnel.control().getPort();
        ProcessHandle child = ProcessHandle.current().children().filter(p -> p.info().command().orElse("").contains("fastrsc-cli"))
                .findFirst().orElseThrow();
        child.destroyForcibly();
        long end = System.nanoTime() + Duration.ofSeconds(30).toNanos();
        while ((ends.isEmpty() || tunnel.control() == null || tunnel.control().getPort() == port) && System.nanoTime() < end) {
            Thread.sleep(50);
        }
        assertEquals(1, ends.size(), "told once: " + ends);
        assertNotNull(tunnel.control(), "started again");
        CliTunnel.State again = await(x -> x.started() && x != first && x.ports().size() == 2);
        assertEquals("WXYZ-1234", again.code());
    }

    @Test
    void stopped_the_child_ends_and_is_not_started_again() throws Exception {
        tunnel.start();
        assertNotNull(tunnel.awaitStart(-1, Duration.ofSeconds(30)));
        assertTrue(tunnel.stop());
        Thread.sleep(1500);
        assertTrue(ends.isEmpty(), "a stop asked for is no end to tell: " + ends);
        assertEquals(0, ProcessHandle.current().children().filter(p -> p.info().command().orElse("").contains("fastrsc-cli")).count());
    }

    @Test
    void a_headless_tunnel_running_first_is_attached_to_and_left_running_when_the_window_closes() throws Exception {
        startHeadless();
        tunnel.start();
        CliTunnel.State s = tunnel.awaitStart(-1, Duration.ofSeconds(30));
        assertNotNull(s, "a first state: " + ends);
        assertTrue(tunnel.attached());
        assertEquals("WXYZ-1234", await(x -> x.code() != null).code(), "the headless tunnel's own sign-in");
        assertEquals(List.of(headless.pid()), fastrscClis(), "no child of the window's own");

        approved.set(true);
        CliTunnel.State in = await(x -> x.signedIn() && x.directory().me() != null && x.ports().size() == 2);
        assertEquals("Wren", in.directory().me().user());

        assertTrue(tunnel.stop());
        Thread.sleep(500);
        assertTrue(headless.isAlive(), "closing the window leaves the tunnel running");
        assertNotNull(Instance.find(dir.resolve("data"), Instance.TUNNEL));
        assertTrue(ends.isEmpty(), ends.toString());
    }

    @Test
    void the_attached_tunnel_stopping_the_window_starts_its_own() throws Exception {
        startHeadless();
        tunnel.start();
        assertNotNull(tunnel.awaitStart(-1, Duration.ofSeconds(30)));
        assertTrue(tunnel.attached());
        headless.destroy();
        assertTrue(headless.waitFor(10, TimeUnit.SECONDS));
        long end = System.nanoTime() + Duration.ofSeconds(30).toNanos();
        while ((tunnel.attached() || tunnel.control() == null) && System.nanoTime() < end) {
            Thread.sleep(50);
        }
        assertEquals(List.of("pid " + headless.pid() + " ended"), ends, "told once");
        assertFalse(tunnel.attached());
        assertNotNull(tunnel.control(), "its own child started");
        await(x -> x.started() && x.ports().size() == 2);
        Instance.Running own = Instance.find(dir.resolve("data"), Instance.TUNNEL);
        assertNotNull(own);
        assertEquals(fastrscClis(), List.of(own.pid()), "the window's child holds the data folder");
    }

    @Test
    void a_stale_record_is_ignored_and_a_second_tunnel_is_refused() throws Exception {
        Path data = dir.resolve("data");
        Files.createDirectories(data);
        Files.writeString(Instance.file(data, Instance.TUNNEL), "pid=999999999\nport=" + freePort() + "\nsecret=old\n");
        tunnel.start();
        assertNotNull(tunnel.awaitStart(-1, Duration.ofSeconds(30)));
        assertFalse(tunnel.attached(), "a stale record is no tunnel");
        Instance.Running own = Instance.find(data, Instance.TUNNEL);
        assertNotNull(own, "the child's own record, over the stale one");
        assertEquals(fastrscClis(), List.of(own.pid()));

        Process second = headlessCommand().redirectErrorStream(true).start();
        assertTrue(second.waitFor(30, TimeUnit.SECONDS));
        assertEquals(1, second.exitValue());
        assertEquals("FastRSC is already running (pid " + own.pid() + ")", new String(second.getInputStream().readAllBytes(),
                StandardCharsets.UTF_8).strip());
    }

    // ---- helpers ----

    private String siteUrl() {
        return "http://127.0.0.1:" + site.getAddress().getPort();
    }

    private ProcessBuilder headlessCommand() {
        ProcessBuilder b = new ProcessBuilder(program.toString(), "tunnel", "--home", dir.toString(), "--site", siteUrl(), "--release",
                siteUrl() + "/rel/");
        b.environment().put(Main.NO_UPDATE_ENV, "1");
        b.environment().remove(Main.BIND_ENV);
        b.environment().remove(MachineToken.ENV);
        return b;
    }

    /** A headless fastrsc-cli tunnel in the same data folder, running and recorded before the window starts. */
    private void startHeadless() throws Exception {
        headless = headlessCommand().redirectOutput(dir.resolve("headless.out").toFile())
                .redirectError(dir.resolve("headless.err").toFile()).start();
        long end = System.nanoTime() + Duration.ofSeconds(30).toNanos();
        while (Instance.find(dir.resolve("data"), Instance.TUNNEL) == null) {
            assertTrue(headless.isAlive() && System.nanoTime() < end, "the headless tunnel runs: "
                    + Files.readString(dir.resolve("headless.err")));
            Thread.sleep(50);
        }
    }

    /** The pids of this JVM's fastrsc-cli children. */
    private static List<Long> fastrscClis() {
        return ProcessHandle.current().children().filter(p -> p.info().command().orElse("").contains("fastrsc-cli"))
                .map(ProcessHandle::pid).toList();
    }

    private CliTunnel.State await(Predicate<CliTunnel.State> p) throws InterruptedException {
        long end = System.nanoTime() + Duration.ofSeconds(30).toNanos();
        while (System.nanoTime() < end) {
            CliTunnel.State s = tunnel.state();
            if (p.test(s)) {
                return s;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("no such state; the last: " + tunnel.state() + "; ends " + ends);
    }

    private void ports(int kimchi, int radium) throws IOException {
        Files.writeString(settings, "port.kimchi=" + kimchi + "\nport.radium=" + radium + "\n");
    }

    private static int status(int port, String request) throws IOException {
        try (Socket s = new Socket(InetAddress.getLoopbackAddress(), port)) {
            s.setSoTimeout(5000);
            s.getOutputStream().write(request.getBytes(StandardCharsets.ISO_8859_1));
            String answer = new String(s.getInputStream().readAllBytes(), StandardCharsets.ISO_8859_1);
            return Integer.parseInt(answer.substring(9, 12));
        }
    }

    private static int freePort() throws IOException {
        try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            return s.getLocalPort();
        }
    }

    private void answer(String path, String json) {
        site.createContext(path, e -> {
            e.getRequestBody().readAllBytes();
            reply(e, 200, json);
        });
    }

    private static void reply(com.sun.net.httpserver.HttpExchange e, int status, String json) throws IOException {
        byte[] b = json.getBytes(StandardCharsets.UTF_8);
        e.getResponseHeaders().set("Content-Type", "application/json");
        e.sendResponseHeaders(status, b.length);
        e.getResponseBody().write(b);
        e.close();
    }
}
