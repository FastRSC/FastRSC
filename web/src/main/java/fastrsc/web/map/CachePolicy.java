package fastrsc.web.map;

import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletOutputStream;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.livemap.assets.BakedFiles;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.springframework.core.Ordered;
import org.springframework.core.annotation.Order;
import org.springframework.http.HttpHeaders;
import org.springframework.http.server.PathContainer;
import org.springframework.web.filter.OncePerRequestFilter;
import org.springframework.web.util.pattern.PathPattern;
import org.springframework.web.util.pattern.PathPatternParser;

/**
 * How long each response may be kept, by a browser or a cache in front of the service, and who may have a realm's
 * staff files:
 *
 * <ul>
 *   <li>a realm's assets under its root ({@link RealmAddress}), {@code /c/<key>/<hash>/…}: for good ({@link #FOREVER});
 *       its staff's 2D floors ({@link BakedTree#staffOnly}) only to a staff session, kept by its browser alone and
 *       revalidated each time ({@link #STAFF}), so a browser whose session ended is refused them, as anyone else is,
 *       403; under a root the service does not serve, 404; both
 *       {@link #NEVER};
 *   <li>{@code /api/…}, the stream, the logins and every other answer of the moment: {@link #NEVER}, but where an
 *       endpoint says otherwise ({@code /api/realms}, which names the roots, is revalidated each time);
 *   <li>a host's page ({@link MapService.HostPage}), the world map's among them: its {@code assets/}, named by their
 *       content, for good, and everything else of it {@link #NEVER}, so a reload always loads the build the service
 *       serves, whatever the dates of the page it had and of the one served; the root page's are its {@code
 *       /index.html}, {@code /assets/} and routes;
 *   <li>{@code /}, the root page or a redirect, and {@code /play/web}, the browser client's page (the host's root page
 *       there, as a page of a session's own): {@link #NEVER};
 *   <li>anything else: revalidated each time.
 * </ul>
 *
 * An error is never kept. Every decision reads the path the servlet container mapped the request by, decoded,
 * normalised and without its path parameters, never the raw request URI: the path {@link RealmFiles} reads
 * ({@link RealmFiles.Asked}), so no spelling of a staff's floor is a realm asset here and a staff's file there.
 */
@Order(Ordered.HIGHEST_PRECEDENCE + 1)
final class CachePolicy extends OncePerRequestFilter {

    static final String FOREVER = "public, max-age=31536000, immutable";
    static final String STAFF = "private, no-cache";
    static final String NEVER = "no-store";
    static final String REVALIDATE = "no-cache";
    private static final String CLIENT_PAGE = "/play/web";

    private final Map<String, RealmAddress> realms = new LinkedHashMap<>();
    private final StaffAuth auth;
    private final List<String> hostPaths;
    private final List<PathPattern> rootRoutes;

    CachePolicy(List<RealmAddress> realms, StaffAuth auth, List<MapService.HostPage> hostPages) {
        realms.forEach(r -> this.realms.put(r.key(), r));
        this.auth = auth;
        this.hostPaths = hostPages.stream().filter(p -> !p.root()).map(MapService.HostPage::path).toList();
        this.rootRoutes = hostPages.stream()
                .filter(MapService.HostPage::root)
                .flatMap(p -> p.routes().stream())
                .map(PathPatternParser.defaultInstance::parse)
                .toList();
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        String path = mappedPath(request);
        RealmFiles.Asked asked = RealmFiles.Asked.of(request);
        String host = hostPath(path);
        if (asked != null || path.equals("/c") || path.startsWith("/c/")) {
            realmAsset(asked, request, response, chain);
        } else if (host != null) {
            if (path.startsWith((host.equals("/") ? "" : host) + "/assets/")) {
                keep(request, response, chain, FOREVER);
            } else {
                response.setHeader(HttpHeaders.CACHE_CONTROL, NEVER);
                chain.doFilter(request, response);
            }
        } else if (path.startsWith("/api/") || path.equals("/") || path.equals(CLIENT_PAGE)
                || path.equals(CLIENT_PAGE + "/")) {
            response.setHeader(HttpHeaders.CACHE_CONTROL, NEVER);
            chain.doFilter(request, response);
        } else {
            keep(request, response, chain, REVALIDATE);
        }
    }

    private boolean rootRoute(String path) {
        if (rootRoutes.isEmpty()) {
            return false;
        }
        PathContainer c = PathContainer.parsePath(path);
        for (PathPattern r : rootRoutes) {
            if (r.matches(c)) {
                return true;
            }
        }
        return false;
    }

