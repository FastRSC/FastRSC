package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The HTTP API's rules (docs/launcher-tunnel.md §7), each request as its bytes on the port. */
class HttpApiTest {

    private static final int PORT = 43595;

    @TempDir
    Path dir;

    private FakeLauncher launcher;
    private HttpApi api;

    @BeforeEach
    void open() throws Exception {
        launcher = new FakeLauncher(dir);
        api = new HttpApi(launcher, FakeLauncher.REALM, PORT);
    }

    private String send(String request) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        api.serve(new ByteArrayInputStream(request.getBytes(StandardCharsets.UTF_8)), out);
        return out.toString(StandardCharsets.UTF_8);
    }

    private static String get(String path, String headers) {
        return "GET " + path + " HTTP/1.1\r\n" + headers + "\r\n";
    }

    private static final String OK = "Host: 127.0.0.1:" + PORT + "\r\nAuthorization: Bearer " + FakeLauncher.TOKEN + "\r\n";

    private static String post(String path, String headers, String type, String body) {
        return "POST " + path + " HTTP/1.1\r\n" + headers + (type == null ? "" : "Content-Type: " + type + "\r\n")
                + "Content-Length: " + body.getBytes(StandardCharsets.UTF_8).length + "\r\n\r\n" + body;
    }

    private static int status(String response) {
        return Integer.parseInt(response.substring(9, 12));
    }

    private static String body(String response) {
        return response.substring(response.indexOf("\r\n\r\n") + 4).strip();
    }

    @Test
    void the_worlds_are_listed_default_first_with_their_population() throws Exception {
        String r = send(get("/worlds", OK));
        assertEquals(200, status(r));
        assertEquals(true, r.contains("Content-Type: application/json\r\n"));
        assertEquals("{\"realm\":\"kimchi\",\"default\":1,\"worlds\":[{\"world\":3,\"population\":2000,\"full\":true,\"live\":true},"
                + "{\"world\":1,\"population\":120,\"full\":false,\"live\":true},{\"world\":2,\"population\":30,\"full\":false,\"live\":true}]}",
                body(r));
    }

    @Test
    void a_characters_world_is_its_files_with_character() throws Exception {
        String worlds = "\"worlds\":[{\"world\":3,\"population\":2000,\"full\":true,\"live\":true},"
                + "{\"world\":1,\"population\":120,\"full\":false,\"live\":true},{\"world\":2,\"population\":30,\"full\":false,\"live\":true}]";
        launcher.characters.write("Wren", "kimchi", "2");
        assertEquals("{\"realm\":\"kimchi\",\"default\":1," + worlds + ",\"current\":2}", body(send(get("/worlds?character=wren", OK))));
        assertEquals("{\"realm\":\"kimchi\",\"default\":1," + worlds + ",\"current\":\"default\"}",
                body(send(get("/worlds?character=Robin", OK))));
        assertEquals("{\"realm\":\"kimchi\",\"default\":1," + worlds + ",\"current\":null}",
                body(send(get("/worlds?character=Mr%20Otto", OK))), "not the user's: no choice");
        assertEquals(400, status(send(get("/worlds?character=", OK))));
        assertEquals(400, status(send(get("/worlds?character=Wren&x=1", OK))));
        assertEquals(404, status(send(get("/worlds?name=Wren", OK))));
    }

    @Test
    void a_characters_world_is_set_and_listed() throws Exception {
        String r = send(post("/characters/Mr%20Wren/world", OK, "application/json", "{\"world\":2}"));
        assertEquals(404, status(r), "not the user's");
        r = send(post("/characters/wren/world", OK, "application/json", "{\"world\":2}"));
        assertEquals(200, status(r), r);
        assertEquals("{\"name\":\"Wren\",\"world\":2}", body(r));
        assertEquals("2", launcher.characters.world("Wren", "kimchi"));
        assertEquals(400, status(send(post("/characters/Wren/world", OK, "application/json", "{\"world\":9}"))), "no such world");
        assertEquals(200, status(send(post("/characters/Wren/world", OK, "application/json; charset=utf-8", "{\"world\":\"default\"}"))));
        assertEquals("default", launcher.characters.world("Wren", "kimchi"));
        r = send(get("/characters", OK));
        assertEquals("{\"realm\":\"kimchi\",\"characters\":[{\"name\":\"Wren\",\"world\":\"default\",\"worlds\":{\"kimchi\":\"default\"},"
                + "\"online\":null},{\"name\":\"Robin\",\"world\":\"default\",\"worlds\":{\"kimchi\":\"default\"},\"online\":2}]}", body(r));
    }

    @Test
    void the_token_is_the_key_by_either_header() throws Exception {
        String host = "Host: 127.0.0.1:" + PORT + "\r\n";
        assertEquals(401, status(send(get("/worlds", host))));
        assertEquals(401, status(send(get("/worlds", host + "Authorization: Bearer zzzzzzzzzzzzzzzzzzzz\r\n"))));
        assertEquals(401, status(send(get("/worlds", host + "Authorization: Basic " + FakeLauncher.TOKEN + "\r\n"))));
        assertEquals(200, status(send(get("/worlds", host + "X-Api-Key: " + FakeLauncher.TOKEN + "\r\n"))));
        assertEquals(200, status(send(get("/worlds", "Host: localhost:" + PORT + "\r\nX-Api-Key: " + FakeLauncher.TOKEN + "\r\n"))));
    }

    @Test
    void the_host_must_be_loopback_on_any_port() throws Exception {
        String key = "X-Api-Key: " + FakeLauncher.TOKEN + "\r\n";
        assertEquals(421, status(send(get("/worlds", key))), "none");
        assertEquals(421, status(send(get("/worlds", "Host: evil.example:" + PORT + "\r\n" + key))), "rebound DNS");
        assertEquals(421, status(send(get("/worlds", "Host: 127.0.0.1\r\n" + key))), "no port");
        assertEquals(200, status(send(get("/worlds", "Host: 127.0.0.1:1\r\n" + key))), "another port: a published one");
        assertEquals(200, status(send(get("/worlds", "Host: [::1]:" + PORT + "\r\n" + key))), "IPv6 loopback");
        assertEquals(421, status(send(get("/worlds", "Host: 127.0.0.2:" + PORT + "\r\n" + key))), "not loopback's address");
        assertEquals(421, status(send(get("/worlds", "Host: localhost.evil.example:" + PORT + "\r\n" + key))), "a name");
    }

    @Test
    void a_web_page_is_refused_and_no_cors_header_is_sent() throws Exception {
        String r = send(get("/worlds", OK + "Origin: https://evil.example\r\n"));
        assertEquals(403, status(r));
        assertEquals(false, r.toLowerCase().contains("access-control"));
        r = send("OPTIONS /worlds HTTP/1.1\r\n" + OK + "Origin: https://evil.example\r\nAccess-Control-Request-Method: POST\r\n\r\n");
        assertEquals(403, status(r), "a preflight");
        assertEquals(405, status(send("OPTIONS /worlds HTTP/1.1\r\n" + OK + "\r\n")), "no preflight is answered");
        r = send(get("/worlds", OK));
        assertEquals(false, r.toLowerCase().contains("access-control"));
    }

    @Test
    void a_body_is_json() throws Exception {
        assertEquals(415, status(send(post("/characters/Wren/world", OK, "text/plain", "{\"world\":2}"))));
        assertEquals(415, status(send(post("/characters/Wren/world", OK, null, "{\"world\":2}"))), "a simple form post");
        assertEquals(415, status(send(post("/characters/Wren/world", OK, "application/x-www-form-urlencoded", "world=2"))));
        assertEquals(400, status(send(post("/characters/Wren/world", OK, "application/json", "{"))));
    }

    @Test
    void what_is_not_a_route_or_a_request_is_refused() throws Exception {
        assertEquals(404, status(send(get("/nope", OK))));
        assertEquals(405, status(send(post("/worlds", OK, "application/json", "{}"))));
        assertEquals(400, status(send("GET /worlds\r\n\r\n")));
        assertEquals(400, status(send(get("/worlds", OK + "Host: 127.0.0.1:" + PORT + "\r\n"))), "a header twice");
        assertEquals(413, status(send(post("/characters/Wren/world", OK, "application/json", "x".repeat(5000)))));
        assertEquals(426, status(send(post("/play", OK, "application/json", "{\"world\":2}"))), "/play upgrades or is refused");
    }

    @Test
    void the_first_bytes_tell_http_from_the_game() {
        assertEquals(true, LocalPort.http("GET /".getBytes(StandardCharsets.US_ASCII)));
        assertEquals(true, LocalPort.http("POST /".getBytes(StandardCharsets.US_ASCII)));
        assertEquals(true, LocalPort.http("OPTIONS ".getBytes(StandardCharsets.US_ASCII)));
        assertEquals(false, LocalPort.http(new byte[] {0, 1, 19}), "the configs request");
        assertEquals(false, LocalPort.http(new byte[] {'G', 'E', 'T'}), "no space yet");
        assertEquals(false, LocalPort.http(new byte[] {70, 1, 0, 0}), "a one-byte length of a capital");
        assertEquals(false, LocalPort.http(new byte[0]));
    }
}
