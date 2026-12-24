package fastrsc.web;

import fastrsc.web.map.AuthEndpoints;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.PageBuild;
import fastrsc.web.map.RealmCard3d;
import fastrsc.web.map.WorldsEndpoint;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.ObjectProvider;
import org.springframework.core.Ordered;
import org.springframework.core.annotation.Order;
import org.springframework.http.HttpHeaders;
import org.springframework.http.server.PathContainer;
import org.springframework.stereotype.Component;
import org.springframework.web.filter.OncePerRequestFilter;
import org.springframework.web.util.pattern.PathPattern;
import org.springframework.web.util.pattern.PathPatternParser;
import tools.jackson.databind.ObjectMapper;

/**
 * What a page knows at its first paint: the home page and its routes ({@link Home#ROUTES}), the browser client's page
 * ({@link #CLIENT}, a route of the home page's while the settings name a client), the map's page and the lab's ({@link
 * WebMain#LAB}) are sent from here, their {@code index.html} with {@code <script id="boot" type="application/json">{
 * "session", "build", "me", "site", "worlds", "activity", "realmPlayers"}</script>} before its {@code </head>}: {@code
 * session} the login the page is served as, in {@code /api/auth/status}'s shape ({@link AuthEndpoints#sessionOf}),
 * {@code build} the build it is ({@link PageBuild}; absent for a dev build), {@code me} the {@code /api/me} answer for
 * the request's session (null signed out), {@code site}, {@code worlds} and {@code activity} the {@code /api/site},
 * {@code /api/worlds} and {@code /api/activity} ones, and {@code realmPlayers} the {@code /api/realms/players} one. So
 * the page draws who is signed in, and each realm's facts, figures and card's shot, without asking first; {@code me}
 * and the facts after it are left out while they cannot be read, and the page asks for them itself. Beside it go the
 * page's link-preview tags ({@link LinkTags}: its title, the online counts, the absolute URL of the page and of a
 * realm's 3D card image, {@code RealmCard3d}'s), for the readers of a shared link that run no script. The page is never
 * kept ({@code no-store}), so one sent to a session is not another's; its assets are the same for all and kept as ever.
 * A page whose {@code index.html} the jar does not hold is left to the host pages ({@code HostPages}).
 */
@Component
@Order(Ordered.LOWEST_PRECEDENCE - 10)
class SiteBoot extends OncePerRequestFilter {

    private static final Logger LOG = LoggerFactory.getLogger(SiteBoot.class);
    private static final String HEAD_END = "</head>";
    private static final String HOME = "/fastrsc/web/pages/home/index.html";
    private static final String MAP = "/fastrsc/web/pages/world/index.html";
    private static final String LAB = "/fastrsc/web/pages/lab/index.html";
    private static final List<PathPattern> HOME_ROUTES =
            Home.ROUTES.stream().map(PathPatternParser.defaultInstance::parse).toList();
    /** The browser client's page, a route of the home page's; its frame and files are the map's ({@code PlayEndpoints}). */
    static final String CLIENT = "/play/web";
    /** The page that approves a launcher's or runner's sign-in, its code typed (docs/launcher.md §4.3). */
    static final String LINK = "/link";

    private final SiteEndpoints endpoints;
    private final AuthEndpoints auth;
    private final PageBuild build;
    private final WorldsEndpoint worlds;
    private final ObjectProvider<RealmCard3d> cards3d;
    private final ObjectMapper mapper;
    private final MapSettings settings;
    private final SiteSettings site;
    private final boolean client;
    private final boolean launcher;
    private final Map<String, String> pages = new ConcurrentHashMap<>();

    SiteBoot(SiteEndpoints endpoints, AuthEndpoints auth, PageBuild build, WorldsEndpoint worlds, ObjectMapper mapper,
            MapSettings settings, SiteSettings site, ObjectProvider<RealmCard3d> cards3d) {
        this.auth = auth;
        this.build = build;
        this.cards3d = cards3d;
        this.endpoints = endpoints;
        this.worlds = worlds;
        this.mapper = mapper;
        this.settings = settings;
        this.site = site;
        this.client = settings.play() != null;
        this.launcher = site.launcher().enabled();
    }

    @Override
    protected boolean shouldNotFilter(HttpServletRequest request) {
        return page(request, client, launcher) == null;
    }

