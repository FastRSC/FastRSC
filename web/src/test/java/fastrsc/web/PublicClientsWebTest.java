package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The website under {@code map.public_clients_only} (D-public-clients): a request whose client is no public address (the
 * trusted proxy names none, or names a loopback or private one) makes no user and no character, and every address the
 * website records of such a request, a website session's, its staff rows', a launcher's sign-in's, is 0.0.0.0; a
 * request the proxy names a public client for is recorded with it, as ever:
 * a deliberate deviation (design §2, D-public-clients).
 */
class PublicClientsWebTest {

    private static final Pattern BINDING = Pattern.compile(OAuthEndpoints.BINDING + "=([A-Za-z0-9_-]{43});");
    private static final String CF = "CF-Connecting-IP";
    private static final String PUBLIC = "5.6.7.8";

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

    private void start(String... more) throws Exception {
        provider = new FakeProvider();
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        Files.writeString(dir.resolve("launcher.txt"), "# world, address\n1 wss://fastrsc.example/ws/1\n");
        List<String> settings = new ArrayList<>(provider.settings("discord-secret"));
        settings.addAll(List.of("map.client_address_header = " + CF, "map.public_clients_only = true", "site.launcher = true",
                "site.launcher_addresses = launcher.txt", "site.rate_limit_writes = 1000", "site.rate_limit_reads = 1000"));
        settings.addAll(List.of(more));
        f = new WebFixture(dir, settings.toArray(String[]::new));
        f.start();
    }

    /** A whole provider sign-in of {@code subject} by a fresh browser, each request's client {@code client} (null: none named). */
    private HttpResponse<String> signIn(String subject, @Nullable String client) throws Exception {
        HttpResponse<String> r = client == null ? f.get("/api/auth/oauth/discord/start?return=/account")
                : f.get("/api/auth/oauth/discord/start?return=/account", CF, client);
        assertEquals(302, r.statusCode(), r.body());
        URI to = URI.create(r.headers().firstValue("Location").orElseThrow());
        Matcher m = BINDING.matcher(String.join("\n", r.headers().allValues("Set-Cookie")));
        assertTrue(m.find(), r.headers().toString());
        String cookie = OAuthEndpoints.BINDING + "=" + m.group(1);
        String back = provider.grant(to, subject, "u" + subject, "U " + subject);
        return client == null ? f.get(back, "Cookie", cookie) : f.get(back, "Cookie", cookie, CF, client);
    }

    private static String location(HttpResponse<?> r) {
        return r.headers().firstValue("Location").orElse("");
    }

    private List<String> users(String subject) throws Exception {
        return f.query("SELECT count(*) FROM user_logins WHERE subject = '" + subject + "'");
    }

    private List<String> sessionPeers() throws Exception {
        return f.query("SELECT peer FROM website_sessions ORDER BY peer");
    }

    @Test
    void a_request_naming_no_public_client_signs_up_no_user_and_its_session_is_recorded_as_unspecified() throws Exception {
        start();
        HttpResponse<String> none = signIn("9001", null);
        assertEquals("/account?login=address", location(none), "the trusted proxy names no client");
        HttpResponse<String> lan = signIn("9001", "192.168.1.20");
        assertEquals("/account?login=address", location(lan), "the proxy names a private address");
        HttpResponse<String> loop = signIn("9001", "127.0.0.2");
        assertEquals("/account?login=address", location(loop), "a loopback one past the trusted hops");
        assertEquals(List.of("0"), users("9001"), "no user made");
        assertEquals(List.of(), sessionPeers());

        HttpResponse<String> made = signIn("9001", PUBLIC);
        assertEquals("/account?login=ok", location(made));
        assertEquals(List.of("1"), users("9001"));
        assertEquals(List.of(PUBLIC), sessionPeers(), "a public client's session is recorded with its address");

        HttpResponse<String> again = signIn("9001", null);
        assertEquals("/account?login=ok", location(again), "a user made signs in from anywhere");
        assertEquals(List.of("0.0.0.0", PUBLIC), sessionPeers(), "not a public client: recorded as 0.0.0.0");
        assertEquals(List.of(PUBLIC, "0.0.0.0"), f.query("SELECT detail->>'peer' FROM staff_actions WHERE action = 'map_session'"
                + " ORDER BY id"), "each session's staff row alike");
    }

