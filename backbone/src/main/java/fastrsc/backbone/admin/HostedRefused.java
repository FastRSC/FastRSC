package fastrsc.backbone.admin;

import java.util.Map;

/**
 * A change of a user's script files or hosted bots refused (docs/hosted-engine.md §12): the API answers it with {@code
 * status} and {@code {"error", "message"}} and what {@code details} holds beside them.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedRefused extends RuntimeException {

    /** A write naming a version the file no longer has: {@code version} the one it has, 0 for none. */
    public static final String STALE = "stale";
    /** A file, or the user's files together, past their caps. */
    public static final String TOO_BIG = "too_big";
    /** A script that does not compile: {@code errors}, each {@code {"file", "at", "end", "message"}}. */
    public static final String COMPILE = "compile";
    /**
     * As many other characters online in the realm as the user's online limit, counted as a login counts them, the bots
     * wanted running with them: {@code onlineLimit} and {@code online}.
     */
    public static final String ONLINE_LIMIT = "online_limit";
    /** No such file, character or bot of the user's. */
    public static final String NOT_FOUND = "not_found";
    /** Against the rules: a path, a world, an argument. */
    public static final String RULES = "rules";
    /** The compiler cannot be run now: none set, or as many compiles as it takes at once. */
    public static final String COMPILER = "compiler_unavailable";

    private final int status;
    private final String error;
    private final Map<String, Object> details;

    public HostedRefused(int status, String error, String message, Map<String, Object> details) {
        super(message, null, false, false);
        this.status = status;
        this.error = error;
        this.details = Map.copyOf(details);
    }

    public HostedRefused(int status, String error, String message) {
        this(status, error, message, Map.of());
    }

    public int status() {
        return status;
    }

    public String error() {
        return error;
    }

    public Map<String, Object> details() {
        return details;
    }

    static HostedRefused notFound(String message) {
        return new HostedRefused(404, NOT_FOUND, message);
    }

    static HostedRefused rules(String message) {
        return new HostedRefused(400, RULES, message);
    }
}
