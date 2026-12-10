package fastrsc.web.map;

import fastrsc.map.FeedWorld;
import jakarta.servlet.http.HttpServletRequest;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.servlet.config.annotation.ResourceHandlerRegistry;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;

/**
 * The browser game client, when the settings name one ({@link MapSettings.Play}); 404 otherwise. The page, {@code GET
 * /play/web}, is the website's (its home page's route, {@code fastrsc.web.SiteBoot}): the site's top bar and the client
 * in a frame, {@code GET /play/web/frame?world=<n>}, which runs it against that world with the client's own login, or,
 * given {@code &character=<account name>} of a signed-in user's character, logged in as it with a login token the frame asks the
 * website for ({@code POST /api/play/token}); signed out, each sends the browser to the sign-in itself, the page from
 * its session and the frame when the website mints it no token. {@code /play} redirects to the page. {@code GET /api/play} answers the
 * worlds that have a link as {@code [{"world", "name", "realm", "link"}]}, in the settings' order, {@code link} the URL of
 * the link of the JVM serving the world ({@link WorldLinks}); the client's files are at {@code /play/web/client/}. The
 * frame takes a world's number alone and connects only where the website says, so no link points the client, and the
 * token given it, anywhere else.
 */
@RestController
public class PlayEndpoints {

    private static final String FRAME = "/fastrsc/web/map/play/frame.html";
    static final String CLIENT = "/play/web/client/";

    private final MapSettings settings;
    private final SiteWorlds site;
    private final WorldsEndpoint worlds;

    public PlayEndpoints(MapSettings settings, SiteWorlds site, WorldsEndpoint worlds) {
        this.settings = settings;
        this.site = site;
        this.worlds = worlds;
    }

    @GetMapping({"/play", "/play/"})
    public ResponseEntity<Void> play(HttpServletRequest request) {
        if (settings.play() == null) {
            return ResponseEntity.notFound().build();
        }
        String q = request.getQueryString();
        return ResponseEntity.status(302)
                .header(HttpHeaders.LOCATION, "/play/web" + (q == null ? "" : "?" + q))
                .build();
    }

    @GetMapping("/play/web/frame")
    public ResponseEntity<byte[]> frame() throws IOException {
        if (settings.play() == null) {
            return ResponseEntity.notFound().build();
        }
        try (InputStream in = PlayEndpoints.class.getResourceAsStream(FRAME)) {
            if (in == null) {
                throw new IOException(FRAME + " is not on the classpath");
            }
            return ResponseEntity.ok()
                    .contentType(new MediaType("text", "html", StandardCharsets.UTF_8))
                    .cacheControl(CacheControl.noCache())
                    // Framed by its own origin alone: the page frames the client, nothing else may.
                    .header("X-Frame-Options", "SAMEORIGIN")
                    .header("Content-Security-Policy", "frame-ancestors 'self'")
                    .body(in.readAllBytes());
        }
    }

    @GetMapping("/api/play")
    public ResponseEntity<List<Map<String, Object>>> worlds() {
        MapSettings.Play play = settings.play();
        if (play == null) {
            return ResponseEntity.notFound().build();
        }
        Map<Integer, FeedWorld> byNumber = new LinkedHashMap<>();
        for (FeedWorld w : site.worlds()) {
            byNumber.put(w.number(), w);
        }
        List<Map<String, Object>> out = new ArrayList<>();
        for (MapSettings.Realm r : settings.realms()) {
            for (int a : r.worlds()) {
                String link = worlds.link(a);
                if (link == null) {
                    continue;
                }
                FeedWorld w = byNumber.get(a);
                String name = w != null ? w.name() : null;
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("world", a);
                o.put("name", name != null ? name : String.valueOf(a));
                o.put("realm", r.name());
                o.put("link", link);
                out.add(o);
            }
        }
        return ResponseEntity.ok().cacheControl(CacheControl.noCache()).body(out);
    }

    /**
     * The client's files at {@link #CLIENT}, when there is a client: its code, {@code teavm/}, and its assets, {@code
     * cache/} and {@code pack/}, alone. The build's own {@code index.html} is never served: it takes its server from the
     * query, which would make a login page on this origin for any host.
     */
    static WebMvcConfigurer clientFiles(MapSettings settings) {
        return new WebMvcConfigurer() {
            @Override
            public void addResourceHandlers(ResourceHandlerRegistry registry) {
                MapSettings.Play play = settings.play();
                if (play != null) {
                    for (String dir : java.util.List.of("teavm/", "cache/", "pack/")) {
                        String uri = play.client().toAbsolutePath().resolve(dir).toUri().toString();
                        registry.addResourceHandler(CLIENT + dir + "**")
                                .addResourceLocations(uri.endsWith("/") ? uri : uri + "/")
                                .setCacheControl(CacheControl.noCache());
                    }
                }
            }
        };
    }
}
