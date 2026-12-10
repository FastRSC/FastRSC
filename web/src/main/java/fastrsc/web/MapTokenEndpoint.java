package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.map.MapToken;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.MapTokens;
import fastrsc.web.map.StaffAuth;
import fastrsc.web.map.StaffLogins;
import jakarta.servlet.http.HttpServletRequest;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import org.springframework.http.CacheControl;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;
import tools.jackson.databind.JsonNode;

/**
 * {@code POST /api/map/token} {@code {"realm", "follow"?}}: a token to read the realm's worlds with over their JVMs' links
 * (docs/2026-11-24-world-map.md §7.2), {@code {"token", "expires"}} (epoch s). A visitor signed out is given the
 * public's; a signed-in player its characters' ({@code owner}); staff the staff view their group's capabilities allow
 * ({@code staff}). {@code follow} names a character whose live record the token may follow, a staff read authorised and
 * recorded by the admin module ({@code character_live}: 403 below {@code character}, 404 for a character the realm has
 * not), asked again at most each {@link #AUTHORISED_FOR_NANOS} for one session, group and character, as the page renews
 * its token every minute. 404 for a realm the map has not.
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
    /** Each follow authorised, by session, group, realm and name: when ({@link System#nanoTime}). */
    private final Map<String, Long> authorised = new ConcurrentHashMap<>();

    MapTokenEndpoint(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, MapTokens tokens) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.tokens = tokens;
    }

    @PostMapping("/api/map/token")
    ResponseEntity<Map<String, Object>> token(@RequestBody(required = false) @Nullable JsonNode body, HttpServletRequest request) {
        String realm = body == null ? "" : body.path("realm").asString("");
        String follow = body == null ? "" : body.path("follow").asString("");
        if (map.realms().stream().noneMatch(r -> r.key().equals(realm))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no realm " + realm);
        }
        StaffAuth.Session session = auth.session(request);
        StaffLogins.Login login = session == null ? null : session.login();
        String token;
        if (login == null) {
            if (!follow.isEmpty()) {
                throw new SiteEndpoints.Unauthorized();
            }
            token = tokens.mint(realm, MapToken.Audience.PUBLIC, null, List.of(), null, -1, List.of());
        } else if (!login.staff()) {
            if (!follow.isEmpty()) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "staff only");
            }
            token = tokens.mint(realm, MapToken.Audience.OWNER, login.username(), login.characters(), null, -1, List.of());
        } else {
            if (!follow.isEmpty()) {
                authorise(session.token(), login.group(), realm, follow, request);
            }
            token = tokens.mint(realm, MapToken.Audience.STAFF, login.username(), login.characters(), login.reads(),
                    login.group(), follow.isEmpty() ? List.of() : List.of(follow));
        }
        long expires = System.currentTimeMillis() / 1000 + MapToken.LIFETIME_S;
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(Map.of("token", token, "expires", expires));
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
