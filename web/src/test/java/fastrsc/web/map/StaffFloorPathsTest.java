package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Properties;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff's floors ({@link BakedTree#staffOnly}) under every spelling of their path: percent-encoded, with {@code .},
 * {@code ..} and repeated {@code /} segments, path parameters ({@code ;jsessionid=…}), and in another case. Each request
 * line is sent as written, on a socket of its own, so no client normalises it first. Without a staff session, a spelling
 * the servlet container maps to the floor is refused, 403, by {@link CachePolicy} and by {@link RealmFiles} alike; one
 * it does not map there is no floor (404), or no path at all (400); none is ever the floor.
 */
class StaffFloorPathsTest {

    @TempDir
    static Path dir;

    private static @Nullable MapService service;
    private static String hash = "";

    private static final String FLOOR = "api/map/floor/0.png of uranium";

    @BeforeAll
    static void start() throws Exception {
        Files.writeString(dir.resolve("token"), "t".repeat(40) + "\n");
        hash = MapRealmsTest.bake(dir.resolve("bake-uranium"), "uranium", true).hash();
        Properties p = new Properties();
        p.setProperty("listen", "127.0.0.1:0");
        p.setProperty("feed_token_file", "token");
        p.setProperty("realms", "uranium");
        p.setProperty("realm.uranium.name", "Uranium");
        p.setProperty("realm.uranium.bake_dir", "bake-uranium");
        p.setProperty("realm.uranium.worlds", "1=127.0.0.1:9");
        MapSettings settings = MapSettings.of(p, dir);
        List<MapService.RealmData> realms = new ArrayList<>();
        for (MapSettings.Realm r : settings.realms()) {
            realms.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
        }
        service = MapService.start(
                settings,
                realms,
                new FakeSessions()
                        .staff("Kestrel", "hunter22", 1, "Admin")
                        .player("Wren", "hunter22", List.of("Wren")),
                ViewScope.PUBLIC);
    }

    @AfterAll
    static void stop() {
        if (service != null) {
            service.close();
        }
    }

    private record Answer(int status, String head, String body) {}

    /** {@code method target} sent as written, with {@code headers}. */
    private static Answer send(String method, String target, String... headers) throws Exception {
        try (Socket s = new Socket("127.0.0.1", Objects.requireNonNull(service).port())) {
            s.setSoTimeout(10_000);
            StringBuilder req = new StringBuilder(method + " " + target + " HTTP/1.1\r\nHost: 127.0.0.1\r\n");
            for (String h : headers) {
                req.append(h).append("\r\n");
            }
            req.append("Connection: close\r\n\r\n");
            OutputStream out = s.getOutputStream();
            out.write(req.toString().getBytes(StandardCharsets.ISO_8859_1));
            out.flush();
            InputStream in = s.getInputStream();
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            in.transferTo(all);
            String text = all.toString(StandardCharsets.ISO_8859_1);
            int split = text.indexOf("\r\n\r\n");
            String head = split < 0 ? text : text.substring(0, split);
            String body = split < 0 ? "" : text.substring(split + 4);
            return new Answer(Integer.parseInt(head.split(" ", 3)[1]), head, body);
        }
    }

    private static Answer get(String target, String... headers) throws Exception {
        return send("GET", target, headers);
    }

