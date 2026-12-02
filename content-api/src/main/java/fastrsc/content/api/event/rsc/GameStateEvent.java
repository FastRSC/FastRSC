package fastrsc.content.api.event.rsc;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.Callable;

/**
 * Upstream's {@code GameStateEvent} (com/openrsc/server/event/rsc/GameStateEvent.java): an event that runs a
 * numbered state each time it is due, each state naming the next and its delay; a delay of 0 runs the next
 * state at once. It has no notify links ({@code GameNotifyEvent}): no ported content names them.
 *
 * <p>Upstream's state tasks log and swallow what they throw, and a state that fails ends the event
 * (GameStateEvent.java:78-86, :101-114). Kept, but for {@link UnsupportedOperationException}: a refusal of
 * the port fails the tick, as the engine's events do, rather than passing as upstream's swallowed failure.
 */
public abstract class GameStateEvent extends GameTickEvent {

    private static final int STATE_WAITING_FOR_NOTIFY = -1;
    private static final int STATE_ENDED = -2;
    private static final int STATE_CLEANUP = -3;

    private int eventState = 0;
    private final Map<Integer, StateEventTask> tasks = new HashMap<>();


    /** GameStateEvent.java:27-30: its states are added by {@link #init}, at once. */
    public GameStateEvent(World world, Mob owner, int initTickDelay, String descriptor) {
        super(world, owner, initTickDelay, descriptor, DuplicationStrategy.ALLOW_MULTIPLE);
        this.init();
    }

    public abstract void init();

    /** GameStateEvent.java:34-36. */
    public abstract class StateEventTask implements Callable<StateEventContext> {
        public abstract StateEventContext call();
    }

    /** GameStateEvent.java:38-59. */
    @Override
    public void run() {
        if (getState() == STATE_WAITING_FOR_NOTIFY) {
            return;
        } else if (getState() == STATE_ENDED) {
            stop();
            return;
        }
        StateEventContext result = action();
        if (result == null) {
            stop();
        } else {
            setState(result.getState());
            setDelayTicks(result.getDelay());
            if (result.getDelay() == 0) {
                run();
            }
        }
    }

    /** GameStateEvent.java:61-68: a cleanup state runs once the event stops. */
    @Override
    public void stop() {
        super.stop();
        if (hasState(STATE_CLEANUP)) {
            setState(STATE_CLEANUP);
            action();
        }
    }

    public boolean hasState(final int state) {
        return tasks.containsKey(state);
    }

    private StateEventContext action() {
        return action(getState());
    }

    /** GameStateEvent.java:78-86: a missing state's null task fails here too, logged, the event's end. */
    private StateEventContext action(final int state) {
        StateEventContext result = null;
        try {
            result = tasks.get(state).call();
        } catch (Exception a) {
            refusal(a);
            getWorld().log("action() for Event \"" + getDescriptor() + "\": " + a.getMessage());
        }
        return result;
    }

    /** A refusal of the port in the event's own catches: it stops the tick, or contained is caught as upstream's are. */
    private void refusal(Exception e) {
        if (e instanceof UnsupportedOperationException u) {
            getWorld().engine().notBuilt.contain(u, fastrsc.server.NotBuilt.who(getOwner() == null ? null : getOwner().engineMob()),
                    "the event " + getDescriptor());
        }
    }

    /** GameStateEvent.java:88-95: a negative state is refused, logged. */
    public void addState(final int state, final Callable<StateEventContext> block) {
        if (state < 0) {
            getWorld().log("Invalid addState(" + state + ") for Event \"" + getDescriptor() + "\"");
            return;
        }
        addStateInternal(state, block);
    }

    public void addCleanupState(final Callable<StateEventContext> block) {
        addStateInternal(STATE_CLEANUP, block);
    }

    /** GameStateEvent.java:101-114. */
    private void addStateInternal(final int state, final Callable<StateEventContext> block) {
        tasks.put(state, new StateEventTask() {
            @Override
            public StateEventContext call() {
                try {
                    return block.call();
                } catch (Exception a) {
                    refusal(a);
                    getWorld().log("addState() for Event \"" + getDescriptor() + "\": " + a.getMessage() + " (" + a + ")");
                }
                return null;
            }
        });
    }

    public StateEventContext invokeNextState() {
        return invokeNextState(0);
    }

    public StateEventContext invokeNextState(final int delay) {
        return invoke(getState() + 1, delay);
    }

    public StateEventContext invoke(final int state) {
        return invoke(state, 0);
    }

    public StateEventContext invoke(final int state, final int delay) {
        return new StateEventContext(state, delay);
    }

    public int getState() {
        return this.eventState;
    }

    /** GameStateEvent.java:164-170: a negative state other than the three markers is refused, logged. */
    public void setState(int state) {
        if (state < 0 && (state != STATE_CLEANUP && state != STATE_ENDED && state != STATE_WAITING_FOR_NOTIFY)) {
            getWorld().log("Invalid setState(" + state + ") for Event \"" + getDescriptor() + "\"");
            return;
        }
        this.eventState = state;
    }

    /** GameStateEvent.java:187-203. */
    public class StateEventContext {
        private final int delay;
        private final int state;

        public StateEventContext(int state, int delay) {
            this.delay = delay;
            this.state = state;
        }

        public int getDelay() {
            return this.delay;
        }

        public int getState() {
            return this.state;
        }
    }
}
