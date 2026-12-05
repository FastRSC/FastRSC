package fastrsc.web.map;

import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Locale;
import java.util.Set;
import openrsc.livemap.SameOrigin;
import org.jspecify.annotations.Nullable;
import org.springframework.core.Ordered;
import org.springframework.core.annotation.Order;
import org.springframework.http.HttpHeaders;
import org.springframework.http.InvalidMediaTypeException;
import org.springframework.http.MediaType;
import org.springframework.web.filter.OncePerRequestFilter;

/**
 * Keeps other sites' pages from acting for a logged-in viewer: a write ({@code POST}, …) must carry JSON, which a page
 * of another site cannot send without the browser asking first, and, when it has an {@code Origin}, the map's own. No
 * page of another site may frame the map. The stream's handshake checks its Origin itself ({@link SameOrigin}).
 */
@Order(Ordered.HIGHEST_PRECEDENCE)
final class WriteGuard extends OncePerRequestFilter {

    private static final Set<String> READ_METHODS = Set.of("GET", "HEAD", "OPTIONS");

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        response.setHeader("Content-Security-Policy", "frame-ancestors 'self'");
        response.setHeader("X-Frame-Options", "SAMEORIGIN");
        response.setHeader("Referrer-Policy", "same-origin");
        String refused = refusal(
                request.getMethod(),
                request.getHeader(HttpHeaders.HOST),
                request.getHeader(HttpHeaders.ORIGIN),
                request.getContentType());
        if (refused != null) {
            response.setStatus(HttpServletResponse.SC_FORBIDDEN);
            response.setContentType("text/plain;charset=UTF-8");
            response.getWriter().write(refused);
            return;
        }
        chain.doFilter(request, response);
    }

    /** Why a request with these headers is refused; null when it is let through. */
    static @Nullable String refusal(
            String method, @Nullable String host, @Nullable String origin, @Nullable String contentType) {
        if (READ_METHODS.contains(method.toUpperCase(Locale.ROOT))) {
            return null;
        }
        if (!json(contentType)) {
            return "a write to the map carries JSON";
        }
        if (origin != null && !SameOrigin.allowed(origin, host)) {
            return "a page of " + origin + " cannot write to the map";
        }
        return null;
    }

    private static boolean json(@Nullable String contentType) {
        try {
            return contentType != null
                    && MediaType.APPLICATION_JSON.isCompatibleWith(MediaType.parseMediaType(contentType));
        } catch (InvalidMediaTypeException e) {
            return false;
        }
    }
}
