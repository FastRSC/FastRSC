package fastrsc.content.runtime;

import fastrsc.content.api.model.world.World;

/**
 * What upstream logs and then goes on past: a block that throws counts as not blocking
 * (PluginHandler.java:214-216), and a plugin that throws is over (PluginHandler.java:256-275,
 * PluginTask.java:53-64). Both are kept. With the test capability on, each is also logged with its
 * trigger, plugin class, exception and top frames, and counted for the world, because a facade gap
 * that throws a {@code NullPointerException} instead of "not built" would otherwise pass as upstream's
 * rule and the default action run in its place.
 *
 * <p>The lines read {@code content: block threw #n: <trigger> <plugin>: <exception> at <frames>} and
 * {@code content: plugin threw #n: <event>: <exception> at <frames>}, n counting that kind for the world
 * from its boot, whose own line names the conf the world booted (a replay's, under rrec's log dir).
 */
final class Failures {

    /** Frames printed: from the throw down to, at most, the runtime's own call into the plugin. */
    private static final int FRAMES = 8;
    private static final String RUNTIME = "fastrsc.content.runtime.";

    private final World world;
    private final boolean flagged;
    private int blocks;
    private int plugins;

    Failures(World world, boolean flagged) {
        this.world = world;
        this.flagged = flagged;
    }

    void block(String trigger, String plugin, Throwable e) {
        world.engine().metrics.pluginException();
        if (!flagged) {
            world.log("Error while handling shouldBlockDefault plugin: " + trigger + ": " + e);
            return;
        }
        world.log("content: block threw #" + ++blocks + ": " + trigger + " " + plugin + ": " + e + " at " + frames(e));
    }

    void plugin(String event, Throwable e) {
        world.engine().metrics.pluginException();
        if (flagged) {
            world.log("content: plugin threw #" + ++plugins + ": " + event + ": " + e + " at " + frames(e));
        }
    }

    int blocks() {
        return blocks;
    }

    int plugins() {
        return plugins;
    }

    private static String frames(Throwable e) {
        StringBuilder s = new StringBuilder();
        StackTraceElement[] trace = e.getStackTrace();
        for (int i = 0; i < trace.length && i < FRAMES; i++) {
            StackTraceElement f = trace[i];
            if (f.getClassName().startsWith(RUNTIME)) {
                break;
            }
            if (!s.isEmpty()) {
                s.append(" < ");
            }
            String cls = f.getClassName();
            s.append(cls.substring(cls.lastIndexOf('.') + 1)).append('.').append(f.getMethodName())
                    .append('(').append(f.getFileName()).append(':').append(f.getLineNumber()).append(')');
        }
        return s.toString();
    }
}
