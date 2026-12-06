package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Launchers;
import fastrsc.backbone.admin.Users;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

/**
 * The launcher's and runners' routes (docs/launcher.md §4.5), served while {@code site.launcher} is on and answering 404
 * {@code not_found} while it is off. A launcher or runner asks for a device code ({@code /device}) and polls with it
 * ({@code /token}); the signed-in user types its user code and approves ({@code /link}) or refuses ({@code /deny}) with
 * the session cookie; once approved the poll gets the session's token, which signs in the launcher's links (docs/bot-
 * transport.md §12.2) and, sent as {@code Authorization: Bearer}, opens this API's reads of the user's characters and the
 * worlds, its own label and its own sign-out, and nothing else of the website. The user lists their sessions ({@code /api/me/sessions})
 * and revokes one with the cookie. Tokens travel in bodies and the header alone; every answer is {@code no-store}.
 */
@RestController
class LauncherEndpoints {

    private static final String BEARER = "Bearer ";

    private final SiteSettings site;
    private final SiteSettings.Launcher launcher;
    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final fastrsc.web.map.WorldsEndpoint listing;

    LauncherEndpoints(SiteSettings site, Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy,
            fastrsc.web.map.WorldsEndpoint listing) {
        this.site = site;
        this.listing = listing;
        this.launcher = site.launcher();
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
    }

    public record DeviceBody(@Nullable String label, @Nullable String kind) {}

    /**
     * A launcher's or runner's device code (RFC 8628 §3.2): {@code {"label", "kind"}} ({@code launcher} or {@code runner},
     * the runner's when left out) answers {@code {"deviceCode", "userCode", "verificationUri", "expiresIn", "interval"}};
     * it shows the page's address and the user code apart, never one address carrying the code, and polls {@code
     * /api/launcher/token} with the device code.
     */
    @PostMapping("/api/launcher/device")
    ResponseEntity<Map<String, Object>> device(@RequestBody(required = false) @Nullable DeviceBody body, HttpServletRequest request) {
        on();
        String peer = map.clientAddress().recorded(request);
        String kind = body == null || body.kind() == null ? "runner" : body.kind();
        Launchers.Device d = backend.call(op -> op.accounts().launchers().device(kind, body == null ? null : body.label(), peer,
                SiteSettings.Launcher.DEVICE_SECONDS * 1000L));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("deviceCode", d.deviceCode());
        o.put("userCode", d.userCode());
        o.put("verificationUri", (site.publicUrl() == null ? "" : strip(site.publicUrl().toString())) + SiteBoot.LINK);
        o.put("expiresIn", SiteSettings.Launcher.DEVICE_SECONDS);
        o.put("interval", SiteSettings.Launcher.POLL_SECONDS);
        return ok(o);
    }

    public record LinkBody(@Nullable String userCode, @Nullable Boolean approve) {}

    /**
     * The signed-in user's look at, then approval of, a sign-in's user code, which they typed: {@code {"userCode", "approve"}} answers
     * {@code {"label", "ip", "ageSeconds"}}: the runner's label, the address it asked from, and how long ago it asked; 404
     * alike for every code no sign-in waits with; 429 after too many of those.
     */
    @PostMapping("/api/launcher/link")
    ResponseEntity<Map<String, Object>> link(@RequestBody(required = false) @Nullable LinkBody body, HttpServletRequest request) {
        on();
        Accounts.MapSession s = session(request);
        String code = body == null ? null : body.userCode();
        boolean approve = body != null && Boolean.TRUE.equals(body.approve());
        Launchers.Pending p = backend.call(op -> op.accounts().launchers().link(s.userId(), code, approve));
        return ok(Map.of("label", p.label(), "ip", p.ip(), "ageSeconds", p.ageMs() / 1000));
    }

    public record DenyBody(@Nullable String userCode) {}

