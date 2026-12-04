package fastrsc.launcher;

import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.Map;

/**
 * The website's routes the launcher calls (docs/launcher.md §4.5): its sign-in (a device code and its polls), the user's characters and the
 * worlds' addresses, its sign-out, the public facts it shows, and the release's files. The session's token goes in the
 * {@code Authorization} header, never a URL; nothing here logs a token.
 */
final class SiteApi {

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
     * A world the launcher can reach: its address, and its JVM's link ({@code link}, the address where the website names
     * none), which every world of that JVM shares (docs/launcher-tunnel.md §6).
     */
    record WorldAddress(int world, String realm, String address, String link) {}

    /** What {@code /api/launcher/me} answers: the user by the name the website shows them, its session's label, characters, worlds. */
    record Me(String user, String sessionLabel, List<Character> characters, List<WorldAddress> worlds) {

        /** The address of world {@code world} for the clients; null for none. */
        String address(int world) {
            for (WorldAddress w : worlds) {
                if (w.world() == world) {
                    return w.address();
                }
            }
            return null;
        }

        /** The link of world {@code world}'s JVM; null for none. */
        String link(int world) {
            for (WorldAddress w : worlds) {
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
    private final HttpClient http;

    SiteApi(URI site, URI release) {
        this.site = site;
        this.release = release;
        this.http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NORMAL).build();
    }

    URI at(String path) {
        String base = site.toString();
        return URI.create((base.endsWith("/") ? base.substring(0, base.length() - 1) : base) + path);
    }

    /** A device code issued: the code polled with, the code the user types, seconds between polls and to its lapse. */
    record Device(String deviceCode, String userCode, long interval, long expiresIn) {}

    /** A device code for this launcher's sign-in, its machine called {@code label}. */
    Device device(String label) throws IOException {
        Map<String, Object> o = post("/api/launcher/device", null, Map.of("label", label, "kind", "launcher"));
        return new Device(Json.string(o, "deviceCode"), Json.string(o, "userCode"), Json.number(o, "interval"),
                Json.number(o, "expiresIn"));
    }

    /**
     * A poll of device code {@code deviceCode}: the session's token and label once approved; before, a {@link
     * Failed} whose code is {@code authorization_pending}, {@code slow_down} or {@code expired_token}.
     */
    MachineStore.Machine poll(String deviceCode) throws IOException {
        Map<String, Object> o = post("/api/launcher/token", null, Map.of("deviceCode", deviceCode));
        Map<String, Object> m = Json.map(o, "session");
        return new MachineStore.Machine(site.toString(), Json.string(o, "token"), Json.string(m, "label"));
    }

    Me me(String token) throws IOException {
        Map<String, Object> o = get("/api/launcher/me", token);
        List<Character> characters = new java.util.ArrayList<>();
        for (Map<String, Object> c : Json.maps(o, "characters")) {
            Object online = c.get("online");
            characters.add(new Character(Json.string(c, "account"), Json.string(c, "realm"),
                    (int) Json.number(c, "combatLevel"), (int) Json.number(c, "totalLevel"),
                    online instanceof Long l ? Integer.valueOf(l.intValue()) : null));
        }
        List<WorldAddress> worlds = new java.util.ArrayList<>();
        for (Map<String, Object> w : Json.maps(o, "worlds")) {
            String address = Json.string(w, "address");
            worlds.add(new WorldAddress((int) Json.number(w, "world"), Json.stringOr(w, "realm", ""), address,
                    Json.stringOr(w, "link", address)));
        }
        Map<String, Object> session = Json.map(o, "session");
        return new Me(Json.string(Json.map(o, "user"), "name"), Json.string(session, "label"), characters, worlds);
    }

    void signOut(String token) throws IOException {
        post("/api/launcher/signout", token, Map.of());
    }

    List<World> worlds() throws IOException {
        Object v = Json.parse(text(send(HttpRequest.newBuilder(at("/api/worlds")).GET(), null)));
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
        Map<String, Object> o = get("/api/site", null);
        List<Realm> out = new java.util.ArrayList<>();
        for (Map<String, Object> r : Json.maps(o, "realms")) {
            out.add(new Realm(Json.string(r, "realm"), Json.stringOr(r, "label", ""),
                    Boolean.TRUE.equals(r.get("authenticClients"))));
        }
        return out;
    }

    /** A file beside the manifest (the manifest, its signature) by its name, its bytes; at most {@code max}. */
    byte[] download(String path, long max) throws IOException {
        HttpResponse<InputStream> r = send(HttpRequest.newBuilder(release.resolve(path)).GET(), null);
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
        return Json.object(text(send(HttpRequest.newBuilder(at(path)).GET(), token)));
    }

    private Map<String, Object> post(String path, String token, Map<String, Object> body) throws IOException {
        return Json.object(text(send(HttpRequest.newBuilder(at(path)).header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(Json.write(body))), token)));
    }

    private HttpResponse<InputStream> send(HttpRequest.Builder b, String token) throws IOException {
        b.timeout(Duration.ofSeconds(30)).header("Accept", "application/json");
        if (token != null) {
            b.header("Authorization", "Bearer " + token);
        }
        HttpResponse<InputStream> r;
        try {
            r = http.send(b.build(), HttpResponse.BodyHandlers.ofInputStream());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        }
        if (r.statusCode() / 100 != 2) {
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
            throw new Failed(r.statusCode(), code, message);
        }
        return r;
    }

    private static String text(HttpResponse<InputStream> r) throws IOException {
        try (InputStream in = r.body()) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }
}