    /** The path within the application the container mapped the request by: its servlet's path and the rest. */
    static String mappedPath(HttpServletRequest request) {
        String info = request.getPathInfo();
        return request.getServletPath() + (info == null ? "" : info);
    }

    private @Nullable String hostPath(String path) {
        if (path.equals("/index.html") || path.startsWith("/assets/") || rootRoute(path)) {
            return "/";
        }
        for (String p : hostPaths) {
            if (path.equals(p) || path.startsWith(p + "/")) {
                return p;
            }
        }
        return null;
    }

    private void realmAsset(
            RealmFiles.@Nullable Asked asked,
            HttpServletRequest request,
            HttpServletResponse response,
            FilterChain chain)
            throws ServletException, IOException {
        RealmAddress realm = asked == null ? null : realms.get(asked.key());
        if (asked == null || realm == null) {
            refuse(response, HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        String hash = asked.hash();
        if (!realm.serves(hash)) {
            refuse(response, HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        boolean staffOnly = asked.staffOnly();
        if (staffOnly && !RealmFiles.staff(auth.session(request))) {
            refuse(response, HttpServletResponse.SC_FORBIDDEN);
            return;
        }
        String policy = staffOnly ? STAFF : FOREVER;
        String tag = request.getHeader(HttpHeaders.IF_NONE_MATCH);
        if (tag != null && BakedFiles.matches(tag, hash)) {
            response.setHeader(HttpHeaders.CACHE_CONTROL, policy);
            response.setHeader(HttpHeaders.ETAG, tag.startsWith("W/") ? tag.substring(2) : tag);
            response.setStatus(HttpServletResponse.SC_NOT_MODIFIED);
            return;
        }
        keep(request, response, chain, policy);
    }

    private static void keep(HttpServletRequest request, HttpServletResponse response, FilterChain chain, String policy)
            throws ServletException, IOException {
        Kept kept = new Kept(response, policy);
        chain.doFilter(request, kept);
        if (!response.isCommitted()) {
            kept.decide();
        }
    }

    private static void refuse(HttpServletResponse response, int status) throws IOException {
        response.setHeader(HttpHeaders.CACHE_CONTROL, NEVER);
        response.setStatus(status);
    }

    /**
     * A response kept as {@code policy} says if it succeeds, and never kept if it does not: the header goes on at its
     * first byte, when its status is known, and whatever the handler sets in its place is dropped.
     */
    private static final class Kept extends HttpServletResponseWrapper {

        private final String policy;
        private boolean decided;

        Kept(HttpServletResponse response, String policy) {
            super(response);
            this.policy = policy;
        }

        private void decide() {
            if (decided) {
                return;
            }
            decided = true;
            int status = getStatus();
            boolean ok = status < 300 || status == SC_NOT_MODIFIED;
            super.setHeader(HttpHeaders.CACHE_CONTROL, ok ? policy : NEVER);
        }

        @Override
        public void setHeader(String name, @Nullable String value) {
            if (!ours(name)) {
                super.setHeader(name, value);
            }
        }

        @Override
        public void addHeader(String name, @Nullable String value) {
            if (!ours(name)) {
                super.addHeader(name, value);
            }
        }

        private boolean ours(String name) {
            return HttpHeaders.CACHE_CONTROL.equalsIgnoreCase(name)
                    || HttpHeaders.EXPIRES.equalsIgnoreCase(name)
                    || HttpHeaders.PRAGMA.equalsIgnoreCase(name);
        }

        @Override
        public ServletOutputStream getOutputStream() throws IOException {
            decide();
            return super.getOutputStream();
        }

        @Override
        public PrintWriter getWriter() throws IOException {
            decide();
            return super.getWriter();
        }

        @Override
        public void flushBuffer() throws IOException {
            decide();
            super.flushBuffer();
        }

        @Override
        public void sendError(int sc) throws IOException {
            decided = true;
            super.setHeader(HttpHeaders.CACHE_CONTROL, NEVER);
            super.sendError(sc);
        }

        @Override
        public void sendError(int sc, String msg) throws IOException {
            decided = true;
            super.setHeader(HttpHeaders.CACHE_CONTROL, NEVER);
            super.sendError(sc, msg);
        }

        @Override
        public void setContentLength(int len) {
            decide();
            super.setContentLength(len);
        }

        @Override
        public void setContentLengthLong(long len) {
            decide();
            super.setContentLengthLong(len);
        }
    }
}
