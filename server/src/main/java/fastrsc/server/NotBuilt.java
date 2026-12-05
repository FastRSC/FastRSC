package fastrsc.server;

import java.util.function.Consumer;

/**
 * What a "not built" refusal does: an {@link UnsupportedOperationException}, which fastrsc throws for a facade member or an
 * engine path it has not ported. In tests and replays it stops the tick, so the gap shows ({@link Mode#STOP}). Live it is
 * contained as upstream contains a plugin's exception ({@link Mode#CONTAIN}): logged with the player and the action, and
 * only that action fails, as {@code PluginHandler}'s task logs what its plugin throws and returns
 * (PluginHandler.java:254-272), a throwing block counts as not blocking (:204-216), an event that throws is logged and
 * stopped (GameTickEvent.java:57-64) and one player's tick that throws is skipped for the rest of that tick
 * (Server.java:673-685); the tick and every other player go on.
 *
 * <p>An {@link Unreachable} guard that is reached all the same takes the same road, and is logged and counted under its
 * own name, so that the gaps' line and count name gaps only.
 */
public final class NotBuilt {

    /** {@code not_built}: {@code stop} or {@code contain}. */
    public enum Mode {
        STOP, CONTAIN
    }

    /** Stops the tick, and logs nothing: the tick's own failure names the gap. */
    public static final NotBuilt STOPPING = new NotBuilt(Mode.STOP, line -> {}, t -> {});

    private final Mode mode;
    private final Consumer<String> line;
    private final Consumer<String> unreachableLine;
    private final Consumer<Throwable> trace;

    /** Both kinds of line to {@code line}. */
    public NotBuilt(Mode mode, Consumer<String> line, Consumer<Throwable> trace) {
        this(mode, line, line, trace);
    }

    /**
     * @param line takes a contained gap's line
     * @param unreachableLine takes a contained {@link Unreachable} guard's line
     */
    public NotBuilt(Mode mode, Consumer<String> line, Consumer<String> unreachableLine, Consumer<Throwable> trace) {
        this.mode = mode;
        this.line = line;
        this.unreachableLine = unreachableLine;
        this.trace = trace;
    }

    public Mode mode() {
        return mode;
    }

    /** A mob as the log names it: a player by its name, an NPC as {@code Npc.toString}, the world for none. */
    public static String who(fastrsc.server.model.Mob m) {
        if (m instanceof fastrsc.server.model.player.Player p) {
            return "player " + p.username;
        }
        return m == null ? "the world" : m.toString();
    }

    /**
     * Rethrows {@code e} when stopping; when containing, logs it loudly, naming {@code who} (the player, the NPC or the
     * world) and {@code action} (the packet, plugin, event or phase), and returns for the caller to end that action as
     * upstream's catch there ends it.
     */
    public void contain(UnsupportedOperationException e, String who, String action) {
        if (mode == Mode.STOP) {
            throw e;
        }
        if (e instanceof Unreachable) {
            unreachableLine.accept("UNREACHABLE, contained: " + action + " of " + who + " failed: " + e.getMessage());
        } else {
            line.accept("NOT BUILT, contained: " + action + " of " + who + " failed: " + e.getMessage());
        }
        trace.accept(e);
    }
}
