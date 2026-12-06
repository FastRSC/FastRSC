package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ~/FastRSC/README.md} and {@code launcher.json}, the launcher's own: each written where missing, rewritten where
 * it differs (an edit of the user's too) and left as it is otherwise; neither holding the token; every route the readme
 * names answered by the HTTP API.
 */
class FolderFilesTest {

    private static final FileTime OLD = FileTime.fromMillis(1_000_000_000_000L);

    @TempDir
    Path dir;

    private Path readme() {
        return dir.resolve(Places.README_FILE);
    }

    @Test
    void a_missing_file_is_written() throws Exception {
        assertTrue(FolderFiles.writeChanged(readme(), FolderFiles.readme()));
        assertArrayEquals(FolderFiles.readme(), Files.readAllBytes(readme()));
    }

    @Test
    void an_equal_file_is_untouched() throws Exception {
        Files.write(readme(), FolderFiles.readme());
        Files.setLastModifiedTime(readme(), OLD);
        assertFalse(FolderFiles.writeChanged(readme(), FolderFiles.readme()));
        assertEquals(OLD, Files.getLastModifiedTime(readme()));
    }

    @Test
    void a_file_that_differs_is_rewritten_an_edit_too() throws Exception {
        Files.writeString(readme(), new String(FolderFiles.readme(), StandardCharsets.UTF_8) + "\nMy own notes.\n");
        assertTrue(FolderFiles.writeChanged(readme(), FolderFiles.readme()));
        assertArrayEquals(FolderFiles.readme(), Files.readAllBytes(readme()));
    }

    @Test
    void the_readme_names_no_machine_value() throws Exception {
        String text = new String(FolderFiles.readme(), StandardCharsets.UTF_8);
        assertFalse(text.contains("spud"), "no site's host");
        assertFalse(text.contains("/mnt/"), "no machine's path");
        assertTrue(text.contains(Places.LAUNCHER_FILE), "it sends the reader to the values");
        assertTrue(text.lines().limit(4).anyMatch(l -> l.contains("edits are replaced")), "it says whose it is at the top");
    }

    @Test
    void the_launchers_files_are_no_realms_folder() {
        assertEquals("_README.md", Places.realmFolder("README.md"));
        assertEquals("_Readme.md", Places.realmFolder("readme.md"));
        assertEquals("_Launcher.json", Places.realmFolder("launcher.json"));
        assertEquals("Agents.md", Places.realmFolder("agents.md"), "not the launcher's");
        assertEquals("Kimchi", Places.realmFolder("kimchi"));
    }

    /** Every route the readme names, from its headings and its curl lines, answered by {@link HttpApi}. */
    @Test
    void every_route_the_readme_names_is_the_apis() throws Exception {
        String text = new String(FolderFiles.readme(), StandardCharsets.UTF_8);
        Set<String> routes = new LinkedHashSet<>();
        Matcher heading = Pattern.compile("(?m)^#+ (GET|POST) (/\\S*)$").matcher(text);
        while (heading.find()) {
            routes.add(heading.group(1) + " " + heading.group(2));
        }
        Matcher curl = Pattern.compile("(?m)^curl (.*)$").matcher(text.replace("\\\n", " "));
        while (curl.find()) {
            Matcher url = Pattern.compile("http://127\\.0\\.0\\.1:\\$PORT(/[^\"\\s]*)").matcher(curl.group(1));
            assertTrue(url.find(), curl.group());
            routes.add((curl.group(1).contains(" -d ") ? "POST " : "GET ") + url.group(1));
        }
        assertTrue(routes.containsAll(List.of("GET /worlds", "GET /characters", "POST /characters/<name>/world",
                "POST /play")), "the API's routes, each named: " + routes);

        FakeLauncher launcher = new FakeLauncher(dir);
        int port = 43595;
        HttpApi api = new HttpApi(launcher, FakeLauncher.REALM, port);
        for (String route : routes) {
            String method = route.substring(0, route.indexOf(' '));
            String path = route.substring(method.length() + 1).replace("<name>", "Wren");
            String head = method + " " + path + " HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\nAuthorization: Bearer "
                    + FakeLauncher.TOKEN + "\r\n";
            String body = "{\"world\":1}";
            String request = method.equals("GET") ? head + "\r\n"
                    : head + (path.equals("/play") ? "Connection: Upgrade\r\nUpgrade: " + HttpApi.UPGRADE + "\r\n" : "")
                            + "Content-Type: application/json\r\nContent-Length: " + body.length() + "\r\n\r\n" + body;
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            HttpApi.Response r = api.serve(new ByteArrayInputStream(request.getBytes(StandardCharsets.UTF_8)), out);
            assertTrue(r.status() == 200 || r.status() == 101, route + ": " + out.toString(StandardCharsets.UTF_8));
        }
    }

    /** The values file as a running launcher writes it, from a website and a folder of a test's. */
    @Nested
    class Values {

        private HttpServer site;
        private Places places;
        private MachineToken token;
        private Tunnel tunnel;

        @BeforeEach
        void started() throws Exception {
            site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
            answer("/api/site", """
                    {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},
                               {"realm":"radium","label":"Radium","authenticClients":true}]}""");
            answer("/api/worlds", "[]");
            site.start();
            URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
            places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
            token = MachineToken.load(places.folders().resolve(".token"));
            tunnel = new Tunnel(new SiteApi(at, at), () -> null, token, new Characters(places.folders()), line -> {});
            tunnel.refresh();
        }

        private void answer(String path, String json) {
            site.createContext(path, x -> {
                byte[] b = json.getBytes(StandardCharsets.UTF_8);
                x.getResponseHeaders().set("Content-Type", "application/json");
                x.sendResponseHeaders(200, b.length);
                x.getResponseBody().write(b);
                x.close();
            });
        }

        @AfterEach
        void stop() {
            tunnel.close();
            site.stop(0);
        }

        private Path values() {
            return places.folders().resolve(Places.LAUNCHER_FILE);
        }

        private Map<String, Object> read() throws Exception {
            return Json.object(Files.readString(values()));
        }

        private Map<String, Object> realm(String key) throws Exception {
            for (Map<String, Object> r : Json.maps(read(), "realms")) {
                if (r.get("key").equals(key)) {
                    return r;
                }
            }
            throw new AssertionError("no realm " + key);
        }

        private static int free() throws Exception {
            try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
                return s.getLocalPort();
            }
        }

        private Map<String, Integer> ports(int kimchi, int radium) {
            Map<String, Integer> m = new LinkedHashMap<>();
            m.put("kimchi", kimchi);
            m.put("radium", radium);
            return m;
        }

        @Test
        void the_start_writes_both_with_the_realms_and_their_ports() throws Exception {
            assertFalse(Files.exists(values()), "nothing before a port is held");
            int kimchi = free();
            int radium = free();
            tunnel.listen(ports(kimchi, radium));
            assertArrayEquals(FolderFiles.readme(), Files.readAllBytes(places.folders().resolve(Places.README_FILE)));
            Map<String, Object> v = read();
            assertTrue(String.valueOf(v.get("_written_by")).contains("FastRSC launcher"));
            assertEquals(Main.VERSION, v.get("launcher_version"));
            assertEquals(places.folders().toAbsolutePath().normalize().toString(), v.get("folder"));
            assertEquals(token.file().toAbsolutePath().normalize().toString(), v.get("token_file"));
            assertEquals("127.0.0.1", v.get("host"));
            assertEquals(Tunnel.launcherKeys().modulus().toString(), v.get("rsa_modulus"));
            assertEquals("65537", v.get("rsa_exponent"));
            assertEquals(Map.of("key", "kimchi", "name", "Kimchi", "folder", "Kimchi", "port", (long) kimchi, "listening", true,
                    "api", "http://127.0.0.1:" + kimchi, "authentic_clients", false), realm("kimchi"));
            assertEquals(Map.of("key", "radium", "name", "Radium", "folder", "Radium", "port", (long) radium, "listening", true,
                    "api", "http://127.0.0.1:" + radium, "authentic_clients", true), realm("radium"));
        }

        @Test
        void a_port_moved_rewrites_it_and_nothing_changed_leaves_it() throws Exception {
            int radium = free();
            tunnel.listen(ports(free(), radium));
            Files.setLastModifiedTime(values(), OLD);
            tunnel.refresh();
            tunnel.listen(ports(tunnel.port("kimchi"), radium));
            assertEquals(OLD, Files.getLastModifiedTime(values()), "the same values: not written");

            int moved = free();
            tunnel.listen(ports(moved, radium));
            assertEquals((long) moved, realm("kimchi").get("port"));
            assertEquals("http://127.0.0.1:" + moved, realm("kimchi").get("api"));
            assertEquals((long) radium, realm("radium").get("port"));

            tunnel.close();
            assertEquals(false, realm("kimchi").get("listening"), "the ports let go");
            assertEquals(false, realm("radium").get("listening"));
        }

        @Test
        void a_launcher_that_binds_no_port_leaves_the_file_to_the_one_that_holds_them() throws Exception {
            int kimchi = free();
            int radium = free();
            tunnel.listen(ports(kimchi, radium));
            byte[] was = Files.readAllBytes(values());
            Tunnel second = new Tunnel(siteApi(), () -> null, token,
                    new Characters(places.folders()), line -> {});
            second.refresh();
            assertEquals(2, second.listen(ports(kimchi, radium)).size(), "both ports held by the first");
            second.close();
            assertArrayEquals(was, Files.readAllBytes(values()));
        }

        private SiteApi siteApi() {
            URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
            return new SiteApi(at, at);
        }

        @Test
        void the_readme_is_written_at_the_start_and_an_edit_replaced_at_the_next_refresh() throws Exception {
            Path readme = places.folders().resolve(Places.README_FILE);
            tunnel.listen(ports(free(), free()));
            assertArrayEquals(FolderFiles.readme(), Files.readAllBytes(readme));
            Files.setLastModifiedTime(readme, OLD);
            tunnel.refresh();
            assertEquals(OLD, Files.getLastModifiedTime(readme), "equal: untouched");
            Files.writeString(readme, "My own readme.\n");
            tunnel.refresh();
            assertArrayEquals(FolderFiles.readme(), Files.readAllBytes(readme));
            assertFalse(Files.exists(places.folders().resolve("AGENTS.md")));
        }

        @Test
        void neither_file_holds_the_token() throws Exception {
            tunnel.listen(ports(free(), free()));
            String t = token.token();
            assertFalse(Files.readString(values()).contains(t));
            assertFalse(Files.readString(places.folders().resolve(Places.README_FILE)).contains(t));
            assertTrue(Files.readString(values()).contains("\"token_file\""));
        }
    }
}
