package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.social.MapSession;
import fastrsc.web.map.StaffAuth;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Base64;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * View as and New login over HTTP (docs/staff-pages.md): a View as session's token comes in its start's answer alone and
 * is sent in {@link StaffAuth#HEADER}, which names the request's session whatever its cookie says, an empty one none,
 * and no answer to it sets or drops the cookie; the user's account security refused under it; a test login made, listed,
 * opened by View as alone and making a character.
 */
class ViewAsEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start() throws Exception {
        f = new WebFixture(dir, "site.rate_limit_writes = 1000", "site.rate_limit_reads = 1000", "site.launcher = true",
                "map.link_origin = wss://fastrsc.example", "site.public_url = https://fastrsc.example");
        f.operator.accounts().users().setPolicy(null, true, null, null);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
    }

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private String handle(String account) throws Exception {
        return f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = '" + account + "'").getFirst();
    }

    private static JsonNode json(HttpResponse<String> r, int status) {
        assertEquals(status, r.statusCode(), r.request().uri() + ": " + r.body());
        return WebFixture.MAPPER.readTree(r.body());
    }

    private static void noCookie(HttpResponse<String> r) {
        assertEquals(List.of(), r.headers().allValues("Set-Cookie"), r.request().uri() + ": a View as tab's answer leaves the cookie");
    }

    private JsonNode status(String... headers) throws Exception {
        HttpResponse<String> r = f.get("/api/auth/status", headers);
        JsonNode j = json(r, 200);
        if (List.of(headers).contains(StaffAuth.HEADER)) {
            noCookie(r);
        }
        return j;
    }

    private String viewAs(String cookie, String handle) throws Exception {
        HttpResponse<String> r = f.send("POST", "/api/staff/users/" + handle + "/view-as", "{}", "Cookie", cookie);
        JsonNode j = json(r, 200);
        noCookie(r);
        assertTrue(j.path("until").asLong() > System.currentTimeMillis() + 3_500_000, j.toString());
        HomeEndpointsTest.assertNoId(j, "view-as", java.util.Set.of());
        return j.path("token").asString();
    }

    @Test
    void aTabsHeaderIsItsSessionTheCookieStaysTheAdminsAndItsLogoutEndsItAlone() throws Exception {
        start();
        String admin = cookie("Heron");
        String wren = handle("Wren");
        String kestrel = handle("Kestrel");
        String asWren = viewAs(admin, wren);
        String asKestrel = viewAs(admin, kestrel);

        assertEquals("Heron", status("Cookie", admin).path("username").asString());
        assertTrue(status("Cookie", admin).path("viewAsUntil").isNull());
        JsonNode tab = status("Cookie", admin, StaffAuth.HEADER, asWren);
        assertEquals("Wren", tab.path("username").asString());
        assertFalse(tab.path("staff").asBoolean());
        assertTrue(tab.path("viewAsUntil").asLong() > System.currentTimeMillis(), tab.toString());
        JsonNode other = status("Cookie", admin, StaffAuth.HEADER, asKestrel);
        assertEquals("Kestrel", other.path("username").asString());
        assertTrue(other.path("staff").asBoolean(), "a Moderator's session, staff's");
        assertFalse(status(StaffAuth.HEADER, asWren).path("username").isNull(), "with no cookie at all");
        JsonNode ended = status("Cookie", admin, StaffAuth.HEADER, "");
        assertFalse(ended.path("authed").asBoolean(), "an ended tab is the public's, never the cookie's: " + ended);

        JsonNode me = json(f.get("/api/me", "Cookie", admin, StaffAuth.HEADER, asWren), 200);
        assertEquals("view_as", me.path("session").path("via").asString());
        assertEquals(1, me.path("user").path("accounts").size(), me.toString());
        assertEquals("Wren", me.path("user").path("accounts").get(0).path("name").asString());
        assertEquals(401, f.get("/api/me", "Cookie", admin, StaffAuth.HEADER, "").statusCode());
        assertEquals(403, f.get("/api/staff/players?user=" + wren, "Cookie", admin, StaffAuth.HEADER, asWren).statusCode(),
                "the player's rights in the tab");

        String key = MapSession.key(f.query("SELECT id FROM website_sessions WHERE viewed_by IS NOT NULL AND user_id = "
                + "(SELECT id FROM users WHERE handle = '" + wren + "')").getFirst());
        HttpResponse<String> mint = f.send("POST", "/api/map/token", "{\"realm\":\"radium\"}", "Cookie", admin, StaffAuth.HEADER, asWren);
        String token = json(mint, 200).path("token").asString();
        JsonNode claims = WebFixture.MAPPER.readTree(new String(Base64.getUrlDecoder().decode(token.split("\\.")[2]), StandardCharsets.UTF_8));
        assertEquals(key, claims.path("s").asString(), "the tab's map token is its session's");
        // As the login would play, a deliberate deviation (design §2, D-map-control).
        assertEquals("[\"Wren\"]", claims.path("ctl").toString(), "and plays as the login would");

        for (String[] r : List.of(new String[] {"/api/me/logout-everywhere", "{}"}, new String[] {"/api/me/sessions/x/revoke", "{}"},
                new String[] {"/api/me/launchers/x/revoke", "{}"}, new String[] {"/api/launcher/link", "{\"userCode\":\"BCDF-GHJK\"}"},
                new String[] {"/api/auth/oauth/invite", "{\"code\":\"x\"}"})) {
            HttpResponse<String> refused = f.send("POST", r[0], r[1], "Cookie", admin, StaffAuth.HEADER, asWren);
            assertEquals(403, refused.statusCode(), r[0] + ": " + refused.body());
            noCookie(refused);
        }
        HttpResponse<String> again = f.send("POST", "/api/staff/users/" + wren + "/view-as", "{}", "Cookie", admin, StaffAuth.HEADER, asKestrel);
        assertEquals(403, again.statusCode(), "never from a View as tab: " + again.body());

        HttpResponse<String> out = f.send("POST", "/api/auth/logout", "{}", "Cookie", admin, StaffAuth.HEADER, asWren);
        assertEquals(200, out.statusCode());
        noCookie(out);
        assertFalse(status("Cookie", admin, StaffAuth.HEADER, asWren).path("authed").asBoolean(), "End ends the tab's session");
        assertEquals("Kestrel", status("Cookie", admin, StaffAuth.HEADER, asKestrel).path("username").asString(), "and no other");
        assertEquals("Heron", status("Cookie", admin).path("username").asString(), "the admin's own sign-in holds");
        assertEquals(List.of("start", "start", "end"), f.query("SELECT detail->>'event' FROM staff_actions WHERE action = 'view_as'"
                + " AND issuer = 'Heron' ORDER BY id"));
    }

    @Test
    void belowAdminViewAsIsRefusedAndAnAdminNotAsAnotherAdmin() throws Exception {
        start();
        f.operator.accounts().create("Ibis", WebFixture.PASSWORD, "10.5.5.5");
        f.operator.accounts().setGroup("Ibis", "Admin", false);
        String wren = handle("Wren");
        for (String caller : List.of("Kestrel", "Wren")) {
            HttpResponse<String> r = f.send("POST", "/api/staff/users/" + wren + "/view-as", "{}", "Cookie", cookie(caller));
            assertEquals(403, r.statusCode(), caller + ": " + r.body());
            assertFalse(r.body().contains("token"), r.body());
        }
        HttpResponse<String> admin = f.send("POST", "/api/staff/users/" + handle("Ibis") + "/view-as", "{}", "Cookie", cookie("Heron"));
        assertEquals(403, admin.statusCode(), admin.body());
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM website_sessions WHERE viewed_by IS NOT NULL"));
    }

    @Test
    void aTestLoginIsMadeListedOpenedByViewAsAloneAndMakesACharacter() throws Exception {
        start();
        String admin = cookie("Heron");
        assertEquals(403, f.send("POST", "/api/staff/users", "{\"name\":\"Tester\"}", "Cookie", cookie("Kestrel")).statusCode());
        assertEquals(400, f.send("POST", "/api/staff/users", "{\"name\":\"\"}", "Cookie", admin).statusCode());
        JsonNode made = json(f.send("POST", "/api/staff/users", "{\"name\":\"Tester\"}", "Cookie", admin), 201);
        String tester = made.path("user").asString();
        assertTrue(tester.matches("[0-9a-z]{8}"), made.toString());

        JsonNode logins = json(f.get("/api/staff/logins", "Cookie", admin), 200);
        JsonNode row = null;
        for (JsonNode l : logins.path("logins")) {
            if (l.path("user").asString().equals(tester)) {
                row = l;
            }
        }
        assertTrue(row != null && row.path("test").asBoolean() && row.path("provider").asString().isEmpty(), logins.toString());
        HomeEndpointsTest.assertNoId(logins, "logins", java.util.Set.of());
        assertTrue(json(f.get("/api/staff/players?user=" + tester, "Cookie", admin), 200).path("test").asBoolean());
        assertFalse(json(f.get("/api/staff/players?user=" + handle("Wren"), "Cookie", admin), 200).path("test").asBoolean());

        HttpResponse<String> link = f.send("POST", "/api/staff/users/" + tester + "/logins",
                "{\"provider\":\"discord\",\"subject\":\"9001\"}", "Cookie", admin);
        assertTrue(link.statusCode() == 403, "no sign-in method is ever linked: " + link.body());

        String tab = viewAs(admin, tester);
        assertEquals("Tester", status("Cookie", admin, StaffAuth.HEADER, tab).path("username").asString());
        HttpResponse<String> character = f.send("POST", "/api/accounts", "{\"name\":\"Test Char\"}", "Cookie", admin, StaffAuth.HEADER, tab);
        assertEquals(201, character.statusCode(), character.body());
        noCookie(character);
        assertEquals("[\"Test Char\"]", status("Cookie", admin, StaffAuth.HEADER, tab).path("characters").toString());

        HttpResponse<String> owns = f.send("DELETE", "/api/staff/users/" + tester, "{}", "Cookie", admin);
        assertEquals(400, owns.statusCode(), "not while it owns a character: " + owns.body());
        assertEquals(403, f.send("DELETE", "/api/staff/users/" + handle("Wren"), "{}", "Cookie", admin).statusCode(),
                "an ordinary user is not deleted here");
        String spare = json(f.send("POST", "/api/staff/users", "{\"name\":\"Spare\"}", "Cookie", admin), 201).path("user").asString();
        assertEquals(403, f.send("DELETE", "/api/staff/users/" + spare, "{}", "Cookie", cookie("Kestrel")).statusCode());
        assertEquals(200, f.send("DELETE", "/api/staff/users/" + spare, "{}", "Cookie", admin).statusCode());
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM users WHERE handle = '" + spare + "'"));
    }
}
