package fastrsc.web.map;

import jakarta.servlet.http.HttpServletRequest;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseCookie;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * Logging in to the map: {@code POST /api/auth/login} with {@code {"username", "password"}} sets the session cookie
 * (401 for a login the logins do not take, 429 after too many, 503 while they cannot be reached), ending
 * the session of any cookie the request already carried; {@code POST /api/auth/logout} ends it and drops the cookie;
 * and {@code GET /api/auth/status} says whether the viewer is logged in, and as whom, as the logins answer now,
 * setting the cookie again with the session's renewed end, or dropping one the API holds no session for; 503, the
 * cookie left as it is, when the API cannot be asked about the cookie's session and no answer of its is held.
 *
 * <p>The cookie, {@link StaffAuth#cookie} ({@code session_cookie}), holds the session's token: {@code HttpOnly}, {@code SameSite=Lax}, {@code
 * Path=/}, {@code Max-Age} until the session's end, and {@code Secure} as {@link MapSettings.CookieSecure} says. The
 * page never sees the token, and no other part of a request is read for one.
 *
 * <p>Each answer is {@code {"authed", "authEnabled", "username", "staff", "characters", "unchecked"}}, live-map's own
 * shape with the name added, whether the session is staff's, the names of the characters it owns, and, false here,
 * whether a login could not be checked ({@link MapStream}'s first event sets it).
 *
 * <p>A page carries its selected player across logging in and out: {@code GET /api/auth/player?world=&public=} gives
 * a staff member the key staff hold the player under whom the public knows by that id, and {@code GET
 * /api/auth/public-id?world=&key=}, asked while still logged in as part of logging out, the public id of the player
 * staff hold under that key, only while the public is shown that player. Each answers {@code {"key"}} or {@code
 * {"id"}}, 404 for none, and 401 to a viewer not logged in as staff: nobody else learns which id is whose.
 */
@RestController
@RequestMapping("/api/auth")
public class AuthEndpoints {

    private final StaffAuth auth;
    private final MapSettings settings;
    private final WorldHub hub;

    public AuthEndpoints(StaffAuth auth, MapSettings settings, WorldHub hub) {
        this.auth = auth;
        this.settings = settings;
        this.hub = hub;
    }

    public record LoginRequest(
            @Nullable String username, @Nullable String password) {}

    @PostMapping("/login")
    public ResponseEntity<Map<String, Object>> login(
            @RequestBody(required = false) @Nullable LoginRequest body, HttpServletRequest request) {
        String name = body == null ? null : body.username();
        String password = body == null ? null : body.password();
        if (name == null || name.isBlank() || password == null || password.isEmpty()) {
            return ResponseEntity.status(401).body(answer(null));
        }
        StaffAuth.Result r = auth.login(
                name, password, settings.clientAddress().recorded(request), request.getHeader(HttpHeaders.USER_AGENT));
        return switch (r.outcome()) {
            case IN -> {
                StaffAuth.Session s = java.util.Objects.requireNonNull(r.session());
                String before = auth.token(request);
                if (before != null && !before.equals(s.token())) {
                    auth.logout(before);
                }
                yield ResponseEntity.ok()
                        .header(HttpHeaders.SET_COOKIE, cookies(request, s))
                        .body(answer(s));
            }
            case DENIED -> ResponseEntity.status(401).body(answer(null));
            case TOO_MANY_GUESSES -> ResponseEntity.status(429).body(answer(null));
            case UNREACHABLE -> ResponseEntity.status(503).body(answer(null));
        };
    }

    @PostMapping("/logout")
    public ResponseEntity<Map<String, Object>> logout(HttpServletRequest request) {
        auth.logout(auth.token(request));
        return ResponseEntity.ok()
                .header(HttpHeaders.SET_COOKIE, cookies(request, null))
                .body(answer(null));
    }

    @GetMapping("/player")
    public ResponseEntity<Map<String, Object>> player(
            @RequestParam int world, @RequestParam("public") long publicId, HttpServletRequest request) {
        StaffAuth.Session s = auth.session(request);
        if (!staff(s)) {
            return ResponseEntity.status(401).build();
        }
        long key = hub.staffKeyOf(world, publicId, ViewScope.staff(s.login()).rows());
        return key < 0 ? ResponseEntity.notFound().build() : ResponseEntity.ok(Map.of("key", key));
    }

    @GetMapping("/public-id")
    public ResponseEntity<Map<String, Object>> publicId(
            @RequestParam int world, @RequestParam long key, HttpServletRequest request) {
        StaffAuth.Session s = auth.session(request);
        if (!staff(s)) {
            return ResponseEntity.status(401).build();
        }
        long id = hub.publicIdOf(world, key, ViewScope.staff(s.login()).rows());
        return id < 0 ? ResponseEntity.notFound().build() : ResponseEntity.ok(Map.of("id", id));
    }

    @GetMapping("/status")
    public ResponseEntity<Map<String, Object>> status(HttpServletRequest request) {
        String token = auth.token(request);
        StaffAuth.Check check = auth.check(token);
        if (check.unknown()) {
            return ResponseEntity.status(503).build();
        }
        StaffAuth.Session s = check.session();
        ResponseEntity.BodyBuilder ok = ResponseEntity.ok();
        if (s != null || auth.refused(token)) {
            ok.header(HttpHeaders.SET_COOKIE, cookies(request, s));
        }
        return ok.body(answer(s));
    }

    /**
     * The cookie of session {@code s}, or the cookie dropped for null; and each cookie of a former name the request
     * carried dropped, so a browser moves to the cookie's name at its first answer.
     */
    public String[] cookies(HttpServletRequest request, StaffAuth.@Nullable Session s) {
        java.util.List<String> out = new java.util.ArrayList<>();
        if (s != null) {
            long left = s.expiresMs() - System.currentTimeMillis();
            out.add(cookie(request, auth.cookie(), s.token(), Duration.ofMillis(Math.max(0, left))));
        } else {
            out.add(cookie(request, auth.cookie(), "", Duration.ZERO));
        }
        for (String former : auth.formerCookiesToDrop(request)) {
            out.add(cookie(request, former, "", Duration.ZERO));
        }
        return out.toArray(String[]::new);
    }

    private String cookie(HttpServletRequest request, String name, String value, Duration maxAge) {
        return ResponseCookie.from(name, value)
                .httpOnly(true)
                .secure(secure(request))
                .sameSite("Lax")
                .path("/")
                .maxAge(Duration.ofSeconds(maxAge.toSeconds()))
                .build()
                .toString();
    }

    /** Whether the request's cookies are set {@code Secure}, as {@link MapSettings.CookieSecure} says. */
    public boolean secure(HttpServletRequest request) {
        return switch (settings.secureCookie()) {
            case ALWAYS -> true;
            case NEVER -> false;
            case AUTO -> request.isSecure() || settings.clientAddress().forwardedHttps(request);
        };
    }

    private static boolean staff(StaffAuth.@Nullable Session s) {
        return s != null && s.login().staff();
    }

    private static Map<String, Object> answer(StaffAuth.@Nullable Session s) {
        return answerFor(s != null ? s.login() : null, false);
    }

    /**
     * The answer for login {@code l}, logged out for null: the status's, and the socket's {@code session}; {@code
     * unchecked} when there may be a login the logins could not be asked about.
     */
    static Map<String, Object> answerFor(StaffLogins.@Nullable Login l, boolean unchecked) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("authed", l != null);
        o.put("authEnabled", true);
        o.put("username", l != null ? l.username() : null);
        o.put("staff", l != null && l.staff());
        o.put("characters", l != null ? l.characters() : java.util.List.of());
        o.put("unchecked", unchecked);
        return o;
    }
}
