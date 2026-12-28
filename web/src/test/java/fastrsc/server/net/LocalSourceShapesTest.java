package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.ScriptFiles;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The website's answers and hub events that the self-hosted engine's local page reads, held to the shapes in {@code
 * bot-lang-rs/engine/tests/vectors/local-source-shapes.json}, which the engine's local source is held to as well
 * (docs/self-hosted-bots.md §5.1): a bot of {@code /api/me/hosted}, a file of {@code /api/me/scripts}, and the map hub's
 * {@code bot} and {@code botStatus} events. A shape is each object's keys and each value's JSON type, a null matching
 * any; the notes' and the script's own JSON (status, log entries, templates, variables) are their own tests', and a
 * bot's files, by path, are of their kind alone.
 */
class LocalSourceShapesTest {

    private static final Path VECTORS = Path.of("..", "bot-lang-rs", "engine", "tests", "vectors", "local-source-shapes.json");
    private static final Set<String> OPAQUE = Set.of("status", "templates", "vars", "entries", "files");

    private final ObjectMapper mapper = JsonMapper.builder().build();

    private JsonNode vector(String name) throws IOException {
        return mapper.readTree(Files.readString(VECTORS)).get(name);
    }

    /** {@code v}'s shape: each object's keys sorted, each value's type, an array's by its first element. */
    private static Object shape(String key, JsonNode v) {
        if (v.isNull()) {
            return "null";
        }
        if (OPAQUE.contains(key)) {
            return v.isObject() ? "object" : v.isArray() ? "array" : v.getNodeType().toString();
        }
        if (v.isObject()) {
            Map<String, Object> o = new TreeMap<>();
            for (Map.Entry<String, JsonNode> e : v.properties()) {
                o.put(e.getKey(), shape(e.getKey(), e.getValue()));
            }
            return o;
        }
        if (v.isArray()) {
            List<Object> a = new ArrayList<>();
            if (!v.isEmpty()) {
                a.add(shape("", v.get(0)));
            }
            return a;
        }
        return v.isNumber() ? "number" : v.isBoolean() ? "boolean" : "string";
    }

    private void same(String name, String json) throws IOException {
        assertEquals(shape("", vector(name)), shape("", mapper.readTree(json)), name);
    }

    @Test
    void aHostedBotAndAScriptFileAreAsTheLocalPageReadsThem() throws IOException {
        HostedBots.Bot bot = new HostedBots.Bot("kimchi", "Wren", 1, "woodcutter.ts", Map.of("woodcutter.ts", 3L), "p1",
                true, 2, "running", "", 1_700_000_000_000L, 4, "", null);
        same("hostedBot", mapper.writeValueAsString(bot));
        same("scriptFile", mapper.writeValueAsString(new ScriptFiles.File("woodcutter.ts", 3, 120, 1_700_000_000_000L, 4, "")));
    }

    @Test
    void theHubsBotAndBotStatusEventsAreAsTheLocalPageReadsThem() throws IOException {
        BotWatch.Part p = new BotWatch.Part("Wren", 1, 10, true, EngineFrames.STATE_RUNNING, "", EngineFrames.TURN_RAN, 5,
                100, List.<String[]>of(new String[] {"public", "Ann", "hi"}), "{}", "{\"md\":false,\"lines\":[]}", true,
                List.of(), "p1", "[]");
        same("bot", BotWatch.json(mapper, p));
        same("botStatus", BotWatch.statusJson(p));
    }
}
