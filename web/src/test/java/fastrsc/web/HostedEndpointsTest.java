package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.postgresql.PGConnection;
import tools.jackson.databind.JsonNode;

/**
 * A user's bot script files and hosted bots through the website, on a real Postgres: files written only on the version
 * they were made on, so two tabs never overwrite each other unseen; the caps; a script compiled on its assign by the
 * real compiler and refused with its errors, a script made to cost the compiler refused as quickly in its words, the
 * compiles held to one a user and so many a JVM; a bot started only within the user's online limit, counted as the
 * world's login counts it, and the realm's JVMs' doorbell rung; the files and bots of an earlier bot API migrated once,
 * as a deploy brings a new one, the files' originals kept, a bot compiled from its owner's file as it is now or the
 * example as the build ships it, a stuck bot stopped with why; an owner's write reaching their running bot as a new
 * program, or, where it does not compile, the bot running on with why, and an assign since a bot's read winning.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;
    private String cookie;

    private static final String WALK = "export function home(): Action { return bot.walk(120, 650); }\n";
    private static final String MAIN = "import { home } from \"./lib/walk\";\nexport const scriptConfig: ScriptConfig = {};\n"
            + "export function onTick(): Action { return bot.npcs().length > 0 ? idle() : home(); }\n";

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start(String... settings) throws Exception {
        String compiler = System.getProperty("fastrsc.botCompiler");
        assertNotNull(compiler, "-Dfastrsc.botCompiler names the bot-lang compiler (:bot-lang-rs:botCompiler)");
        startWith(compiler, settings);
    }

    private void startWith(String compiler, String... settings) throws Exception {
        List<String> all = new java.util.ArrayList<>(List.of("site.bot_compiler = " + compiler));
        all.addAll(List.of(settings));
        f = new WebFixture(dir, all.toArray(String[]::new));
        f.start();
        f.linked(1, "radium", "radium-1");
        cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
    }

    private HttpResponse<String> send(String method, String path, String json) throws Exception {
        return f.send(method, path, json, "Cookie", cookie);
    }

    private JsonNode ok(HttpResponse<String> r) {
        assertEquals(200, r.statusCode(), r.body());
        return WebFixture.MAPPER.readTree(r.body());
    }

    private JsonNode refused(HttpResponse<String> r, int status, String error) {
        assertEquals(status, r.statusCode(), r.body());
        JsonNode b = WebFixture.MAPPER.readTree(r.body());
        assertEquals(error, b.get("error").asString(), r.body());
        return b;
    }

    private static String json(Object o) {
        return WebFixture.MAPPER.writeValueAsString(o);
    }

    private long write(String path, String text, long base) throws Exception {
        return ok(send("PUT", "/api/me/scripts/file", json(Map.of("path", path, "text", text, "base", base)))).get("version").asLong();
    }

    /** A script of bot API 8, which the last migration rewrites: the library's walkTo, now the bot's own. */
    private static final String OLD = "import {walkTo} from \"@fastrsc/library\";\nexport const scriptConfig: ScriptConfig = {};\n"
            + "export function onTick(): Action { return walkTo(120, 650) ?? idle(); }\n";
    /** An example as an earlier build shipped it, of bot API 10: its buyOne of four arguments, which migration 11 cannot rewrite. */
    private static final String OLD_EXAMPLE = "import {buyOne} from \"@fastrsc/library\";\nexport const scriptConfig: ScriptConfig = {};\n"
            + "export function onTick(): Action { return buyOne(1, 2, 3, 4); }\n";
    /** A script of bot API 0 that no migration rewrites: bot.wallAt read, not called. */
    private static final String STUCK = "export const scriptConfig: ScriptConfig = {};\nconst f = bot.wallAt;\n"
            + "export function onTick(): Action { return idle(); }\n";

    private long write(String path, String text, long base, int api) throws Exception {
        return ok(send("PUT", "/api/me/scripts/file", json(Map.of("path", path, "text", text, "base", base, "api", api))))
                .get("version").asLong();
    }

    @Test
    void a_deploy_migrates_each_stored_script_once_keeping_its_original_and_stops_a_bot_it_cannot() throws Exception {
        start();
        f.operator.accounts().create("Wren2", WebFixture.PASSWORD, "0.0.0.0");
        f.query("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE username = 'Wren') WHERE username = 'Wren2'"
                + " RETURNING id");
        PlayTokenTest.character(f, "Wren", "radium");
        PlayTokenTest.character(f, "Wren2", "radium");
        HostedMigrations m = f.bean(HostedEndpoints.class).migrations();
        assertEquals(new HostedMigrations.Done(0, 0, 0, 0, 0), m.started().get(30, java.util.concurrent.TimeUnit.SECONDS));
        long old = write("old.ts", OLD, 0, 8);
        long stuck = write("stuck.ts", STUCK, 0, 0);
        long now = write("main.ts", MAIN, 0);
        write("lib/walk.ts", WALK, 0);
        JsonNode assigned = ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "old.ts", "world", 1))));
        assertEquals(fastrsc.backbone.admin.HostedBots.API, assigned.get("api").asInt(), "an assign migrates first");
        JsonNode refused = refused(send("PUT", "/api/me/hosted/radium/wren2", json(Map.of("entry", "stuck.ts", "world", 1))), 422,
                "compile");
        assertEquals("Stuck at bot API version 0: bot.wallAt not called", refused.get("errors").get(0).get("message").asString());
        // Two bots of programs an earlier deploy compiled, both wanted running: one whose file its migrations rewrite, one
        // whose file and sources they cannot.
        ok(send("PUT", "/api/me/hosted/radium/wren2", json(Map.of("entry", "main.ts", "world", 1))));
        f.query("UPDATE hosted_bots SET api = 8, sources = jsonb_build_object('old.ts', '" + (OLD + "// as assigned\n").replace("'", "''")
                + "'), desired = 'running', ir_sha256 = sha256(convert_to('an older program', 'UTF8')) WHERE entry = 'old.ts' RETURNING 1");
        f.query("UPDATE hosted_bots SET api = 0, entry = 'stuck.ts', sources = jsonb_build_object('stuck.ts', '" + STUCK
                + "'), desired = 'running' WHERE entry = 'main.ts' RETURNING 1");
        List<String> before = f.query("SELECT generation FROM hosted_bots WHERE entry = 'old.ts'");

        assertEquals(new HostedMigrations.Done(1, 1, 1, 1, 0), m.run());
        JsonNode migrated = ok(f.get("/api/me/scripts/file?path=old.ts", "Cookie", cookie));
        assertTrue(migrated.get("text").asString().contains("bot.walkTo(120, 650)"), migrated.toString());
        assertEquals(fastrsc.backbone.admin.HostedBots.API, migrated.get("api").asInt());
        assertEquals(OLD, migrated.get("original").asString(), "its text before the migration kept");
        assertEquals(8, migrated.get("originalApi").asInt());
        long version = migrated.get("version").asLong();
        assertTrue(version > old, "a migration is a change: a new version, which a tab's write on the old one is refused");
        JsonNode left = ok(f.get("/api/me/scripts/file?path=stuck.ts", "Cookie", cookie));
        assertEquals(List.of(0L, stuck, (long) STUCK.length()), List.of(left.get("api").asLong(), left.get("version").asLong(),
                (long) left.get("text").asString().length()), "a file no migration rewrites is left as it was");
        assertEquals("Stuck at bot API version 0: bot.wallAt not called", left.get("stuck").asString());
        assertEquals(now, ok(f.get("/api/me/scripts/file?path=main.ts", "Cookie", cookie)).get("version").asLong(), "a current file untouched");
        JsonNode bot = ok(f.get("/api/me/hosted/radium/wren", "Cookie", cookie));
        assertEquals(fastrsc.backbone.admin.HostedBots.API, bot.get("api").asInt());
        assertTrue(bot.get("running").asBoolean(), "compiled again, it runs on");
        assertEquals(List.of(String.valueOf(Long.parseLong(before.getFirst()) + 1)),
                f.query("SELECT generation FROM hosted_bots WHERE entry = 'old.ts'"), "its new program a new generation");
        assertEquals(List.of(version + " true false"), f.query("SELECT files->>'old.ts', sources->>'old.ts' LIKE '%bot.walkTo(120, 650)%',"
                + " sources->>'old.ts' LIKE '%as assigned%' FROM hosted_bots WHERE entry = 'old.ts'"),
                "compiled from its owner's file as it is now, migrated, not its own sources");
        JsonNode halted = ok(f.get("/api/me/hosted/radium/wren2", "Cookie", cookie));
        assertFalse(halted.get("running").asBoolean(), "a bot no migration rewrites is not run");
        assertEquals("faulted", halted.get("state").asString());
        assertTrue(halted.get("reason").asString().contains("Stuck at bot API version 0: bot.wallAt not called"), halted.toString());

        List<String> rows = f.query("SELECT path, version, text, original FROM script_files ORDER BY path");
        List<String> bots = f.query("SELECT character_id, generation, encode(ir_sha256, 'hex'), state_at FROM hosted_bots ORDER BY character_id");
        assertEquals(new HostedMigrations.Done(0, 1, 0, 1, 0), m.run(), "the stuck ones tried again, the rest left");
        assertEquals(rows, f.query("SELECT path, version, text, original FROM script_files ORDER BY path"), "once");
        assertEquals(bots, f.query("SELECT character_id, generation, encode(ir_sha256, 'hex'), state_at FROM hosted_bots ORDER BY character_id"));
        refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", "x.ts", "text", "x", "base", 0, "api", 99))), 400, "rules");
    }

    @Test
    void a_deploy_brings_an_examples_bot_whose_stored_copy_is_stuck_up_from_the_example_as_the_build_ships_it() throws Exception {
        start();
        PlayTokenTest.character(f, "Wren", "radium");
        HostedMigrations m = f.bean(HostedEndpoints.class).migrations();
        m.started().get(30, java.util.concurrent.TimeUnit.SECONDS);
        ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "examples/fisher.ts", "world", 1))));
        f.query("UPDATE hosted_bots SET api = 10, sources = jsonb_build_object('examples/fisher.ts', '" + OLD_EXAMPLE.replace("'", "''")
                + "'), desired = 'running', ir_sha256 = sha256(convert_to('an older program', 'UTF8')) RETURNING 1");
        long generation = Long.parseLong(f.query("SELECT generation FROM hosted_bots").getFirst());

        assertEquals(new HostedMigrations.Done(0, 0, 1, 0, 0), m.run());
        JsonNode bot = ok(f.get("/api/me/hosted/radium/wren", "Cookie", cookie));
        assertEquals(fastrsc.backbone.admin.HostedBots.API, bot.get("api").asInt());
        assertTrue(bot.get("running").asBoolean(), "it runs on");
        assertFalse("faulted".equals(bot.get("state").asString()), bot.toString());
        assertEquals(generation + 1, bot.get("generation").asLong(), "the example's program a new generation");
        String shipped;
        try (var in = HostedEndpointsTest.class.getClassLoader().getResourceAsStream("fastrsc/web/examples/fisher.ts")) {
            shipped = new String(java.util.Objects.requireNonNull(in, "the shipped fisher").readAllBytes(), java.nio.charset.StandardCharsets.UTF_8);
        }
        assertEquals(List.of("true"), f.query("SELECT sources->>'examples/fisher.ts' = '" + shipped.replace("'", "''") + "' FROM hosted_bots"),
                "compiled from the example as this build ships it, not its stored copy");
        assertEquals(new HostedMigrations.Done(0, 0, 0, 0, 0), m.run(), "once");
        refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "examples/nope.ts", "world", 1))), 404, "not_found");
    }

    /** {@code name}'s bot once {@code until} holds of it, within 30 s. */
    private JsonNode botOnce(String name, java.util.function.Predicate<JsonNode> until) throws Exception {
        long end = System.nanoTime() + java.util.concurrent.TimeUnit.SECONDS.toNanos(30);
        JsonNode b = ok(send("GET", "/api/me/hosted/radium/" + name, null));
        while (!until.test(b) && System.nanoTime() < end) {
            Thread.sleep(100);
            b = ok(send("GET", "/api/me/hosted/radium/" + name, null));
        }
        assertTrue(until.test(b), b.toString());
        return b;
    }

    @Test
    void an_owners_write_reaches_their_running_bot_and_one_that_does_not_compile_leaves_it_running_with_why() throws Exception {
        start();
        PlayTokenTest.character(f, "Wren", "radium");
        write("lib/walk.ts", WALK, 0);
        long main = write("main.ts", MAIN, 0);
        ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))));
        JsonNode running = ok(send("POST", "/api/me/hosted/radium/wren/start", "{}"));
        long generation = running.get("generation").asLong();
        String program = running.get("program").asString();

        main = write("main.ts", MAIN.replace("> 0", "> 1"), main);
        long saved = main;
        JsonNode followed = botOnce("wren", b -> b.get("files").path("main.ts").asLong() == saved);
        assertEquals(generation + 1, followed.get("generation").asLong(), "its new program a new generation, which the bot takes up");
        assertFalse(program.equals(followed.get("program").asString()));
        assertTrue(followed.get("running").asBoolean());
        assertEquals("", followed.get("updateError").asString());

        main = write("main.ts", "export function onTick(): Action { return nope(); }\n", main);
        JsonNode kept = botOnce("wren", b -> !b.get("updateError").asString().isEmpty());
        assertTrue(kept.get("updateError").asString().startsWith("Your latest version of main.ts does not compile, so it runs the one"
                + " before: main.ts: "), kept.toString());
        assertEquals(List.of(generation + 1, followed.get("program").asString(), true), List.of(kept.get("generation").asLong(),
                kept.get("program").asString(), kept.get("running").asBoolean()), "it runs the program it has");

        main = write("main.ts", MAIN.replace("> 0", "> 2"), main);
        long fixed = main;
        JsonNode again = botOnce("wren", b -> b.get("files").path("main.ts").asLong() == fixed);
        assertEquals("", again.get("updateError").asString(), "the next good write applies");
        assertEquals(generation + 2, again.get("generation").asLong());

        if (!RustSite.on()) {
            write("other.ts", MAIN.replace("> 0", "> 3"), 0);
            fastrsc.backbone.admin.HostedBots.Assigned read = f.operator.accounts().hosted().assigned(
                    Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst())).getFirst();
            ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "other.ts", "world", 1))));
            List<String> assigned = f.query("SELECT entry, generation, encode(ir_sha256, 'hex') FROM hosted_bots");
            f.operator.accounts().hosted().updated(read, new fastrsc.backbone.admin.HostedBots.Compiled("{}", new byte[32], 0,
                    Map.of("main.ts", fixed), Map.of("main.ts", MAIN)));
            f.operator.accounts().hosted().notUpdated(read, "why", Long.MAX_VALUE);
            assertEquals(assigned, f.query("SELECT entry, generation, encode(ir_sha256, 'hex') FROM hosted_bots"),
                    "an assign since the bot's read wins");
            assertEquals(List.of(""), f.query("SELECT update_error FROM hosted_bots"));
        }
    }

    private void wrenUser(String set) throws Exception {
        f.query("UPDATE users SET " + set + " WHERE id = (SELECT user_id FROM accounts WHERE username = 'Wren') RETURNING id");
    }

    @Test
    void a_file_is_written_only_on_the_version_it_was_made_on_so_two_tabs_never_overwrite_unseen() throws Exception {
        start();
        long v1 = write("main.ts", "a", 0);
        JsonNode again = refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", "main.ts", "text", "b", "base", 0))), 409, "stale");
        assertEquals(v1, again.get("version").asLong(), "a new file's write finds one there, and is told its version");
        long v2 = write("main.ts", "tab A", v1);
        JsonNode lost = refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", "main.ts", "text", "tab B", "base", v1))), 409, "stale");
        assertEquals(v2, lost.get("version").asLong());
        HttpResponse<String> read = f.get("/api/me/scripts/file?path=main.ts", "Cookie", cookie);
        assertEquals("tab A", ok(read).get("text").asString());
        assertEquals("\"" + v2 + "\"", read.headers().firstValue("ETag").orElse(""));
        JsonNode moved = ok(send("POST", "/api/me/scripts/rename", json(Map.of("from", "main.ts", "to", "lib/main.ts", "base", v2))));
        assertTrue(moved.get("version").asLong() > v2, "a rename is a change: a new version");
        refused(send("POST", "/api/me/scripts/delete", json(Map.of("path", "lib/main.ts", "base", v2))), 409, "stale");
        ok(send("POST", "/api/me/scripts/delete", json(Map.of("path", "lib/main.ts", "base", moved.get("version").asLong()))));
        long v3 = write("lib/main.ts", "c", 0);
        assertTrue(v3 > moved.get("version").asLong(), "a file written again after its delete never has a version it had");
        JsonNode list = ok(f.get("/api/me/scripts", "Cookie", cookie));
        assertEquals(1, list.get("files").size());
        assertEquals("lib/main.ts", list.get("files").get(0).get("path").asString());
        assertEquals(1, list.get("bytes").asLong());
        refused(f.get("/api/me/scripts/file?path=nope.ts", "Cookie", cookie), 404, "not_found");
        assertEquals(401, f.get("/api/me/scripts").statusCode(), "no session, no files");
    }

    @Test
    void paths_and_sizes_are_held_to_the_caps() throws Exception {
        start();
        for (String bad : List.of("", "/a.ts", "a//b.ts", "../a.ts", ".hidden", "a\\b.ts", "a/b/c/d/e/f/g/h/i.ts")) {
            refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", bad, "text", "x", "base", 0))), 400, "rules");
        }
        refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", "big.ts", "text", "x".repeat(128 * 1024 + 1), "base", 0))),
                413, "too_big");
        String chunk = "y".repeat(128 * 1024);
        for (int i = 0; i < 16; i++) {
            write("f" + i + ".ts", chunk, 0);
        }
        JsonNode over = refused(send("PUT", "/api/me/scripts/file", json(Map.of("path", "one-more.ts", "text", "z", "base", 0))), 413, "too_big");
        assertEquals(2 * 1024 * 1024, over.get("userMost").asInt());
    }

    @Test
    void an_assign_compiles_the_users_files_and_refuses_a_script_with_its_errors() throws Exception {
        start();
        PlayTokenTest.character(f, "Wren", "radium");
        long walk = write("lib/walk.ts", WALK, 0);
        long main = write("main.ts", MAIN, 0);
        write("unused.ts", "this is not even a script", 0);
        JsonNode bot = ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))));
        assertEquals("Wren", bot.get("character").asString());
        assertEquals(1, bot.get("world").asInt());
        assertEquals(Map.of("main.ts", main, "lib/walk.ts", walk), Map.of("main.ts", bot.get("files").get("main.ts").asLong(),
                "lib/walk.ts", bot.get("files").get("lib/walk.ts").asLong()), "the versions of the files it was compiled from");
        assertEquals(2, bot.get("files").size(), "a file the script does not import is not its");
        assertFalse(bot.get("running").asBoolean());
        assertEquals("stopped", bot.get("state").asString());
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM hosted_bots WHERE ir LIKE '{%' AND octet_length(ir_sha256) = 32"));
        assertEquals(List.of("127.0.0.1"), f.query("SELECT address FROM hosted_bots"), "the user's address, as the website recorded the assign");
        assertEquals("", bot.get("updateError").asString(), "compiled from the files as they are");
        assertTrue(bot.get("lastStatus").isNull(), "no status yet");
        String status = "{\"md\":true,\"lines\":[{\"v\":[3],\"parts\":[\"Killed \",\"\"]}]}";
        f.query("UPDATE hosted_bots SET last_status = '" + status + "' RETURNING character_id");
        assertEquals(status, ok(send("GET", "/api/me/hosted/radium/wren", null)).get("lastStatus").asString(),
                "the status it stopped with, as its engine's JVM kept it");
        main = write("main.ts", MAIN + "// changed\n", main);
        long changed = main;
        botOnce("wren", b -> b.get("files").path("main.ts").asLong() == changed);
        JsonNode example = ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "examples/fighter.ts", "world", 1))));
        assertEquals("examples/fighter.ts", example.get("entry").asString(), "a shipped example, as the build ships it");
        assertEquals(0, example.get("files").get("examples/fighter.ts").asLong(), "no file of the user's");
        refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "examples/library.ts", "world", 1))), 404, "not_found");
        write("main.ts", "export function onTick(): Action { return nope(); }\n", main);
        JsonNode broken = refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))), 422, "compile");
        JsonNode e = broken.get("errors").get(0);
        assertEquals("main.ts", e.get("file").asString());
        assertTrue(e.get("message").asString().contains("nope"), broken.toString());
        assertTrue(e.get("end").asInt() > e.get("at").asInt());
        refused(send("PUT", "/api/me/hosted/radium/nobody", json(Map.of("entry", "lib/walk.ts", "world", 1))), 404, "not_found");
        refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "lib/walk.ts", "world", 9))), 400, "rules");
    }

    @Test
    void a_script_made_to_cost_the_compiler_is_refused_quickly_in_its_words() throws Exception {
        start("site.bot_compile_mib = 32");
        PlayTokenTest.character(f, "Wren", "radium");
        String head = "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action { return idle(); }\n";
        long main = write("main.ts", head, 0);
        ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))));
        Map<String, String> costly = new java.util.LinkedHashMap<>();
        costly.put("nested brackets", "const v = " + "[".repeat(60_000) + "1" + "]".repeat(60_000) + ";\n");
        costly.put("nested operators", "const v = " + "!".repeat(120_000) + "1;\n");
        costly.put("a long chain", "const v = " + "1+".repeat(60_000) + "1;\n");
        costly.put("a huge literal", "const a = [" + "1,".repeat(60_000) + "1];\n");
        Map<String, String> said = Map.of("nested brackets", "nested more than 256 deep", "nested operators", "nested more than 256 deep",
                "a long chain", "nested more than 256 deep", "a huge literal", "more than 32 MiB");
        for (var c : costly.entrySet()) {
            main = write("main.ts", head + c.getValue(), main);
            long t0 = System.nanoTime();
            JsonNode refused = refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))), 422,
                    "compile");
            long ms = (System.nanoTime() - t0) / 1_000_000;
            JsonNode e = refused.get("errors").get(0);
            assertEquals("main.ts", e.get("file").asString(), c.getKey());
            assertTrue(e.get("message").asString().contains(said.get(c.getKey())), c.getKey() + ": " + refused);
            assertTrue(ms < 5_000, c.getKey() + ": refused in " + ms + " ms");
        }
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM hosted_bots"), "the program assigned before stands");
        StringBuilder many = new StringBuilder(head);
        for (int i = 0; i < 3_000; i++) {
            many.append("function f").append(i).append("(): number { return ").append(i).append("; }\n");
        }
        write("main.ts", many.toString(), main);
        long t0 = System.nanoTime();
        ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))));
        long ms = (System.nanoTime() - t0) / 1_000_000;
        assertTrue(ms < 5_000, "a file of functions compiles within its bounds, in " + ms + " ms");
    }

    @Test
    void compiles_are_one_a_user_and_so_many_a_jvm() throws Exception {
        Path started = dir.resolve("started");
        Path compiler = dir.resolve("slow-compiler");
        java.nio.file.Files.writeString(compiler, "#!/bin/sh\ncat > /dev/null\ntouch '" + started + "'\nsleep 3\n"
                + "printf '{\"ir\": \"{}\", \"interests\": 0, \"files\": [\"main.ts\"], \"api\": " + fastrsc.backbone.admin.HostedBots.API
                + ", \"migrated\": {}}'\n");
        assertTrue(compiler.toFile().setExecutable(true));
        startWith(compiler.toString(), "site.bot_compiles_at_once = 1");
        PlayTokenTest.character(f, "Wren", "radium");
        write("main.ts", MAIN, 0);
        f.operator.accounts().create("Ash", WebFixture.PASSWORD, "0.0.0.0");
        String ash = WebFixture.cookie(WebFixture.token(f.login("Ash")));
        PlayTokenTest.character(f, "Ash", "radium");
        assertEquals(200, f.send("PUT", "/api/me/scripts/file", json(Map.of("path", "main.ts", "text", MAIN, "base", 0)), "Cookie", ash)
                .statusCode());
        var first = java.util.concurrent.CompletableFuture.supplyAsync(() -> {
            try {
                return send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1)));
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        });
        WebFixture.eventually(() -> java.nio.file.Files.exists(started), 10_000, "the first compile runs");
        refused(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))), 429, "rate_limited");
        refused(f.send("PUT", "/api/me/hosted/radium/ash", json(Map.of("entry", "main.ts", "world", 1)), "Cookie", ash), 503,
                "compiler_unavailable");
        ok(first.get(30, java.util.concurrent.TimeUnit.SECONDS));
        ok(f.send("PUT", "/api/me/hosted/radium/ash", json(Map.of("entry", "main.ts", "world", 1)), "Cookie", ash));
    }

    /** {@code account}'s character in radium logged in on world 1, live, or logged out. */
    private void online(String account, boolean in) throws Exception {
        f.query("INSERT INTO game_sessions (account_id, realm, epoch, world, instance, claimed_at) SELECT a.id, r.id, 1, "
                + (in ? "1, 0" : "NULL, NULL") + ", now() FROM accounts a, realms r WHERE a.username = '" + account
                + "' AND r.name = 'radium' ON CONFLICT (account_id, realm) DO UPDATE SET world = excluded.world,"
                + " instance = excluded.instance RETURNING account_id");
    }

    @Test
    void a_start_is_held_to_the_online_limit_as_the_login_counts_it_and_rings_the_realms_doorbell() throws Exception {
        start();
        for (String other : List.of("Wren2", "Wren3")) {
            f.operator.accounts().create(other, WebFixture.PASSWORD, "0.0.0.0");
            f.query("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE username = 'Wren') WHERE username = '" + other
                    + "' RETURNING id");
        }
        for (String a : List.of("Wren", "Wren2", "Wren3")) {
            PlayTokenTest.character(f, a, "radium");
        }
        f.query("UPDATE worlds SET up = true, heartbeat = now() WHERE number = 1 RETURNING number");
        write("lib/walk.ts", WALK, 0);
        write("main.ts", MAIN, 0);
        ok(send("PUT", "/api/me/hosted/radium/wren", json(Map.of("entry", "main.ts", "world", 1))));
        ok(send("PUT", "/api/me/hosted/radium/wren2", json(Map.of("entry", "main.ts", "world", 1))));
        wrenUser("online_limit = 2");
        try (Connection listen = f.operator.deployment().db().dedicated("test doorbell");
                Statement s = listen.createStatement()) {
            listen.setAutoCommit(true);
            s.execute("LISTEN fastrsc_hosted_bots");
            JsonNode started = ok(send("POST", "/api/me/hosted/radium/wren/start", "{}"));
            assertTrue(started.get("running").asBoolean());
            assertEquals("starting", started.get("state").asString());
            assertEquals(2, started.get("generation").asLong(), "a start is a new generation, which a new token goes with");
            var rung = listen.unwrap(PGConnection.class).getNotifications(10_000);
            assertTrue(rung != null && rung.length > 0, "the realm's JVMs are rung");
            assertEquals(f.query("SELECT id FROM realms WHERE name = 'radium'").getFirst(), rung[0].getParameter());
        }
        online("Wren3", true);
        JsonNode full = refused(send("POST", "/api/me/hosted/radium/wren2/start", "{}"), 409, "online_limit");
        assertEquals(2, full.get("online").asInt(), "wren's bot wanted running and Wren3 logged in from a client, as a login counts them");
        f.query("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1 RETURNING number");
        ok(send("POST", "/api/me/hosted/radium/wren2/start", "{}"));
        ok(send("POST", "/api/me/hosted/radium/wren2/stop", "{}"));
        f.query("UPDATE worlds SET heartbeat = now() WHERE number = 1 RETURNING number");
        online("Wren3", false);
        online("Wren2", true);
        JsonNode attach = ok(send("POST", "/api/me/hosted/radium/wren2/start", "{}"));
        assertTrue(attach.get("running").asBoolean(), "a character logged in already attaches its bot: it counts nothing more");
        JsonNode list = ok(f.get("/api/me/hosted", "Cookie", cookie));
        assertEquals(2, list.get("running").asLong());
        assertEquals(2, list.get("bots").size());
        ok(send("POST", "/api/me/hosted/radium/wren/stop", "{}"));
        online("Wren3", true);
        wrenUser("online_limit = 1");
        refused(send("POST", "/api/me/hosted/radium/wren/start", "{}"), 409, "online_limit");
        ok(send("POST", "/api/me/hosted/radium/wren2/remove", "{}"));
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM hosted_bots"));
        refused(send("POST", "/api/me/hosted/radium/wren2/start", "{}"), 404, "not_found");
    }
}
