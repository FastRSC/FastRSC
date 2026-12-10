package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The pages that need the website's sign-in decide it themselves, from the session the page's own calls name: the
 * website serves each to anyone, its boot block naming no one signed out and decided by no cookie, so a View as tab's
 * pages follow its session alone (the browser's side, {@code ViewAsBrowserTest} and {@code HomePageBrowserTest}). A
 * provider's sign-in begun with the page asked for as its return comes back to it, and one begun with a return off the
 * site comes back to the root.
 */
class SignInReturnTest {

    private static final Pattern BINDING = Pattern.compile(OAuthEndpoints.BINDING + "=([A-Za-z0-9_-]{43});");

    @TempDir
    Path dir;

    private WebFixture f;
    private FakeProvider provider;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        List<String> settings = new ArrayList<>();
        settings.addAll(List.of("map.play_client = client", "map.link_origin = ws://127.0.0.1:9"));
        f = new WebFixture(dir, settings.toArray(String[]::new));
        provider = f.provider;
        f.start();
        f.linked(1, "radium", "radium-1");
    }

    private static String location(HttpResponse<?> r) {
        return r.headers().firstValue("Location").orElse("");
    }

    /** A provider's sign-in of a fresh browser begun with {@code back}, granted: where the callback sends it. */
    private String signInBackTo(String back, String subject) throws Exception {
        HttpResponse<String> begun = f.get("/api/auth/oauth/discord/start?return=" + URLEncoder.encode(back, StandardCharsets.UTF_8));
        assertEquals(302, begun.statusCode(), begun.body());
        Matcher m = BINDING.matcher(String.join("\n", begun.headers().allValues("Set-Cookie")));
        assertTrue(m.find(), begun.headers().toString());
        String callback = provider.grant(URI.create(location(begun)), subject, "u" + subject, "U " + subject);
        HttpResponse<String> in = f.get(callback, "Cookie", OAuthEndpoints.BINDING + "=" + m.group(1));
        assertEquals(302, in.statusCode(), in.body());
        return location(in);
    }

    @Test
    void every_page_is_served_to_anyone_signed_out_naming_no_one() throws Exception {
        start();
        for (String path : List.of("/play/web?world=1&character=Wren", "/play/web", "/play/web/", "/characters", "/characters/radium/Big%20Wren",
                "/account", "/welcome", "/account?tab=1", "/staff", "/staff/p/Wren", "/staff/u/k3v9q2xa", "/staff/audit?action=ban",
                "/staff/characters?realm=radium", "/staff/logins", "/", "/worlds/radium", "/play/1", "/login", "/hiscores", "/news")) {
            JsonNode boot = f.boot(path, null);
            assertFalse(boot.path("session").path("authed").asBoolean(), path);
            assertTrue(boot.path("me").isNull(), path + ": no one's");
            assertEquals("no-store", f.get(path).headers().firstValue("Cache-Control").orElse(""), path);
        }
        HttpResponse<String> out = f.get("/play/web/frame?world=1&character=Wren");
        assertEquals(200, out.statusCode(), "the frame, which sends a browser the website mints no token to the sign-in");
        assertTrue(out.body().contains("signIn()"), out.body());
        assertEquals(404, f.get("/characters/x/y/z").statusCode(), "no page there, signed in or not");
        assertEquals(404, f.get("/staff/x").statusCode(), "no staff page there");

        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        for (String path : List.of("/play/web?world=1&character=Wren", "/characters", "/account", "/welcome", "/staff",
                "/staff/p/Wren")) {
            HttpResponse<String> page = f.get(path, "Cookie", cookie);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<title>FastRSC</title>"), path);
        }
        HttpResponse<String> frame = f.get("/play/web/frame?world=1&character=Wren", "Cookie", cookie);
        assertEquals(200, frame.statusCode());
        assertTrue(frame.body().contains("/play/web/client/teavm/classes.js"), frame.body());
    }

    @Test
    void a_sign_in_begun_from_the_login_page_comes_back_to_the_page_asked_for() throws Exception {
        start();
        assertEquals("/play/web?world=1&character=Wren&login=ok", signInBackTo("/play/web?world=1&character=Wren", "5001"));
        assertEquals("/characters?login=ok", signInBackTo("/characters", "5002"));
    }

    @Test
    void a_return_off_the_site_comes_back_to_the_root() throws Exception {
        start();
        int subject = 5100;
        for (String bad : List.of("//evil.com", "https://evil.com", "/\\evil.com", "//evil.com/play/web", "/api/me")) {
            assertEquals("/?login=ok", signInBackTo(bad, String.valueOf(subject++)), bad);
        }
    }
}
