package fastrsc.launcher;

import java.io.IOException;
import java.io.InputStream;
import java.net.ConnectException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpConnectTimeoutException;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.Map;

/**
 * The website's routes the launcher calls (docs/launcher.md §4.5): its sign-in (a device code and its polls), the user's characters and the
 * worlds' addresses, its label, its sign-out, the public facts it shows, and the release's files. The session's token goes in the
 * {@code Authorization} header, never a URL; nothing here logs a token.
 *
 * <p>A call rides out a restart of the website: one answered 502, 503 or 504, or whose connection failed, is sent again
 * after 0.5 s, doubling to 4 s, for up to {@link #PATIENCE_MS} in all, and only then fails. A call that is not safe to
 * repeat (a device code issued, a device code's poll, which spends it once approved) is sent again only when its
 * connection was never made, so the website never saw it.
 */
final class SiteApi {

    static final long FIRST_PAUSE_MS = 500;
    static final long LONGEST_PAUSE_MS = 4000;
    static final long PATIENCE_MS = 30_000;

    /** How a request goes out: the HTTP client's, or a test's. */
    interface Transport {
        HttpResponse<InputStream> send(HttpRequest request) throws IOException, InterruptedException;
    }

    /** The time the retries wait on: the system's, or a test's. */
    interface Clock {
        Clock SYSTEM = new Clock() {
            @Override
            public long millis() {
                return System.nanoTime() / 1_000_000;
            }

            @Override
            public void sleep(long millis) throws InterruptedException {
                Thread.sleep(millis);
            }
        };

        long millis();

        void sleep(long millis) throws InterruptedException;
    }

    /** A route's refusal: its status, and the website's error code and message. */
    static final class Failed extends IOException {
        final int status;
        final String code;

        Failed(int status, String code, String message) {
            super(message);
            this.status = status;
            this.code = code;
        }
    }

    /** A character of the user's: its account's name and its realm name it. */
    record Character(String account, String realm, int combatLevel, int totalLevel, Integer online) {}

    /**
     * A world the launcher can reach, and the URL of its JVM's link, which every world of that JVM shares: the launcher
     * keeps one link a URL (docs/launcher-tunnel.md §6).
     */
    record WorldLink(int world, String realm, String link) {}

    /** What {@code /api/launcher/me} answers: the user by the name the website shows them, its session's label, characters, worlds. */
    record Me(String user, String sessionLabel, List<Character> characters, List<WorldLink> worlds) {

        /** The link of world {@code world}'s JVM; null for none. */
        String link(int world) {
            for (WorldLink w : worlds) {
                if (w.world() == world) {
                    return w.link();
                }
            }
            return null;
        }
    }

    /** A world as {@code /api/worlds} lists it. */
    record World(int world, String realm, String name, boolean live, int players, boolean full) {}

    /**
     * A realm as {@code /api/site} names it: its key, its card's label, and whether its worlds take the authentic clients
     * (false where unsaid).
     */
    record Realm(String key, String label, boolean authentic) {}

    final URI site;
    /** The folder the release's manifest is read from (docs/launcher.md §6.1). */
    final URI release;
    /** This machine's label, which a session signed in under another takes at its first read ({@link #me}); null for none. */
    private final String label;
    private final java.util.concurrent.atomic.AtomicBoolean relabelled = new java.util.concurrent.atomic.AtomicBoolean();
    private final HttpClient http;
    private final Transport transport;
    private final Clock clock;

    SiteApi(URI site, URI release) {
        this(site, release, null);
    }

    SiteApi(URI site, URI release, String label) {
        this(site, release, label, null, Clock.SYSTEM);
    }

    SiteApi(URI site, URI release, Transport transport, Clock clock) {
        this(site, release, null, transport, clock);
    }

