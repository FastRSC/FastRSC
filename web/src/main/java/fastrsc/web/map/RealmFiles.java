package fastrsc.web.map;

import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.livemap.assets.BakedFiles;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;

/**
 * Serves each realm's baked files at {@code /c/<key>/<hash>/<path>}, the file {@code <path>} of its bake
 * ({@link BakedFiles}): 404 for a root it does not serve or a file the bake has not, and 403 for a staff's floor
 * ({@link BakedTree#staffOnly}) to any request but a staff session's. {@link CachePolicy} decides the same beforehand,
 * and for how long an answer may be kept; both read the path the servlet container mapped the request by
 * ({@link Asked#of}), so no spelling of a path is read one way by one and another way by the other.
 */
final class RealmFiles extends HttpServlet {

    /** The servlet's mapping, {@code /c/*}. */
    static final String MAPPING = "/c/*";

    private static final String SERVLET_PATH = "/c";

    /**
     * A request for {@code path} under the root {@code /c/<key>/<hash>}, read from the path the container mapped it
     * to this servlet by: decoded, normalised ({@code .}, {@code ..}, repeated {@code /}) and without its path
     * parameters ({@code ;…}), never the raw request URI.
     */
    record Asked(String key, String hash, String path) {

        /** What {@code request} asks of this servlet; null for one the container did not map to it, or no file's. */
        static @Nullable Asked of(HttpServletRequest request) {
            String info = request.getPathInfo();
            if (!SERVLET_PATH.equals(request.getServletPath()) || info == null) {
                return null;
            }
            // /<key>/<hash>/<path>
            String[] parts = info.split("/", 4);
            return parts.length == 4 ? new Asked(parts[1], parts[2], parts[3]) : null;
        }

        boolean staffOnly() {
            return BakedTree.staffOnly(path);
        }
    }

    private final Map<String, BakedTree> trees = new LinkedHashMap<>();
    private final StaffAuth auth;

    RealmFiles(List<RealmAddress> realms, StaffAuth auth) {
        realms.forEach(r -> trees.put(r.key(), r.tree()));
        this.auth = auth;
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        Asked asked = Asked.of(request);
        BakedTree tree = asked == null ? null : trees.get(asked.key());
        if (asked == null || tree == null || !tree.hash().equals(asked.hash())) {
            response.sendError(HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        if (asked.staffOnly() && !staff(auth.session(request))) {
            response.sendError(HttpServletResponse.SC_FORBIDDEN);
            return;
        }
        BakedFiles.send(tree, asked.path(), request, response);
    }

    /** Whether {@code s} is a session sent the staff's view, whose floors these are. */
    static boolean staff(StaffAuth.@Nullable Session s) {
        return s != null && s.login().staff();
    }
}
