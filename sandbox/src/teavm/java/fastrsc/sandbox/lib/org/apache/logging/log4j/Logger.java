package fastrsc.sandbox.lib.org.apache.logging.log4j;

/** log4j's {@code Logger} as the world calls it, to the console: what it logs is the operator's, never a player's. */
public final class Logger {
    private final String name;

    Logger(String name) {
        this.name = name;
    }

    public void catching(Throwable t) {
        System.out.println("[" + name + "] caught " + t);
        t.printStackTrace();
    }

    public void error(Object message) {
        System.out.println("[" + name + "] ERROR " + message);
    }

    public void error(String message) {
        System.out.println("[" + name + "] ERROR " + message);
    }

    public void info(String message) {
        System.out.println("[" + name + "] " + message);
    }

    public void warn(String message) {
        System.out.println("[" + name + "] WARN " + message);
    }
}
