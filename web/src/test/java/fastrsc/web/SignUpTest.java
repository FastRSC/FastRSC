package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * Signing up and in with a provider against an OAuth provider in the test's own process ({@link FakeProvider}), and the
 * signed-in user's routes: the first sign-in makes the user and a later one of the same subject finds it; a state no
 * sign-in of this browser's holds (made up, used before, another browser's) and a denied grant sign nobody in; the
 * code is traded with the PKCE verifier and the scope is identify alone; a user's accounts, a name's availability, the
 * game password (refused to a password login's session), signing out everywhere, the rate limit, the password login's
 * switch, invite codes, and staff's user routes, below the capability refused and every call a staff row.
 */
class SignUpTest {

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

    private void start(String... more) throws Exception {
        List<String> settings = new ArrayList<>();
        settings.addAll(List.of(more));
        f = new WebFixture(dir, settings.toArray(String[]::new));
        provider = f.provider;
        f.start();
    }

    /** A browser's sign-in begun: the provider's URL it is sent to and its binding cookie. */
    private record Begun(URI authorize, String binding) {}

    private Begun begin(@Nullable String binding) throws Exception {
        HttpResponse<String> r = binding == null ? f.get("/api/auth/oauth/discord/start?return=/account")
                : f.get("/api/auth/oauth/discord/start?return=/account", "Cookie", OAuthEndpoints.BINDING + "=" + binding);
        assertEquals(302, r.statusCode(), r.body());
        URI to = URI.create(r.headers().firstValue("Location").orElseThrow());
        assertTrue(to.toString().startsWith(provider.base() + "/authorize?"), to.toString());
        Matcher m = BINDING.matcher(String.join("\n", r.headers().allValues("Set-Cookie")));
        assertTrue(m.find(), r.headers().toString());
        return new Begun(to, m.group(1));
    }

    private HttpResponse<String> callback(String path, @Nullable String binding, String... more) throws Exception {
        List<String> cookies = new ArrayList<>();
        if (binding != null) {
            cookies.add(OAuthEndpoints.BINDING + "=" + binding);
        }
        cookies.addAll(List.of(more));
        return cookies.isEmpty() ? f.get(path) : f.get(path, "Cookie", String.join("; ", cookies));
    }

    /** A whole sign-in of {@code subject} by a fresh browser; the session token. */
    private String signIn(String subject, String name) throws Exception {
        Begun b = begin(null);
        HttpResponse<String> r = callback(provider.grant(b.authorize(), subject, name, name + " D"), b.binding());
        assertEquals(302, r.statusCode());
        assertEquals("/account?login=ok", r.headers().firstValue("Location").orElse(""));
        return WebFixture.token(r);
    }

    private JsonNode me(String token) throws Exception {
        HttpResponse<String> r = f.get("/api/me", "Cookie", WebFixture.cookie(token));
        assertEquals(200, r.statusCode(), r.body());
        return WebFixture.MAPPER.readTree(r.body());
    }

    private static String location(HttpResponse<?> r) {
        return r.headers().firstValue("Location").orElse("");
    }

    private static boolean setsSession(HttpResponse<?> r) {
        return r.headers().allValues("Set-Cookie").stream().anyMatch(c -> c.startsWith(WebFixture.COOKIE + "=") && !c.startsWith(
                WebFixture.COOKIE + "=;"));
    }

    @Test
    void the_first_sign_in_makes_the_user_and_the_next_finds_it() throws Exception {
        start();
        JsonNode site = WebFixture.MAPPER.readTree(f.get("/api/site").body());
        assertEquals("discord", site.path("providers").get(0).path("id").asString());

        Begun b = begin(null);
        java.util.Map<String, String> q = FakeProvider.query(b.authorize());
        assertEquals("identify", q.get("scope"), "the identify scope alone: no email");
        assertEquals("S256", q.get("code_challenge_method"));
        assertEquals("http://site.test/api/auth/oauth/discord/callback", q.get("redirect_uri"), "derived from the public URL");
        assertEquals(FakeProvider.CLIENT, q.get("client_id"));
        HttpResponse<String> in = callback(provider.grant(b.authorize(), "80351110224678912", "wren", "Wren"), b.binding());
        assertEquals("/account?login=ok", location(in));
        String token = WebFixture.token(in);
        assertTrue(in.headers().allValues("Set-Cookie").stream().anyMatch(c -> c.startsWith(OAuthEndpoints.BINDING + "=;")),
                "the binding cookie dropped");
        JsonNode u = me(token).path("user");
        assertEquals("Wren", u.path("label").asString());
        assertEquals("80351110224678912", u.path("logins").get(0).path("subject").asString());
        assertEquals("discord", me(token).path("session").path("via").asString());
        assertEquals(0, u.path("accounts").size());
        assertEquals(300, u.path("onlineLimit").path("limit").asInt(), "characters logged in in each realm, the policy's default");
        assertEquals(0, u.path("onlineLimit").path("online").size(), "no character in any realm");
        assertEquals(0, u.path("nextCreateMs").asLong(), "an account may be made now");
        assertTrue(f.status(token).path("authed").asBoolean(), "the map's status knows the session");

        String again = signIn("80351110224678912", "wren");
        assertEquals(List.of("2 1"), f.query("SELECT count(*) || ' ' || count(DISTINCT s.user_id) FROM website_sessions s"
                + " JOIN user_logins l ON l.id = s.login_id WHERE l.subject = '80351110224678912'"),
                "an already-linked subject signs in as its user");
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM users u JOIN user_logins l ON l.user_id = u.id"
                + " WHERE l.subject = '80351110224678912'"));
        assertEquals(List.of(), provider.refusals);
    }

    @Test
    void a_state_no_sign_in_of_this_browsers_holds_signs_nobody_in() throws Exception {
        start();
        Begun b = begin(null);
        String granted = provider.grant(b.authorize(), "1001", "kes", "Kes");

        String madeUp = granted.replaceAll("state=[^&]+", "state=" + OAuth.nonce());
        HttpResponse<String> r = callback(madeUp, b.binding());
        assertEquals("/?login=expired", location(r), "a made-up state");
        assertFalse(setsSession(r));

        r = callback(granted, OAuth.nonce());
        assertEquals("/?login=expired", location(r), "another browser's binding");
        assertFalse(setsSession(r));
        r = callback(granted, b.binding());
        assertEquals("/?login=expired", location(r), "the state was given up at the first try of it");
        assertFalse(setsSession(r));

        Begun c = begin(null);
        String ok = provider.grant(c.authorize(), "1001", "kes", "Kes");
        r = callback(ok, null);
        assertEquals("/?login=expired", location(r), "no binding cookie at all");

        Begun d = begin(null);
        String once = provider.grant(d.authorize(), "1001", "kes", "Kes");
        assertEquals("/account?login=ok", location(callback(once, d.binding())));
        r = callback(once, d.binding());
        assertEquals("/?login=expired", location(r), "a replayed callback");
        assertFalse(setsSession(r));
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM users"
                + " WHERE id IN (SELECT user_id FROM user_logins WHERE subject = '1001')"));
    }

    @Test
    void a_denied_grant_signs_nobody_in_and_a_bad_code_fails() throws Exception {
        start();
        Begun b = begin(null);
        HttpResponse<String> r = callback(provider.deny(b.authorize()), b.binding());
        assertEquals("/account?login=denied", location(r));
        assertFalse(setsSession(r));

        Begun c = begin(null);
        String granted = provider.grant(c.authorize(), "1002", "x", "X");
        r = callback(granted.replaceAll("code=[^&]+", "code=nope"), c.binding());
        assertEquals("/account?login=failed", location(r));
        assertFalse(setsSession(r));
        assertEquals(List.of("code"), provider.refusals);
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM users WHERE id IN (SELECT user_id FROM user_logins)"));
        assertEquals("/?login=expired", location(callback("/api/auth/oauth/discord/callback?error=access_denied", b.binding())),
                "an error with no state of ours is no sign-in");
        assertEquals(404, f.get("/api/auth/oauth/github/start").statusCode(), "a provider not configured");
    }

    @Test
    void a_sign_in_ends_the_session_the_browser_had_and_starts_a_new_one() throws Exception {
        start();
        String first = signIn("1003", "fix");
        Begun b = begin(null);
        HttpResponse<String> r = callback(provider.grant(b.authorize(), "1003", "fix", "Fix"), b.binding(), WebFixture.cookie(first));
        String second = WebFixture.token(r);
        assertFalse(first.equals(second), "a new token every sign-in");
        assertEquals(401, f.get("/api/me", "Cookie", WebFixture.cookie(first)).statusCode(), "the request's own session ended");
        assertEquals("/", OAuthEndpoints.safe("//evil.example/x"));
        assertEquals("/", OAuthEndpoints.safe("https://evil.example/"));
        assertEquals("/", OAuthEndpoints.safe("/\\evil.example"));
        assertEquals("/", OAuthEndpoints.safe("/api/me"));
        assertEquals("/account?tab=1", OAuthEndpoints.safe("/account?tab=1"));
    }

    /** A world of the realm booted once: its store writes the realm's new character, a registration's (Uranium's skills). */
    private void realmBooted() {
        int[] level = new int[18];
        int[] xp = new int[18];
        java.util.Arrays.fill(level, 1);
        level[3] = 10;
        xp[3] = 4000;
        fastrsc.backbone.WorldNode node = f.operator.deployment().register(1, "Authentic 1", "radium", false);
        try (fastrsc.backbone.store.PgCharacterStore _ = new fastrsc.backbone.store.PgCharacterStore(node,
                new fastrsc.backbone.store.PgCharacterStore.RealmDefaults(216, 451, level, xp), 1)) {
            // Its boot is the whole of it.
        } finally {
            node.close();
        }
    }

    @Test
    void the_user_makes_accounts_sets_the_game_password_and_signs_out_everywhere() throws Exception {
        start();
        realmBooted();
        String token = signIn("2001", "maker");
        HttpResponse<String> free = f.get("/api/names/Maker%20One", "Cookie", WebFixture.cookie(token));
        assertTrue(WebFixture.MAPPER.readTree(free.body()).path("available").asBoolean(), free.body());
        assertEquals(401, f.get("/api/names/Maker%20One").statusCode(), "a session's alone");
        HttpResponse<String> made = f.send("POST", "/api/accounts", "{\"name\":\"Maker One\"}", "Cookie", WebFixture.cookie(token));
        assertEquals(201, made.statusCode(), made.body());
        assertEquals("Maker One", WebFixture.MAPPER.readTree(made.body()).path("name").asString());
        HttpResponse<String> taken = f.send("POST", "/api/accounts", "{\"name\":\"maker one\"}", "Cookie", WebFixture.cookie(token));
        assertEquals(409, taken.statusCode(), taken.body());
        assertEquals("taken", WebFixture.MAPPER.readTree(taken.body()).path("error").asString());
        assertEquals(400, f.send("POST", "/api/accounts", "{\"name\":\"Mod Maker\"}", "Cookie", WebFixture.cookie(token)).statusCode());
        assertEquals(409, f.send("POST", "/api/accounts", "{\"name\":\"Wren\"}", "Cookie", WebFixture.cookie(token)).statusCode(),
                "the fixture's Wren is taken in every realm");
        assertFalse(WebFixture.MAPPER.readTree(f.get("/api/names/Kestrel", "Cookie", WebFixture.cookie(token)).body()).path("available")
                .asBoolean());
        JsonNode accounts = me(token).path("user").path("accounts");
        assertEquals(1, accounts.size());
        JsonNode characters = accounts.get(0).path("characters");
        assertEquals(1, characters.size(), "the account is made with its character in the realm: " + characters);
        assertEquals("radium", characters.get(0).path("realm").asString());
        assertEquals(27, characters.get(0).path("totalLevel").asInt(), "a registration's: every skill 1, hits 10");
        assertEquals(0, characters.get(0).path("lastSeenMs").asLong(), "never logged in");

        HttpResponse<String> cross = f.send("POST", "/api/accounts", "{\"name\":\"Maker Two\"}", "Cookie", WebFixture.cookie(token),
                "Origin", "https://evil.example");
        assertEquals(403, cross.statusCode(), "another site's page cannot write");
        assertTrue(me(token).path("user").path("gamePassword").isMissingNode(), "no game password is set or shown");
        assertEquals(404, f.send("PUT", "/api/me/game-password", "{\"password\":\"hunter22\"}", "Cookie", WebFixture.cookie(token))
                .statusCode());

        String again = WebFixture.token(f.login("Maker One"));
        assertEquals("discord", me(again).path("session").path("via").asString());
        JsonNode sessions = WebFixture.MAPPER.readTree(f.get("/api/me/sessions", "Cookie", WebFixture.cookie(token)).body());
        assertEquals(2, sessions.path("sessions").size(), sessions.toString());

        HttpResponse<String> out = f.send("POST", "/api/me/logout-everywhere", "{}", "Cookie", WebFixture.cookie(token));
        assertEquals(200, out.statusCode(), out.body());
        assertEquals(2, WebFixture.MAPPER.readTree(out.body()).path("ended").asInt());
        assertEquals(401, f.get("/api/me", "Cookie", WebFixture.cookie(token)).statusCode());
        assertEquals(401, f.get("/api/me", "Cookie", WebFixture.cookie(again)).statusCode(), "every session of the user's");
        assertEquals(200, f.get("/api/me/history", "Cookie", WebFixture.cookie(signIn("2001", "maker"))).statusCode());
    }

    @Test
    void a_new_user_makes_their_first_character_before_their_characters_answer() throws Exception {
        start();
        String token = signIn("2101", "newbie");
        String cookie = WebFixture.cookie(token);
        assertTrue(me(token).path("needsFirstCharacter").asBoolean(), "no account yet");
        HttpResponse<String> character = f.get("/api/me/characters/radium/Newbie", "Cookie", cookie);
        assertEquals(403, character.statusCode(), character.body());
        assertEquals("first_character", WebFixture.MAPPER.readTree(character.body()).path("error").asString());
        for (String path : new String[] {"/api/me/history", "/api/me/sessions"}) {
            assertEquals(200, f.get(path, "Cookie", cookie).statusCode(), path + ": the account page answers");
        }
        assertEquals(200, f.get("/api/names/Newbie%20One", "Cookie", cookie).statusCode(), "the name check answers");
        HttpResponse<String> made = f.send("POST", "/api/accounts", "{\"name\":\"Newbie One\"}", "Cookie", cookie);
        assertEquals(201, made.statusCode(), made.body());
        HomeEndpointsTest.assertNoId(WebFixture.MAPPER.readTree(made.body()), "the new account");
        HomeEndpointsTest.assertNoId(me(token), "/api/me with an account");
        assertFalse(me(token).path("needsFirstCharacter").asBoolean());
        assertEquals(200, f.get("/api/me/history", "Cookie", cookie).statusCode(), "once made, the rest answers");
    }

    private HttpResponse<String> invite(String code, @Nullable String binding) throws Exception {
        return binding == null ? f.send("POST", "/api/auth/oauth/invite", "{\"code\":\"" + code + "\"}")
                : f.send("POST", "/api/auth/oauth/invite", "{\"code\":\"" + code + "\"}", "Cookie", OAuthEndpoints.BINDING + "=" + binding);
    }

    private List<String> usersOf(String subject) throws Exception {
        return f.query("SELECT count(*) FROM user_logins WHERE subject = '" + subject + "'");
    }

    /**
     * With invite codes set, a first sign-in is held until its browser gives one: a wrong code makes no user, the right
     * one makes it and signs in, once; five wrong codes give the held sign-in up; a user made before signs in as ever.
     */
    @Test
    void a_first_sign_in_makes_its_user_only_with_an_invite_code() throws Exception {
        start("site.invite_codes = alpha-1, beta2");
        f.operator.accounts().users().signIn(new fastrsc.backbone.admin.Users.Proved("discord", "7001", "old", "Old", ""));
        signIn("7001", "old");

        Begun b = begin(null);
        HttpResponse<String> r = callback(provider.grant(b.authorize(), "7002", "newcomer", "Newcomer"), b.binding());
        assertEquals("/login?login=invite&return=%2Faccount", location(r));
        assertFalse(setsSession(r));
        assertTrue(r.headers().allValues("Set-Cookie").stream().anyMatch(c -> c.startsWith(OAuthEndpoints.BINDING + "=" + b.binding())),
                "the binding cookie kept for the code");
        assertEquals(List.of("0"), usersOf("7002"), "no user before the code");

        HttpResponse<String> wrong = invite("gamma", b.binding());
        assertEquals(403, wrong.statusCode(), wrong.body());
        assertEquals("invite", WebFixture.MAPPER.readTree(wrong.body()).path("error").asString());
        assertFalse(setsSession(wrong));
        assertEquals(List.of("0"), usersOf("7002"));
        assertEquals("/login?login=expired", WebFixture.MAPPER.readTree(invite("beta2", OAuth.nonce()).body()).path("to").asString(),
                "another browser's binding holds nothing");
        assertEquals("/login?login=expired", WebFixture.MAPPER.readTree(invite("beta2", null).body()).path("to").asString());

        HttpResponse<String> right = invite("beta2", b.binding());
        assertEquals(200, right.statusCode(), right.body());
        assertEquals("/account?login=ok", WebFixture.MAPPER.readTree(right.body()).path("to").asString());
        assertEquals("Newcomer", me(WebFixture.token(right)).path("user").path("label").asString());
        assertEquals(List.of("1"), usersOf("7002"));
        HttpResponse<String> again = invite("beta2", b.binding());
        assertEquals("/login?login=expired", WebFixture.MAPPER.readTree(again.body()).path("to").asString(), "taken once");
        assertFalse(setsSession(again));
        signIn("7002", "newcomer");

        Begun c = begin(null);
        callback(provider.grant(c.authorize(), "7003", "guesser", "Guesser"), c.binding());
        for (int i = 0; i < OAuth.MAX_WRONG; i++) {
            assertEquals(403, invite("guess" + i, c.binding()).statusCode());
        }
        assertEquals("/login?login=expired", WebFixture.MAPPER.readTree(invite("alpha-1", c.binding()).body()).path("to").asString(),
                "given up after five wrong codes");
        assertEquals(List.of("0"), usersOf("7003"));
    }

    @Test
    void the_sign_up_routes_are_rate_limited_by_address() throws Exception {
        // The limit's windows are the clock's whole minutes: held at a minute's start, every write below is in one.
        AtomicLong now = new AtomicLong(System.currentTimeMillis() / 60_000 * 60_000);
        f = new WebFixture(dir, "site.rate_limit_writes = 2");
        provider = f.provider;
        f.limitClock = now::get;
        f.start();
        String token = signIn("4001", "busy");
        assertEquals(201, f.send("POST", "/api/accounts", "{\"name\":\"Busy One\"}", "Cookie", WebFixture.cookie(token)).statusCode(),
                "the sign-in's start was the first write, this the second");
        HttpResponse<String> r = f.send("POST", "/api/accounts", "{\"name\":\"Busy Two\"}", "Cookie", WebFixture.cookie(token));
        assertEquals(429, r.statusCode(), r.body());
        assertEquals("60", r.headers().firstValue("Retry-After").orElseThrow(), "until the minute turns");
        now.addAndGet(60_000);
        assertEquals(201, f.send("POST", "/api/accounts", "{\"name\":\"Busy Two\"}", "Cookie", WebFixture.cookie(token)).statusCode(),
                "the next minute's first write");
    }

    /** An empty creation bucket: 429 with when the next account may be made, which the user's page says too. */
    @Test
    void making_accounts_is_paced_by_the_users_bucket() throws Exception {
        start();
        f.operator.accounts().users().setPolicy(null, null, 1, 600);
        String token = signIn("4501", "pacer");
        String cookie = WebFixture.cookie(token);
        assertEquals(201, f.send("POST", "/api/accounts", "{\"name\":\"Pacer One\"}", "Cookie", cookie).statusCode());
        long before = System.currentTimeMillis();
        HttpResponse<String> r = f.send("POST", "/api/accounts", "{\"name\":\"Pacer Two\"}", "Cookie", cookie);
        assertEquals(429, r.statusCode(), r.body());
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        assertEquals("rate_limited", body.path("error").asString());
        long next = body.path("nextMs").asLong();
        assertTrue(next > before && next <= before + 600_000, "the next a refill on: " + r.body());
        long retry = Long.parseLong(r.headers().firstValue("Retry-After").orElseThrow());
        assertTrue(retry > 590 && retry <= 600, "Retry-After " + retry);
        assertEquals(next, me(token).path("user").path("nextCreateMs").asLong());
        assertEquals(List.of("1"), f.query("SELECT count(*) FROM accounts a JOIN user_logins l ON l.user_id = a.user_id"
                + " WHERE l.subject = '4501'"));
    }

    @Test
    void staff_user_routes_need_the_capability_and_each_call_is_a_staff_row() throws Exception {
        start();
        String person = signIn("5001", "lost");
        String userId = f.query("SELECT user_id FROM user_logins WHERE subject = '5001'").getFirst();
        String user = f.query("SELECT handle FROM users WHERE id = " + userId).getFirst();
        String mod = WebFixture.token(f.login("Kestrel"));
        assertEquals(403, f.get("/api/staff/users?by=subject&q=5001", "Cookie", WebFixture.cookie(mod)).statusCode(), "a Moderator");
        assertEquals(401, f.get("/api/staff/users?by=subject&q=5001").statusCode());
        f.operator.accounts().create("Boss", WebFixture.PASSWORD, "0.0.0.0");
        f.operator.accounts().setGroup("Boss", "Admin", false);
        String admin = WebFixture.token(f.login("Boss"));
        String c = WebFixture.cookie(admin);
        HttpResponse<String> found = f.get("/api/staff/users?by=subject&q=5001", "Cookie", c);
        assertEquals(200, found.statusCode(), found.body());
        JsonNode hits = WebFixture.MAPPER.readTree(found.body());
        HomeEndpointsTest.assertNoId(hits, "/api/staff/users");
        assertEquals(user, hits.path("users").get(0).path("handle").asString());
        JsonNode byHandle = WebFixture.MAPPER.readTree(f.get("/api/staff/users?by=handle&q=" + user, "Cookie", c).body()).path("users");
        assertEquals(1, byHandle.size(), "by its handle: " + byHandle);
        assertEquals(user, byHandle.get(0).path("handle").asString());
        HttpResponse<String> read = f.get("/api/staff/users/" + user, "Cookie", c);
        assertEquals(200, read.statusCode(), read.body());
        HomeEndpointsTest.assertNoId(WebFixture.MAPPER.readTree(read.body()), "/api/staff/users/{user}");
        assertEquals(user, WebFixture.MAPPER.readTree(read.body()).path("handle").asString());
        assertEquals(404, f.get("/api/staff/users/" + userId, "Cookie", c).statusCode(), "never by its id");
        assertEquals(200, f.send("POST", "/api/staff/users/" + user + "/logins/discord/unlink", "{}", "Cookie", c).statusCode());
        assertEquals(401, f.get("/api/me", "Cookie", WebFixture.cookie(person)).statusCode(), "the unlinked login's session ended");
        HttpResponse<String> linked = f.send("POST", "/api/staff/users/" + user + "/logins",
                "{\"provider\":\"discord\",\"subject\":\"5002\"}", "Cookie", c);
        assertEquals(200, linked.statusCode(), linked.body());
        HttpResponse<String> limited = f.send("PUT", "/api/staff/users/" + user + "/online-limit", "{\"limit\":5}", "Cookie", c);
        assertEquals(200, limited.statusCode(), limited.body());
        assertEquals(5, WebFixture.MAPPER.readTree(limited.body()).path("onlineLimit").path("override").asInt());
        HomeEndpointsTest.assertNoId(WebFixture.MAPPER.readTree(limited.body()), "/api/staff/users/{user}/online-limit");
        signIn("5002", "found");
        assertEquals(List.of(userId), f.query("SELECT DISTINCT user_id FROM website_sessions WHERE login_id ="
                + " (SELECT id FROM user_logins WHERE subject = '5002')"), "the relinked login signs in as them");
        // Another person's login, whose user owns an account, is never taken by a link, move or not.
        String theirs = signIn("6001", "other");
        assertEquals(201, f.send("POST", "/api/accounts", "{\"name\":\"Other One\"}", "Cookie", WebFixture.cookie(theirs)).statusCode());
        f.send("POST", "/api/staff/users/" + user + "/logins/discord/unlink", "{}", "Cookie", c);
        HttpResponse<String> takeover = f.send("POST", "/api/staff/users/" + user + "/logins",
                "{\"provider\":\"discord\",\"subject\":\"6001\",\"move\":true}", "Cookie", c);
        assertEquals(409, takeover.statusCode(), takeover.body());
        assertEquals(200, f.get("/api/me", "Cookie", WebFixture.cookie(theirs)).statusCode(), "their session stands");
        // The fourth lookup is the read by its id, which names no handle: a capable caller's lookup of none is a row too.
        assertEquals(List.of("user_lookup", "user_lookup", "user_lookup", "user_lookup", "user_login_unlinked", "user_login_linked",
                "user_online_limit", "user_login_unlinked"), f.query("SELECT action FROM staff_actions WHERE issuer = 'Boss' AND action <> 'map_session'"
                + " ORDER BY id"));
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM staff_actions WHERE issuer = 'Kestrel' AND action <> 'map_session'"));
    }
}
