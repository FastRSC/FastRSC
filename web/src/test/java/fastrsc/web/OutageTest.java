package fastrsc.web;

import static fastrsc.web.WebFixture.cookie;
import static fastrsc.web.WebFixture.token;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The website while its database cannot be reached: the map is served; a session it answered for before stays served,
 * since nothing can revoke one meanwhile; a cookie it never answered for is shown the public's map, told its login
 * cannot be checked; a staff route answers 503 database_unavailable; and once the database answers, all is as before.
 */
class OutageTest {

    private static final String STRANGER = "C".repeat(43);

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private static void unavailable(HttpResponse<String> r) throws Exception {
        assertEquals(503, r.statusCode(), r.body());
        JsonNode b = WebFixture.MAPPER.readTree(r.body());
        assertEquals("database_unavailable", b.path("error").asString(), r.body());
        assertEquals("database unavailable", b.path("message").asString());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
    }

    @Test
    void aSessionAnsweredForBeforeTheOutageStaysServedAndAStrangerIsToldItIsUnchecked() throws Exception {
        f = new WebFixture(dir);
        f.start(Probe.class);
        String token = token(f.login("Kestrel"));
        assertTrue(f.pageSession(cookie(token)).path("staff").asBoolean());
        HttpResponse<String> probe = f.get("/api/staff/probe", "Cookie", cookie(token));
        assertEquals(200, probe.statusCode(), probe.body());

        f.link.cut();
        HttpResponse<String> page = f.get("/map");
        assertEquals(200, page.statusCode(), "the map needs no database");
        JsonNode held = f.pageSession(cookie(token));
        assertTrue(held.path("staff").asBoolean(), "answered for before the outage: still staff: " + held);
        assertFalse(held.path("unchecked").asBoolean());
        assertTrue(f.status(token).path("staff").asBoolean(), "and so its status says");

        JsonNode stranger = f.pageSession(cookie(STRANGER));
        assertFalse(stranger.path("authed").asBoolean(), "a cookie never answered for: the public's map: " + stranger);
        assertTrue(stranger.path("unchecked").asBoolean(), "with the notice, not as logged out: " + stranger);
        assertEquals(503, f.get("/api/auth/status", "Cookie", cookie(STRANGER)).statusCode());
        JsonNode none = f.pageSession(null);
        assertFalse(none.path("unchecked").asBoolean(), "no cookie: the public's map as ever");

        unavailable(f.get("/api/staff/probe", "Cookie", cookie(token)));
        unavailable(f.get("/api/staff/probe", "Cookie", cookie(STRANGER)));
        unavailable(f.get("/api/staff/probe"));
        assertEquals("/?login=unavailable", f.login("Wren").headers().firstValue("Location").orElse(""),
                "a sign-in waits for the database");

        f.link.mend();
        WebFixture.eventually(() -> {
            try {
                return f.get("/api/staff/probe", "Cookie", cookie(token)).statusCode() == 200;
            } catch (Exception e) {
                return false;
            }
        }, 20_000, "the database back, the staff routes are served");
        assertEquals(401, f.get("/api/staff/probe", "Cookie", cookie(STRANGER)).statusCode(), "no session: 401");
        assertEquals("/?login=ok", f.login("Wren").headers().firstValue("Location").orElse(""));
    }

    @Test
    void startedWithTheDatabaseDownItServesTheMapAndOpensOnceItAnswers() throws Exception {
        f = new WebFixture(dir);
        String token = token(loginOnce());
        f.link.cut();
        f.start(Probe.class);
        assertEquals(200, f.get("/map").statusCode(), "the map is served from the start");
        JsonNode unknown = f.pageSession(cookie(token));
        assertFalse(unknown.path("authed").asBoolean(), "a session this JVM never answered for: the public's map");
        assertTrue(unknown.path("unchecked").asBoolean(), "with the notice: " + unknown);
        unavailable(f.get("/api/staff/probe", "Cookie", cookie(token)));

        f.link.mend();
        WebFixture.eventually(() -> {
            try {
                return f.get("/api/staff/probe", "Cookie", cookie(token)).statusCode() == 200;
            } catch (Exception e) {
                return false;
            }
        }, 20_000, "opened once the database answers");
        JsonNode back = f.pageSession(cookie(token));
        assertTrue(back.path("staff").asBoolean(), "the session served again: " + back);
        assertFalse(back.path("unchecked").asBoolean());
    }

    /** A staff login on a website started and stopped for it: a session in the database, not in the next one's. */
    private HttpResponse<String> loginOnce() throws Exception {
        f.start();
        HttpResponse<String> in = f.login("Kestrel");
        f.stop();
        return in;
    }
}