    /** {@code transport} null for the HTTP client's own. */
    SiteApi(URI site, URI release, String label, Transport transport, Clock clock) {
        this.site = site;
        this.release = release;
        this.label = label;
        this.http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NORMAL).build();
        this.transport = transport != null ? transport : r -> http.send(r, HttpResponse.BodyHandlers.ofInputStream());
        this.clock = clock;
    }

    URI at(String path) {
        String base = site.toString();
        return URI.create((base.endsWith("/") ? base.substring(0, base.length() - 1) : base) + path);
    }

    /** A device code issued: the code polled with, the code the user types, seconds between polls and to its lapse. */
    record Device(String deviceCode, String userCode, long interval, long expiresIn) {}

    /** A device code for this launcher's sign-in, its machine called {@code label}. */
    Device device(String label) throws IOException {
        Map<String, Object> o = post("/api/launcher/device", null, Map.of("label", label, "kind", "launcher"), false);
        return new Device(Json.string(o, "deviceCode"), Json.string(o, "userCode"), Json.number(o, "interval"),
                Json.number(o, "expiresIn"));
    }

    /**
     * A poll of device code {@code deviceCode}: the session's token and label once approved; before, a {@link
     * Failed} whose code is {@code authorization_pending}, {@code slow_down} or {@code expired_token}.
     */
    MachineStore.Machine poll(String deviceCode) throws IOException {
        Map<String, Object> o = post("/api/launcher/token", null, Map.of("deviceCode", deviceCode), false);
        Map<String, Object> m = Json.map(o, "session");
        return new MachineStore.Machine(site.toString(), Json.string(o, "token"), Json.string(m, "label"));
    }

    Me me(String token) throws IOException {
        Map<String, Object> o = get("/api/launcher/me", token);
        Me me = me(o);
        String sessionLabel = me.sessionLabel();
        if (label != null && !label.equals(sessionLabel) && relabelled.compareAndSet(false, true)) {
            try {
                sessionLabel = Json.string(post("/api/launcher/label", token, Map.of("label", label), true), "label");
            } catch (IOException e) {
                // the session keeps the label it has until the launcher's next start
            }
        }
        return new Me(me.user(), sessionLabel, me.characters(), me.worlds());
    }

    /** {@code /api/launcher/me}'s answer read. */
    static Me me(Map<String, Object> o) {
        List<Character> characters = new java.util.ArrayList<>();
        for (Map<String, Object> c : Json.maps(o, "characters")) {
            Object online = c.get("online");
            characters.add(new Character(Json.string(c, "account"), Json.string(c, "realm"),
                    (int) Json.number(c, "combatLevel"), (int) Json.number(c, "totalLevel"),
                    online instanceof Long l ? Integer.valueOf(l.intValue()) : null));
        }
        List<WorldLink> worlds = new java.util.ArrayList<>();
        for (Map<String, Object> w : Json.maps(o, "worlds")) {
            worlds.add(new WorldLink((int) Json.number(w, "world"), Json.stringOr(w, "realm", ""), Json.string(w, "link")));
        }
        return new Me(Json.string(Json.map(o, "user"), "name"), Json.string(Json.map(o, "session"), "label"), characters, worlds);
    }

    void signOut(String token) throws IOException {
        post("/api/launcher/signout", token, Map.of(), true);
    }

    List<World> worlds() throws IOException {
        return worlds(Json.parse(text(send(HttpRequest.newBuilder(at("/api/worlds")).GET(), null, true))));
    }

    /** {@code /api/worlds}' answer read. */
    static List<World> worlds(Object v) {
        List<World> out = new java.util.ArrayList<>();
        if (v instanceof List<?> l) {
            for (Object o : l) {
                if (o instanceof Map<?, ?> raw) {
                    @SuppressWarnings("unchecked")
                    Map<String, Object> w = (Map<String, Object>) raw;
                    out.add(new World((int) Json.number(w, "world"), Json.stringOr(w, "realm", ""), Json.stringOr(w, "name", ""),
                            Boolean.TRUE.equals(w.get("live")), w.get("players") instanceof Long p ? p.intValue() : 0,
                            Boolean.TRUE.equals(w.get("full"))));
                }
            }
        }
        return out;
    }

    List<Realm> realms() throws IOException {
        return realms(get("/api/site", null));
    }

    /** {@code /api/site}'s realms read. */
    static List<Realm> realms(Map<String, Object> o) {
        List<Realm> out = new java.util.ArrayList<>();
        for (Map<String, Object> r : Json.maps(o, "realms")) {
            out.add(new Realm(Json.string(r, "realm"), Json.stringOr(r, "label", ""),
                    Boolean.TRUE.equals(r.get("authenticClients"))));
        }
        return out;
    }

    /** A file beside the manifest (the manifest, its signature) by its name, its bytes; at most {@code max}. */
    byte[] download(String path, long max) throws IOException {
        HttpResponse<InputStream> r = send(HttpRequest.newBuilder(release.resolve(path)).GET(), null, true);
        try (InputStream in = r.body()) {
            byte[] b = in.readNBytes((int) Math.min(Integer.MAX_VALUE - 8, max + 1));
            if (b.length > max) {
                throw new IOException(path + " is larger than " + max + " bytes");
            }
            return b;
        }
    }

    /**
     * Where {@code a} is (docs/launcher.md §6.1): read from a GitHub repository's latest release
     * ({@code <repo>/releases/latest/download/}), the asset of the manifest's own tag ({@code <repo>/releases/download/<tag>/}),
     * so a newer release landing meanwhile mixes nothing in; read from any other folder, beside the manifest.
     */
    URI file(Release.Artifact a) {
        String base = release.toString();
        String latest = "/releases/latest/download/";
        URI dir = base.endsWith(latest)
                ? URI.create(base.substring(0, base.length() - latest.length()) + "/releases/download/" + a.tag() + "/")
                : release;
        return dir.resolve(a.asset());
    }

    /** A download's bytes so far, of its {@code total}. */
    interface Progress {
        Progress NONE = (done, total) -> {};

        void at(long done, long total);
    }

    void downloadTo(Release.Artifact a, Path to) throws IOException {
        downloadTo(a, to, Progress.NONE);
    }

    /**
     * A file of the release streamed into {@code to}, at most the size the manifest signed: a longer answer is refused
     * once it passes it, so a server cannot fill the disk. {@code progress} hears each block written.
     */
    void downloadTo(Release.Artifact a, Path to, Progress progress) throws IOException {
        HttpResponse<InputStream> r;
        try {
            r = http.send(HttpRequest.newBuilder(file(a)).timeout(Duration.ofMinutes(30)).GET().build(),
                    HttpResponse.BodyHandlers.ofInputStream());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        }
        try (InputStream in = r.body()) {
            if (r.statusCode() != 200) {
                throw new Failed(r.statusCode(), "download", a.asset() + ": HTTP " + r.statusCode());
            }
            try (var out = java.nio.file.Files.newOutputStream(to)) {
                byte[] buf = new byte[64 * 1024];
                long total = 0;
                for (int n; (n = in.read(buf)) > 0; ) {
                    total += n;
                    if (total > a.size()) {
                        throw new IOException(a.asset() + " is larger than the release's " + a.size() + " bytes");
                    }
                    out.write(buf, 0, n);
                    progress.at(total, a.size());
                }
            }
        }
    }

    private Map<String, Object> get(String path, String token) throws IOException {
        return Json.object(text(send(HttpRequest.newBuilder(at(path)).GET(), token, true)));
    }

    private Map<String, Object> post(String path, String token, Map<String, Object> body, boolean repeatable)
            throws IOException {
        return Json.object(text(send(HttpRequest.newBuilder(at(path)).header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(Json.write(body))), token, repeatable)));
    }

    /**
     * The request's 2xx answer, sent again as the class says through a restart; else its last failure. {@code repeatable}
     * says whether the website may see it twice.
     */
    private HttpResponse<InputStream> send(HttpRequest.Builder b, String token, boolean repeatable) throws IOException {
        b.timeout(Duration.ofSeconds(30)).header("Accept", "application/json");
        if (token != null) {
            b.header("Authorization", "Bearer " + token);
        }
        HttpRequest request = b.build();
        long start = clock.millis();
        long pause = FIRST_PAUSE_MS;
        while (true) {
            IOException failure;
            boolean again;
            try {
                HttpResponse<InputStream> r = transport.send(request);
                if (r.statusCode() / 100 == 2) {
                    return r;
                }
                failure = failed(r);
                again = repeatable && (r.statusCode() == 502 || r.statusCode() == 503 || r.statusCode() == 504);
            } catch (ConnectException | HttpConnectTimeoutException e) {
                failure = e;
                again = true;
            } catch (IOException e) {
                failure = e;
                again = repeatable;
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
            if (!again || clock.millis() - start + pause > PATIENCE_MS) {
                throw failure;
            }
            try {
                clock.sleep(pause);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
            pause = Math.min(pause * 2, LONGEST_PAUSE_MS);
        }
    }

    /** A refusal's status and the website's error code and message, or the status alone. */
    private static Failed failed(HttpResponse<InputStream> r) throws IOException {
        String body;
        try (InputStream in = r.body()) {
            body = new String(in.readNBytes(64 * 1024), StandardCharsets.UTF_8);
        }
        String code = "http_" + r.statusCode();
        String message = "HTTP " + r.statusCode();
        try {
            Map<String, Object> e = Json.object(body);
            code = Json.stringOr(e, "error", code);
            message = Json.stringOr(e, "message", message);
        } catch (IllegalArgumentException e) {
            // not the website's JSON error: the status says it
        }
        return new Failed(r.statusCode(), code, message);
    }

    private static String text(HttpResponse<InputStream> r) throws IOException {
        try (InputStream in = r.body()) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }
}
