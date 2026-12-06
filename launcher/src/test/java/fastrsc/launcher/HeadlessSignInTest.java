package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code tunnel} as the one command (docs/launcher-tunnel.md §3.2): not signed in, or signed in with a session the website
 * no longer knows, it signs in by the device code it prints, then binds the ports and prints what a client connects
 * with, the machine token among it. The website on a local server, its sign-in approved at the first poll.
 */
class HeadlessSignInTest {

    private static final String SESSION = "session-token";

    @TempDir
    Path dir;

    private HttpServer site;
    private URI at;
    private Places places;
    private MachineToken token;
    private int kimchi;
    private int radium;
    private final ByteArrayOutputStream out = new ByteArrayOutputStream();
    private PrintStream stdout;
    private Tunnel tunnel;

    @BeforeEach
    void site() throws Exception {
        site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        answer("/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},
                           {"realm":"radium","label":"Radium","authenticClients":false}]}""");
        answer("/api/worlds", """
                [{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false,"link":"wss://site.example/ws/k"}]""");
        answer("/api/launcher/device", """
                {"deviceCode":"device-1","userCode":"WXYZ-1234","interval":1,"expiresIn":600}""");
        answer("/api/launcher/token", """
                {"token":"session-token","session":{"id":1,"kind":"launcher","label":"pc"}}""");
        site.createContext("/api/launcher/me", e -> {
            boolean known = ("Bearer " + SESSION).equals(e.getRequestHeaders().getFirst("Authorization"));
            byte[] b = (known ? """
                    {"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},
                     "characters":[{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                                   {"id":2,"account":"Robin","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}],
                     "worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"wss://site.example/ws/k"}]}"""
                    : "{\"error\":\"unauthorized\",\"message\":\"no session: sign in first\"}").getBytes(StandardCharsets.UTF_8);
            e.getResponseHeaders().set("Content-Type", "application/json");
            e.sendResponseHeaders(known ? 200 : 401, b.length);
            e.getResponseBody().write(b);
            e.close();
        });
        site.start();
        at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
        places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        token = MachineToken.load(dir.resolve(".token"));
        kimchi = freePort();
        radium = freePort();
        Files.createDirectories(places.config());
        Files.writeString(places.settingsFile(), "port.kimchi=" + kimchi + "\nport.radium=" + radium + "\n");
        stdout = System.out;
        System.setOut(new PrintStream(out, true, StandardCharsets.UTF_8));
    }

    @AfterEach
    void stop() {
        System.setOut(stdout);
        if (tunnel != null) {
            tunnel.close();
        }
        site.stop(0);
    }

    private List<String> open(MachineStore store) throws Exception {
        tunnel = new Headless(new SiteApi(at, at), places, List.of(), token, "test", Main.VERSION, OptionalInt::empty)
                .signInWait(ms -> {
                    throw new InterruptedException();
                }).open(store);
        assertNotNull(tunnel, out.toString(StandardCharsets.UTF_8));
        return out.toString(StandardCharsets.UTF_8).lines().toList();
    }

    @Test
    void not_signed_in_it_signs_in_by_the_printed_code_then_prints_what_a_client_connects_with() throws Exception {
        MachineStore store = new MachineStore(places.machineFile());
        List<String> lines = open(store);
        assertEquals("Sign in: open " + at + "/link and enter WXYZ-1234", lines.get(0));
        assertEquals("Signed in.", lines.get(1));
        assertEquals(SESSION, store.load(at.toString()).token(), "the sign-in saved");
        var rsa = Tunnel.launcherKeys();
        Path folders = places.folders();
        assertEquals(List.of(
                "kimchi        127.0.0.1:" + kimchi,
                "radium        127.0.0.1:" + radium,
                "username      the character's name",
                "password      " + token.token(),
                "rsa-exponent  " + rsa.exponent(),
                "rsa-modulus   " + rsa.modulus(),
                "values        " + folders.resolve("launcher.json"),
                "readme        " + folders.resolve("README.md")), lines.subList(lines.size() - 8, lines.size()),
                String.join("\n", lines));
        assertTrue(Files.isRegularFile(folders.resolve("README.md")));
    }

    @Test
    void a_session_the_website_no_longer_knows_is_forgotten_and_signed_in_again() throws Exception {
        MachineStore store = new MachineStore(places.machineFile());
        store.save(new MachineStore.Machine(at.toString(), "ended-session", "pc"));
        List<String> lines = open(store);
        assertEquals(List.of("Signed out by the website.", "Sign in: open " + at + "/link and enter WXYZ-1234", "Signed in."),
                lines.subList(0, 3));
        assertEquals(SESSION, store.load(at.toString()).token());
        assertTrue(lines.contains("password      " + token.token()), String.join("\n", lines));
    }

    private static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            return s.getLocalPort();
        }
    }

    private void answer(String path, String json) {
        site.createContext(path, e -> {
            byte[] b = json.getBytes(StandardCharsets.UTF_8);
            e.getResponseHeaders().set("Content-Type", "application/json");
            e.sendResponseHeaders(200, b.length);
            e.getResponseBody().write(b);
            e.close();
        });
    }
}
