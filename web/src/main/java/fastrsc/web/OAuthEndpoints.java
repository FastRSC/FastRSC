package fastrsc.web;

import fastrsc.backbone.admin.Users;
import fastrsc.web.map.AuthEndpoints;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import fastrsc.web.map.StaffLogins;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServletRequest;
import java.net.URI;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseCookie;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * Signing in with a provider ({@link SiteSettings}, Discord): {@code GET /api/auth/oauth/<provider>/start?return=<path>}
 * sends the browser to the provider to grant {@code identify}, and {@code GET /api/auth/oauth/<provider>/callback} takes
 * it back, its first sign-in making the user ({@link Users#signIn}), and starts a website session (the session cookie,
 * the request's own session ended, a new token every time), then sends the browser to the
 * path it began on. Every outcome is a redirect to a path of the site, the callback's with {@code login=<outcome>}
 * added: {@code ok}, {@code denied} (the person refused the grant), {@code expired} (a state no sign-in of this
 * browser's holds: never begun, used before, older than ten minutes, begun before a restart), {@code failed} (the
 * provider's answer could not be used), {@code refused} (the logins took no session) and {@code unavailable} (the
 * database could not be reached).
 *
 * <p>While the settings name invite codes ({@code site.invite_codes}), a first sign-in makes no user by itself: the
 * callback holds who the provider proved for this browser ({@link OAuth#hold}) and sends it to {@code
 * /login?login=invite&return=<path>}, which asks the code; {@code POST /api/auth/oauth/invite} {@code {code}} with the
 * right one makes the user and starts the session, answering {@code {to}}, the path with {@code login=ok} (or {@code
 * refused}, {@code unavailable}); a wrong one is 403 {@code invite}, and a browser with none held, or whose held sign-in
 * expired or took {@value OAuth#MAX_WRONG} wrong codes, is answered {@code {to}} with {@code login=expired}. A user
 * made before signs in as ever.
 *
 * <p>The state is single-use and bound to the browser that began it by a second nonce in an {@code HttpOnly}, {@code
 * SameSite=Lax} cookie on this path alone ({@link #BINDING}), so a callback another browser was sent signs nobody in.
 */
@RestController
@RequestMapping("/api/auth/oauth")
class OAuthEndpoints {

    private static final Logger LOG = LoggerFactory.getLogger(OAuthEndpoints.class);

    static final String BINDING = "fastrsc_oauth";
    private static final String BINDING_PATH = "/api/auth/oauth";
    private static final int MAX_CODE = 512;
    /** A path of the site to go back to: one leading slash, no scheme or host, no backslash or space, not the API. */
    private static final Pattern RETURN = Pattern.compile("/(?![/\\\\])[^\\s\\\\]{0,511}");

    private final SiteSettings site;
    private final Backend backend;
    private final WebSessions sessions;
    private final StaffAuth auth;
    private final AuthEndpoints cookies;
    private final MapSettings map;
    private final OAuth oauth;

    OAuthEndpoints(SiteSettings site, Backend backend, WebSessions sessions, StaffAuth auth, AuthEndpoints cookies, MapSettings map) {
        this.site = site;
        this.backend = backend;
        this.sessions = sessions;
        this.auth = auth;
        this.cookies = cookies;
        this.map = map;
        this.oauth = new OAuth(site, System::currentTimeMillis);
    }

    @GetMapping("/{provider}/start")
    ResponseEntity<Void> start(@PathVariable String provider, @RequestParam(name = "return", required = false) @Nullable String back,
            HttpServletRequest request) {
        SiteSettings.Provider p = site.provider(provider);
        if (p == null) {
            return ResponseEntity.notFound().header(HttpHeaders.CACHE_CONTROL, "no-store").build();
        }
        String to = safe(back);
        if (!backend.available()) {
            return redirect(with(to, "unavailable"), List.of());
        }
        String binding = cookie(request, BINDING);
        if (binding == null || !OAuth.NONCE.matcher(binding).matches()) {
            binding = OAuth.nonce();
        }
        URI go = oauth.begin(p, binding, to, map.clientAddress().of(request));
        return ResponseEntity.status(302)
                .location(go)
                .header(HttpHeaders.CACHE_CONTROL, "no-store")
                .header(HttpHeaders.SET_COOKIE, bindingCookie(request, binding, Duration.ofMillis(OAuth.TTL_MS)))
                .build();
    }

    @GetMapping("/{provider}/callback")
    ResponseEntity<Void> callback(@PathVariable String provider, @RequestParam(required = false) @Nullable String code,
            @RequestParam(required = false) @Nullable String state, @RequestParam(required = false) @Nullable String error,
            HttpServletRequest request) {
        SiteSettings.Provider p = site.provider(provider);
        if (p == null) {
            return ResponseEntity.notFound().header(HttpHeaders.CACHE_CONTROL, "no-store").build();
        }
        String peer = map.clientAddress().of(request);
        List<String> drop = List.of(bindingCookie(request, "", Duration.ZERO));
        OAuth.Pending sign = oauth.take(provider, state, cookie(request, BINDING));
        if (sign == null) {
            LOG.info("{} sign-in from {}: no sign-in of this browser's has the state", provider, peer);
            return redirect(with("/", "expired"), drop);
        }
        if (error != null) {
            LOG.info("{} sign-in from {}: the provider answered {}", provider, peer, clip(error));
            return redirect(with(sign.returnTo(), "denied"), drop);
        }
        if (code == null || code.isBlank() || code.length() > MAX_CODE) {
            return redirect(with(sign.returnTo(), "failed"), drop);
        }
        OAuth.Identity id;
        try {
            id = oauth.identify(p, sign, code);
        } catch (OAuth.Failed e) {
            LOG.warn("{} sign-in from {}: {}", provider, peer, e.getMessage());
            return redirect(with(sign.returnTo(), "failed"), drop);
        }
        // Under public_clients_only a request that names no public client signs a user in but makes none, as a world
        // refuses its registration: a deliberate deviation (design §2, D-public-clients).
        String why = map.clientAddress().refusal(request);
        boolean open = !site.invites().required() && why == null;
        Users.SignedIn in;
        try {
            in = backend.call(op -> op.accounts().users().signIn(proved(provider, id), open));
        } catch (Backend.Unavailable e) {
            return redirect(with(sign.returnTo(), "unavailable"), drop);
        }
        if (in == null && why != null) {
            LOG.info("{} sign-up from {}: refused, {}", provider, peer, why);
            return redirect(with(sign.returnTo(), StaffErrors.ADDRESS), drop);
        }
        if (in == null) {
            String binding = java.util.Objects.requireNonNull(cookie(request, BINDING));
            oauth.hold(provider, id, binding, sign.returnTo(), peer);
            LOG.info("{} sign-in from {}: no user yet, an invite code asked", provider, peer);
            return redirect("/login?login=invite&return=" + URLEncoder.encode(sign.returnTo(), StandardCharsets.UTF_8),
                    List.of(bindingCookie(request, binding, Duration.ofMillis(OAuth.TTL_MS))));
        }
        List<String> set = new ArrayList<>();
        String outcome = session(provider, in, peer, request, set);
        set.addAll(drop);
        return redirect(with(sign.returnTo(), outcome), set);
    }

    public record InviteBody(@Nullable String code) {}

    /** The invite code for the first sign-in held for this browser: the user made and signed in with the right one. */
    @PostMapping("/invite")
    ResponseEntity<Map<String, Object>> invite(@RequestBody(required = false) @Nullable InviteBody body, HttpServletRequest request) {
        String binding = cookie(request, BINDING);
        String peer = map.clientAddress().of(request);
        List<String> drop = List.of(bindingCookie(request, "", Duration.ZERO));
        String code = body == null ? null : body.code();
        String why = map.clientAddress().refusal(request);
        if (why != null) {
            LOG.info("sign-up from {}: refused, {}", peer, why);
            return json(403, Map.of("error", StaffErrors.ADDRESS, "message", StaffErrors.ADDRESS_MESSAGE), drop);
        }
        if (StaffAuth.tabScoped(request)) {
            // A View as tab's session is never the browser's sign-in, which this one would be.
            return json(403, Map.of("error", "forbidden", "message", "not in a View as tab"), List.of());
        }
        if (!site.invites().admit(code)) {
            if (oauth.wrongCode(binding)) {
                LOG.info("sign-up from {}: a wrong invite code", peer);
                return json(403, Map.of("error", "invite", "message", "Wrong code"), List.of());
            }
            return json(200, Map.of("to", with("/login", "expired")), drop);
        }
        OAuth.Held h = oauth.takeHeld(binding);
        if (h == null) {
            return json(200, Map.of("to", with("/login", "expired")), drop);
        }
        Users.SignedIn in;
        try {
            in = backend.call(op -> op.accounts().users().signIn(proved(h.provider(), h.identity()), true));
        } catch (Backend.Unavailable e) {
            return json(200, Map.of("to", with(h.returnTo(), "unavailable")), drop);
        }
        List<String> set = new ArrayList<>();
        String outcome = session(h.provider(), java.util.Objects.requireNonNull(in), peer, request, set);
        set.addAll(drop);
        return json(200, Map.of("to", with(h.returnTo(), outcome)), set);
    }

    private static Users.Proved proved(String provider, OAuth.Identity id) {
        return new Users.Proved(provider, id.subject(), id.username(), id.displayName(), id.avatar());
    }

    /**
     * A website session started for the user {@code in} signed in as, its cookies added to {@code set} and the session
     * the request had ended; the outcome, {@code ok}, {@code refused} or {@code unavailable}.
     */
    private String session(String provider, Users.SignedIn in, String peer, HttpServletRequest request, List<String> set) {
        StaffAuth.Session s;
        try {
            StaffLogins.Started started = sessions.startUser(in.user(), in.login(), map.clientAddress().recorded(request),
                    request.getHeader(HttpHeaders.USER_AGENT));
            if (started == null) {
                return "refused";
            }
            s = auth.adopt(started);
        } catch (Backend.Unavailable e) {
            return "unavailable";
        }
        if (s == null) {
            return "unavailable";
        }
        LOG.info("{} sign-in from {}: user #{}{}", provider, peer, in.user(), in.made() ? ", made by it" : "");
        String before = auth.cookieToken(request);
        if (before != null && !before.equals(s.token())) {
            auth.logout(before);
        }
        set.addAll(List.of(cookies.cookies(request, s)));
        return "ok";
    }

    private static ResponseEntity<Map<String, Object>> json(int status, Map<String, Object> body, List<String> setCookies) {
        ResponseEntity.BodyBuilder b = ResponseEntity.status(status).header(HttpHeaders.CACHE_CONTROL, "no-store");
        for (String c : setCookies) {
            b.header(HttpHeaders.SET_COOKIE, c);
        }
        return b.body(body);
    }

    /** {@code back} if it is a path of the site's own pages, else the root. */
    static String safe(@Nullable String back) {
        if (back == null || !RETURN.matcher(back).matches() || back.startsWith("/api/")) {
            return "/";
        }
        return back;
    }

    private static String with(String path, String outcome) {
        int hash = path.indexOf('#');
        String base = hash < 0 ? path : path.substring(0, hash);
        String frag = hash < 0 ? "" : path.substring(hash);
        return base + (base.contains("?") ? "&" : "?") + "login=" + outcome + frag;
    }

    private static ResponseEntity<Void> redirect(String path, List<String> setCookies) {
        ResponseEntity.BodyBuilder b = ResponseEntity.status(302).header(HttpHeaders.LOCATION, path).header(HttpHeaders.CACHE_CONTROL,
                "no-store");
        for (String c : setCookies) {
            b.header(HttpHeaders.SET_COOKIE, c);
        }
        return b.build();
    }

    private String bindingCookie(HttpServletRequest request, String value, Duration maxAge) {
        return ResponseCookie.from(BINDING, value)
                .httpOnly(true)
                .secure(cookies.secure(request))
                .sameSite("Lax")
                .path(BINDING_PATH)
                .maxAge(Duration.ofSeconds(maxAge.toSeconds()))
                .build()
                .toString();
    }

    private static @Nullable String cookie(HttpServletRequest request, String name) {
        Cookie[] all = request.getCookies();
        if (all == null) {
            return null;
        }
        for (Cookie c : all) {
            if (name.equals(c.getName())) {
                return c.getValue();
            }
        }
        return null;
    }

    private static String clip(String s) {
        String t = s.replaceAll("[^A-Za-z0-9_.-]", "?");
        return t.length() > 64 ? t.substring(0, 64) : t;
    }
}
