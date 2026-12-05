package fastrsc.web;

import fastrsc.web.map.StaffAuth;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.springframework.http.HttpHeaders;
import org.springframework.web.filter.OncePerRequestFilter;

/**
 * The pages a visitor must be signed in to the website for: the user's own ({@code /characters}, {@code /account},
 * {@code /welcome}), the staff pages ({@code /staff}), while the settings name a browser client its page and frame
 * ({@code /play/web}, whose login is the website's: the frame's login token), and while the launcher is served its
 * approval pages ({@code /launcher}, {@code /link}). A {@code GET} of one without a live session is a 302 to {@code
 * /login?return=<the path and query>}, the frame's return its page's with the same query; the sign-in comes back there
 * ({@link OAuthEndpoints#safe}). A path no page is served at is left to answer as ever (404). While the logins cannot be
 * asked, the page is served as ever and asks for itself.
 */
final class SignInGate extends OncePerRequestFilter {

    static final String FRAME = SiteBoot.CLIENT + "/frame";

    private final StaffAuth auth;
    private final boolean client;
    private final boolean launcher;

    SignInGate(StaffAuth auth, boolean client, boolean launcher) {
        this.auth = auth;
        this.client = client;
        this.launcher = launcher;
    }

    /**
     * The servlet container's patterns the gate is registered for, matched against the request's decoded path as the
     * routes are, so that no spelling of a page passes it by; the browser client's with {@code client}.
     */
    static String[] patterns(boolean client, boolean launcher) {
        List<String> p = new ArrayList<>(List.of("/characters", "/characters/*", "/account", "/welcome", "/staff", "/staff/*"));
        if (client) {
            p.addAll(List.of(SiteBoot.CLIENT, SiteBoot.CLIENT + "/", FRAME));
        }
        if (launcher) {
            p.add(SiteBoot.LINK);
        }
        return p.toArray(String[]::new);
    }

    @Override
    protected boolean shouldNotFilter(HttpServletRequest request) {
        return !"GET".equals(request.getMethod())
                || (!path(request).equals(FRAME) && SiteBoot.page(request, client, launcher) == null);
    }

    /** The request's path as the container decoded it, which its patterns and the routes match. */
    private static String path(HttpServletRequest request) {
        return request.getServletPath() + (request.getPathInfo() == null ? "" : request.getPathInfo());
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        StaffAuth.Check c = auth.check(auth.token(request));
        if (c.unknown() || c.session() != null) {
            chain.doFilter(request, response);
            return;
        }
        String path = path(request);
        String q = request.getQueryString();
        // The path as the request spelled it: a name's space stays %20, which a return path may hold.
        String asked = request.getRequestURI().substring(request.getContextPath().length());
        String back = OAuthEndpoints.safe((path.equals(FRAME) ? SiteBoot.CLIENT : asked) + (q == null ? "" : "?" + q));
        response.setStatus(302);
        response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
        response.setHeader(HttpHeaders.LOCATION, "/login?return=" + URLEncoder.encode(back, StandardCharsets.UTF_8));
    }
}
