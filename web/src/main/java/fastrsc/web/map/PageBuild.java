package fastrsc.web.map;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * The build of the world map's page the website serves ({@link #PAGE}, web/frontend's {@code world} page): the file name
 * of its entry script, {@code index-<hash>.js}, which the bundler names by its content. With the realms' roots, which
 * name their bakes, it is the version of everything a page loads as it opens ({@link #version}); a page of another
 * version is told this one's on connecting, and reloads.
 */
final class PageBuild {

    private PageBuild() {}

    /** The world map's page on the classpath, as {@code :web} puts it in the jar. */
    static final String PAGE = "/fastrsc/web/pages/world/index.html";

    /** The page's first module script under {@code assets/}, as the bundler writes it. */
    private static final Pattern ENTRY =
            Pattern.compile("<script\\b[^>]*\\bsrc=\"(?:[^\"]*/)?assets/([^\"/]+\\.js)\"", Pattern.CASE_INSENSITIVE);

    /** The served page's build; null when the classpath has no page, or one with no bundled entry (a dev build). */
    static @Nullable String served() {
        try (InputStream in = PageBuild.class.getResourceAsStream(PAGE)) {
            return in == null ? null : of(new String(in.readAllBytes(), StandardCharsets.UTF_8));
        } catch (IOException e) {
            return null;
        }
    }

    /**
     * The version a page loaded from this service is of: the page's build and every realm's root, sorted, joined by
     * spaces, as the page writes its own; null for a page with no build, which never reloads.
     */
    static @Nullable String version(@Nullable String build, Collection<String> roots) {
        if (build == null) {
            return null;
        }
        List<String> sorted = new ArrayList<>(roots);
        Collections.sort(sorted);
        sorted.add(0, build);
        return String.join(" ", sorted);
    }

    /** The build {@code html} loads; null for a page with no bundled entry. */
    static @Nullable String of(String html) {
        Matcher m = ENTRY.matcher(html);
        return m.find() ? m.group(1) : null;
    }
}
