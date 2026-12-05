package fastrsc.web.map;

/**
 * How long a shared cache in front of the service, and no browser, may keep a public answer that is the same for every
 * caller: {@code CDN-Cache-Control} (RFC 9213). A browser ignores it and goes by the endpoint's own {@code
 * Cache-Control}. Only an answer that reads nothing of its request but its path and query, and sets no cookie, carries
 * it; an error never does.
 */
public final class SharedCache {

    public static final String HEADER = "CDN-Cache-Control";

    private SharedCache() {}

    /** The header's value for an answer kept {@code seconds}. */
    public static String keep(int seconds) {
        return "public, max-age=" + seconds;
    }
}
