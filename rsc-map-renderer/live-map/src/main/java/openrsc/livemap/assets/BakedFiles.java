package openrsc.livemap.assets;

import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Enumeration;
import openrsc.bot.api.Nullable;
import openrsc.mapbake.BakedTree;
import org.springframework.http.HttpHeaders;

/**
 * Sends a file of a {@link BakedTree}: its gzipped copy, with {@code Content-Encoding: gzip}, to a browser that takes
 * gzip, and a strong {@code ETag} of the bake and the encoding. The caller sets how long it may be kept.
 */
public final class BakedFiles {

    private BakedFiles() {}

    /** Sends {@code path} (under the bake's files, {@code api/…}), or 404 when the bake has no such file. */
    public static void send(BakedTree tree, String path, HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        Path file = tree.file(path);
        if (file == null) {
            response.sendError(HttpServletResponse.SC_NOT_FOUND);
            return;
        }
        @Nullable Path gz = tree.file(path + ".gz");
        if (gz != null) {
            response.setHeader(HttpHeaders.VARY, HttpHeaders.ACCEPT_ENCODING);
        }
        if (gz != null && !takesGzip(request)) {
            gz = null;
        }
        String etag = "\"" + tree.hash() + (gz != null ? "-gz" : "") + "\"";
        response.setHeader(HttpHeaders.ETAG, etag);
        if (matches(request.getHeader(HttpHeaders.IF_NONE_MATCH), tree.hash())) {
            response.setStatus(HttpServletResponse.SC_NOT_MODIFIED);
            return;
        }
        Path sent = gz != null ? gz : file;
        response.setContentType(BakedTree.contentType(path));
        if (gz != null) {
            response.setHeader(HttpHeaders.CONTENT_ENCODING, "gzip");
        }
        response.setContentLengthLong(Files.size(sent));
        if (!"HEAD".equals(request.getMethod())) {
            try (OutputStream out = response.getOutputStream()) {
                Files.copy(sent, out);
            }
        }
    }

    /** Whether an {@code If-None-Match} names a representation of the bake {@code hash}: either encoding's. */
    public static boolean matches(@Nullable String asked, String hash) {
        if (asked == null) {
            return false;
        }
        for (String tag : asked.split(",")) {
            String t = tag.trim();
            if (t.startsWith("W/")) {
                t = t.substring(2);
            }
            if (t.equals("\"" + hash + "\"") || t.equals("\"" + hash + "-gz\"")) {
                return true;
            }
        }
        return false;
    }

    /** Whether the request takes a gzipped answer: its {@code Accept-Encoding} names gzip, at a quality above 0. */
    public static boolean takesGzip(HttpServletRequest request) {
        for (Enumeration<String> e = request.getHeaders(HttpHeaders.ACCEPT_ENCODING); e.hasMoreElements(); ) {
            for (String coding : e.nextElement().split(",")) {
                String[] parts = coding.trim().split(";");
                if (!parts[0].trim().equalsIgnoreCase("gzip")) {
                    continue;
                }
                boolean refused = false;
                for (int i = 1; i < parts.length; i++) {
                    String q = parts[i].trim().replace(" ", "");
                    if (q.startsWith("q=")
                            && Double.parseDouble("0" + q.substring(2).replaceAll("[^0-9.]", "")) == 0) {
                        refused = true;
                    }
                }
                return !refused;
            }
        }
        return false;
    }
}
