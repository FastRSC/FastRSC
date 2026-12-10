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
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * The map's session, which a provider's sign-in starts ({@code fastrsc.web.OAuthEndpoints}): {@code POST
 * /api/auth/logout} ends it and drops the cookie;
 * and {@code GET /api/auth/status} says whether the viewer is logged in, and as whom, as the logins answer now,
 * setting the cookie again with the session's renewed end, or dropping one the API holds no session for; 503, the
 * cookie left as it is, when the API cannot be asked about the cookie's session and no answer of its is held.
 *
 * <p>The cookie, {@link StaffAuth#cookie} ({@code session_cookie}), holds the session's token: {@code HttpOnly}, {@code SameSite=Lax}, {@code
 * Path=/}, {@code Max-Age} until the session's end, and {@code Secure} as {@link MapSettings.CookieSecure} says. The
 * page never sees the token, and no other part of a request is read for one but a View as tab's {@link
 * StaffAuth#HEADER}, whose session is the tab's alone: its logout ends that session, and neither answer sets or drops
 * the cookie.
 *
 * <p>Each answer is {@code {"authed", "authEnabled", "username", "staff", "characters", "unchecked", "viewAsUntil"}},
 * live-map's own shape with the name added, whether the session is staff's, the names of the characters it owns,
 * whether a login could not be checked (false here; {@link #sessionOf} sets it), and when a View as session ends (epoch
 * ms; null for any other).
 */
@RestController
@RequestMapping("/api/auth")
public class AuthEndpoints {

    private final StaffAuth auth;
    private final MapSettings settings;

    public AuthEndpoints(StaffAuth auth, MapSettings settings) {
        this.auth = auth;
        this.settings = settings;
    }

    @PostMapping("/logout")
    public ResponseEntity<Map<String, Object>> logout(HttpServletRequest request) {
        auth.logout(auth.token(request));
        ResponseEntity.BodyBuilder ok = ResponseEntity.ok();
        for (String c : cookies(request, null)) {
            ok.header(HttpHeaders.SET_COOKIE, c);
        }
        return ok.body(answer(null));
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
            for (String c : cookies(request, s)) {
                ok.header(HttpHeaders.SET_COOKIE, c);
            }
        }
        return ok.body(answer(s));
    }

    /**
     * The answer for the request's session, as the status gives it, for a page's boot block: never refused, the public's
     * with {@code unchecked} set while the API cannot be asked about the cookie's session.
     */
    public Map<String, Object> sessionOf(HttpServletRequest request) {
        String token = auth.token(request);
        StaffAuth.Check c = auth.check(token);
        StaffAuth.Session s = c.session();
        return answerFor(s, s == null && c.unknown() && token != null);
    }

    /**
     * The cookie of session {@code s}, or the cookie dropped for null; and each cookie of a former name the request
     * carried dropped, so a browser moves to the cookie's name at its first answer. None for a View as tab's request
     * ({@link StaffAuth#tabScoped}): the cookie is the browser's sign-in, never the tab's.
     */
    public String[] cookies(HttpServletRequest request, StaffAuth.@Nullable Session s) {
        if (StaffAuth.tabScoped(request)) {
            return new String[0];
        }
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

    private static Map<String, Object> answer(StaffAuth.@Nullable Session s) {
        return answerFor(s, false);
    }

    /**
     * The answer for session {@code s}, logged out for null; {@code unchecked} when there may be a login the logins could
     * not be asked about.
     */
    static Map<String, Object> answerFor(StaffAuth.@Nullable Session s, boolean unchecked) {
        StaffLogins.Login l = s != null ? s.login() : null;
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("authed", l != null);
        o.put("authEnabled", true);
        o.put("username", l != null ? l.username() : null);
        o.put("staff", l != null && l.staff());
        o.put("characters", l != null ? l.characters() : java.util.List.of());
        o.put("unchecked", unchecked);
        o.put("viewAsUntil", l != null && l.viewAs() ? s.expiresMs() : null);
        return o;
    }
}
