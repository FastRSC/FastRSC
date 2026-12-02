package fastrsc.content.api.util;

/**
 * The reference's {@code SystemUtil} (reference util/SystemUtil.java), as ported content reaches it:
 * whether the server runs embedded in a test host, which its test commands require. Per JVM, as the
 * reference's flag is; fastrsc's is its test capability.
 */
public class SystemUtil {

    private static volatile boolean embedded;

    /** Reference SystemUtil.java:19-21. */
    public static boolean isEmbedded() {
        return embedded;
    }

    public static void setEmbedded(boolean on) {
        embedded = on;
    }
}
