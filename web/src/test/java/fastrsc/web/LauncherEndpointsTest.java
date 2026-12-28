package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SessionTokens;
import java.net.URI;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The launcher's and runners' routes (docs/launcher.md §4): off unless the settings turn them on; a launcher or a runner
 * signed in by a device code whose user code its user types and approves, the code hardened against guessing; either
 * session's one token, a login token's shape, opening the launcher's routes and nothing of the website's own; the
 * user's sessions listed and revoked, website sessions too, and every launcher's and runner's session ended by "log out
 * everywhere" and a ban. The launcher's own sign-in, the native fastrsc-cli's, runs against the website here too.
 */
class LauncherEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start(String... settings) throws Exception {
        List<String> all = new java.util.ArrayList<>(List.of("site.launcher = true", "map.link_origin = wss://fastrsc.example",
                "site.public_url = https://fastrsc.example"));
        all.addAll(List.of(settings));
        if (all.stream().noneMatch(l -> l.startsWith("site.rate_limit_writes"))) {
            // the address's limit is RateLimit's, tested there; these tests make many calls from one address
            all.addAll(List.of("site.rate_limit_writes = 1000", "site.rate_limit_reads = 1000"));
        }
        f = new WebFixture(dir, all.toArray(String[]::new));
        f.start();
        f.linked(1, "radium", "radium-1");
    }

    /** A device code of kind {@code kind} called {@code label}: its device code and its user code. */
    private String[] device(String kind, String label) throws Exception {
        HttpResponse<String> d = f.send("POST", "/api/launcher/device", WebFixture.MAPPER.writeValueAsString(Map.of("kind", kind,
                "label", label)));
        assertEquals(200, d.statusCode(), d.body());
        return new String[] {json(d).path("deviceCode").asString(), json(d).path("userCode").asString()};
    }

    private HttpResponse<String> link(String cookie, String userCode, boolean approve) throws Exception {
        return f.send("POST", "/api/launcher/link", WebFixture.MAPPER.writeValueAsString(Map.of("userCode", userCode, "approve", approve)),
                "Cookie", cookie);
    }

    private HttpResponse<String> poll(String deviceCode) throws Exception {
        f.query("UPDATE launcher_grants SET polled_ms = 0 RETURNING 1");
        return f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + deviceCode + "\"}");
    }

    /** A launcher of the cookie's user signed in, its code typed and approved: its session's token. */
    private String launcher(String cookie) throws Exception {
        String[] d = device("launcher", "box");
        assertEquals(200, link(cookie, d[1], false).statusCode());
        assertEquals(200, link(cookie, d[1], true).statusCode());
        HttpResponse<String> r = poll(d[0]);
        assertEquals(200, r.statusCode(), r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        return WebFixture.MAPPER.readTree(r.body()).path("token").asString();
    }

    private HttpResponse<String> me(String token) throws Exception {
        return f.get("/api/launcher/me", "Authorization", "Bearer " + token);
    }

    private long count(String sql) throws Exception {
        return Long.parseLong(f.query("SELECT count(*) FROM " + sql).getFirst());
    }

    private JsonNode json(HttpResponse<String> r) throws Exception {
        return WebFixture.MAPPER.readTree(r.body());
    }

    @Test
    void off_unless_the_settings_turn_it_on() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        assertEquals(404, f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + "c".repeat(43) + "\"}").statusCode());
        assertEquals(404, f.send("POST", "/api/launcher/device", "{\"label\":\"box\"}").statusCode());
        assertEquals(404, f.send("POST", "/api/launcher/link", "{\"userCode\":\"BCDF-GHJK\"}", "Cookie", cookie).statusCode());
        assertEquals(404, me("A".repeat(20)).statusCode());
        assertEquals(404, f.get("/api/launcher/scripts", "Authorization", "Bearer " + "A".repeat(20)).statusCode());
        assertEquals(404, f.send("POST", "/api/me/launchers/1/revoke", "{}", "Cookie", cookie).statusCode());
        assertEquals(404, f.get("/link", "Cookie", cookie).statusCode(), "no page");
    }

    @Test
    void a_launcher_is_signed_in_by_the_code_its_user_types_and_approves() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        assertEquals(400, f.send("POST", "/api/launcher/device", "{\"kind\":\"launcher\",\"label\":\"" + "x".repeat(65) + "\"}")
                .statusCode(), "a label too long");
        for (String hidden : List.of("box\u202Eexe.cmd", "a\u200Bb", "a\u2066b\u2069", "a\u2028b", "a\u0007b")) {
            assertEquals(400, f.send("POST", "/api/launcher/device", WebFixture.MAPPER.writeValueAsString(Map.of("kind", "launcher",
                    "label", hidden))).statusCode(), "an invisible or bidirectional character: " + hidden.codePoints().boxed().toList());
        }
        assertEquals(400, f.send("POST", "/api/launcher/device", "{\"kind\":\"admin\",\"label\":\"box\"}").statusCode(), "a kind");

        String[] d = device("launcher", "box");
        assertEquals("authorization_pending", json(poll(d[0])).path("error").asString());
        HttpResponse<String> look = link(cookie, " " + d[1].toLowerCase().replace("-", " - ") + " ", false);
        assertEquals(200, look.statusCode(), look.body());
        assertEquals("127.0.0.1", json(look).path("ip").asString(), "the address that asked");
        assertTrue(json(look).path("ageSeconds").asLong() >= 0 && json(look).path("ageSeconds").asLong() < 60, look.body());
        assertEquals("authorization_pending", json(poll(d[0])).path("error").asString(), "a look approves nothing");
        assertEquals(200, link(cookie, d[1], true).statusCode());
        HttpResponse<String> taken = poll(d[0]);
        assertEquals(200, taken.statusCode(), taken.body());
        String token = json(taken).path("token").asString();
        assertTrue(SessionTokens.shaped(token), "a login token's shape: every client sends it as its password, unchanged");
        assertEquals("box", json(taken).path("session").path("label").asString());
        HomeEndpointsTest.assertNoId(json(taken), "/api/launcher/token");
        assertEquals("expired_token", json(poll(d[0])).path("error").asString(), "once");
        assertEquals(0, count("launcher_grants"));
        assertEquals(List.of("launcher " + HexFormat.of().formatHex(SessionTokens.digest(token)) + " true true box"),
                f.query("SELECT kind, encode(token_hash, 'hex'), account_id IS NULL, realm IS NULL, label FROM session_tokens"),
                "kept as its SHA-256 alone, of every account and every realm");
        assertEquals(90, Long.parseLong(f.query("SELECT idle_ms / 86400000 FROM session_tokens").getFirst()), "90 days unused");

        assertEquals(401, f.get("/api/me", "Authorization", "Bearer " + token).statusCode(), "no website session");
        assertEquals(401, f.get("/api/me/sessions", "Authorization", "Bearer " + token).statusCode(), "nor the user's sessions");
        assertEquals(401, f.send("POST", "/api/me/logout-everywhere", "{}", "Authorization", "Bearer " + token).statusCode());
        assertEquals(401, f.send("POST", "/api/launcher/link", "{}", "Authorization", "Bearer " + token).statusCode(),
                "nor another sign-in's approval");
        assertEquals(401, me("B".repeat(20)).statusCode());
        assertEquals(401, f.get("/api/launcher/me").statusCode());
        assertEquals(400, f.send("POST", "/api/launcher/token", "{\"code\":\"" + "c".repeat(43) + "\",\"verifier\":\"" + "v".repeat(43)
                + "\"}").statusCode(), "no other way in");
    }

    @Test
    void a_session_token_opens_its_users_script_files_and_a_machine_token_or_none_does_not() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String token = launcher(cookie);
        String bearer = "Bearer " + token;
        HttpResponse<String> put = f.send("PUT", "/api/launcher/scripts/file", WebFixture.MAPPER.writeValueAsString(Map.of("path",
                "woodcutter.ts", "text", "chop();\n", "base", 0)), "Authorization", bearer);
        assertEquals(200, put.statusCode(), put.body());
        assertEquals("no-store", put.headers().firstValue("Cache-Control").orElse(""));
        long v1 = json(put).path("version").asLong();

        JsonNode mine = json(f.get("/api/me/scripts", "Cookie", cookie));
        assertEquals("woodcutter.ts", mine.path("files").path(0).path("path").asString(), "the same files as the website's");
        assertEquals(v1, mine.path("files").path(0).path("version").asLong());
        HttpResponse<String> list = f.get("/api/launcher/scripts", "Authorization", bearer);
        assertEquals(200, list.statusCode(), list.body());
        assertEquals(mine.path("files"), json(list).path("files"));
        assertEquals(256, json(list).path("userFiles").asInt());
        HttpResponse<String> read = f.get("/api/launcher/scripts/file?path=woodcutter.ts", "Authorization", bearer);
        assertEquals(200, read.statusCode(), read.body());
        assertEquals("chop();\n", json(read).path("text").asString());
        assertEquals("\"" + v1 + "\"", read.headers().firstValue("ETag").orElse(""));

        HttpResponse<String> stale = f.send("PUT", "/api/launcher/scripts/file", WebFixture.MAPPER.writeValueAsString(Map.of("path",
                "woodcutter.ts", "text", "x", "base", 0)), "Authorization", bearer);
        assertEquals(409, stale.statusCode(), stale.body());
        HttpResponse<String> moved = f.send("POST", "/api/launcher/scripts/rename", WebFixture.MAPPER.writeValueAsString(Map.of("from",
                "woodcutter.ts", "to", "lib/woodcutter.ts", "base", v1)), "Authorization", bearer);
        assertEquals(200, moved.statusCode(), moved.body());
        HttpResponse<String> gone = f.send("POST", "/api/launcher/scripts/delete", WebFixture.MAPPER.writeValueAsString(Map.of("path",
                "lib/woodcutter.ts", "base", json(moved).path("version").asLong())), "Authorization", bearer);
        assertEquals(200, gone.statusCode(), gone.body());
        assertEquals(0, json(f.get("/api/me/scripts", "Cookie", cookie)).path("files").size());

        String kestrel = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        assertEquals(200, f.send("PUT", "/api/me/scripts/file", "{\"path\":\"k.ts\",\"text\":\"k\",\"base\":0}", "Cookie", kestrel)
                .statusCode());
        assertEquals(0, json(f.get("/api/launcher/scripts", "Authorization", bearer)).path("files").size(), "the token's user's alone");

        // The machine token (docs/launcher-tunnel.md §5): 20 lowercase letters and digits, which the clients hold.
        String machine = "Bearer " + "k3n9q2x7w4m8p1z6r5t0";
        String body = WebFixture.MAPPER.writeValueAsString(Map.of("path", "x.ts", "text", "x", "base", 0));
        for (String[] auth : List.of(new String[] {"Authorization", machine}, new String[] {"Cookie", cookie},
                new String[] {"Authorization", "Bearer"}, new String[] {"X-None", "1"})) {
            String why = auth[0] + ": " + auth[1];
            assertEquals(401, f.get("/api/launcher/scripts", auth).statusCode(), why);
            assertEquals(401, f.get("/api/launcher/scripts/file?path=k.ts", auth).statusCode(), why);
            assertEquals(401, f.send("PUT", "/api/launcher/scripts/file", body, auth).statusCode(), why);
            assertEquals(401, f.send("POST", "/api/launcher/scripts/rename", "{\"from\":\"k.ts\",\"to\":\"j.ts\",\"base\":1}",
                    auth).statusCode(), why);
            assertEquals(401, f.send("POST", "/api/launcher/scripts/delete", "{\"path\":\"k.ts\",\"base\":1}", auth).statusCode(),
                    why);
        }
        assertEquals(401, f.get("/api/me/scripts", "Authorization", bearer).statusCode(), "the website's own routes take no token");
        assertEquals(401, f.send("PUT", "/api/me/scripts/file", body, "Authorization", bearer).statusCode());

        assertEquals(200, f.send("POST", "/api/launcher/signout", "{}", "Authorization", bearer).statusCode());
        assertEquals(401, f.get("/api/launcher/scripts", "Authorization", bearer).statusCode(), "a revoked session");
    }

    @Test
    void a_code_cannot_be_guessed_while_it_waits() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String[] d = device("launcher", "box");
        HttpResponse<String> unknown = link(cookie, "BCDF-GHJK".equals(d[1]) ? "BCDF-GHJL" : "BCDF-GHJK", false);
        assertEquals(404, unknown.statusCode());
        f.query("UPDATE launcher_grants SET expires_ms = 0 RETURNING 1");
        HttpResponse<String> lapsed = link(cookie, d[1], false);
        assertEquals(404, lapsed.statusCode());
        assertEquals(json(unknown).path("message").asString(), json(lapsed).path("message").asString(), "no word of which");

        String[] e = device("launcher", "box");
        for (int i = 0; i < 5; i++) {
            assertEquals(200, link(cookie, e[1], false).statusCode(), "look " + (i + 1));
        }
        assertEquals(404, link(cookie, e[1], false).statusCode(), "a code looked up too often is spent");
        assertEquals("expired_token", json(poll(e[0])).path("error").asString());

        String kestrel = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        String[] g = device("runner", "vps-1");
        List<java.util.concurrent.CompletableFuture<Integer>> guesses = new java.util.ArrayList<>();
        for (int i = 0; i < 20; i++) {
            String guess = "ZZZZ-ZZZ" + "BCDFGHJKLMNPQRSTVWXZ".charAt(i);
            guesses.add(java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                try {
                    return link(kestrel, guess, false).statusCode();
                } catch (Exception x) {
                    throw new IllegalStateException(x);
                }
            }));
        }
        List<Integer> answers = guesses.stream().map(java.util.concurrent.CompletableFuture::join).sorted().toList();
        assertEquals(java.util.Collections.nCopies(10, 404), answers.subList(0, 10), "guessing at once: " + answers);
        assertEquals(java.util.Collections.nCopies(10, 429), answers.subList(10, 20), "never past ten: " + answers);
        HttpResponse<String> barred = link(kestrel, g[1], false);
        assertEquals(429, barred.statusCode(), "a user who guessed too often is turned away, the right code too: " + barred.body());
        assertTrue(json(barred).path("message").asString().startsWith("too many codes tried"), barred.body());
        assertEquals(200, link(cookie, g[1], false).statusCode(), "another user is not");
    }

    @Test
    void the_session_reads_the_users_characters_and_the_worlds() throws Exception {
        start();
        PlayTokenTest.character(f, "Wren", "radium");
        PlayTokenTest.character(f, "Kestrel", "radium");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String token = launcher(cookie);

        HttpResponse<String> r = me(token);
        assertEquals(200, r.statusCode(), r.body());
        JsonNode me = json(r);
        assertEquals(1, me.path("characters").size(), "the user's own characters alone");
        assertEquals("Wren", me.path("characters").get(0).path("account").asString());
        HomeEndpointsTest.assertNoId(me, "/api/launcher/me");
        assertEquals("radium", me.path("characters").get(0).path("realm").asString());
        assertEquals("wss://fastrsc.example/ws/radium-1", me.path("worlds").get(0).path("link").asString());
        assertEquals("radium", me.path("worlds").get(0).path("realm").asString());
        HttpResponse<String> listed = f.get("/api/launcher/worlds", "Authorization", "Bearer " + token);
        assertEquals(200, listed.statusCode(), listed.body());
        assertEquals("no-store", listed.headers().firstValue("Cache-Control").orElse(""));
        JsonNode world = json(listed).get(0);
        assertEquals(1, json(listed).size());
        assertEquals(1, world.path("world").asInt());
        assertEquals("radium", world.path("realm").asString());
        assertTrue(world.path("players").isNull(), "no population while the world is down");
        assertTrue(!world.path("full").asBoolean());
        assertEquals("wss://fastrsc.example/ws/radium-1", world.path("link").asString(), "its JVM's link");
        assertTrue(world.path("address").isMissingNode(), "no address besides");
        assertEquals(me.path("worlds"), json(listed), "the list /me carries");
        HomeEndpointsTest.assertNoId(json(listed), "/api/launcher/worlds");
        assertEquals(401, f.get("/api/launcher/worlds").statusCode(), "the session's alone");
        // The launcher reads the worlds at the website's origin, whichever process serves them.
        for (String path : List.of("/api/worlds", "/api/realms/players")) {
            HttpResponse<String> game = f.get(path);
            HttpResponse<String> atSite = f.http.send(java.net.http.HttpRequest.newBuilder(
                    java.net.URI.create("http://127.0.0.1:" + f.port() + path)).build(), HttpResponse.BodyHandlers.ofString());
            assertEquals(200, atSite.statusCode(), path + ": " + atSite.body());
            assertEquals(game.body(), atSite.body(), path + ": the game's");
            assertEquals(game.headers().firstValue("Content-Type"), atSite.headers().firstValue("Content-Type"), path);
            assertEquals(game.headers().firstValue("Cache-Control"), atSite.headers().firstValue("Cache-Control"), path);
        }
        assertEquals("launcher", me.path("session").path("kind").asString());
        String user = "(SELECT user_id FROM accounts WHERE username = 'Wren')";
        f.query("UPDATE user_logins SET display_name = 'Wren the Bold' WHERE user_id = " + user + " RETURNING 1");
        assertEquals("Wren the Bold", json(me(token)).path("user").path("name").asString(), "the name the website shows the user");
        assertTrue(Long.parseLong(f.query("SELECT last_used_ms FROM session_tokens").getFirst()) > 0, "its use is kept");

        assertEquals(200, f.send("POST", "/api/auth/logout", "{}", "Cookie", cookie).statusCode());
        assertEquals(200, me(token).statusCode(), "a website logout leaves the launcher signed in");
    }

    @Test
    void a_runner_is_signed_in_by_a_device_code_its_user_approves() throws Exception {
        start();
        HttpResponse<String> d = f.send("POST", "/api/launcher/device", "{\"label\":\"vps-1\"}");
        assertEquals(200, d.statusCode(), d.body());
        JsonNode device = json(d);
        String deviceCode = device.path("deviceCode").asString();
        String userCode = device.path("userCode").asString();
        assertTrue(userCode.matches("[BCDFGHJKLMNPQRSTVWXZ]{4}-[BCDFGHJKLMNPQRSTVWXZ]{4}"), userCode);
        assertEquals("https://fastrsc.example/link", device.path("verificationUri").asString(), "no code in the address");
        assertEquals(5, device.path("interval").asInt());
        String poll = "{\"deviceCode\":\"" + deviceCode + "\"}";

        assertEquals("authorization_pending", json(f.send("POST", "/api/launcher/token", poll)).path("error").asString());
        assertEquals("slow_down", json(f.send("POST", "/api/launcher/token", poll)).path("error").asString(), "before its interval");

        assertEquals(401, f.send("POST", "/api/launcher/link", "{\"userCode\":\"" + userCode + "\"}").statusCode(), "signed out");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        assertEquals(404, f.send("POST", "/api/launcher/link", "{\"userCode\":\"BCDF-GHJK\"}", "Cookie", cookie).statusCode());
        HttpResponse<String> look = f.send("POST", "/api/launcher/link", "{\"userCode\":\"" + userCode.toLowerCase().replace("-", "")
                + "\"}", "Cookie", cookie);
        assertEquals(200, look.statusCode(), look.body());
        assertEquals("vps-1", json(look).path("label").asString(), "any case, the dash optional");
        f.query("UPDATE launcher_grants SET polled_ms = 0 RETURNING 1");
        assertEquals("authorization_pending", json(f.send("POST", "/api/launcher/token", poll)).path("error").asString(),
                "a look approves nothing");
        assertEquals(200, f.send("POST", "/api/launcher/link", "{\"userCode\":\"" + userCode + "\",\"approve\":true}", "Cookie", cookie)
                .statusCode());
        assertEquals(404, f.send("POST", "/api/launcher/link", "{\"userCode\":\"" + userCode + "\",\"approve\":true}", "Cookie", cookie)
                .statusCode(), "once");

        f.query("UPDATE launcher_grants SET polled_ms = 0 RETURNING 1");
        HttpResponse<String> taken = f.send("POST", "/api/launcher/token", poll);
        assertEquals(200, taken.statusCode(), taken.body());
        String token = json(taken).path("token").asString();
        assertTrue(SessionTokens.shaped(token));
        assertEquals("runner", json(me(token)).path("session").path("kind").asString());
        assertEquals("expired_token", json(f.send("POST", "/api/launcher/token", poll)).path("error").asString(), "spent");
        assertEquals("expired_token", json(f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + "x".repeat(43) + "\"}"))
                .path("error").asString());
    }

    @Test
    void a_sign_in_refused_on_the_website_stops_its_poll() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String[] d = device("launcher", "box");
        assertEquals(401, f.send("POST", "/api/launcher/deny", "{\"userCode\":\"" + d[1] + "\"}").statusCode(), "signed out");
        assertEquals(403, f.send("POST", "/api/launcher/deny", "{}", "Cookie", cookie, "Origin", "https://elsewhere.example")
                .statusCode(), "another site's page");
        assertEquals(200, link(cookie, d[1], false).statusCode());
        assertEquals(200, f.send("POST", "/api/launcher/deny", "{\"userCode\":\"" + d[1].toLowerCase() + "\"}", "Cookie", cookie)
                .statusCode());
        assertEquals("access_denied", json(poll(d[0])).path("error").asString());
        assertEquals("expired_token", json(poll(d[0])).path("error").asString(), "once");
        assertEquals(404, link(cookie, d[1], true).statusCode(), "spent: nothing left to approve");
        assertEquals(404, f.send("POST", "/api/launcher/deny", "{\"userCode\":\"" + d[1] + "\"}", "Cookie", cookie).statusCode());
        assertEquals(0, count("session_tokens"));
    }

    @Test
    void launchers_behind_one_address_sign_in_side_by_side() throws Exception {
        start("site.rate_limit_writes = 20");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        List<String[]> codes = new java.util.ArrayList<>();
        for (int i = 0; i < 3; i++) {
            codes.add(device("launcher", "box-" + i));
        }
        // Each polls 8 times, at its interval (the test moves its clock): 24 polls, past the address's 20 writes a minute.
        List<java.util.concurrent.CompletableFuture<List<String>>> polls = new java.util.ArrayList<>();
        for (String[] d : codes) {
            polls.add(java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                List<String> answers = new java.util.ArrayList<>();
                try {
                    for (int i = 0; i < 8; i++) {
                        f.query("UPDATE launcher_grants SET polled_ms = 0 WHERE user_code = '" + d[1].replace("-", "") + "' RETURNING 1");
                        answers.add(json(f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + d[0] + "\"}")).path("error").asString());
                    }
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
                return answers;
            }));
        }
        for (var p : polls) {
            assertEquals(java.util.Collections.nCopies(8, "authorization_pending"), p.join(), "never the address's limit");
        }
        for (String[] d : codes) {
            assertEquals(200, link(cookie, d[1], true).statusCode());
            assertEquals(200, poll(d[0]).statusCode(), "each signed in");
        }
        assertEquals(3, count("session_tokens"));
        String[] r = device("runner", "r");
        assertEquals("authorization_pending", json(f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + r[0] + "\"}"))
                .path("error").asString());
        assertEquals("slow_down", json(f.send("POST", "/api/launcher/token", "{\"deviceCode\":\"" + r[0] + "\"}"))
                .path("error").asString(), "each code is still held to its interval");
    }

    @Test
    void a_user_lists_and_revokes_their_sessions() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String other = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String first = launcher(cookie);
        String second = launcher(cookie);

        HttpResponse<String> list = f.get("/api/me/sessions", "Cookie", cookie);
        assertEquals(200, list.statusCode(), list.body());
        JsonNode body = json(list);
        assertEquals(2, body.path("sessions").size(), "both website sessions");
        JsonNode launchers = body.path("launchers");
        assertEquals(2, launchers.size());
        assertEquals("box", launchers.get(0).path("label").asString());
        assertEquals("launcher", launchers.get(0).path("kind").asString());
        assertEquals("127.0.0.1", launchers.get(0).path("lastIp").asString());
        String id = launchers.get(0).path("id").asString();
        assertTrue(id.matches("[0-9a-f]{32}"), "the session's handle: " + body);
        HomeEndpointsTest.assertNoId(body, "/api/me/sessions", java.util.Set.of("sessions[].id", "launchers[].id"));
        assertEquals(404, f.send("POST", "/api/me/launchers/" + f.query("SELECT id FROM session_tokens LIMIT 1").getFirst() + "/revoke", "{}",
                "Cookie", cookie).statusCode(), "not by its row's id");

        String kestrel = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        assertEquals(404, f.send("POST", "/api/me/launchers/" + id + "/revoke", "{}", "Cookie", kestrel).statusCode(), "another's");
        assertEquals(200, f.send("POST", "/api/me/launchers/" + id + "/revoke", "{}", "Cookie", cookie).statusCode());
        assertEquals(1, count("session_tokens"));
        String left = me(first).statusCode() == 200 ? first : second;
        assertEquals(401, me(left.equals(first) ? second : first).statusCode(), "the revoked one");

        assertEquals(403, f.send("POST", "/api/launcher/signout", null, "Authorization", "Bearer " + left).statusCode(),
                "a write carries JSON");
        assertEquals(200, f.send("POST", "/api/launcher/signout", "{}", "Authorization", "Bearer " + left).statusCode());
        assertEquals(401, me(left).statusCode(), "the launcher's own sign-out");

        String otherId = json(f.get("/api/me/sessions", "Cookie", other)).path("current").asString();
        assertEquals(404, f.send("POST", "/api/me/sessions/" + otherId + "/revoke", "{}", "Cookie", kestrel).statusCode(), "another's");
        assertEquals(200, f.send("POST", "/api/me/sessions/" + otherId + "/revoke", "{}", "Cookie", cookie).statusCode());
        assertEquals(401, f.get("/api/me", "Cookie", other).statusCode(), "a website session revoked");
        assertEquals(200, f.get("/api/me", "Cookie", cookie).statusCode());

        launcher(cookie);
        assertEquals(200, f.send("POST", "/api/me/logout-everywhere", "{}", "Cookie", cookie).statusCode());
        assertEquals(0, count("session_tokens"), "log out everywhere ends every launcher's session");

        String again = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String token = launcher(again);
        f.operator.accounts().ban("Wren", 60, "operator");
        assertEquals(0, count("session_tokens"), "and so does a ban");
        assertEquals(401, me(token).statusCode());
    }

    private HttpResponse<String> relabel(String token, String label) throws Exception {
        return f.send("POST", "/api/launcher/label", WebFixture.MAPPER.writeValueAsString(Map.of("label", label)),
                "Authorization", "Bearer " + token);
    }

    @Test
    void a_token_renames_its_own_session_alone() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String mine = launcher(cookie);
        String sibling = launcher(cookie);
        String kestrels = launcher(WebFixture.cookie(WebFixture.token(f.login("Kestrel"))));

        HttpResponse<String> r = relabel(mine, "  Linux launcher on nas ");
        assertEquals(200, r.statusCode(), r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        assertEquals("Linux launcher on nas", json(r).path("label").asString(), "stripped as a sign-in's");
        assertEquals("Linux launcher on nas", json(me(mine)).path("session").path("label").asString());
        assertEquals("box", json(me(sibling)).path("session").path("label").asString(), "the user's other session");
        assertEquals("box", json(me(kestrels)).path("session").path("label").asString(), "another user's");
        assertEquals(List.of("Linux launcher on nas", "box"), List.of(json(f.get("/api/me/sessions", "Cookie", cookie)).path("launchers")
                .valueStream().map(l -> l.path("label").asString()).sorted().toArray(String[]::new)),
                "the Sessions card's labels");

        assertEquals(400, relabel(mine, "x".repeat(65)).statusCode(), "a label too long");
        for (String hidden : List.of("box‮exe.cmd", "a​b", "a b", "a\u0007b", " ")) {
            assertEquals(400, relabel(mine, hidden).statusCode(), "a label out of shape: " + hidden.codePoints().boxed().toList());
        }
        assertEquals("Linux launcher on nas", json(me(mine)).path("session").path("label").asString(), "kept through refusals");

        assertEquals(401, relabel("A".repeat(20), "stolen").statusCode(), "a token of no session");
        String cookieToken = WebFixture.token(f.login("Wren"));
        assertEquals(401, relabel(cookieToken, "stolen").statusCode(), "a website session's token");
        assertEquals(403, f.send("POST", "/api/launcher/label", null, "Authorization", "Bearer " + mine).statusCode(),
                "a write carries JSON");
        assertEquals(0, count("session_tokens WHERE label = 'stolen'"));

        assertEquals(200, f.send("POST", "/api/launcher/signout", "{}", "Authorization", "Bearer " + mine).statusCode());
        assertEquals(401, relabel(mine, "after").statusCode(), "a revoked session");
    }

    @Test
    void the_approval_pages_are_a_signed_in_users() throws Exception {
        start();
        for (String page : List.of("/link")) {
            // The page sends a signed-out browser to the sign-in itself; the website names it no one.
            assertTrue(f.boot(page, null).path("me").isNull(), page);
        }
        assertEquals(401, f.send("POST", "/api/launcher/link", "{\"userCode\":\"BCDF-GHJK\"}").statusCode(), "signed out");
    }

    @Test
    void the_launchers_own_sign_in_runs_against_the_website() throws Exception {
        start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        String site = "http://127.0.0.1:" + f.web.port();
        Path home = Files.createTempDirectory("fastrsc-cli-sign-in");
        ProcessBuilder b = new ProcessBuilder(System.getProperty("fastrsc.nativeCli", "fastrsc.nativeCli is not set"),
                "tunnel", "--home", home.toString(), "--site", site, "--release", site + "/rel/")
                .redirectErrorStream(true);
        b.environment().put("FASTRSC_NO_UPDATE", "1");
        b.environment().remove("FASTRSC_TOKEN_FILE");
        b.environment().remove("FASTRSC_BIND");
        Process p = b.start();
        java.util.concurrent.BlockingQueue<String> lines = new java.util.concurrent.LinkedBlockingQueue<>();
        Thread.ofPlatform().daemon().start(() -> {
            try (var out = new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream(), java.nio.charset.StandardCharsets.UTF_8))) {
                for (String line = out.readLine(); line != null; line = out.readLine()) {
                    lines.add(line);
                }
            } catch (java.io.IOException e) {
                // the process ended
            }
        });
        try {
            // Each code as the tunnel prints it, typed on the website's /link, until one is waiting there; then approved.
            String prefix = "Sign in: open " + site + "/link and enter ";
            StringBuilder said = new StringBuilder();
            String code = null;
            long until = System.nanoTime() + Duration.ofSeconds(60).toNanos();
            while (code == null && System.nanoTime() < until) {
                String line = lines.poll(1, java.util.concurrent.TimeUnit.SECONDS);
                if (line == null) {
                    continue;
                }
                said.append(line).append('\n');
                if (line.startsWith(prefix)) {
                    String c = line.substring(prefix.length()).strip();
                    HttpResponse<String> looked = link(cookie, c, false);
                    said.append("/link: ").append(looked.statusCode()).append(' ').append(looked.body()).append('\n');
                    if (looked.statusCode() == 200) {
                        code = c;
                    }
                }
            }
            assertTrue(code != null, "a code the tunnel printed is waiting on the website: " + said);
            assertEquals(200, link(cookie, code, true).statusCode());
            Path signIn = home.resolve("config/launcher.properties");
            long end = System.nanoTime() + Duration.ofSeconds(30).toNanos();
            String token = null;
            while (token == null && System.nanoTime() < end) {
                if (Files.isRegularFile(signIn)) {
                    java.util.Properties props = new java.util.Properties();
                    try (var r = Files.newBufferedReader(signIn)) {
                        props.load(r);
                    }
                    token = props.getProperty("token");
                }
                if (token == null) {
                    Thread.sleep(100);
                }
            }
            assertTrue(token != null, "the sign-in kept in " + signIn);
            assertEquals(200, me(token).statusCode());
            assertEquals("launcher", json(me(token)).path("session").path("kind").asString());
        } finally {
            p.destroy();
            p.waitFor();
        }
    }
}
