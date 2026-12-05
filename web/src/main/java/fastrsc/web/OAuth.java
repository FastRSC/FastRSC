package fastrsc.web;

import java.io.IOException;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.Base64;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.LongSupplier;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The OAuth 2 authorization-code grant (RFC 6749 §4.1) with PKCE (RFC 7636, S256), as the website signs in with a
 * provider: {@link #begin} makes a sign-in's state, its code verifier and a browser binding; {@link #take} hands back a
 * state's sign-in once, to the browser that began it, within {@link #TTL_MS}; {@link #identify} trades the code for a
 * token and reads the provider's user object. The states live in this process alone: a restart between the two halves
 * fails that sign-in, which is begun again. At most {@link #MAX_PENDING} sign-ins wait at once, the oldest given up
 * past that, and {@link #MAX_PENDING_PER_ADDRESS} of one address. A first sign-in that needs an invite code is held
 * ({@link #hold}) for the browser that made it, as long and under the same caps, until a right code takes it ({@link
 * #takeHeld}) or {@link #MAX_WRONG} wrong ones give it up. Thread-safe.
 */
final class OAuth {

    /** How long a sign-in may take from its start to its callback. */
    static final long TTL_MS = Duration.ofMinutes(10).toMillis();
    static final int MAX_PENDING = 10_000;
    /** The most sign-ins one address has waiting: a new one gives up its oldest, so no address fills the rest's room. */
    static final int MAX_PENDING_PER_ADDRESS = 5;
    /** The wrong invite codes a held sign-in takes before it is given up. */
    static final int MAX_WRONG = 5;
    /** 256 random bits, URL-safe base64: a state, a verifier, a binding. */
    static final Pattern NONCE = Pattern.compile("[A-Za-z0-9_-]{43}");
    private static final Duration CALL_TIMEOUT = Duration.ofSeconds(10);
    private static final int MAX_BODY = 64 * 1024;
    private static final ObjectMapper JSON = JsonMapper.builder().build();
    private static final SecureRandom RANDOM = new SecureRandom();

    /** A sign-in begun: its provider, state, code verifier, the browser binding's SHA-256, where to go after, when begun. */
    record Pending(String provider, String state, String verifier, byte[] binding, String returnTo, long atMs, String peer) {}

    /**
     * A first sign-in held for an invite code: its provider, who the provider proved, the browser binding's SHA-256 (the
     * key it is held by), where to go after, when held, from where, and how many wrong codes it has had.
     */
    record Held(String provider, Identity identity, String binding, String returnTo, long atMs, String peer, int wrong) {}

    /** What a provider's user object names. */
    record Identity(String subject, String username, String displayName, String avatar) {}

    /** A sign-in the provider or its answer refused: the reason is logged, never shown. */
    static final class Failed extends Exception {
        Failed(String why) {
            super(why);
        }

        Failed(String why, Throwable cause) {
            super(why, cause);
        }
    }

    private final SiteSettings site;
    private final HttpClient http;
    private final LongSupplier clock;
    private final Map<String, Pending> pending = new LinkedHashMap<>();
    private final Map<String, Held> held = new LinkedHashMap<>();

    OAuth(SiteSettings site, LongSupplier clock) {
        this.site = site;
        this.clock = clock;
        this.http = HttpClient.newBuilder().connectTimeout(CALL_TIMEOUT).followRedirects(HttpClient.Redirect.NEVER).build();
    }

    /**
     * A sign-in with {@code p} begun for the browser holding {@code binding}, at the address {@code peer}; the provider's
     * authorization URL to send it to.
     */
    URI begin(SiteSettings.Provider p, String binding, String returnTo, String peer) {
        String state = nonce();
        String verifier = nonce();
        long now = clock.getAsLong();
        synchronized (pending) {
            for (Iterator<Pending> it = pending.values().iterator(); it.hasNext(); ) {
                Pending x = it.next();
                if (now - x.atMs() >= TTL_MS || pending.size() >= MAX_PENDING) {
                    it.remove();
                } else {
                    break;
                }
            }
            Pending oldest = null;
            int mine = 0;
            for (Pending x : pending.values()) {
                if (x.peer().equals(peer)) {
                    oldest = oldest == null ? x : oldest;
                    mine++;
                }
            }
            if (mine >= MAX_PENDING_PER_ADDRESS) {
                pending.remove(oldest.state());
            }
            pending.put(state, new Pending(p.id(), state, verifier, sha256(binding), returnTo, now, peer));
        }
        Map<String, String> q = new LinkedHashMap<>();
        q.put("response_type", "code");
        q.put("client_id", p.clientId());
        q.put("scope", p.scope());
        q.put("state", state);
        q.put("redirect_uri", site.redirectUri(p).toString());
        if (p.pkce()) {
            q.put("code_challenge", challenge(verifier));
            q.put("code_challenge_method", "S256");
        }
        String base = p.authorizeUrl().toString();
        return URI.create(base + (base.contains("?") ? "&" : "?") + form(q));
    }

    /**
     * The sign-in {@code state} names, taken: once, whatever comes of it. Null for a state none has (never begun, taken
     * before, given up, of this process's past), one of another provider, one past {@link #TTL_MS}, and one another
     * browser began ({@code binding} not its own).
     */
    @Nullable
    Pending take(String provider, @Nullable String state, @Nullable String binding) {
        if (state == null || !NONCE.matcher(state).matches()) {
            return null;
        }
        Pending p;
        synchronized (pending) {
            p = pending.remove(state);
        }
        if (p == null || !p.provider().equals(provider) || clock.getAsLong() - p.atMs() >= TTL_MS || binding == null
                || !MessageDigest.isEqual(p.binding(), sha256(binding))) {
            return null;
        }
        return p;
    }

    /** The first sign-in of {@code id} at {@code provider}, held for the browser holding {@code binding} until its code. */
    void hold(String provider, Identity id, String binding, String returnTo, String peer) {
        String key = java.util.Objects.requireNonNull(heldKey(binding));
        long now = clock.getAsLong();
        synchronized (held) {
            held.remove(key);
            for (Iterator<Held> it = held.values().iterator(); it.hasNext(); ) {
                Held x = it.next();
                if (now - x.atMs() >= TTL_MS || held.size() >= MAX_PENDING) {
                    it.remove();
                } else {
                    break;
                }
            }
            Held oldest = null;
            int mine = 0;
            for (Held x : held.values()) {
                if (x.peer().equals(peer)) {
                    oldest = oldest == null ? x : oldest;
                    mine++;
                }
            }
            if (mine >= MAX_PENDING_PER_ADDRESS) {
                held.remove(oldest.binding());
            }
            held.put(key, new Held(provider, id, key, returnTo, now, peer, 0));
        }
    }

    /**
     * The sign-in held for the browser holding {@code binding}, taken: once, by the right code. Null for none held for it
     * within {@link #TTL_MS}.
     */
    @Nullable
    Held takeHeld(@Nullable String binding) {
        String key = heldKey(binding);
        if (key == null) {
            return null;
        }
        Held h;
        synchronized (held) {
            h = held.remove(key);
        }
        return h == null || clock.getAsLong() - h.atMs() >= TTL_MS ? null : h;
    }

    /**
     * A wrong invite code given for the sign-in held for the browser holding {@code binding}, which is given up at the
     * {@link #MAX_WRONG}th; false for none held for it.
     */
    boolean wrongCode(@Nullable String binding) {
        String key = heldKey(binding);
        if (key == null) {
            return false;
        }
        synchronized (held) {
            Held h = held.get(key);
            if (h == null || clock.getAsLong() - h.atMs() >= TTL_MS || h.wrong() + 1 >= MAX_WRONG) {
                held.remove(key);
                return h != null && clock.getAsLong() - h.atMs() < TTL_MS;
            }
            held.replace(key, new Held(h.provider(), h.identity(), key, h.returnTo(), h.atMs(), h.peer(), h.wrong() + 1));
            return true;
        }
    }

    private static @Nullable String heldKey(@Nullable String binding) {
        return binding == null || !NONCE.matcher(binding).matches() ? null
                : Base64.getUrlEncoder().withoutPadding().encodeToString(sha256(binding));
    }

    int pending() {
        synchronized (pending) {
            return pending.size();
        }
    }

    /** The code traded for a token at the provider, and the provider's user object read with it. */
    Identity identify(SiteSettings.Provider p, Pending sign, String code) throws Failed {
        Map<String, String> form = new LinkedHashMap<>();
        form.put("grant_type", "authorization_code");
        form.put("code", code);
        form.put("redirect_uri", site.redirectUri(p).toString());
        if (p.pkce()) {
            form.put("code_verifier", sign.verifier());
        }
        String basic = Base64.getEncoder().encodeToString((url(p.clientId()) + ":" + url(p.clientSecret())).getBytes(StandardCharsets.UTF_8));
        JsonNode token = call(HttpRequest.newBuilder(p.tokenUrl())
                .timeout(CALL_TIMEOUT)
                .header("Authorization", "Basic " + basic)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Accept", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(form(form)))
                .build(), "token");
        String access = token.path("access_token").asString("");
        if (access.isEmpty() || !token.path("token_type").asString("").equalsIgnoreCase("bearer")) {
            throw new Failed("the token answer holds no bearer token");
        }
        JsonNode user = call(HttpRequest.newBuilder(p.userUrl())
                .timeout(CALL_TIMEOUT)
                .header("Authorization", "Bearer " + access)
                .header("Accept", "application/json")
                .GET()
                .build(), "user");
        String subject = text(user, p.subjectField());
        if (subject.isEmpty() || subject.length() > 128) {
            throw new Failed("the user object has no " + p.subjectField());
        }
        return new Identity(subject, text(user, p.usernameField()), text(user, p.displayField()), text(user, p.avatarField()));
    }

    private JsonNode call(HttpRequest r, String what) throws Failed {
        HttpResponse<byte[]> a;
        try {
            a = http.send(r, HttpResponse.BodyHandlers.ofByteArray());
        } catch (IOException e) {
            throw new Failed("the provider's " + what + " endpoint could not be reached: " + e.getMessage(), e);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new Failed("interrupted");
        }
        if (a.statusCode() != 200) {
            throw new Failed("the provider's " + what + " endpoint answered " + a.statusCode());
        }
        if (a.body().length > MAX_BODY) {
            throw new Failed("the provider's " + what + " answer is too long");
        }
        try {
            JsonNode n = JSON.readTree(a.body());
            if (n == null || !n.isObject()) {
                throw new Failed("the provider's " + what + " answer is not an object");
            }
            return n;
        } catch (RuntimeException e) {
            throw new Failed("the provider's " + what + " answer is not JSON", e);
        }
    }

    private static String text(JsonNode n, String field) {
        if (field.isEmpty()) {
            return "";
        }
        JsonNode v = n.path(field);
        return v.isString() || v.isNumber() ? v.asString("") : "";
    }

    static String nonce() {
        byte[] b = new byte[32];
        RANDOM.nextBytes(b);
        return Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    /** RFC 7636 §4.2: BASE64URL(SHA256(ASCII(verifier))). */
    static String challenge(String verifier) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(sha256(verifier));
    }

    private static byte[] sha256(String s) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(s.getBytes(StandardCharsets.US_ASCII));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String form(Map<String, String> q) {
        StringBuilder b = new StringBuilder();
        for (Map.Entry<String, String> e : q.entrySet()) {
            b.append(b.isEmpty() ? "" : "&").append(url(e.getKey())).append('=').append(url(e.getValue()));
        }
        return b.toString();
    }

    private static String url(String s) {
        return URLEncoder.encode(s, StandardCharsets.UTF_8);
    }
}
