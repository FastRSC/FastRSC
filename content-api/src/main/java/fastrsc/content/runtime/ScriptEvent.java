package fastrsc.content.runtime;

import fastrsc.server.action.WalkToAction;
import fastrsc.server.event.PluginEvent;
import fastrsc.server.model.player.Player;

/**
 * A plugin's run as its event drives it, upstream's {@code PluginTickEvent.run} (event/rsc/PluginTickEvent.java:
 * 27-58): the task of the engine's {@link PluginEvent}, which runs it every tick in its owner's event
 * pass and stops on the tick it finishes. The event's name, {@code <plugin class's simple name>.on<Trigger>},
 * and its owner are its de-duplication key (GameTickEventStore.java:172-226), so two classes with one
 * simple name share it.
 */
public final class ScriptEvent implements PluginEvent.Task {

    private final Player owner;
    private final WalkToAction walkToAction;
    private final Carried carried;
    private final Script script;

    /**
     * The owner's items a trigger names, each the inventory's or the equipment's object, shared by the plugins one dispatch
     * starts. Whether they are all still carried is asked once, when the first of those plugins first runs, and holds for
     * the rest: upstream runs each plugin that took the trigger, the later ones after the earlier have used the items
     * (DragonSlayer.java:470-473 and InvUseOnItem.java:271-282 both take two map pieces).
     */
    public static final class Carried {
        private final fastrsc.server.model.player.Item[] items;
        private Boolean held;

        public Carried(fastrsc.server.model.player.Item[] items) {
            this.items = items;
        }

        boolean held(Player owner) {
            if (held == null) {
                held = true;
                for (fastrsc.server.model.player.Item item : items) {
                    if (!carries(owner, item)) {
                        held = false;
                        break;
                    }
                }
            }
            return held;
        }
    }

    /**
     * @param walkToAction the walk-to action the dispatch came from, or null: the plugin never starts if
     *     the player has run another one since (PluginTickEvent.java:27-35)
     * @param carried the trigger's items, shared by the dispatch's plugins: the plugin never starts if one is no longer
     *     carried when the first of them starts ({@link #tick})
     */
    public ScriptEvent(Player owner, WalkToAction walkToAction, Carried carried, Script script) {
        this.owner = owner;
        this.walkToAction = walkToAction;
        this.carried = carried;
        this.script = script;
    }

    public Script script() {
        return script;
    }

    /**
     * A plugin first runs in its owner's event pass, after the rest of the tick's packets and the plugins queued before it
     * (Player.java:2413-2423), and its owner is busy only from that run (ScriptContext.java:397-409). An item of the
     * trigger's may be gone by then: alched or enchanted by a packet behind the trigger's, dropped by a drop queued
     * before it, used up by another plugin. Upstream runs the plugin anyway, and one that takes the item without looking
     * gives its product for nothing (InvUseOnItem.java:297-305). Here a plugin whose trigger's item is no longer carried
     * never starts, as one whose walk-to action was replaced never does (PluginTickEvent.java:27-35),
     * a deliberate deviation (design §2, U178).
     */
    @Override
    public boolean tick() {
        if (walkToAction != null && owner != null && walkToAction != owner.lastExecutedWalkToAction && !script.started()) {
            return true;
        }
        if (!script.started() && owner != null && !carried.held(owner)) {
            return true;
        }
        if (owner != null && owner.content instanceof fastrsc.content.api.model.entity.player.Player view) {
            view.fromEngine();
            try {
                return script.tick();
            } finally {
                view.toEngine();
            }
        }
        return script.tick();
    }

    /** The very object in the inventory or the equipment, not another of its id. */
    static boolean carries(Player p, fastrsc.server.model.player.Item item) {
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i == item) {
                return true;
            }
        }
        for (fastrsc.server.model.player.Item i : p.equipment) {
            if (i == item) {
                return true;
            }
        }
        return false;
    }

    /** {@code PluginTickEvent.stop} (PluginTickEvent.java:61-64): the event and its script. */
    @Override
    public void stop() {
        script.stop();
    }
}
