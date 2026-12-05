package fastrsc.web;

import fastrsc.web.map.StaffAuth;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import org.springframework.http.HttpHeaders;
import org.springframework.http.MediaType;
import org.springframework.web.filter.OncePerRequestFilter;

/**
 * What every staff route ({@code /api/staff/…}, {@code staff-api.yaml}) answers before its own work: 503 {@code
 * database_unavailable} while the database cannot be reached (every staff answer is read from it, and its audit
 * written to it), 401 {@code unauthorized} to a request whose cookie names no live session; otherwise the request goes
 * on with its session at {@link #SESSION}, never kept by a cache ({@code no-store}). Which ranks may have which answer
 * is each route's.
 */
final class StaffGuard extends OncePerRequestFilter {

    /** The request attribute holding the request's {@link StaffAuth.Session}. */
    static final String SESSION = "fastrsc.staff.session";

    static final String PATH = "/api/staff";

    /**
     * The servlet container's patterns the guard is registered for: matched against the request's path as the routes
     * are, decoded and with its path parameters left out, so that no spelling of a staff route passes it by.
     */
    static final String[] PATTERNS = {PATH, PATH + "/*"};

    private final Backend backend;
    private final StaffAuth auth;

    StaffGuard(Backend backend, StaffAuth auth) {
        this.backend = backend;
        this.auth = auth;
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
        if (!backend.available()) {
            unavailable(response);
            return;
        }
        StaffAuth.Check c = auth.check(auth.token(request));
        if (c.unknown()) {
            unavailable(response);
            return;
        }
        StaffAuth.Session s = c.session();
        if (s == null) {
            error(response, 401, "unauthorized", "no session: log in first");
            return;
        }
        request.setAttribute(SESSION, s);
        chain.doFilter(request, response);
    }

    static void unavailable(HttpServletResponse response) throws IOException {
        error(response, 503, StaffErrors.UNAVAILABLE, StaffErrors.UNAVAILABLE_MESSAGE);
    }

    private static void error(HttpServletResponse response, int status, String kind, String message) throws IOException {
        response.setStatus(status);
        response.setContentType(MediaType.APPLICATION_JSON_VALUE);
        response.setCharacterEncoding(StandardCharsets.UTF_8.name());
        response.getWriter().write("{\"error\":\"" + kind + "\",\"message\":\"" + message + "\"}");
    }
}