    /**
     * The signed-in user's refusal of a sign-in's user code, which they typed: {@code {"userCode"}} answers {@code {}} and
     * spends the code, whose poll then answers 400 {@code access_denied}; 404 and 429 as {@code /link}'s.
     */
    @PostMapping("/api/launcher/deny")
    ResponseEntity<Map<String, Object>> deny(@RequestBody(required = false) @Nullable DenyBody body, HttpServletRequest request) {
        on();
        Accounts.MapSession s = session(request);
        String code = body == null ? null : body.userCode();
        backend.call(op -> {
            op.accounts().launchers().deny(s.userId(), code);
            return null;
        });
        return ok(Map.of());
    }

    public record TokenBody(@Nullable String deviceCode) {}

    /**
     * A device code's poll: {@code {"deviceCode"}} answers, once approved, {@code {"token", "session": {"id", "label"}}},
     * the session's token, which no other answer carries, and its {@link #legacyNumber}; before, 400 {@code
     * authorization_pending}, {@code slow_down} or {@code expired_token} (RFC 8628 §3.5).
     */
    @PostMapping("/api/launcher/token")
    ResponseEntity<Map<String, Object>> token(@RequestBody(required = false) @Nullable TokenBody body, HttpServletRequest request) {
        on();
        String peer = map.clientAddress().recorded(request);
        String code = body == null ? null : body.deviceCode();
        Launchers.Poll p = backend.call(op -> op.accounts().launchers().poll(code, peer, SiteSettings.Launcher.POLL_SECONDS * 1000L,
                launcher.idleMs()));
        return switch (p) {
            case Launchers.Poll.Approved a -> signedIn(a.session());
            case Launchers.Poll.Pending _ -> StaffErrors.error(400, "authorization_pending", "not approved yet");
            case Launchers.Poll.SlowDown _ -> StaffErrors.error(400, "slow_down", "poll less often");
            case Launchers.Poll.Expired _ -> StaffErrors.error(400, "expired_token", "the code is unknown, lapsed or used");
            case Launchers.Poll.Denied _ -> StaffErrors.error(400, "access_denied", "the sign-in was refused");
        };
    }

    private static ResponseEntity<Map<String, Object>> signedIn(Launchers.SignedIn in) {
        return ok(Map.of("token", in.token(), "session", Map.of("id", legacyNumber(in.handle()), "label", in.label())));
    }

    /**
     * What a launcher or runner shows: the user (its label, and its name as the website shows it: the first provider
     * login's display name, else its username, else the label, so a sign-in approved into another's account shows), its
     * session, the user's characters in every realm, each named by its account and realm, and the worlds as {@code
     * /api/launcher/worlds} gives them. The session's and each character's {@code id} is a {@link #legacyNumber}.
     */
    @GetMapping("/api/launcher/me")
    ResponseEntity<Map<String, Object>> me(HttpServletRequest request) {
        on();
        Launchers.Resolved m = bearer(request);
        Users.User u = backend.call(op -> op.accounts().users().user(m.user()));
        List<Map<String, Object>> characters = new ArrayList<>();
        for (Users.OwnedAccount a : u.accounts()) {
            for (Users.Character c : a.characters()) {
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("id", legacyNumber(c.realm() + "/" + a.name().toLowerCase(java.util.Locale.ROOT)));
                o.put("account", a.name());
                o.put("realm", c.realm());
                o.put("combatLevel", c.combatLevel());
                o.put("totalLevel", c.totalLevel());
                o.put("online", c.online() == null ? null : c.online().world());
                o.put("lastSeenMs", c.lastSeenMs());
                characters.add(o);
            }
        }
        Map<String, Object> o = new LinkedHashMap<>();
        Users.Login first = u.logins().isEmpty() ? null : u.logins().getFirst();
        String name = java.util.stream.Stream.of(first == null ? null : first.displayName(), first == null ? null : first.username(),
                u.label()).filter(s -> s != null && !s.isEmpty()).findFirst().orElse("?");
        o.put("user", Map.of("label", u.label(), "name", name));
        o.put("session", Map.of("id", legacyNumber(m.handle()), "kind", m.kind(), "label", m.label()));
        o.put("characters", characters);
        o.put("worlds", worlds());
        return ok(o);
    }

