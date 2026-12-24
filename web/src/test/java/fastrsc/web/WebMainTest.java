package fastrsc.web;

import static fastrsc.web.WebFixture.cookie;
import static fastrsc.web.WebFixture.setCookie;
import static fastrsc.web.WebFixture.token;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The website's JVM over a real database: it boots and serves the map's page and its own pages, logs staff in through the admin module in
 * its own process with each session's start and end in {@code staff_actions}, ends a banned account's session at its
 * next resolve, and serves the admin API's HTTP surface on loopback only when asked.
 */
class WebMainTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    @Test
    void itBootsAndServesTheMapsPageAndRealms() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> page = f.get("/map");
        assertEquals(200, page.statusCode());
        assertTrue(page.body().contains("<html") || page.body().contains("<!doctype"), page.body());
        assertEquals("no-store", page.headers().firstValue("Cache-Control").orElse(""));
        Matcher script = Pattern.compile("src=\"(/map/assets/[^\"]+\\.js)\"").matcher(page.body());
        assertTrue(script.find(), page.body());
        HttpResponse<String> js = f.get(script.group(1));
        assertEquals(200, js.statusCode(), script.group(1));
        assertEquals("public, max-age=31536000, immutable", js.headers().firstValue("Cache-Control").orElse(""));
        JsonNode realms = WebFixture.MAPPER.readTree(f.get("/api/realms").body());
        assertEquals("radium", realms.get(0).path("key").asString(), realms.toString());
        assertNull(Objects.requireNonNull(f.web).http(), "no admin API unless asked for");
    }

    @Test
    void theRootIsTheHomePageAndAnOldMapLinkGoesToTheMap() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        for (String path : List.of("/", "/?login=ok", "/worlds/radium", "/play/1", "/characters", "/characters/radium/Big%20Wren",
                "/account", "/login", "/index.html")) {
            HttpResponse<String> page = f.get(path, "Cookie", cookie);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<title>FastRSC</title>"), path + ": " + page.body());
            assertEquals("no-store", page.headers().firstValue("Cache-Control").orElse(""), path);
        }
        Matcher script = Pattern.compile("src=\"(/assets/[^\"]+\\.js)\"").matcher(f.get("/").body());
        assertTrue(script.find());
        HttpResponse<String> js = f.get(script.group(1));
        assertEquals(200, js.statusCode(), script.group(1));
        assertEquals("public, max-age=31536000, immutable", js.headers().firstValue("Cache-Control").orElse(""));
        assertEquals(404, f.get("/assets/missing.js").statusCode(), "a missing asset is never the page");
        for (String path : List.of("/nowhere", "/play/x", "/characters/x/y/z", "/play/web")) {
            assertEquals(404, f.get(path).statusCode(), path + " is no route of the page's");
        }
        HttpResponse<String> link = f.get("/?world=1001&x=122.0&z=648.0&thing=npc:1361");
        assertEquals(302, link.statusCode());
        assertEquals("/map?world=1001&x=122.0&z=648.0&thing=npc:1361", location(link), "an old link to the map");
        assertEquals("no-store", link.headers().firstValue("Cache-Control").orElse(""));
    }

    @Test
    void theIconsAndTheManifestAreServedAtTheRootAndBothPagesLinkThem() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> manifest = f.get("/manifest.webmanifest");
        assertEquals(200, manifest.statusCode());
        assertEquals("application/manifest+json", manifest.headers().firstValue("Content-Type").orElse("").split(";")[0]);
        JsonNode m = WebFixture.MAPPER.readTree(manifest.body());
        assertEquals("FastRSC", m.path("name").asString());
        assertEquals("/worlds", m.path("start_url").asString());
        assertEquals("standalone", m.path("display").asString());
        List<String> icons = new java.util.ArrayList<>(List.of("/favicon.ico", "/icons/apple-touch-icon.png"));
        m.path("icons").forEach(i -> icons.add(i.path("src").asString()));
        assertEquals(5, icons.size(), m.toString());
        for (String path : icons) {
            HttpResponse<String> icon = f.get(path);
            assertEquals(200, icon.statusCode(), path);
            assertTrue(icon.headers().firstValue("Content-Type").orElse("").startsWith("image/"), path);
            assertEquals("no-cache", icon.headers().firstValue("Cache-Control").orElse(""), path);
        }
        assertEquals(404, f.get("/icons/missing.png").statusCode(), "a missing icon is never a page");
        for (String page : List.of("/", "/map")) {
            String body = f.get(page).body();
            for (String tag : List.of("<link rel=\"icon\" href=\"/favicon.ico\"", "<link rel=\"apple-touch-icon\" href=\"/icons/apple-touch-icon.png\"",
                    "<link rel=\"manifest\" href=\"/manifest.webmanifest\"")) {
                assertTrue(body.contains(tag), page + " links " + tag + ": " + body);
            }
        }
    }

    @Test
    void theBrowserClientsPageIsTheHomePagesWhileThereIsAClient() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        f = new WebFixture(dir, "map.play_client = client", "map.link_origin = wss://game.example.org");
        f.start();
        f.linked(1, "radium", "radium-1");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        for (String path : List.of("/play/web?world=1", "/play/web/", "/play/web")) {
            HttpResponse<String> page = f.get(path, "Cookie", cookie);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<title>FastRSC</title>"), path + ": " + page.body());
            assertTrue(page.body().contains("<script id=\"boot\""), path + ": sent with its boot facts");
            assertEquals("no-store", page.headers().firstValue("Cache-Control").orElse(""), path);
        }
        HttpResponse<String> frame = f.get("/play/web/frame?world=1", "Cookie", cookie);
        assertEquals(200, frame.statusCode());
        assertTrue(frame.body().contains("/play/web/client/teavm/classes.js"), frame.body());
        assertEquals(302, f.get("/play?world=1").statusCode());
    }

    @Test
    void theWorldsAreListedAsThePublicMapCountsThem() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> r = f.get("/api/worlds");
        assertEquals(200, r.statusCode(), r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        assertEquals("public, max-age=1", r.headers().firstValue("CDN-Cache-Control").orElse(""), "a shared cache's second");
        JsonNode w = WebFixture.MAPPER.readTree(r.body()).get(0);
        assertEquals(1, w.path("world").asInt(), r.body());
        assertEquals("radium", w.path("realm").asString());
        assertFalse(w.path("live").asBoolean(), "a feed never up is no live world");
        assertTrue(w.path("players").isNull(), "and has no count");
        assertFalse(w.path("full").asBoolean(), "nor is full");
        assertTrue(w.path("tick").isNull());
        assertFalse(w.path("browser").asBoolean());
        assertTrue(w.has("pending"), "whether its feed is still to be heard from: " + r.body());
        HttpResponse<String> shot = f.get("/api/realms/players");
        assertEquals("no-store", shot.headers().firstValue("Cache-Control").orElse(""),
                "kept by no browser, whose cache would hold each poll on the one before");
        assertEquals("public, max-age=1", shot.headers().firstValue("CDN-Cache-Control").orElse(""),
                "kept a second by a shared cache, the cards' poll");
        JsonNode at = WebFixture.MAPPER.readTree(shot.body()).path("radium");
        assertTrue(at.path("count").isNull(), "no live world, no count: " + at);
        assertTrue(at.path("world").isNull(), "nor a busiest world");
    }

    /**
     * The launcher's worlds are those of the world list, their links at {@code map.link_origin}, which it needs; the file
     * of the worlds' addresses it took before refuses to start, naming what took its place.
     */
    @Test
    void theLinkOriginIsRequiredAndTheLaunchersAddressesFileIsGone() throws Exception {
        f = new WebFixture(dir);
        Path props = f.webProperties;
        String base = Files.readString(props).replace("map.link_origin = ws://127.0.0.1:9\n", "");
        Files.writeString(props, base + "site.launcher = true\n");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> WebSettings.load(props)).getMessage()
                .contains("link_origin is required"), "the map reads every world over its JVM's link");
        Files.writeString(props, base + "site.launcher = true\nmap.link_origin = wss://fastrsc.example\n");
        assertTrue(WebSettings.load(props).site().launcher().enabled());
        Files.writeString(props, base + "site.launcher = true\nmap.link_origin = wss://fastrsc.example\n"
                + "site.launcher_addresses = launcher.txt\n");
        String gone = assertThrows(IllegalArgumentException.class, () -> WebSettings.load(props)).getMessage();
        assertTrue(gone.startsWith("site.launcher_addresses is gone") && gone.contains("map.link_origin"), gone);
    }

    @Test
    void aRealmsWorldsAreFullAtItsConfsMaxPlayersAndTheWorldListsSlotsAtMost() throws Exception {
        f = new WebFixture(dir);
        assertEquals(2000, WebSettings.load(f.webProperties).capacity().fullAt("radium"), "upstream's default");
        Files.writeString(f.webProperties, "world.1.overrides = max_players=3\n", java.nio.file.StandardOpenOption.APPEND);
        assertEquals(3, WebSettings.load(f.webProperties).capacity().fullAt("radium"));
        Files.writeString(f.webProperties, "world.1.overrides = max_players=5000\n", java.nio.file.StandardOpenOption.APPEND);
        assertEquals(2000, WebSettings.load(f.webProperties).capacity().fullAt("radium"), "the slots");
    }

    /** A redirect's target, its path and query, however absolute Spring makes it. */
    private static String location(HttpResponse<?> r) {
        String l = r.headers().firstValue("Location").orElse("(none)");
        return l.replaceFirst("^https?://[^/]+", "");
    }

    @Test
    void theBotLabIsServedToAnyoneWithItsBootBlockAndKeptOutOfSearchEngines() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (String path : List.of("/lab/bots", "/lab/bots/")) {
            HttpResponse<String> page = f.get(path);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<title>FastRSC lab</title>"), path + ": " + page.body());
            assertTrue(page.body().contains("<meta name=\"robots\" content=\"noindex\" />"), page.body());
            assertEquals("no-store", page.headers().firstValue("Cache-Control").orElse(""), path);
            assertTrue(page.body().contains("<script id=\"boot\" type=\"application/json\">"), path + ": its boot block");
        }
        String body = f.get("/lab/bots").body();
        Matcher script = Pattern.compile("src=\"(/lab/bots/assets/[^\"]+\\.js)\"").matcher(body);
        assertTrue(script.find(), body);
        HttpResponse<String> js = f.get(script.group(1));
        assertEquals(200, js.statusCode(), script.group(1));
        assertEquals("public, max-age=31536000, immutable", js.headers().firstValue("Cache-Control").orElse(""));
    }

    /**
     * Each page's boot block names the login it is served as, in the status's shape, and the build it is, the one every
     * answer under {@code /api/} names.
     */
    @Test
    void aPagesBootBlockNamesTheLoginAndTheBuildItIsServedAs() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String build = f.get("/api/realms").headers().firstValue(fastrsc.web.map.PageBuild.HEADER).orElse("");
        assertTrue(build.matches("[0-9a-f]{16} \\d+"), "the jar's pages have a build: " + build);
        String wren = cookie(token(f.login("Wren")));
        String kestrel = cookie(token(f.login("Kestrel")));
        for (String path : List.of("/", "/map")) {
            JsonNode anonymous = f.boot(path, null);
            assertEquals(build, anonymous.path("build").asString(), path);
            assertFalse(anonymous.path("session").path("authed").asBoolean(), path + ": " + anonymous.path("session"));
            assertFalse(anonymous.path("session").path("unchecked").asBoolean(), path);

            JsonNode owner = f.boot(path, wren);
            assertEquals(build, owner.path("build").asString(), path);
            assertEquals("Wren", owner.path("session").path("username").asString(), path + ": " + owner.path("session"));
            assertFalse(owner.path("session").path("staff").asBoolean(), path);
            assertEquals("[\"Wren\"]", owner.path("session").path("characters").toString(), path);

            JsonNode staff = f.boot(path, kestrel);
            assertEquals("Kestrel", staff.path("session").path("username").asString(), path + ": " + staff.path("session"));
            assertTrue(staff.path("session").path("staff").asBoolean(), path);
            assertTrue(staff.path("me").path("session").path("staff").asBoolean(), path + ": and its user's facts");
        }
        JsonNode staffPage = f.boot("/staff/characters", kestrel);
        assertEquals(build, staffPage.path("build").asString());
        assertTrue(staffPage.path("session").path("staff").asBoolean(), staffPage.path("session").toString());
    }

    @Test
    void itServesItsPagesAtTheirPathsAndEachRouteBelowThem() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        for (String path : List.of("/staff", "/staff/p/Kestrel", "/staff/u/k3v9q2xa", "/staff/characters", "/staff/logins", "/staff/audit", "/map",
                "/map/x")) {
            HttpResponse<String> page = f.get(path, "Cookie", cookie);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<div id=\"root\">"), path + ": " + page.body());
            assertEquals("no-store", page.headers().firstValue("Cache-Control").orElse(""), path);
        }
        String staff = f.get("/staff", "Cookie", cookie).body();
        assertTrue(staff.contains("<title>FastRSC</title>"), "the staff pages are the site's: " + staff);
        assertTrue(staff.contains("<script id=\"boot\""), "sent with the site's boot facts: " + staff);
        assertTrue(f.get("/map").body().contains("<title>world map</title>"));
        Matcher script = Pattern.compile("src=\"(/assets/[^\"]+\\.js)\"")
                .matcher(staff);
        assertTrue(script.find(), staff);
        HttpResponse<String> js = f.get(script.group(1));
        assertEquals(200, js.statusCode(), script.group(1));
        assertEquals("public, max-age=31536000, immutable", js.headers().firstValue("Cache-Control").orElse(""));
        assertEquals(404, f.get("/assets/missing.js").statusCode(), "a missing asset is never the page");
        assertEquals(404, f.get("/staff/assets/x.js").statusCode(), "the staff pages have no files of their own");
    }

    @Test
    void aStaffLoginResolvesAndLogsOutWithItsRows() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> in = f.login("Kestrel");
        assertEquals(302, in.statusCode(), in.body());
        String token = token(in);
        assertTrue(setCookie(in).contains("HttpOnly"), setCookie(in));
        JsonNode s = f.status(token);
        assertTrue(s.path("staff").asBoolean(), s.toString());
        assertEquals("Kestrel", s.path("username").asString());
        assertTrue(f.pageSession(cookie(token)).path("staff").asBoolean(), "its page is served as staff's");

        HttpResponse<String> out = f.send("POST", "/api/auth/logout", "{}", "Cookie", cookie(token));
        assertEquals(200, out.statusCode());
        assertFalse(f.status(token).path("authed").asBoolean(), "logged out");
        List<String> rows = f.query("SELECT detail->>'event', coalesce(detail->>'reason', '') FROM staff_actions"
                + " WHERE action = 'map_session' ORDER BY id");
        assertEquals(List.of("login ", "end logout"), rows);
        assertEquals(List.of(), f.query("SELECT id FROM website_sessions"), "the session's row is gone");
    }

    @Test
    void aPlayersLoginOwnsItsCharacters() throws Exception {
        f = new WebFixture(dir);
        f.start();
        JsonNode s = f.status(token(f.login("Wren")));
        assertTrue(s.path("authed").asBoolean(), s.toString());
        assertFalse(s.path("staff").asBoolean());
        assertEquals("[\"Wren\"]", s.path("characters").toString());
    }

    @Test
    void aBannedAccountLogsInToTheWebsiteAsAPlayerAndTheGameStillRefusesIt() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String before = token(f.login("Kestrel"));
        assertTrue(f.status(before).path("staff").asBoolean());
        f.operator.accounts().ban("Kestrel", 60, "test");
        JsonNode after = f.status(before);
        assertTrue(after.path("authed").asBoolean(), "a ban leaves the website's session: " + after);
        assertFalse(after.path("staff").asBoolean(), "and takes its staff view");
        assertEquals("[\"Kestrel\"]", after.path("characters").toString(), "its own characters stay its");
        JsonNode page = f.pageSession(cookie(before));
        assertTrue(page.path("authed").asBoolean() && !page.path("staff").asBoolean(), "its page is served as its own: " + page);

        JsonNode fresh = f.status(token(f.login("Kestrel")));
        assertTrue(fresh.path("authed").asBoolean(), "a banned account logs in: " + fresh);
        assertFalse(fresh.path("staff").asBoolean(), "as a player");
        assertEquals(10, f.operator.accounts().staffActor(before, "10.0.0.1", fastrsc.backbone.admin.Accounts.MapPolicy.of(true))
                .group(), "its staff reads are a player's: none");
        assertEquals(List.of(), f.query("SELECT detail->>'reason' FROM staff_actions"
                + " WHERE action = 'map_session' AND detail->>'event' = 'end'"), "no session ended");

        fastrsc.backbone.WorldNode node = f.operator.deployment().register(1, "Authentic 1", "radium", false);
        try (fastrsc.backbone.store.PgCharacterStore store =
                new fastrsc.backbone.store.PgCharacterStore(node, null, 1)) {
            assertTrue(store.loginData("Kestrel").join().orElseThrow().banned() != 0,
                    "the game's login reads the ban, and refuses it (Logins)");
        } finally {
            node.close();
        }
    }

    @Test
    void aSessionOutlivesARestartOfTheWebsite() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String token = token(f.login("Kestrel"));
        f.stop();
        f.start();
        assertTrue(f.status(token).path("staff").asBoolean(), "the session is the database's");
    }

    @Test
    void aLoginEndsTheBrowsersSessionBeforeAndATokenAnywhereButTheCookieIsNone() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> first = f.login("Kestrel");
        String before = token(first);
        String c = setCookie(first);
        assertTrue(c.contains("HttpOnly") && c.contains("SameSite=Lax") && c.contains("Path=/"), c);
        assertTrue(c.contains("Max-Age=2592000") || c.contains("Max-Age=259199"), "thirty days: " + c);
        HttpResponse<String> again = f.login("Wren", "Cookie", cookie(before));
        String after = token(again);
        assertFalse(f.status(before).path("authed").asBoolean(), "the session before is ended");
        assertEquals("Wren", f.status(after).path("username").asString());
        assertFalse(WebFixture.MAPPER.readTree(f.get("/api/auth/status?token=" + after).body()).path("authed").asBoolean());
        assertFalse(WebFixture.MAPPER.readTree(f.get("/api/auth/status", "Authorization", "Bearer " + after).body())
                .path("authed").asBoolean(), "a token in any header but the cookie is no session");
    }

    @Test
    void everySpellingOfAStaffRoutePassesTheGuard() throws Exception {
        f = new WebFixture(dir);
        f.start(Probe.class);
        for (String path : List.of("/api/staff/probe", "/api/st%61ff/probe", "/api/staff;x=1/probe", "/api//staff/probe")) {
            HttpResponse<String> r = f.get(path);
            assertTrue(r.statusCode() == 401 || r.statusCode() == 400 || r.statusCode() == 404,
                    path + " without a session: " + r.statusCode() + " " + r.body());
            assertFalse(r.body().contains("Kestrel"), path + " served the route: " + r.body());
        }
        String token = token(f.login("Kestrel"));
        HttpResponse<String> in = f.get("/api/st%61ff/probe", "Cookie", cookie(token));
        assertTrue(in.statusCode() != 200 || in.body().contains("Kestrel"), in.body());
        assertEquals(200, f.get("/api/staff/probe", "Cookie", cookie(token)).statusCode());
    }

    @Test
    void anyAccountLogsInAndAMapsCookieStaysLoggedInUnderTheWebsitesName() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Kite", WebFixture.PASSWORD, "0.0.0.0");
        f.operator.accounts().setGroup("Kite", "8", false);
        f.start();
        JsonNode pmod = f.status(token(f.login("Kite")));
        assertTrue(pmod.path("authed").asBoolean(), "a Player Moderator logs in: " + pmod);
        assertTrue(pmod.path("staff").asBoolean(), "with the staff capabilities of the group: " + pmod);
        assertTrue(f.status(token(f.login("Wren"))).path("authed").asBoolean(), "and so does a player");

        String token = token(f.login("Kestrel"));
        HttpResponse<String> old = f.get("/api/auth/status", "Cookie", WebFixture.FORMER_COOKIE + "=" + token);
        assertTrue(WebFixture.MAPPER.readTree(old.body()).path("staff").asBoolean(), "the map's cookie: " + old.body());
        List<String> set = old.headers().allValues("Set-Cookie");
        assertTrue(set.get(0).startsWith(WebFixture.COOKIE + "=" + token + ";"), "moved to the website's: " + set);
        assertTrue(set.stream().anyMatch(c -> c.startsWith(WebFixture.FORMER_COOKIE + "=;")), "the map's dropped: " + set);
        assertTrue(f.pageSession(WebFixture.FORMER_COOKIE + "=" + token).path("staff").asBoolean(), "and so is its page");
    }

    @Test
    void theAdminApiServesOnLoopbackOnlyWhenAsked() throws Exception {
        Files.writeString(dir.resolve("admin-secret"), "s".repeat(40) + "\n");
        f = new WebFixture(dir, "admin.bind = 127.0.0.1", "admin.port = 0", "admin.secret_file = admin-secret");
        f.start();
        var api = Objects.requireNonNull(f.web).http();
        assertNotNull(api, "asked for: served");
        HttpResponse<String> health = f.http.send(
                HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + api.address().getPort() + "/v1/accounts/Kestrel"))
                        .header("Authorization", "Bearer " + "s".repeat(40))
                        .build(),
                HttpResponse.BodyHandlers.ofString());
        assertEquals(200, health.statusCode(), health.body());
        assertTrue(health.body().contains("Kestrel"), health.body());
        f.stop();

        String settings = Files.readString(f.webProperties).replace("admin.bind = 127.0.0.1", "admin.bind = 0.0.0.0");
        Files.writeString(f.webProperties, settings);
        assertTrue(assertThrows(IllegalArgumentException.class, () -> WebSettings.load(f.webProperties))
                .getMessage()
                .startsWith("admin.bind is a loopback address here"));
    }
}
