package fastrsc.content.runtime;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.server.rng.Streams;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;

/** The script's tick semantics: upstream's PluginTask countdown, on a continuation. */
class ScriptTest {

    private final List<String> log = new ArrayList<>();
    private long tick;

    private Script script(Consumer<Script> body) {
        return new Script("Test.onTest", Streams.seeded(1).stream("plugin:test", 0),
                new ScriptContext(null, null, ScriptContext.EntityType.NONE), new Object[0], body);
    }

    private void note(String what) {
        log.add(tick + ":" + what);
    }

    /** Runs the script's event once per tick, as the player's event pass does, until it ends. */
    private void run(Script s, int ticks) {
        for (tick = 0; tick < ticks && !s.ended(); tick++) {
            s.tick();
        }
    }

    @Test
    void aPauseOfNResumesNTicksLaterAndZeroWaitsOneTick() {
        run(script(s -> {
            note("start");
            s.pause(3);
            note("after 3");
            s.pause(0);
            note("after 0");
            s.pause(1);
            note("after 1");
            s.pause(-2);
            note("after -2");
        }), 20);
        assertEquals(List.of("0:start", "3:after 3", "4:after 0", "5:after 1", "6:after -2"), log);
    }

    @Test
    void aPluginThatNeverWaitsEndsOnTheTickItRan() {
        Script s = script(x -> note("ran"));
        assertTrue(s.tick());
        assertTrue(s.ended());
        assertEquals(List.of("0:ran"), log);
    }

    @Test
    void aStoppedScriptIsNeverResumed() {
        Script s = script(x -> {
            note("start");
            x.pause(1);
            note("resumed");
        });
        s.tick();
        s.stop();
        for (int i = 0; i < 5; i++) {
            assertTrue(s.tick());
        }
        assertEquals(List.of("0:start"), log);
    }

    @Test
    void anEndStopsThePluginWhereItIs() {
        Script s = script(x -> {
            note("start");
            throw new Script.End("Plugin Ended");
        });
        assertTrue(s.tick());
        assertEquals(List.of("0:start"), log);
        assertEquals(null, s.failure());
    }

    /**
     * A plugin that throws an {@code Error}: {@code Method.invoke} hands it over as an {@code InvocationTargetException},
     * which the task logs, and the plugin is over, its script context ended (PluginHandler.java:254-272,
     * PluginTask.java:52-63, :111-124).
     */
    @Test
    void aPluginThatThrowsAnErrorIsOverOnTheTickItThrew() {
        Script s = script(x -> {
            note("start");
            throw new StackOverflowError();
        });
        assertTrue(s.tick());
        assertTrue(s.ended());
        Object failure = s.failure();
        assertTrue(failure instanceof StackOverflowError, String.valueOf(failure));
        assertEquals(List.of("0:start"), log);
    }

    /** The plugin's event runs its script once a tick and is done on the tick the script ends. */
    @Test
    void anEventIsDoneOnTheTickItsScriptEnds() {
        ScriptEvent e = new ScriptEvent(null, null, new ScriptEvent.Carried(new fastrsc.server.model.player.Item[0]), script(x -> {
            note("start");
            x.pause(1);
            note("resumed");
        }));
        tick = 0;
        assertFalse(e.tick());
        tick = 1;
        assertTrue(e.tick());
        assertEquals(List.of("0:start", "1:resumed"), log);
    }

    /** A plugin dispatched from a walk-to action never starts once the player has run another (PluginTickEvent.java:27-35). */
    @Test
    void aPluginWhoseWalkToActionWasReplacedNeverStarts() {
        fastrsc.server.model.player.Player p = new fastrsc.server.model.player.Player("test", 1, 18, 14);
        fastrsc.server.action.WalkToAction mine = new Idle(p);
        p.lastExecutedWalkToAction = new Idle(p);
        ScriptEvent e = new ScriptEvent(p, mine, new ScriptEvent.Carried(new fastrsc.server.model.player.Item[0]), script(x -> note("ran")));
        assertTrue(e.tick());
        assertTrue(log.isEmpty());
    }

    /**
     * The plugins one dispatch starts share their trigger's items, asked about once, before the first runs: one that
     * uses the item up does not keep the next from starting, as upstream runs every plugin that took the trigger
     * (DragonSlayer.java:470-484 joins the map pieces, then InvUseOnItem.java:271-282 says one more is needed).
     */
    @Test
    void aPluginStartsThoughAnEarlierOneOfItsDispatchUsedTheItem() {
        fastrsc.server.model.player.Player p = new fastrsc.server.model.player.Player("test", 1, 18, 14);
        fastrsc.server.model.player.Item piece = new fastrsc.server.model.player.Item(416, 1, false, false);
        p.inventory.add(piece);
        ScriptEvent.Carried carried = new ScriptEvent.Carried(new fastrsc.server.model.player.Item[] {piece});
        ScriptEvent first = new ScriptEvent(p, null, carried, script(x -> {
            note("first");
            p.inventory.remove(piece);
        }));
        ScriptEvent second = new ScriptEvent(p, null, carried, script(x -> note("second")));
        assertTrue(first.tick());
        assertTrue(second.tick());
        assertEquals(List.of("0:first", "0:second"), log);
    }

    /** An item gone before any plugin of the dispatch has run, a drop or a spell's, keeps them all from starting (U178). */
    @Test
    void noPluginOfADispatchStartsOnceTheItemIsGoneBeforeTheFirst() {
        fastrsc.server.model.player.Player p = new fastrsc.server.model.player.Player("test", 1, 18, 14);
        fastrsc.server.model.player.Item piece = new fastrsc.server.model.player.Item(416, 1, false, false);
        p.inventory.add(piece);
        ScriptEvent.Carried carried = new ScriptEvent.Carried(new fastrsc.server.model.player.Item[] {piece});
        ScriptEvent first = new ScriptEvent(p, null, carried, script(x -> note("first")));
        ScriptEvent second = new ScriptEvent(p, null, carried, script(x -> note("second")));
        p.inventory.remove(piece);
        assertTrue(first.tick());
        assertTrue(second.tick());
        assertTrue(log.isEmpty());
    }

    private static final class Idle extends fastrsc.server.action.WalkToAction {
        Idle(fastrsc.server.model.player.Player p) {
            super(p);
        }

        @Override
        protected boolean ready() {
            return false;
        }

        @Override
        protected void run() {}
    }

    @Test
    void drawsTakeTheScriptsStream() {
        Script s = script(x -> {
            x.rng().nextInt(10);
            x.pause(1);
            x.rng().nextInt(10);
        });
        run(s, 5);
        assertEquals(2, s.rng().counter());
    }
}