    /**
     * Every world the launcher may reach, as the launcher polls them: its number, realm, population ({@code players}, null
     * while it is down), whether it is full and {@code link}, the URL of its JVM's link, as {@code /api/worlds} gives them;
     * the worlds of one JVM share a link. A world with none is left out.
     */
    @GetMapping("/api/launcher/worlds")
    ResponseEntity<List<Map<String, Object>>> worlds(HttpServletRequest request) {
        on();
        bearer(request);
        return ok(worlds());
    }

    private List<Map<String, Object>> worlds() {
        List<Map<String, Object>> out = new ArrayList<>();
        for (Map<String, Object> l : listing.listing()) {
            if (l.get("link") == null) {
                continue;
            }
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("world", l.get("world"));
            o.put("realm", l.get("realm"));
            o.put("players", l.get("players"));
            o.put("full", Boolean.TRUE.equals(l.get("full")));
            o.put("link", l.get("link"));
            out.add(o);
        }
        return out;
    }

    public record LabelBody(@Nullable String label) {}

    /**
     * The launcher's or runner's own session called {@code {"label"}} from now, checked as a sign-in's label: answers
     * {@code {"label"}}, the label kept; 400 a label out of shape.
     */
    @PostMapping("/api/launcher/label")
    ResponseEntity<Map<String, Object>> label(@RequestBody(required = false) @Nullable LabelBody body, HttpServletRequest request) {
        on();
        Launchers.Resolved m = bearer(request);
        String label = backend.call(op -> op.accounts().launchers().relabel(m.user(), m.handle(), body == null ? null : body.label()));
        if (label == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        return ok(Map.of("label", label));
    }

    /** The launcher's or runner's own sign-out: its session revoked, the characters it logged in logged out (Accounts#logOut). */
    @PostMapping("/api/launcher/signout")
    ResponseEntity<Map<String, Object>> signOut(HttpServletRequest request) {
        on();
        Launchers.Resolved m = bearer(request);
        boolean revoked = backend.call(op -> op.accounts().launchers().revoke(m.user(), m.handle()));
        return ok(Map.of("revoked", revoked));
    }

    /**
     * One of the signed-in user's launcher or runner sessions, by its handle, revoked, the characters it logged in logged out;
     * 404 for none.
     */
    @PostMapping("/api/me/launchers/{id}/revoke")
    ResponseEntity<Map<String, Object>> revoke(@PathVariable String id, HttpServletRequest request) {
        on();
        Accounts.MapSession s = session(request);
        if (!backend.call(op -> op.accounts().launchers().revoke(s.userId(), id))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such session of yours");
        }
        return ok(Map.of("revoked", true));
    }

    /**
     * {@code key}'s number in a released launcher's {@code id} fields: the first 52 bits of its SHA-256, the same for the
     * same session or character at every call, and no row's id. A released launcher parses a session's and each
     * character's {@code id} as a whole number and fails without one (docs/launcher.md §4.5); this repository's reads neither.
     */
    static long legacyNumber(String key) {
        byte[] h;
        try {
            h = java.security.MessageDigest.getInstance("SHA-256").digest(key.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
        return java.nio.ByteBuffer.wrap(h).getLong() >>> 12;
    }

    private void on() {
        if (!launcher.enabled()) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no launcher here");
        }
    }

    /** The session the request's bearer token names; {@link SiteEndpoints.Unauthorized} for none. */
    private Launchers.Resolved bearer(HttpServletRequest request) {
        String h = request.getHeader(HttpHeaders.AUTHORIZATION);
        if (h == null || !h.startsWith(BEARER)) {
            throw new SiteEndpoints.Unauthorized();
        }
        String token = h.substring(BEARER.length()).strip();
        String peer = map.clientAddress().recorded(request);
        Launchers.Resolved m = backend.call(op -> op.accounts().launchers().resolve(token, peer));
        if (m == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        return m;
    }

    /** The request's website session as the database answers for it now; {@link SiteEndpoints.Unauthorized} for none. */
    private Accounts.MapSession session(HttpServletRequest request) {
        String token = auth.token(request);
        if (token == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        Accounts.MapSession s = backend.call(op -> op.accounts().mapResolve(token, policy));
        if (s == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        return s;
    }

    private static String strip(String url) {
        return url.endsWith("/") ? url.substring(0, url.length() - 1) : url;
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