    /**
     * The page a request loads: the home page at {@code /} (but an old map link, {@code /?world=}, which {@link Home}
     * redirects), at its routes, with a {@code client} at {@link #CLIENT}, and with the {@code launcher} at {@link
     * #LINK}; the map's at {@code /map} and any path below it that names no file outside its assets; the lab's at
     * {@link WebMain#LAB}.
     */
    static @Nullable String page(HttpServletRequest request, boolean client, boolean launcher) {
        if (!"GET".equals(request.getMethod())) {
            return null;
        }
        String path = request.getRequestURI().substring(request.getContextPath().length());
        if (path.equals("/")) {
            return request.getParameter("world") == null ? HOME : null;
        }
        if (path.equals(CLIENT) || path.equals(CLIENT + "/")) {
            return client ? HOME : null;
        }
        if (path.equals(LINK)) {
            return launcher ? HOME : null;
        }
        if (path.equals(Home.MAP) || path.equals(Home.MAP + "/")) {
            return MAP;
        }
        if (path.equals(WebMain.LAB) || path.equals(WebMain.LAB + "/")) {
            return LAB;
        }
        if (path.startsWith(Home.MAP + "/")) {
            String last = path.substring(path.lastIndexOf('/') + 1);
            return last.contains(".") || path.startsWith(Home.MAP + "/assets/") ? null : MAP;
        }
        PathContainer c = PathContainer.parsePath(path);
        for (PathPattern r : HOME_ROUTES) {
            if (r.matches(c)) {
                return HOME;
            }
        }
        return null;
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        String name = page(request, client, launcher);
        String html = name == null ? null : html(name);
        if (html == null) {
            chain.doFilter(request, response);
            return;
        }
        int at = html.indexOf(HEAD_END);
        String sent = at < 0 ? html : html.substring(0, at) + head(request) + html.substring(at);
        byte[] out = sent.getBytes(StandardCharsets.UTF_8);
        response.setStatus(HttpServletResponse.SC_OK);
        response.setContentType("text/html;charset=UTF-8");
        response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
        response.setContentLength(out.length);
        response.getOutputStream().write(out);
    }

    /** The page's {@code index.html} as the jar holds it, read once; null for none. */
    private @Nullable String html(String name) {
        String had = pages.get(name);
        if (had != null) {
            return had;
        }
        try (InputStream in = SiteBoot.class.getResourceAsStream(name)) {
            if (in == null) {
                return null;
            }
            String read = new String(in.readAllBytes(), StandardCharsets.UTF_8);
            pages.put(name, read);
            return read;
        } catch (IOException e) {
            LOG.warn("{} unreadable: {}", name, e.toString());
            return null;
        }
    }

    /** The link-preview tags and the boot script. */
    private String head(HttpServletRequest request) {
        List<Map<String, Object>> listing;
        try {
            listing = worlds.listing();
        } catch (RuntimeException e) {
            LOG.warn("a page sent without its boot facts: {}", e.toString());
            listing = null;
        }
        String tags;
        try {
            tags = LinkTags.of(request, settings, site.publicUrl(), settings.clientAddress().forwardedHttps(request),
                    listing == null ? List.of() : listing, realm -> {
                        RealmCard3d c = cards3d.getIfAvailable();
                        return c != null && c.has(realm);
                    }, System.currentTimeMillis());
        } catch (RuntimeException e) {
            LOG.warn("a page sent without its link-preview tags: {}", e.toString());
            tags = "";
        }
        return tags + script(request, listing);
    }

    /** The boot script. */
    private String script(HttpServletRequest request, @Nullable List<Map<String, Object>> listing) {
        Map<String, Object> boot = new LinkedHashMap<>();
        boot.put("session", auth.sessionOf(request));
        if (build.value() != null) {
            boot.put("build", build.value());
        }
        if (listing != null) {
            try {
                Map<String, Object> facts = new LinkedHashMap<>();
                facts.put("me", endpoints.meOrNull(request));
                facts.put("site", endpoints.siteFacts());
                facts.put("worlds", listing);
                facts.put("activity", endpoints.activityFacts());
                facts.put("realmPlayers", worlds.realmPlayers());
                boot.putAll(facts);
            } catch (RuntimeException e) {
                LOG.warn("a page sent without its boot facts: {}", e.toString());
            }
        }
        // In a script element only "</" could end it early; < escaped everywhere keeps any name from doing so.
        String json = mapper.writeValueAsString(boot).replace("<", "\\u003c");
        return "<script id=\"boot\" type=\"application/json\">" + json + "</script>";
    }
}
