package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.URLDecoder;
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

/**
 * The pages that need the website's sign-in ({@link SignInGate}): signed out, the browser client's page and frame and the
 * user's own pages are a 302 to the login page with the page asked for, query included, as its return (the frame's its
 * page's); signed in they answer; a provider's sign-in begun with that return comes back to it, and one begun with a
 * return off the site comes back to the root.
 */
class SignInGateTest {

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
        if (provider != null) {
            provider.close();
        }
    }

    private void start() throws Exception {
        provider = new FakeProvider();
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        Files.writeString(dir.resolve("web.txt"), "1 ws://127.0.0.1:9/\n");
        List<String> settings = new ArrayList<>(provider.settings("discord-secret"));
        settings.addAll(List.of("map.play_client = client", "map.play_addresses = web.txt"));
        f = new WebFixture(dir, settings.toArray(String[]::new));
        f.start();
    }

    private static String location(HttpResponse<?> r) {
        return r.headers().firstValue("Location").orElse("");
    }

    /** The return a 302 to the login page carries; fails for any other answer. */
    private static String loginReturn(HttpResponse<?> r, String path) {
        assertEquals(302, r.statusCode(), path);
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""), path);
        String to = location(r);
        assertTrue(to.startsWith("/login?return="), path + " -> " + to);
        return URLDecoder.decode(to.substring("/login?return=".length()), StandardCharsets.UTF_8);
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
    void signed_out_each_guarded_page_goes_to_the_login_page_and_comes_back_to_it() throws Exception {
        start();
        for (String path : List.of("/play/web?world=1&character=21", "/play/web", "/play/web/", "/characters", "/characters/12",
                "/account", "/welcome", "/account?tab=1", "/staff", "/staff/p/Wren", "/staff/u/2", "/staff/audit?action=ban")) {
            assertEquals(path, loginReturn(f.get(path), path), "the page asked for, its query kept");
        }
        assertEquals("/play/web?world=1&character=21", loginReturn(f.get("/play/web/frame?world=1&character=21"), "the frame"),
                "the frame's return is its page's");
        for (String path : List.of("/", "/worlds/authentic", "/play/1", "/login", "/hiscores", "/news")) {
            assertEquals(200, f.get(path).statusCode(), path + " needs no sign-in");
        }
        assertEquals(404, f.get("/characters/x/y").statusCode(), "no page there, signed in or not");
        assertEquals(404, f.get("/staff/x").statusCode(), "no staff page there");

        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        for (String path : List.of("/play/web?world=1&character=21", "/characters", "/account", "/welcome", "/staff",
                "/staff/p/Wren")) {
            HttpResponse<String> page = f.get(path, "Cookie", cookie);
            assertEquals(200, page.statusCode(), path);
            assertTrue(page.body().contains("<title>FastRSC</title>"), path);
        }
        HttpResponse<String> frame = f.get("/play/web/frame?world=1&character=21", "Cookie", cookie);
        assertEquals(200, frame.statusCode());
        assertTrue(frame.body().contains("/play/web/client/teavm/classes.js"), frame.body());
    }

    @Test
    void a_sign_in_begun_from_the_login_page_comes_back_to_the_page_asked_for() throws Exception {
        start();
        String back = loginReturn(f.get("/play/web?world=1&character=21"), "the client's page");
        assertEquals("/play/web?world=1&character=21&login=ok", signInBackTo(back, "5001"));
        assertEquals("/characters?login=ok", signInBackTo(loginReturn(f.get("/characters"), "/characters"), "5002"));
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
