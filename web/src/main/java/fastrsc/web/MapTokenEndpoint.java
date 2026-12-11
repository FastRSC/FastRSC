package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.map.MapToken;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.MapTokens;
import fastrsc.web.map.StaffAuth;
import fastrsc.web.map.StaffLogins;
import jakarta.servlet.http.HttpServletRequest;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;
import tools.jackson.databind.JsonNode;

/**
 * {@code POST /api/map/token} {@code {"realm", "follow"?, "fresh"?}}: a token to read the realm's worlds with over their
 * JVMs' links (docs/2026-11-24-world-map.md §7.2), {@code {"token", "expires"}} (epoch s). A visitor signed out is given
 * the public's; a signed-in player its characters' ({@code owner}); staff the staff view their group's capabilities allow
 * ({@code staff}). A token of a session names it and when the logins last answered for it, which the worlds hold it to;
 * {@code "fresh": true} has the logins asked first, as a page does after a world ended its link for its session's news.
 * {@code follow} names a character whose live record the token may follow, a staff read authorised and recorded by the
 * admin module ({@code character_live}: 403 below {@code character}, 404 for a character the realm has not), asked again
 * at most each {@link #AUTHORISED_FOR_NANOS} for one session, group and character, as the page renews its token every
 * minute. A token of a session the logins answered for within {@link StaffAuth#current}, of a user not banned, names
 * in {@code ctl} the characters its link may play from the map (docs/2026-11-24-world-map.md §7.8): an owner's its
 * characters, a staff member's their own, never one they follow; a View as tab's session is the viewed login's, whose
 * characters it names. A deliberate deviation (design §2, D-map-control). 404 for a realm the map has not. At most {@link SiteSettings.MapTokenLimits#perAddress} a minute of a client
 * address and {@link SiteSettings.MapTokenLimits#perLogin} of a login ({@link RateLimit}), then 429 {@code rate_limited}.
 */
@RestController
class MapTokenEndpoint {

    /** How long a follow's authorising holds for the same session and group. */
    static final long AUTHORISED_FOR_NANOS = TimeUnit.MINUTES.toNanos(30);

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final MapTokens tokens;
    /** The tokens minted, counted by client address, and by login. */
    private final RateLimit perAddress;

    private final RateLimit perLogin;
    /** Each follow authorised, by session, group, realm and name: when ({@link System#nanoTime}). */
    private final Map<String, Long> authorised = new ConcurrentHashMap<>();

    MapTokenEndpoint(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, MapTokens tokens,
            SiteSettings site) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.tokens = tokens;
        SiteSettings.MapTokenLimits l = site.mapTokens();
        this.perAddress = new RateLimit(map.clientAddress(), System::currentTimeMillis, l.perAddress(), l.perAddress());
        this.perLogin = new RateLimit(map.clientAddress(), System::currentTimeMillis, l.perLogin(), l.perLogin());
    }

    @PostMapping("/api/map/token")
    ResponseEntity<Map<String, Object>> token(@RequestBody(required = false) @Nullable JsonNode body, HttpServletRequest request) {
        String realm = body == null ? "" : body.path("realm").asString("");
        String follow = body == null ? "" : body.path("follow").asString("");
        boolean fresh = body != null && body.path("fresh").asBoolean(false);
        long wait = perAddress.admit(map.clientAddress().of(request), true);
        if (wait > 0) {
            return limited(wait);
        }
        if (map.realms().stream().noneMatch(r -> r.key().equals(realm))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no realm " + realm);
        }
        StaffAuth.Session session = fresh ? auth.checked(auth.token(request)) : auth.session(request);
        StaffLogins.Login login = session == null ? null : session.login();
        if (login != null) {
            wait = perLogin.admit(login.username(), true);
            if (wait > 0) {
                return limited(wait);
            }
        }
        MapTokens.Minted minted;
        if (login == null) {
            if (!follow.isEmpty()) {
                throw new SiteEndpoints.Unauthorized();
            }
            minted = tokens.mint(realm, MapToken.Audience.PUBLIC, null, List.of(), null, -1, List.of(), List.of(), null);
        } else if (!login.staff()) {
            if (!follow.isEmpty()) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "staff only");
            }
            minted = tokens.mint(realm, MapToken.Audience.OWNER, login.username(), login.characters(), null, -1, List.of(),
                    control(session), session);
        } else {
            if (!follow.isEmpty()) {
                authorise(session.token(), login.group(), realm, follow, request);
            }
            minted = tokens.mint(realm, MapToken.Audience.STAFF, login.username(), login.characters(), login.reads(),
                    login.group(), follow.isEmpty() ? List.of() : List.of(follow), control(session), session);
        }
        if (session != null) {
            auth.mapped(session, minted.expires() * 1000);
        }
        return ResponseEntity.ok().cacheControl(CacheControl.noStore())
                .body(Map.of("token", minted.token(), "expires", minted.expires()));
    }

    /**
     * The characters a token of {@code session} may play from the map: the login's own, as the logins last answered for
     * it, unless that answer is not current or its user is banned. A deliberate deviation (design §2, D-map-control).
     */
    private List<String> control(StaffAuth.Session session) {
        StaffLogins.Login login = session.login();
        return login.banned() || !auth.current(session) ? List.of() : login.characters();
    }

    private static ResponseEntity<Map<String, Object>> limited(long waitMs) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", "rate_limited");
        o.put("message", "too many requests: try again shortly");
        return ResponseEntity.status(429).header(HttpHeaders.RETRY_AFTER, String.valueOf((waitMs + 999) / 1000))
                .header(HttpHeaders.CACHE_CONTROL, "no-store").body(o);
    }

    private void authorise(String session, int group, String realm, String name, HttpServletRequest request) {
        long now = System.nanoTime();
        authorised.values().removeIf(at -> now - at > AUTHORISED_FOR_NANOS);
        String key = session + "\n" + group + "\n" + realm + "\n" + name;
        if (authorised.containsKey(key)) {
            return;
        }
        String peer = map.clientAddress().recorded(request);
        backend.call(op -> {
            StaffActor a = op.accounts().staffActor(session, peer, policy);
            return op.accounts().staffReads().characterOnline(a, name, realm);
        });
        authorised.put(key, now);
    }
}
