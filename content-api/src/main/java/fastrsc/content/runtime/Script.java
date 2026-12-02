package fastrsc.content.runtime;

import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.server.rng.Stream;
import java.util.function.Consumer;
import jdk.internal.vm.Continuation;
import jdk.internal.vm.ContinuationScope;

/**
 * One plugin invocation, upstream's {@code PluginTask} (event/rsc/PluginTask.java), run as a
 * continuation on the game thread instead of on a thread of its own. Ported content waits only through
 * {@link #pause}, on the handle every waiting helper is passed.
 *
 * <p>The countdown is {@code GameTickEvent}'s as {@code PluginTickEvent} drives it: the event runs every
 * tick (delay 0, PluginTickEvent.java:20), and each run counts the task down once and resumes it at zero
 * or below (GameTickEvent.java:42-53, PluginTask.java:68-81). A pause of {@code n} therefore resumes
 * {@code max(n, 1)} ticks later, in the same phase of the tick: {@code pause(0)} waits one tick, as
 * {@code pause(1)} does.
 *
 * <p>Stopping a script means never resuming it. Upstream interrupts the plugin's thread
 * (PluginTask.java:111-124), which throws out of the pause (PluginTask.java:89-100); no plugin catches
 * that and goes on to act (content-port.md, interruption), so the outcome is the same.
 *
 * <p>A continuation has no thread stack, so a dialogue that calls itself goes on as long as it is answered, a
 * deliberate deviation (design §2, U42): upstream's plugin thread overflows its stack after about 4,000 answers to Ungadulu
 * (LegendsQuestUngadulu.java:504, :551, :606), and the conversation ends.
 */
public final class Script {

    private static final ContinuationScope SCOPE = new ContinuationScope("content");

    /** A plugin's {@code end()}: it stops where it is (Functions.java:712-714, RuneScript.java:205-207). */
    public static final class End extends RuntimeException {
        public End(String message) {
            super(message, null, false, false);
        }
    }

    private final String name;
    private final Stream rng;
    private java.util.Random random;
    private final ScriptContext context;
    private final Continuation continuation;
    private long delayTicks;
    private long ticksBeforeRun;
    private boolean started;
    private boolean ended;
    private Throwable failure;
    /** What fails the tick when the continuation gives it back: a gap, or any failure of the engine's own plugins. */
    private Throwable fatal;
    private final boolean engineCode;
    /** Its {@code PluginTickEvent} (PluginTask.java's {@code pluginTickEvent}), once queued. */
    private fastrsc.server.event.GameEvent pluginEvent;

    /** The script whose continuation the game thread is running, if any. */
    private static final ThreadLocal<Script> RUNNING = new ThreadLocal<>();
    /** What runs once the plugin has ended ({@link #whenEnded}); null for nothing. */
    private Runnable whenEnded;
    /** What runs as the body starts ({@link #whenStarted}); null for nothing. */
    private Runnable whenStarted;
    /** Whether the body returned, or ended as a plugin ends: not stopped, not failed. */
    private boolean finished;

    /**
     * @param name the plugin event's name, {@code <class simple name>.on<Trigger>} (PluginHandler.java:252)
     * @param rng the dispatch stream: {@code plugin:<class>} and its owner (rng-streams §4)
     * @param data the trigger's arguments, which start the script context (PluginTask.java:102-109)
     * @param body the plugin's {@code on*} method, given this handle
     */
    public Script(String name, Stream rng, ScriptContext context, Object[] data, Consumer<Script> body) {
        this(name, rng, context, data, body, false);
    }

    /**
     * A plugin class the engine implements (the test fixture), run as upstream runs every plugin, so
     * that content it calls can wait in it. Its failures fail the tick, as the engine's own code does.
     */
    public static Script ofEngine(String name, Stream rng, ScriptContext context, Object[] data, Consumer<Script> body) {
        return new Script(name, rng, context, data, body, true);
    }

    private Script(String name, Stream rng, ScriptContext context, Object[] data, Consumer<Script> body, boolean engineCode) {
        this.name = name;
        this.rng = rng;
        this.context = context;
        this.engineCode = engineCode;
        this.continuation = new Continuation(SCOPE, () -> {
            context.startScript(this, data);
            if (whenStarted != null) {
                whenStarted.run();
            }
            try {
                body.accept(this);
                finished = true;
            } catch (End e) {
                // An ended plugin returns from its action as a finished one does (PluginHandler.java:256-275).
                finished = true;
            } catch (UnsupportedOperationException e) {
                // What fastrsc has not built yet: the tick fails, as the engine's own events do; contained, the plugin is
                // over as one that throws is (PluginHandler.java:254-272).
                fastrsc.server.NotBuilt notBuilt = context.getWorld().engine().notBuilt;
                if (this.engineCode || notBuilt.mode() == fastrsc.server.NotBuilt.Mode.STOP) {
                    fatal = e;
                } else {
                    fastrsc.content.api.model.entity.player.Player owner = context.getContextPlayer();
                    notBuilt.contain(e, fastrsc.server.NotBuilt.who(owner == null ? null : owner.engine()), "the plugin " + this.name);
                    failure = e;
                }
            } catch (RuntimeException | Error e) {
                if (this.engineCode) {
                    fatal = e;
                } else {
                    // Logged, and the plugin is over (PluginHandler.java:256-275, PluginTask.java:53-64): an Error too,
                    // which Method.invoke hands over as an InvocationTargetException.
                    failure = e;
                }
            }
            end();
        });
    }

