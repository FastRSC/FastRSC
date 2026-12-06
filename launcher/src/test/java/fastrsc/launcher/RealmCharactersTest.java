package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayInputStream;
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
import java.util.stream.Stream;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The characters' files a realm's folder each: a realm's folder holds its own characters' files, each {@code world=} alone,
 * and a world written in one realm's leaves every other realm's as it was, through the tunnel, the HTTP API and the
 * headless commands.
 */
class RealmCharactersTest {

    private static final int PORT = 43595;

    @TempDir
    Path dir;

    private HttpServer site;
    private Places places;
    private MachineToken token;
    private Tunnel tunnel;

    @BeforeEach
    void signedIn() throws Exception {
        site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        answer("/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},
                           {"realm":"radium","label":"Radium","authenticClients":true}]}""");
        answer("/api/worlds", """
                [{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false,"link":"wss://site.example/ws/k"},
                 {"world":2,"realm":"radium","name":"2","live":true,"players":5,"full":false,"link":"wss://site.example/ws/r"}]""");
        answer("/api/launcher/me", """
                {"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},
                 "characters":[{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                               {"id":2,"account":"Robin","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},
                               {"id":3,"account":"Wren","realm":"radium","combatLevel":3,"totalLevel":32,"online":2},
                               {"id":4,"account":"Ash","realm":"radium","combatLevel":3,"totalLevel":32,"online":2}],
                 "worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"wss://site.example/ws/k"},
                           {"world":2,"realm":"radium","players":5,"full":false,"link":"wss://site.example/ws/r"}]}""");
        site.start();
        URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
        places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        token = MachineToken.load(dir.resolve(".token"));
        tunnel = new Tunnel(new SiteApi(at, at), () -> "session-token", token, new Characters(places.folders()), line -> {});
        tunnel.refresh();
    }

    @AfterEach
    void stop() {
        tunnel.close();
        site.stop(0);
    }

    @Test
    void two_realms_with_different_characters_give_two_folders_of_their_own_characters() throws Exception {
        Path folders = places.folders();
        try (Stream<Path> s = Files.walk(folders)) {
            assertEquals(List.of("Kimchi/characters/Robin.properties", "Kimchi/characters/Wren.properties",
                    "Radium/characters/Ash.properties", "Radium/characters/Wren.properties"),
                    s.filter(Files::isRegularFile).map(p -> folders.relativize(p).toString().replace('\\', '/')).sorted().toList());
        }
        assertEquals("world=default\n", Files.readString(folders.resolve("Radium/characters/Ash.properties")));
        assertFalse(Files.exists(folders.resolve("characters")), "no folder of every realm's characters");
        assertEquals(List.of("Robin", "Wren"), tunnel.characters().names("kimchi"));
        assertEquals(List.of("Ash", "Wren"), tunnel.characters().names("radium"));
    }

    @Test
    void a_world_written_in_one_realms_file_changes_only_that_realm() throws Exception {
        Path kimchi = places.folders().resolve("Kimchi/characters/Wren.properties");
        Files.writeString(kimchi, "world=1\n");
        assertEquals("1", tunnel.characters().world("Wren", "kimchi"));
        assertEquals(Characters.DEFAULT, tunnel.characters().world("Wren", "radium"));

        assertEquals("{\"realm\":\"radium\",\"characters\":[{\"name\":\"Wren\",\"world\":\"default\",\"worlds\":{\"kimchi\":1,"
                + "\"radium\":\"default\"},\"online\":2},{\"name\":\"Ash\",\"world\":\"default\",\"worlds\":{\"radium\":\"default\"},"
                + "\"online\":2}]}", body(send("radium", get("/characters"))), "the port's realm's characters");
        assertEquals(200, status(send("radium", post("/characters/wren/world", "{\"world\":2}"))));
        assertEquals("world=2\n", Files.readString(places.folders().resolve("Radium/characters/Wren.properties")));
        assertEquals("world=1\n", Files.readString(kimchi), "kimchi's file as it was");

        assertEquals(404, status(send("kimchi", post("/characters/Ash/world", "{\"world\":1}"))), "Ash is not in kimchi");
        assertFalse(Files.exists(places.folders().resolve("Kimchi/characters/Ash.properties")));
        assertEquals(true, body(send("kimchi", get("/worlds?character=Ash"))).endsWith(",\"current\":null}"));
    }

    @Test
    void a_name_online_in_one_realm_is_online_there_alone() throws Exception {
        Directory d = tunnel.directory();
        assertEquals(2, d.online("wren", "RADIUM"));
        assertEquals(null, d.online("Wren", "kimchi"), "Wren's kimchi character is offline");
        assertEquals(null, d.online("Ash", "kimchi"), "Ash has no kimchi character");
        assertEquals(true, body(send("kimchi", get("/characters"))).contains("{\"name\":\"Wren\",\"world\":\"default\","
                + "\"worlds\":{\"kimchi\":\"default\",\"radium\":\"default\"},\"online\":null}"));
        assertEquals(true, body(send("radium", get("/characters"))).contains("{\"name\":\"Wren\",\"world\":\"default\","
                + "\"worlds\":{\"kimchi\":\"default\",\"radium\":\"default\"},\"online\":2}"));
    }

    @Test
    void the_headless_commands_read_and_write_each_realms_files() throws Exception {
        assertEquals(List.of("Radium  Wren  world=3"), headless("world", "Wren", "RADIUM", "3"));
        assertEquals("world=3\n", Files.readString(places.folders().resolve("Radium/characters/Wren.properties")));
        assertEquals("world=default\n", Files.readString(places.folders().resolve("Kimchi/characters/Wren.properties")));
        Files.writeString(places.folders().resolve("Kimchi/characters/Robin.properties"), "# mine\n");
        assertEquals(List.of("Kimchi  Robin", "Kimchi  Wren  world=default", "Radium  Ash  world=default",
                "Radium  Wren  world=3"), headless("characters"));
    }

    private List<String> headless(String command, String... words) {
        PrintStream was = System.out;
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        System.setOut(new PrintStream(out, true, StandardCharsets.UTF_8));
        int status;
        try {
            URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
            status = new Headless(new SiteApi(at, at), places, List.of(), token, "test", Main.VERSION, OptionalInt::empty)
                    .run(command, List.of(words));
        } finally {
            System.setOut(was);
        }
        assertEquals(0, status);
        return out.toString(StandardCharsets.UTF_8).lines().toList();
    }

    private String send(String realm, String request) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        new HttpApi(tunnel, realm, PORT).serve(new ByteArrayInputStream(request.getBytes(StandardCharsets.UTF_8)), out);
        return out.toString(StandardCharsets.UTF_8);
    }

    private String headers() {
        return "Host: 127.0.0.1:" + PORT + "\r\nAuthorization: Bearer " + token.token() + "\r\n";
    }

    private String get(String path) {
        return "GET " + path + " HTTP/1.1\r\n" + headers() + "\r\n";
    }

    private String post(String path, String body) {
        return "POST " + path + " HTTP/1.1\r\n" + headers() + "Content-Type: application/json\r\nContent-Length: "
                + body.getBytes(StandardCharsets.UTF_8).length + "\r\n\r\n" + body;
    }

    private static int status(String response) {
        return Integer.parseInt(response.substring(9, 12));
    }

    private static String body(String response) {
        return response.substring(response.indexOf("\r\n\r\n") + 4).strip();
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
