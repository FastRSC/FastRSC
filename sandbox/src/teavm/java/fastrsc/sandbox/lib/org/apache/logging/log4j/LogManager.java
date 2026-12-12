package fastrsc.sandbox.lib.org.apache.logging.log4j;

/** log4j's {@code LogManager}: a {@link Logger} by class. */
public final class LogManager {
    private LogManager() {}

    public static Logger getLogger(Class<?> c) {
        return new Logger(c.getSimpleName());
    }

    public static Logger getLogger() {
        return new Logger("log");
    }
}
