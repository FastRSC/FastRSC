package openrsc.livemap.assets;

import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.Map;
import openrsc.mapbake.BakedTree;
import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * Serves the world's baked map ({@link BakedWorld}): under its root, {@code /c/<key>/<hash>/api/…}, for good, and
 * under the root of the bake it replaced while this ran, a root of any other bake answering 404; and at the paths of
 * the same files without the root, {@code /api/world3d/…}, {@code /api/world/…}, {@code /api/items/…} and the 2D floors' and scenery atlas's under {@code /api/map/},
 * revalidated each time. Either answers 503 while the world bakes. {@code GET /api/map/root} names the root.
 */
@RestController
public class BakedAssetsController {

    private final BakedWorld world;

    public BakedAssetsController(BakedWorld world) {
        this.world = world;
    }

    /**
     * {@code {"root": "/c/<key>/<hash>", "baked": <whether it holds the 3D world>}}, the root null while the world
     * bakes, with {@code "failure"} when its bake failed.
     */
    @GetMapping("/api/map/root")
    public ResponseEntity<Map<String, Object>> root() {
        Map<String, Object> out = new LinkedHashMap<>();
        BakedTree tree = world.tree();
        out.put("root", world.root());
        out.put("baked", tree != null && tree.info().has3d());
        if (world.failure() != null) {
            out.put("failure", world.failure());
        }
        return ResponseEntity.ok().cacheControl(CacheControl.noCache()).body(out);
    }

    @GetMapping("/c/{key}/{hash}/api/**")
    public void rooted(HttpServletRequest request, HttpServletResponse response) throws IOException {
        // /c/<key>/<hash>/<rest>
        String[] parts = request.getRequestURI()
                .substring(request.getContextPath().length())
                .split("/", 5);
        if (world.tree() == null && world.failure() == null) {
            baking(response);
            return;
        }
        BakedTree tree = parts[2].equals(world.key()) ? world.tree(parts[3]) : null;
        if (tree == null || tree.file(parts[4]) == null) {
            response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
            response.sendError(HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        response.setHeader(HttpHeaders.CACHE_CONTROL, "public, max-age=31536000, immutable");
        BakedFiles.send(tree, parts[4], request, response);
    }

    @GetMapping({
        "/api/world3d/**",
        "/api/world/**",
        "/api/items/defs",
        "/api/items/defs-full",
        "/api/map/scenery-atlas.png",
        "/api/map/scenery-atlas.json",
        "/api/map/floor/{floor:[0-9]+}.png",
        "/api/map/floor/{floor:[0-9]+}.walls-fill.png",
        "/api/map/floor/{floor:[0-9]+}.walls-lines.png"
    })
    public void unrooted(HttpServletRequest request, HttpServletResponse response) throws IOException {
        BakedTree tree = world.tree();
        if (tree == null) {
            baking(response);
            return;
        }
        String path = request.getRequestURI().substring(request.getContextPath().length() + 1);
        response.setHeader(HttpHeaders.CACHE_CONTROL, "no-cache");
        BakedFiles.send(tree, path, request, response);
    }

    private void baking(HttpServletResponse response) throws IOException {
        response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
        if (world.failure() != null) {
            response.sendError(HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        response.setHeader(HttpHeaders.RETRY_AFTER, "10");
        response.sendError(HttpServletResponse.SC_SERVICE_UNAVAILABLE);
    }
}
