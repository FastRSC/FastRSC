package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.backbone.HostedOwners;
import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The owners' watch of a realm's hosted bots ({@link HostedOwners}) on the deployment's Postgres: a page's login's bots
 * sent at once, as {@code /api/me/hosted} answers them, and again at each change of its user's rows (a file's write
 * among them, which the website compiles the bot again from), without a poll.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedOwnersTest {

    @TempDir
    Path dir;

    private WebFixture f;
    private HostedOwners owners;

    private static final String MAIN = "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action { return idle(); }\n";

    @AfterEach
    void down() {
        if (owners != null) {
            owners.close();
        }
        if (f != null) {
            f.close();
        }
    }

    private static JsonNode ok(HttpResponse<String> r) {
        assertEquals(200, r.statusCode(), r.body());
        return WebFixture.MAPPER.readTree(r.body());
    }

    private static JsonNode next(BlockingQueue<Object> q) throws InterruptedException {
        Object o = q.poll(10, TimeUnit.SECONDS);
        assertNotNull(o, "the page is sent its bots");
        return WebFixture.MAPPER.readTree(WebFixture.MAPPER.writeValueAsString(o));
    }

    @Test
    void aPageIsSentItsLoginsBotsAtOnceAndAtEachChangeOfThemAlone() throws Exception {
        String compiler = System.getProperty("fastrsc.botCompiler");
        assertNotNull(compiler, "-Dfastrsc.botCompiler names the bot-lang compiler (:bot-lang-rs:botCompiler)");
        f = new WebFixture(dir, "site.bot_compiler = " + compiler);
        f.start();
        f.linked(1, "radium", "radium-1");
        f.operator.accounts().create("Ash", WebFixture.PASSWORD, "0.0.0.0");
        PlayTokenTest.character(f, "Wren", "radium");
        PlayTokenTest.character(f, "Ash", "radium");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        ok(f.send("PUT", "/api/me/scripts/file", WebFixture.MAPPER.writeValueAsString(Map.of("path", "main.ts", "text", MAIN,
                "base", 0)), "Cookie", cookie));
        ok(f.send("PUT", "/api/me/hosted/radium/wren", WebFixture.MAPPER.writeValueAsString(Map.of("entry", "main.ts", "world", 1)),
                "Cookie", cookie));

        short realm = Short.parseShort(f.query("SELECT id FROM realms WHERE name = 'radium'").getFirst());
        owners = HostedOwners.start(f.operator.deployment().db(), realm, line -> {});
        BlockingQueue<Object> wren = new LinkedBlockingQueue<>();
        BlockingQueue<Object> ash = new LinkedBlockingQueue<>();
        Runnable stop = owners.watch(List.of("Wren"), wren::add);
        owners.watch(List.of("Ash"), ash::add);

        JsonNode first = next(wren);
        JsonNode listed = ok(f.get("/api/me/hosted", "Cookie", cookie));
        assertEquals(listed, first, "the bots as the owner's list has them");
        assertEquals(0, next(ash).get("bots").size(), "another login's page: none of Wren's");

        f.query("UPDATE hosted_bots SET state = 'running', reason = '', state_at = now() RETURNING character_id");
        JsonNode running = next(wren);
        assertEquals("running", running.path("bots").path(0).path("state").asString(), running.toString());
        assertNull(ash.poll(500, TimeUnit.MILLISECONDS), "Ash's page hears nothing of Wren's bots");

        ok(f.send("PUT", "/api/me/scripts/file", WebFixture.MAPPER.writeValueAsString(Map.of("path", "main.ts", "text",
                MAIN.replace("idle()", "bot.walk(120, 650)"), "base", 1)), "Cookie", cookie));
        JsonNode followed = next(wren);
        while (followed.path("bots").path(0).path("files").path("main.ts").asLong() != 2) {
            followed = next(wren);
        }
        assertNotEquals(running.path("bots").path(0).path("program").asString(), followed.path("bots").path(0).path("program").asString(),
                "a file changed under the bot: its new program, the website compiling it again: " + followed);
        assertEquals("", followed.path("bots").path(0).path("updateError").asString(), followed.toString());

        stop.run();
        f.query("UPDATE hosted_bots SET state = 'faulted', reason = 'x', state_at = now() RETURNING character_id");
        assertNull(wren.poll(500, TimeUnit.MILLISECONDS), "a page that stopped watching is sent nothing");
    }
}
