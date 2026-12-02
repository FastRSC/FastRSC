package fastrsc.server.event;

/**
 * An event with no owner that runs once, upstream's {@code SingleEvent} (event/SingleEvent.java): a
 * delay of 0 runs it in the next event phase after it was added.
 */
public final class WorldEvent extends GameEvent {

    private final Runnable action;

    public WorldEvent(String descriptor, long delayTicks, Runnable action) {
        super(null, descriptor, Dedup.ALLOW_MULTIPLE, delayTicks);
        this.action = action;
    }

    @Override
    protected void run() {
        action.run();
        stop();
    }
}