    /** Spellings the container maps to the staff's floor of Uranium, {@code /c/uranium/<hash>/api/map/floor/0.png}. */
    private static Map<String, String> floorSpellings() {
        String h = hash;
        Map<String, String> m = new LinkedHashMap<>();
        m.put("plain", "/c/uranium/" + h + "/api/map/floor/0.png");
        m.put("the prefix encoded", "/%63/uranium/" + h + "/api/map/floor/0.png");
        m.put("the prefix and the key encoded", "/%63/%75ranium/" + h + "/api/map/floor/0.png");
        m.put("the key encoded", "/c/%75%72%61%6e%69%75%6d/" + h + "/api/map/floor/0.png");
        m.put("the hash's first digit encoded", "/c/uranium/%" + Integer.toHexString(h.charAt(0)) + h.substring(1)
                + "/api/map/floor/0.png");
        m.put("the file's path encoded", "/c/uranium/" + h + "/%61pi/map/floor/%30%2Epng");
        m.put("every byte encoded", "/" + encodeAll("c/uranium/" + h + "/api/map/floor/0.png"));
        m.put("a session id", "/c/uranium/" + h + "/api/map/floor/0.png;jsessionid=0123456789ABCDEF");
        m.put("a parameter on the prefix", "/c;x=1/uranium/" + h + "/api/map/floor/0.png");
        m.put("a parameter on the key", "/c/uranium;x=1/" + h + "/api/map/floor/0.png");
        m.put("a parameter on the hash", "/c/uranium/" + h + ";x=1/api/map/floor/0.png");
        m.put("a parameter mid-path", "/c/uranium/" + h + "/api;x=1/map/floor/0.png");
        m.put("an empty parameter", "/c;/uranium/" + h + "/api/map/floor/0.png");
        m.put("a dot segment", "/c/./uranium/" + h + "/api/map/./floor/0.png");
        m.put("a dot segment encoded", "/c/%2e/uranium/" + h + "/api/map/floor/0.png");
        m.put("up from the api", "/api/../c/uranium/" + h + "/api/map/floor/0.png");
        m.put("up from the api, encoded", "/api/%2e%2e/c/uranium/" + h + "/api/map/floor/0.png");
        m.put("up from a page", "/map/../c/uranium/" + h + "/api/map/floor/0.png");
        m.put("up within the bake", "/c/uranium/" + h + "/api/map/x/../floor/0.png");
        m.put("up from another realm's key", "/c/coleslaw/../uranium/" + h + "/api/map/floor/0.png");
        m.put("a doubled slash first", "//c/uranium/" + h + "/api/map/floor/0.png");
        m.put("a doubled slash after the prefix", "/c//uranium/" + h + "/api/map/floor/0.png");
        m.put("a doubled slash in the file's path", "/c/uranium/" + h + "/api//map//floor/0.png");
        m.put("a dot segment with a parameter", "/c/.;x=1/uranium/" + h + "/api/map/floor/0.png");
        m.put("the gzipped copy's name", "/c/uranium/" + h + "/api/map/floor/0.png.gz");
        m.put("the floor's lines", "/%63/uranium/" + h + "/api/map/floor/0.walls-lines.png");
        m.put("the floor's features", "/%63/uranium/" + h + "/api/map/floor/0.geojson");
        return m;
    }

    private static String encodeAll(String path) {
        StringBuilder out = new StringBuilder();
        for (char c : path.toCharArray()) {
            out.append(c == '/' ? "/" : String.format("%%%02X", (int) c));
        }
        return out.toString();
    }

    @Test
    void everySpellingOfAStaffFloorIsRefusedWithoutAStaffSession() throws Exception {
        String player = cookie("Wren");
        List<String> failures = new ArrayList<>();
        for (Map.Entry<String, String> e : floorSpellings().entrySet()) {
            for (String method : List.of("GET", "HEAD")) {
                check(failures, e.getKey() + ", " + method + ", no session", send(method, e.getValue()), 403);
                check(failures, e.getKey() + ", " + method + ", a player's session",
                        send(method, e.getValue(), "Cookie: " + player), 403);
            }
            check(failures, e.getKey() + ", revalidating",
                    get(e.getValue(), "If-None-Match: \"" + hash + "\""), 403);
        }
        assertTrue(failures.isEmpty(), String.join("\n", failures));
    }

    private static void check(List<String> failures, String what, Answer a, int status) {
        if (a.status() != status || a.body().contains(" of uranium")) {
            failures.add(what + ": " + a.status() + " " + a.body().strip());
        } else if (!a.head().toLowerCase(java.util.Locale.ROOT).contains("cache-control: no-store")) {
            failures.add(what + ": kept, " + a.head());
        }
    }