    /** The script the game thread is running now, or null outside every script. */
    public static Script running() {
        return RUNNING.get();
    }

    /** The player the event now running was made for; null outside such an event. */
    private static final ThreadLocal<fastrsc.server.model.player.Player> EVENT_FOR = new ThreadLocal<>();

    /**
     * The engine's player the running script acts for; outside a script, the player the event now running was made
     * for (a projectile's landing, a chest's delayed drop); null for neither.
     */
    public static fastrsc.server.model.player.Player acting() {
        Script s = RUNNING.get();
        if (s == null || s.getScriptContext() == null) {
            return EVENT_FOR.get();
        }
        fastrsc.content.api.model.entity.player.Player p = s.getScriptContext().getContextPlayer();
        return p == null ? EVENT_FOR.get() : p.engine();
    }

    /** {@code body} as an event made for {@code player}: what it hands over is {@code player}'s to hand over. */
    public static void actingFor(fastrsc.server.model.player.Player player, Runnable body) {
        fastrsc.server.model.player.Player was = EVENT_FOR.get();
        EVENT_FOR.set(player);
        try {
            body.run();
        } finally {
            EVENT_FOR.set(was);
        }
    }

    public String name() {
        return name;
    }

    /** The dispatch context's stream: every draw the plugin makes outside a scope of its own takes it. */
    public Stream rng() {
        return rng;
    }

    /** {@link #rng} as a {@code java.util.Random}, for upstream's {@code DataConversions.getRandom()}. */
    public java.util.Random random() {
        if (random == null) {
            random = new StreamRandom(rng);
        }
        return random;
    }

    public ScriptContext getScriptContext() {
        return context;
    }

    /** {@code PluginTask.pause}: give the tick back for {@code ticks} ticks (PluginTask.java:89-100). */
    public void pause(int ticks) {
        if (Continuation.getCurrentContinuation(SCOPE) != continuation) {
            throw new IllegalStateException(name + " paused from outside its own script");
        }
        delayTicks = ticks;
        ticksBeforeRun = ticks;
        Continuation.yield(SCOPE);
    }

    /**
     * One run of the plugin's event: count down, and resume when due. True once the plugin has finished,
     * on the tick it finished: the reference pins upstream's linger race that way in lockstep (reference
     * PluginTickEvent.java:55-62, upstream's race at PluginTickEvent.java:43-58), and fastrsc keeps that
     * outcome everywhere.
     */
    public boolean tick() {
        if (ended) {
            return true;
        }
        ticksBeforeRun--;
        if (ticksBeforeRun <= 0) {
            ticksBeforeRun = delayTicks;
            started = true;
            Script outer = RUNNING.get();
            RUNNING.set(this);
            try {
                continuation.run();
            } finally {
                RUNNING.set(outer);
            }
            if (fatal instanceof RuntimeException r) {
                throw r;
            }
            if (fatal instanceof Error e) {
                throw e;
            }
        }
        return ended;
    }

    /** True once the plugin has run at all: {@code PluginTask.isInitialized} (PluginTask.java:141). */
    public boolean started() {
        return started;
    }

    public boolean ended() {
        return ended;
    }

    void pluginEvent(fastrsc.server.event.GameEvent e) {
        pluginEvent = e;
    }

    fastrsc.server.event.GameEvent pluginEvent() {
        return pluginEvent;
    }

    /** The exception or error the plugin ended on, which upstream logs; null otherwise. */
    public Throwable failure() {
        return failure;
    }

    /**
     * {@code PluginTask.stop}: never resumed again. Its script context ends as upstream's
     * {@code unregisterPluginThread} ends it (PluginTask.java:111-124).
     */
    public void stop() {
        end();
    }

    /** Whether the plugin's body returned or ended as a plugin ends, rather than being stopped or failing. */
    boolean finished() {
        return finished;
    }

    /** {@code r} run as the plugin's body starts, before it runs. */
    void whenStarted(Runnable r) {
        whenStarted = r;
    }

    /** {@code r} run once the plugin has ended, however it ends: finished, failed or stopped. */
    void whenEnded(Runnable r) {
        whenEnded = r;
    }

    private void end() {
        if (!ended) {
            ended = true;
            context.endScript(this);
            if (whenEnded != null) {
                whenEnded.run();
            }
        }
    }
}
