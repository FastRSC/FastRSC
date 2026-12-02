package fastrsc.server.event;

import fastrsc.server.model.player.Player;

/**
 * A plugin's action as upstream queues it ({@code PluginHandler.invokePluginAction}, PluginHandler.java:
 * 232-305): a {@code PluginTickEvent} named {@code <Plugin class>.on<Trigger>}, one per player and name,
 * no delay, so it runs in the player's event pass every tick from the one it was queued in. Each run is
 * one run of its task; the event stops on the tick the task finishes (the reference retires a finished
 * plugin on its own tick in lockstep, reference PluginTickEvent.java:55-62), and leaves the store at that
 * tick's cleanup. Until then a second one under the same name is refused, so a second click of the same
 * kind does nothing while the first plugin runs.
 */
public final class PluginEvent extends GameEvent {

    /** The plugin's run, upstream's {@code PluginTask} as its {@code PluginTickEvent} drives it. */
    public interface Task {

        /** One run of the event (PluginTickEvent.java:27-58): true once the plugin has finished. */
        boolean tick();

        /** The event stopped (a logout, an exception): the plugin never runs again (PluginTickEvent.java:61-64). */
        default void stop() {}
    }

    private final Task task;

    /** A plugin that finishes in its first run. */
    public PluginEvent(Player owner, String pluginName, Runnable action) {
        this(owner, pluginName, () -> {
            action.run();
            return true;
        });
    }

    public PluginEvent(Player owner, String pluginName, Task task) {
        super(owner, pluginName, Dedup.ONE_PER_MOB, 0);
        this.task = task;
    }

    @Override
    protected void run() {
        if (task.tick()) {
            stop();
        }
    }

    @Override
    public void stop() {
        super.stop();
        task.stop();
    }
}