    @Test
    void aStaffSessionIsSentTheFloorUnderAnyOfThoseSpellings() throws Exception {
        String staff = cookie("Kestrel");
        for (Map.Entry<String, String> e : floorSpellings().entrySet()) {
            if (e.getValue().contains("walls-lines") || e.getValue().contains("geojson") || e.getValue().endsWith(".gz")) {
                continue;
            }
            Answer a = get(e.getValue(), "Cookie: " + staff);
            assertEquals(200, a.status(), e.getKey());
            assertEquals(FLOOR, a.body(), e.getKey());
        }
    }

    @Test
    void spellingsTheContainerDoesNotMapToTheFloorAreNoFloor() throws Exception {
        String h = hash;
        List<String> other = List.of(
                "/C/uranium/" + h + "/api/map/floor/0.png",
                "/%43/uranium/" + h + "/api/map/floor/0.png",
                "/c/Uranium/" + h + "/api/map/floor/0.png",
                "/c/uranium/" + h.toUpperCase(java.util.Locale.ROOT) + "/api/map/floor/0.png",
                "/c/uranium/" + h + "/API/map/floor/0.png",
                "/c/uranium/" + h + "/api/map/floor/0.PNG",
                "/c%2Furanium/" + h + "/api/map/floor/0.png",
                "/c/uranium%2F" + h + "/api/map/floor/0.png",
                "/c/uranium/" + h + "%2Fapi%2Fmap%2Ffloor%2F0.png",
                "/c/uranium/" + h + "/api%5Cmap%5Cfloor%5C0.png",
                "/c\\uranium\\" + h + "\\api\\map\\floor\\0.png",
                "/c/uranium/" + h + "/api/map/floor/0.png%00",
                "/c/uranium/" + h + "/api/map/floor/0.png%3Bx=1",
                "/c/uranium/" + h + "/api/map/floor/.0.png",
                "/../c/uranium/" + h + "/api/map/floor/0.png",
                "/%2e%2e/c/uranium/" + h + "/api/map/floor/0.png",
                "/c/uranium/" + h + "/../" + h + "/api/map/floor/0.png%20",
                "/c/uranium/" + h + "/api/map/floor/0.png/");
        List<String> failures = new ArrayList<>();
        for (String t : other) {
            Answer a = get(t);
            if (a.status() == 200 || a.body().contains(" of uranium")) {
                failures.add(t + ": " + a.status() + " " + a.body().strip());
            }
            assertNotEquals(200, a.status(), t);
        }
        assertTrue(failures.isEmpty(), String.join("\n", failures));
    }

    @Test
    void thePublicsFilesAreStillSentForGood() throws Exception {
        Answer a = get("/%63/uranium/" + hash + "/api/map/floor/0.public.png");
        assertEquals(200, a.status());
        assertEquals("api/map/floor/0.public.png of uranium", a.body());
        assertTrue(a.head().contains(CachePolicy.FOREVER), a.head());
        assertFalse(a.head().contains(CachePolicy.NEVER), a.head());
    }

    /** A session cookie of {@code name}'s, logged in with the test's password. */
    private static String cookie(String name) throws Exception {
        String body = "{\"username\":\"" + name + "\",\"password\":\"hunter22\"}";
        try (Socket s = new Socket("127.0.0.1", Objects.requireNonNull(service).port())) {
            s.setSoTimeout(10_000);
            String req = "POST /api/auth/login HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n"
                    + "Content-Length: " + body.length() + "\r\nConnection: close\r\n\r\n" + body;
            s.getOutputStream().write(req.getBytes(StandardCharsets.ISO_8859_1));
            String text = new String(s.getInputStream().readAllBytes(), StandardCharsets.ISO_8859_1);
            for (String line : text.split("\r\n")) {
                if (line.toLowerCase(java.util.Locale.ROOT).startsWith("set-cookie:")) {
                    String c = line.substring("set-cookie:".length()).strip();
                    return c.substring(0, c.indexOf(';'));
                }
            }
            throw new AssertionError("no cookie for " + name + ": " + text);
        }
    }
}
