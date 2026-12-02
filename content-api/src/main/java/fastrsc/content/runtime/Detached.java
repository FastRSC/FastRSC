package fastrsc.content.runtime;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.server.rng.Stream;

/**
 * Upstream's helpers as they behave off a plugin task: in a {@code block*} method, which runs on the
 * game thread (PluginHandler.java:208-209), or in an event's or listener's body. There is no task, so
 * {@code delay} returns at once (Functions.java:159-165) and a helper that reads the task's context
 * throws a {@code NullPointerException}: {@code PluginTask.getContextPluginTask()} is null on a thread
 * that is no plugin's (PluginTask.java:28-30). In a block that counts as not blocking
 * (PluginHandler.java:214-216). The codemod rewrites calls there to these and reports each.
 */
public final class Detached {

    /**
     * The script a call off the plugin task passes to a core method that takes one: none, as upstream's
     * task there is none. A method that reads it fails, as upstream's context read does.
     */
    public static final Script NO_SCRIPT = null;

    private Detached() {}

    public static void delay() {}

    public static void delay(int ticks) {}

    /** A context read with no task: what {@code PluginTask.getContextPluginTask().getScriptContext()} does. */
    public static RuntimeException noTask() {
        return new NullPointerException("no plugin task on this thread");
    }

    /** Functions.java:196-206: the context read throws. */
    public static void mes(String... messages) {
        throw noTask();
    }

    /** Functions.java:214-247: the context read throws. */
    public static void mez(String... messageKeys) {
        throw noTask();
    }

    /** Functions.java:609-627: the context read throws. */
    public static Npc ifnearvisnpc(Player player, int npcId, int radius) {
        throw noTask();
    }

    /** Functions.java:629-649: the context read throws. */
    public static Npc ifnearvisnpc(Player player, int radius, int... npcId) {
        throw noTask();
    }

    /** Functions.java:314-317: the chat line; its {@code delay} returns at once off the task. */
    public static void say(Player player, String message) {
        player.getUpdateFlags().setChatMessage(new ChatMessage(player, message, player));
    }

    /**
     * Functions.java:657-678: the NPC turns to talk to the player and says each line; each line's
     * {@code delay} returns at once off the task, so every line goes out in the one tick.
     */
    public static void npcsay(Player player, Npc npc, String... messages) {
        if (npc != null && !player.inCombat()) {
            fastrsc.content.api.model.entity.npc.NpcInteraction.setInteractions(npc, player,
                    fastrsc.content.api.model.entity.npc.NpcInteraction.NPC_TALK_TO);
        }
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null") && npc != null) {
                if (npc.isRemoved()) {
                    return;
                }
                npc.getUpdateFlags().setChatMessage(new ChatMessage(npc, message, player));
            }
        }
    }

    /** {@code DataConversions.random} (DataConversions.java:493-495) off the task: on the running event's stream. */
    public static int random(int low, int high) {
        return low + drawStream().nextInt(high - low + 1);
    }

    /** The stream a draw off the task takes: the running content event's ({@link #drawIn}). */
    private static final ThreadLocal<java.util.function.Supplier<Stream>> DRAW = new ThreadLocal<>();
    /** The plugin stream the running content event keeps, which an event it makes keeps too. */
    private static final ThreadLocal<Stream> PLUGIN = new ThreadLocal<>();

    /**
     * Runs a content event's body with its streams bound: {@code draw} for its draws, looked up at the first,
     * and {@code plugin}, the plugin stream it was made under or null, for the events it makes (reference
     * GameTickEvent.java, {@code doRun} entering {@code rngContext()}).
     */
    public static void drawIn(java.util.function.Supplier<Stream> draw, Stream plugin, Runnable body) {
        java.util.function.Supplier<Stream> outerDraw = DRAW.get();
        Stream outerPlugin = PLUGIN.get();
        DRAW.set(draw);
        PLUGIN.set(plugin);
        try {
            body.run();
        } finally {
            DRAW.set(outerDraw);
            PLUGIN.set(outerPlugin);
        }
    }

    /**
     * The plugin stream an event made now keeps (reference {@code Rng.pluginContext}): the running script's,
     * else the one the running content event keeps; null outside both.
     */
    public static Stream pluginStream() {
        Script running = Script.running();
        return running != null ? running.rng() : PLUGIN.get();
    }

    /** The stream an open {@code Rng.scope} names, which every draw takes over the script's and the event's. */
    private static final ThreadLocal<Stream> SCOPED = new ThreadLocal<>();

    /** The open scope's stream, or null outside one. */
    public static Stream scoped() {
        return SCOPED.get();
    }

    /** Opens a scope of {@code s}; the stream before it comes back, for its close. */
    public static Stream enterScope(Stream s) {
        Stream outer = SCOPED.get();
        SCOPED.set(s);
        return outer;
    }

    /** Closes a scope, the stream before it open again. */
    public static void leaveScope(Stream outer) {
        SCOPED.set(outer);
    }

    /** A {@code java.util.Random} over {@code s}. */
    public static java.util.Random randomOver(Stream s) {
        return new StreamRandom(s);
    }

    /** The running content event's stream; no content draws with none (a block, a listener). */
    public static Stream drawStream() {
        java.util.function.Supplier<Stream> s = DRAW.get();
        if (s == null) {
            throw new fastrsc.server.Unreachable("content draws off the plugin task only inside an event a plugin made (rng-streams §4)");
        }
        return s.get();
    }

    /** {@code DataConversions.getRandom()} off the task: a {@code java.util.Random} over {@link #drawStream}. */
    public static java.util.Random randomGenerator() {
        return new StreamRandom(drawStream());
    }
}
