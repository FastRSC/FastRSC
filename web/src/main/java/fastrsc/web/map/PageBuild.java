package fastrsc.web.map;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * The build of the pages the website serves (web/frontend's {@code home} and {@code world} pages): each page's entry
 * script, {@code index-<hash>.js}, which the bundler names by its content, and the realms' roots, which name their
 * bakes. A page's boot block names the build it was served as, and every answer under {@code /api/} the build served
 * now, in {@link #HEADER} ({@link BuildHeader}); a page that hears a newer one says it can be reloaded.
 *
 * <p>Its {@link #value} is {@code <digest> <started>}: a digest of the pages' versions, and when this service started,
 * epoch ms. A shared cache may hand out an answer it kept from before a restart; the page heeds a build only when it
 * started after its own.
 */
public final class PageBuild {

    /** The answers' header naming the build served now. */
    public static final String HEADER = "Fastrsc-Build";

    /** The world map's page on the classpath, as {@code :web} puts it in the jar. */
    static final String PAGE = page("world");

    /** The pages whose versions make the build, by the name a page knows itself by. */
    static final List<String> PAGES = List.of("home", "world");

    private final @Nullable String value;

    private PageBuild(@Nullable String value) {
        this.value = value;
    }

    /** The build of {@code versions} ({@link #versions}) started at {@code startedMs}; none for no versions. */
    static PageBuild of(Map<String, String> versions, long startedMs) {
        if (versions.isEmpty()) {
            return new PageBuild(null);
        }
        StringBuilder all = new StringBuilder();
        new java.util.TreeMap<>(versions).forEach((name, v) -> all.append(name).append('=').append(v).append('\n'));
        try {
            byte[] d = MessageDigest.getInstance("SHA-256").digest(all.toString().getBytes(StandardCharsets.UTF_8));
            return new PageBuild(HexFormat.of().formatHex(d, 0, 8) + " " + startedMs);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The build served now; null where the pages have no bundled entry (a dev build), whose pages are never told. */
    public @Nullable String value() {
        return value;
    }

    private static String page(String name) {
        return "/fastrsc/web/pages/" + name + "/index.html";
    }

    /** The page's first module script under {@code assets/}, as the bundler writes it. */
    private static final Pattern ENTRY =
            Pattern.compile("<script\\b[^>]*\\bsrc=\"(?:[^\"]*/)?assets/([^\"/]+\\.js)\"", Pattern.CASE_INSENSITIVE);

    /** The served world map page's build; null when the classpath has no page, or one with no bundled entry (a dev build). */
    static @Nullable String served() {
        return served(PAGE);
    }

    private static @Nullable String served(String page) {
        try (InputStream in = PageBuild.class.getResourceAsStream(page)) {
            return in == null ? null : of(new String(in.readAllBytes(), StandardCharsets.UTF_8));
        } catch (IOException e) {
            return null;
        }
    }

    /** Each of {@link #PAGES}' {@link #version}, by name, with the realms' {@code roots}; a page with none left out. */
    static Map<String, String> versions(Collection<String> roots) {
        Map<String, String> out = new LinkedHashMap<>();
        for (String name : PAGES) {
            String v = version(served(page(name)), roots);
            if (v != null) {
                out.put(name, v);
            }
        }
        return out;
    }

    /**
     * The version of a page loaded from this service: the page's build and every realm's root, sorted, joined by
     * spaces; null for a page with no build.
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