    @Test
    void with_invite_codes_a_request_naming_no_public_client_is_refused_and_not_held_for_one() throws Exception {
        start("site.invite_codes = alpha-1");
        assertEquals("/account?login=address", location(signIn("9101", null)), "refused, not asked for a code");
        HttpResponse<String> code = f.send("POST", "/api/auth/oauth/invite", "{\"code\":\"alpha-1\"}");
        assertEquals(403, code.statusCode(), code.body());
        assertEquals(StaffErrors.ADDRESS, WebFixture.MAPPER.readTree(code.body()).path("error").asString());
        assertEquals(List.of("0"), users("9101"));
        assertEquals("/login?login=invite&return=%2Faccount", location(signIn("9101", PUBLIC)), "a public client is asked for one");
    }

    @Test
    void a_request_naming_no_public_client_makes_no_character_and_a_public_one_is_its_creation_address() throws Exception {
        start();
        String token = WebFixture.token(signIn("9201", PUBLIC));
        String cookie = WebFixture.cookie(token);
        for (String[] client : new String[][] {{}, {CF, "10.0.0.5"}, {CF, "fd00::1"}, {CF, "100.64.1.1"}}) {
            List<String> headers = new ArrayList<>(List.of("Cookie", cookie));
            headers.addAll(List.of(client));
            HttpResponse<String> r = f.send("POST", "/api/accounts", "{\"name\":\"Far One\"}", headers.toArray(String[]::new));
            assertEquals(403, r.statusCode(), List.of(client) + ": " + r.body());
            assertEquals(StaffErrors.ADDRESS, WebFixture.MAPPER.readTree(r.body()).path("error").asString());
        }
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM accounts WHERE username = 'Far One'"), "no character made");
        HttpResponse<String> made = f.send("POST", "/api/accounts", "{\"name\":\"Far One\"}", "Cookie", cookie, CF, PUBLIC);
        assertEquals(201, made.statusCode(), made.body());
        assertEquals(List.of(PUBLIC), f.query("SELECT creation_ip FROM accounts WHERE username = 'Far One'"));
        HttpResponse<String> v6 = f.send("POST", "/api/accounts", "{\"name\":\"Far Two\"}", "Cookie", cookie, CF,
                "2a01:4f8:1:2:3:4:5:6");
        assertEquals(201, v6.statusCode(), v6.body());
        assertEquals(List.of("2a01:4f8:1:2:0:0:0:0"), f.query("SELECT creation_ip FROM accounts WHERE username = 'Far Two'"),
                "a public IPv6 client by its /64, as ever");
    }

    @Test
    void a_password_login_staff_rows_and_a_launchers_sign_in_record_no_address_but_a_public_one() throws Exception {
        start();
        HttpResponse<String> in = f.login("Kestrel");
        assertEquals(200, in.statusCode(), "a website login is no sign-up: taken from anywhere");
        String mod = WebFixture.cookie(WebFixture.token(in));
        HttpResponse<String> lan = f.send("POST", "/api/auth/login", "{\"username\":\"Wren\",\"password\":\"" + WebFixture.PASSWORD
                + "\"}", CF, "172.16.0.9");
        assertEquals(200, lan.statusCode());
        HttpResponse<String> pub = f.send("POST", "/api/auth/login", "{\"username\":\"Wren\",\"password\":\"" + WebFixture.PASSWORD
                + "\"}", CF, PUBLIC);
        assertEquals(200, pub.statusCode());
        assertEquals(List.of("0.0.0.0", "0.0.0.0", PUBLIC), sessionPeers());

        assertEquals(200, f.get("/api/staff/players?account=Wren", "Cookie", mod).statusCode());
        assertEquals(200, f.get("/api/staff/players?account=Wren", "Cookie", mod, CF, PUBLIC).statusCode());
        assertEquals(List.of("0.0.0.0", PUBLIC), f.query("SELECT detail->>'peer' FROM staff_actions WHERE action = 'staff_read'"
                + " ORDER BY id"), "a staff row's address is its request's");

        assertEquals(200, f.send("POST", "/api/launcher/device", "{\"kind\":\"launcher\",\"label\":\"box\"}").statusCode());
        assertEquals(200, f.send("POST", "/api/launcher/device", "{\"kind\":\"launcher\",\"label\":\"far\"}", CF, PUBLIC)
                .statusCode());
        assertEquals(List.of("box 0.0.0.0", "far " + PUBLIC), f.query("SELECT label || ' ' || ip FROM launcher_grants ORDER BY"
                + " label"));
    }

    @Test
    void without_the_setting_a_request_is_recorded_with_its_connections_address_as_ever() throws Exception {
        start("map.public_clients_only = false");
        assertEquals("/account?login=ok", location(signIn("9301", null)));
        assertEquals(List.of("127.0.0.1"), sessionPeers());
    }
}
