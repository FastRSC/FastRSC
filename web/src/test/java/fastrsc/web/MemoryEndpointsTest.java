package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * The bots page's memory editor's endpoints ({@link MemoryEndpoints}, docs/hosted-engine.md §10.1): a user's stores
 * listed, each read and edited through the realm's JVM over the website's own map link, the JVM's answer passed on in
 * the page's terms, and an ask refused before the JVM where it is not the user's or past a limit.
 */
class MemoryEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;
    private FakeWorlds worlds;
    private String cookie;
    /** The asks the JVM was sent, and what it answers each with, by its outcome. */
    private final List<JsonNode> asked = new CopyOnWriteArrayList<>();
    private volatile String outcome = "done";

    @AfterEach
    void down() throws Exception {
        if (f != null) {
            f.close();
        }
        if (worlds != null) {
            worlds.close();
        }
    }

    private void start() throws Exception {
        worlds = new FakeWorlds(() -> f);
        worlds.world("radium-1", "radium", 1);
        worlds.memory("radium-1", "radium", (JsonNode msg, Consumer<String> answer) -> {
            asked.add(msg);
            ObjectNode a = WebFixture.MAPPER.createObjectNode();
            a.put("id", msg.path("id").asLong()).put("outcome", outcome).put("why", outcome.equals("refused") ? "past MAX_SHARED" : "");
            a.put("version", "00000000000000ab").put("live", false).put("kept", 12).put("cap", 65536);
            a.putObject("tree").put("t", "obj").put("id", 1).putArray("items");
            answer.accept(WebFixture.MAPPER.writeValueAsString(a));
        });
        f = new WebFixture(dir, "map.link_origin = " + worlds.origin());
        f.start();
        f.linked(1, "radium", "radium-1");
        cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        long wren = PlayTokenTest.character(f, "Wren", "radium");
        f.query("INSERT INTO hosted_memory (character_id, base, log, kept) VALUES (" + wren + ", '\\x0102', '\\x', 640)"
                + " RETURNING character_id");
        WebFixture.eventually(() -> {
            try {
                return read(Map.of("kind", "user")).statusCode() == 200;
            } catch (Exception e) {
                return false;
            }
        }, 15_000, "the website reaches the realm's JVM");
        asked.clear();
    }

    private HttpResponse<String> read(Map<String, Object> store) throws Exception {
        return f.send("POST", "/api/me/memory/radium/read", WebFixture.MAPPER.writeValueAsString(Map.of("store", store)),
                "Cookie", cookie);
    }

    private HttpResponse<String> edit(Map<String, Object> store, Object edits) throws Exception {
        return f.send("POST", "/api/me/memory/radium/edit", WebFixture.MAPPER.writeValueAsString(Map.of("store", store, "edits",
                edits)), "Cookie", cookie);
    }

    private static JsonNode body(HttpResponse<String> r, int status) {
        assertEquals(status, r.statusCode(), r.body());
        return WebFixture.MAPPER.readTree(r.body());
    }

    private static final List<Map<String, Object>> CLEAR = List.of(Map.of("clear", true));

    @Test
    void the_stores_are_listed_and_each_read_and_edited_through_the_realms_jvm() throws Exception {
        start();
        JsonNode list = body(f.send("GET", "/api/me/memory/radium", null, "Cookie", cookie), 200);
        assertEquals(65536, list.path("memoryMost").asInt());
        assertEquals(16384, list.path("valueMost").asInt());
        assertTrue(list.path("stores").valueStream().anyMatch(s -> s.path("kind").asString().equals("user")), list.toString());
        assertTrue(list.path("stores").valueStream().anyMatch(s -> s.path("kind").asString().equals("bot")
                && s.path("character").asString().equals("Wren") && s.path("kept").asInt() == 640),
                "the character's row, at what it takes as its engine counted it");

        JsonNode shown = body(read(Map.of("kind", "bot", "character", "Wren")), 200);
        assertEquals("00000000000000ab", shown.path("version").asString());
        assertEquals(12, shown.path("kept").asInt());
        assertEquals("obj", shown.path("tree").path("t").asString());
        JsonNode msg = asked.getLast();
        assertEquals("bot", msg.path("store").asString());
        assertEquals("Wren", msg.path("character").asString());
        assertTrue(msg.path("characterId").asLong() > 0);
        assertTrue(msg.path("edits").isMissingNode(), "a read carries no edits");

        body(edit(Map.of("kind", "world", "world", 1), CLEAR), 200);
        msg = asked.getLast();
        assertEquals("world", msg.path("store").asString());
        assertEquals(1, msg.path("world").asInt());
        assertTrue(msg.path("version").isMissingNode(), "an edit is made to the store as it is");
        assertEquals("[{\"clear\":true}]", msg.path("edits").toString());
    }

    @Test
    void the_jvms_refusals_are_passed_on_as_the_page_reads_them() throws Exception {
        start();
        outcome = "refused";
        JsonNode refused = body(edit(Map.of("kind", "user"), CLEAR), 422);
        assertEquals("past MAX_SHARED", refused.path("message").asString());
        outcome = "unavailable";
        assertEquals("unavailable", body(edit(Map.of("kind", "user"), CLEAR), 503).path("error").asString());
        assertEquals(503, read(Map.of("kind", "user")).statusCode());
    }

    @Test
    void an_ask_not_the_users_or_past_a_limit_never_reaches_the_jvm() throws Exception {
        start();
        f.operator.accounts().create("Ash", WebFixture.PASSWORD, "0.0.0.0");
        PlayTokenTest.character(f, "Ash", "radium");
        assertEquals(404, read(Map.of("kind", "bot", "character", "Ash")).statusCode(), "another user's character");
        assertEquals(404, read(Map.of("kind", "world", "world", 9)).statusCode(), "no such world in the realm");
        assertEquals(400, read(Map.of("kind", "wallet")).statusCode());
        List<Map<String, Object>> many = new ArrayList<>();
        for (int i = 0; i <= 256; i++) {
            many.add(Map.of("clear", true));
        }
        assertEquals(400, edit(Map.of("kind", "user"), many).statusCode(), "at most 256 edits");
        Map<String, Object> big = Map.of("at", List.of(Map.of("key", "k")), "set", Map.of("t", "text", "v", "x".repeat(60_000)));
        assertEquals(413, edit(Map.of("kind", "user"), List.of(big)).statusCode(), "at most 60,000 bytes");
        assertTrue(asked.isEmpty(), asked.toString());
        assertEquals(401, f.send("POST", "/api/me/memory/radium/read", "{\"store\":{\"kind\":\"user\"}}").statusCode(),
                "signed out");
    }

    @Test
    void edits_are_held_to_a_users_rate() throws Exception {
        start();
        int status = 200;
        for (int i = 0; i < 40 && status == 200; i++) {
            status = edit(Map.of("kind", "user"), CLEAR).statusCode();
        }
        assertEquals(429, status);
    }
}
