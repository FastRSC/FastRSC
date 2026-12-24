package fastrsc.web;

import static fastrsc.web.WebFixture.cookie;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * Operator sessions (docs/2026-11-27-users-and-accounts.md, Operator sessions): minted by the website's admin API while
 * {@code site.operator_sessions} is on, signed in on {@code /api/me} as their user, listed on the user's Sessions card as
 * the operator's under their label, and ended by the user's revoke, the admin API, their hours, and the setting turned off.
 */
class OperatorSessionsTest {

    private static final String SECRET = "s".repeat(40);

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start(boolean on) throws Exception {
        Files.writeString(dir.resolve("admin-secret"), SECRET + "\n");
        f = new WebFixture(dir, "admin.bind = 127.0.0.1", "admin.port = 0", "admin.secret_file = admin-secret",
                "site.operator_sessions = " + on);
        f.start();
    }

    /** The website restarted with {@code site.operator_sessions} set to {@code on}. */
    private void restart(boolean on) throws Exception {
        f.stop();
        String settings = Files.readString(f.webProperties).replaceAll("site\\.operator_sessions = \\w+", "site.operator_sessions = " + on);
        Files.writeString(f.webProperties, settings);
        f.start();
    }

    private HttpResponse<String> admin(String method, String path, String json) throws Exception {
        int port = Objects.requireNonNull(Objects.requireNonNull(f.web).http()).address().getPort();
        return f.http.send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + path))
                .method(method, json == null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofString(json))
                .header("Authorization", "Bearer " + SECRET)
                .header("Content-Type", "application/json")
                .build(), HttpResponse.BodyHandlers.ofString());
    }

    private static String user(String ref) {
        return "/v1/users/" + URLEncoder.encode(ref, StandardCharsets.UTF_8).replace("+", "%20");
    }

    private static JsonNode json(HttpResponse<String> r) {
        return WebFixture.MAPPER.readTree(r.body());
    }

    /** A minted session's {@code {session, token}}. */
    private JsonNode mint(String ref, String label, int hours) throws Exception {
        HttpResponse<String> r = admin("POST", user(ref) + "/sessions", "{\"label\": \"" + label + "\", \"hours\": " + hours + "}");
        assertEquals(201, r.statusCode(), r.body());
        return json(r);
    }

    private int me(String token) throws Exception {
        return f.get("/api/me", "Cookie", cookie(token)).statusCode();
    }

    private JsonNode sessions(String token) throws Exception {
        HttpResponse<String> r = f.get("/api/me/sessions", "Cookie", cookie(token));
        assertEquals(200, r.statusCode(), r.body());
        return json(r).path("sessions");
    }

    @Test
    void a_test_login_made_by_the_admin_api_signs_in_with_an_operator_session() throws Exception {
        start(true);
        HttpResponse<String> made = admin("POST", "/v1/users", "{\"label\": \"Claude test\"}");
        assertEquals(201, made.statusCode(), made.body());
        assertTrue(json(made).path("test").asBoolean(), "a test login: " + made.body());
        for (String name : List.of("ClaudeTest1", "ClaudeTest2")) {
            HttpResponse<String> a = admin("POST", user("label:Claude test") + "/accounts", "{\"name\": \"" + name + "\"}");
            assertEquals(201, a.statusCode(), "the signup policy's linked login is the website's rule, not the operator's: " + a.body());
        }
        assertEquals(List.of("ClaudeTest1", "ClaudeTest2"), json(admin("GET", user("label:Claude test"), null)).path("accounts")
                .valueStream().map(JsonNode::asString).toList());

        JsonNode minted = mint("label:Claude test", "site-test", 24);
        String token = minted.path("token").asString();
        assertEquals(43, token.length());
        HttpResponse<String> me = f.get("/api/me", "Cookie", cookie(token));
        assertEquals(200, me.statusCode(), me.body());
        assertEquals("operator", json(me).path("session").path("via").asString());
        assertEquals(2, json(me).path("user").path("accounts").size(), me.body());

        JsonNode listed = sessions(token);
        assertEquals(1, listed.size(), listed.toString());
        assertEquals("operator", listed.get(0).path("via").asString(), "listed with its kind");
        assertEquals("site-test", listed.get(0).path("label").asString());
        assertEquals(1, f.query("SELECT 1 FROM staff_actions WHERE action = 'operator_session' AND issuer = 'operator'"
                + " AND detail->>'label' = 'site-test' AND detail::text NOT LIKE '%" + token + "%'").size(), "its staff row, without the token");
        assertEquals(1, f.query("SELECT 1 FROM website_sessions WHERE operator_until_ms - created_ms = 24 * 3600000").size(), "24 h");
    }

    @Test
    void the_admin_api_refuses_while_the_setting_is_off() throws Exception {
        start(false);
        HttpResponse<String> r = admin("POST", user("account:Wren") + "/sessions", "{\"label\": \"check\", \"hours\": 1}");
        assertEquals(403, r.statusCode(), r.body());
        assertEquals("forbidden", json(r).path("error").asString());
        assertTrue(f.query("SELECT 1 FROM website_sessions").isEmpty(), "nothing minted");
    }

    @Test
    void hours_and_label_are_in_range() throws Exception {
        start(true);
        for (String body : List.of("{\"label\": \"check\", \"hours\": 0}", "{\"label\": \"check\", \"hours\": 721}",
                "{\"label\": \"\", \"hours\": 1}", "{\"label\": \"" + "x".repeat(41) + "\", \"hours\": 1}")) {
            HttpResponse<String> r = admin("POST", user("account:Wren") + "/sessions", body);
            assertEquals(422, r.statusCode(), body + ": " + r.body());
        }
        assertEquals(400, admin("POST", user("account:Wren") + "/sessions", "{\"label\": \"check\"}").statusCode(), "hours is required");
        assertEquals(404, admin("POST", user("account:Nobody") + "/sessions", "{\"label\": \"check\", \"hours\": 1}").statusCode());
        mint("account:Wren", "a month", 720);
    }

    @Test
    void a_session_ends_when_the_setting_turns_off() throws Exception {
        start(true);
        String token = mint("account:Wren", "check", 2).path("token").asString();
        assertEquals(200, me(token));
        restart(false);
        assertEquals(401, me(token), "dead at its next use");
        assertTrue(f.query("SELECT 1 FROM website_sessions").isEmpty(), "and its row gone");
        restart(true);
        assertEquals(401, me(token), "and not back when the setting is");
    }

    @Test
    void its_user_revokes_it_on_their_sessions_card() throws Exception {
        start(true);
        JsonNode minted = mint("account:Wren", "check", 2);
        String token = minted.path("token").asString();
        String own = WebFixture.token(f.login("Wren"));
        JsonNode listed = sessions(own);
        assertEquals(2, listed.size(), listed.toString());
        assertTrue(listed.valueStream().anyMatch(s -> s.path("via").asString().equals("operator")
                && s.path("id").asString().equals(minted.path("session").asString())), listed.toString());
        HttpResponse<String> revoked = f.send("POST", "/api/me/sessions/" + minted.path("session").asString() + "/revoke", "{}",
                "Cookie", cookie(own));
        assertEquals(200, revoked.statusCode(), revoked.body());
        assertEquals(401, me(token));
        assertEquals(200, me(own), "their own holds");
    }

    @Test
    void the_admin_api_ends_it() throws Exception {
        start(true);
        JsonNode minted = mint("account:Wren", "check", 2);
        String own = WebFixture.token(f.login("Wren"));
        String ownId = sessions(own).valueStream().filter(s -> !s.path("via").asString().equals("operator")).findFirst().orElseThrow()
                .path("id").asString();
        assertEquals(404, admin("DELETE", user("account:Wren") + "/sessions/" + ownId, null).statusCode(), "the operator's alone");
        assertEquals(404, admin("DELETE", user("account:Kestrel") + "/sessions/" + minted.path("session").asString(), null).statusCode(),
                "the user's alone");
        assertEquals(204, admin("DELETE", user("account:Wren") + "/sessions/" + minted.path("session").asString(), null).statusCode());
        assertEquals(401, me(minted.path("token").asString()));
        assertEquals(200, me(own));
    }

    @Test
    void it_ends_at_its_hours() throws Exception {
        start(true);
        String token = mint("account:Wren", "check", 1).path("token").asString();
        assertEquals(200, me(token));
        f.query("UPDATE website_sessions SET operator_until_ms = created_ms + 1 RETURNING id");
        assertEquals(401, me(token), "its time up, it ends however it is used");
        assertFalse(f.query("SELECT 1 FROM staff_actions WHERE action = 'map_session' AND detail->>'reason' = 'expired'").isEmpty());
    }
}
