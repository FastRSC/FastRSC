package fastrsc.web;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * An OAuth 2 provider in the test's own process, shaped as Discord's: {@link #grant} plays the person granting
 * {@code identify} at the authorization URL the website sent the browser to (its state, redirect URI and PKCE challenge
 * kept with the code), {@link #deny} the person refusing; {@code POST /token} takes a code once, checking the client's
 * Basic credentials, the redirect URI and the PKCE verifier against the challenge, and {@code GET /users/@me} answers the
 * bearer's user object. Each refusal is kept in {@link #refusals}. For a person at a browser (the hosts, the {@code e2e/}
 * checks), {@code GET /authorize} lists the people {@link #offer}ed, each a link that grants as them ({@code as=<name>})
 * and sends the browser to the redirect URI; with {@code path} as well it answers the callback's path as text instead,
 * for a website reached at an address of its own.
 */
final class FakeProvider implements AutoCloseable {

    static final String CLIENT = "client-1";
    static final String SECRET = "not-a-real-secret";

    private record Code(String subject, String username, String display, String challenge, String redirect) {}

    private final HttpServer server;
    private final Map<String, Code> codes = new ConcurrentHashMap<>();
    private final Map<String, String> tokens = new ConcurrentHashMap<>();
    private final Map<String, String[]> people = new ConcurrentHashMap<>();
    private final Map<String, String> offered = new ConcurrentHashMap<>();
    final List<String> refusals = new CopyOnWriteArrayList<>();
    final List<String> scopes = new CopyOnWriteArrayList<>();

    FakeProvider() throws IOException {
        server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext("/token", this::token);
        server.createContext("/users/@me", this::user);
        server.createContext("/authorize", this::authorize);
        server.start();
    }

    String base() {
        return "http://127.0.0.1:" + server.getAddress().getPort();
    }

    /** The settings naming this provider as {@code discord}, its secret in {@code secretFile}. */
    List<String> settings(String secretFile) {
        return List.of("site.public_url = http://site.test", "site.oauth.providers = discord", "site.oauth.discord.client_id = " + CLIENT,
                "site.oauth.discord.client_secret_file = " + secretFile, "site.oauth.discord.authorize_url = " + base() + "/authorize",
                "site.oauth.discord.token_url = " + base() + "/token", "site.oauth.discord.user_url = " + base() + "/users/@me");
    }

    /** The person {@code subject} grants: the callback path the provider sends the browser back to. */
    String grant(URI authorize, String subject, String username, String display) {
        Map<String, String> q = query(authorize);
        scopes.add(q.get("scope"));
        String code = "code-" + OAuth.nonce();
        codes.put(code, new Code(subject, username, display, q.getOrDefault("code_challenge", ""), q.get("redirect_uri")));
        return callback(q, "code=" + code + "&state=" + enc(q.get("state")));
    }

    /** {@code name}, Discord's {@code subject}, among the people {@code GET /authorize} offers to grant as. */
    FakeProvider offer(String name, String subject) {
        offered.put(name, subject);
        return this;
    }

    private void authorize(HttpExchange x) throws IOException {
        Map<String, String> q = query(x.getRequestURI());
        String as = q.get("as");
        if (as == null) {
            StringBuilder page = new StringBuilder("<!doctype html><title>Authorize</title><ul>");
            for (String name : offered.keySet().stream().sorted().toList()) {
                page.append("<li><a data-as=\"").append(name).append("\" href=\"/authorize?").append(x.getRequestURI().getRawQuery())
                        .append("&amp;as=").append(enc(name)).append("\">").append(name).append("</a>");
            }
            byte[] b = page.append("</ul>").toString().getBytes(StandardCharsets.UTF_8);
            x.getResponseHeaders().set("Content-Type", "text/html; charset=utf-8");
            x.sendResponseHeaders(200, b.length);
            x.getResponseBody().write(b);
            x.close();
            return;
        }
        String subject = offered.get(as);
        if (subject == null) {
            send(x, 404, "{}");
            return;
        }
        String path = grant(x.getRequestURI(), subject, as.toLowerCase(java.util.Locale.ROOT), as);
        if (q.containsKey("path")) {
            byte[] b = path.getBytes(StandardCharsets.UTF_8);
            x.getResponseHeaders().set("Content-Type", "text/plain; charset=utf-8");
            x.sendResponseHeaders(200, b.length);
            x.getResponseBody().write(b);
            x.close();
            return;
        }
        URI r = URI.create(q.get("redirect_uri"));
        x.getResponseHeaders().set("Location", r.getScheme() + "://" + r.getRawAuthority() + path);
        x.sendResponseHeaders(302, -1);
        x.close();
    }

    /** The person refuses the grant. */
    String deny(URI authorize) {
        Map<String, String> q = query(authorize);
        return callback(q, "error=access_denied&error_description=" + enc("The resource owner denied the request.") + "&state="
                + enc(q.get("state")));
    }

    /** The path of the redirect URI with {@code params}: the website is reached at its own address, not the public one. */
    private static String callback(Map<String, String> q, String params) {
        URI r = URI.create(q.get("redirect_uri"));
        return r.getRawPath() + "?" + params;
    }

    private void token(HttpExchange x) throws IOException {
        Map<String, String> form = parse(new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
        String basic = "Basic " + Base64.getEncoder().encodeToString((CLIENT + ":" + SECRET).getBytes(StandardCharsets.UTF_8));
        Code c = codes.remove(String.valueOf(form.get("code")));
        String why = !basic.equals(x.getRequestHeaders().getFirst("Authorization")) ? "client"
                : !"authorization_code".equals(form.get("grant_type")) ? "grant_type"
                : c == null ? "code"
                : !c.redirect().equals(form.get("redirect_uri")) ? "redirect_uri"
                : !c.challenge().equals(challenge(form.getOrDefault("code_verifier", ""))) ? "code_verifier"
                : null;
        if (why != null) {
            refusals.add(why);
            send(x, 400, "{\"error\":\"invalid_grant\"}");
            return;
        }
        String token = "at-" + OAuth.nonce();
        tokens.put(token, c.subject());
        people.put(c.subject(), new String[] {c.username(), c.display()});
        send(x, 200, "{\"access_token\":\"" + token + "\",\"token_type\":\"Bearer\",\"expires_in\":604800,\"scope\":\"identify\"}");
    }

    private void user(HttpExchange x) throws IOException {
        String auth = String.valueOf(x.getRequestHeaders().getFirst("Authorization"));
        String subject = auth.startsWith("Bearer ") ? tokens.get(auth.substring(7)) : null;
        if (subject == null) {
            refusals.add("bearer");
            send(x, 401, "{\"message\":\"401: Unauthorized\"}");
            return;
        }
        String[] p = people.get(subject);
        send(x, 200, "{\"id\":\"" + subject + "\",\"username\":\"" + p[0] + "\",\"global_name\":\"" + p[1]
                + "\",\"avatar\":\"a1b2c3\",\"discriminator\":\"0\"}");
    }

    private static String challenge(String verifier) {
        try {
            return Base64.getUrlEncoder().withoutPadding().encodeToString(
                    MessageDigest.getInstance("SHA-256").digest(verifier.getBytes(StandardCharsets.US_ASCII)));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void send(HttpExchange x, int status, String json) throws IOException {
        byte[] b = json.getBytes(StandardCharsets.UTF_8);
        x.getResponseHeaders().set("Content-Type", "application/json");
        x.sendResponseHeaders(status, b.length);
        x.getResponseBody().write(b);
        x.close();
    }

    static Map<String, String> query(URI u) {
        return parse(u.getRawQuery());
    }

    private static Map<String, String> parse(String s) {
        Map<String, String> out = new LinkedHashMap<>();
        if (s == null || s.isEmpty()) {
            return out;
        }
        for (String kv : s.split("&")) {
            int eq = kv.indexOf('=');
            out.put(URLDecoder.decode(eq < 0 ? kv : kv.substring(0, eq), StandardCharsets.UTF_8),
                    eq < 0 ? "" : URLDecoder.decode(kv.substring(eq + 1), StandardCharsets.UTF_8));
        }
        return out;
    }

    private static String enc(String s) {
        return URLEncoder.encode(s, StandardCharsets.UTF_8);
    }

    @Override
    public void close() {
        server.stop(0);
    }
}
