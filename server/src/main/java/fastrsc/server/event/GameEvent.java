package fastrsc.server.event;

import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;

/**
 * A tick event, upstream's {@code GameTickEvent} (event/rsc/GameTickEvent.java): run when its countdown
 * reaches zero, then counted down again from its delay. A delay of 0 or 1 runs it every tick it is
 * processed. It stays in the store until the cleanup after it has stopped.
 */
public abstract class GameEvent {

    /** {@code DuplicationStrategy}: what makes two events the same for the store's de-duplication. */
    public enum Dedup {
        /** One per owner and name; a player is the same owner across logins ({@code new UUID(0, usernameHash)}, Player.java:452). */
        ONE_PER_MOB,
        /** One per name. */
        ONE_PER_SERVER,
        /** Never a duplicate. */
        ALLOW_MULTIPLE
    }

    /** The mob it belongs to: a player's runs in that player's tick, an NPC's or none's in the event phase. */
    final Mob owner;
    /** The de-duplication name: the event's class, or a plugin event's plugin name ({@code GameTickKey.resolveName}). */
    final String name;
    final Dedup dedup;
    private long delayTicks;
    private long ticksBeforeRun;
    /** {@code GameTickEvent.running}, which upstream's events set themselves. */
    protected boolean running = true;
    /** The store it was last added to, which a stop tells. */
    Tracker tracker;
    private int timesRan;

    /** What an event tells the store it is in. */
    interface Tracker {
        void stopped(GameEvent e);
    }

    /**
     * The store whose pass schedules it while it is one of that store's events with no player owner; null otherwise, its
     * countdown then {@link #ticksBeforeRun} itself. Scheduled, its countdown is {@link #zeroAt} less the passes that have
     * visited it ({@link EventStore#visits}).
     */
    EventStore wheel;
    /** Its place in the store's insertion order. */
    long seq;
    long zeroAt;
    /** Moved on by each schedule, so the store's older entries for it are passed over. */
    int gen;
    /** Out of the store in a pass that has yet to reach it, whose snapshot still holds it. */
    boolean leaving;
    /** Put back in the store while {@link #leaving}: its place from the next pass on; -1 for none. */
    long requeue = -1;

    protected GameEvent(Mob owner, String name, Dedup dedup, long delayTicks) {
        this.owner = owner;
        this.name = name;
        this.dedup = dedup;
        this.delayTicks = delayTicks;
        this.ticksBeforeRun = delayTicks;
    }

    /**
     * An event named by its own class, as upstream names every event but a plugin's
     * ({@code String.valueOf(event.getClass())}, GameTickEventStore.java:167-172): each anonymous class its own.
     */
    protected GameEvent(Mob owner, Dedup dedup, long delayTicks) {
        this.owner = owner;
        this.name = getClass().getName();
        this.dedup = dedup;
        this.delayTicks = delayTicks;
        this.ticksBeforeRun = delayTicks;
    }

    /**
     * An event named as {@link #GameEvent(Mob, Dedup, long)} names it, except that one of exactly {@code kind} takes
     * {@code kindName}: content's own instance of a kind the engine also makes, so the store sees both as one class.
     */
    protected GameEvent(Mob owner, Class<?> kind, String kindName, Dedup dedup, long delayTicks) {
        this.owner = owner;
        this.name = getClass() == kind ? kindName : getClass().getName();
        this.dedup = dedup;
        this.delayTicks = delayTicks;
        this.ticksBeforeRun = delayTicks;
    }

    protected abstract void run();

    /** One run: {@link #run}, around which content's events bind the stream their draws take. */
    protected void invoke() {
        run();
    }

    /**
     * {@code GameTickEvent.call} (GameTickEvent.java:43-65): count down first, then run when due. An
     * exception is logged and stops the event, and the pass goes on with the next. What fastrsc does
     * not model ({@link UnsupportedOperationException}) fails the tick, or with {@code notBuilt} containing
     * is logged as any exception is. An {@code Error} passes {@code call}'s catch (GameTickEvent.java:57-66) into the
     * pool's future, which {@code invokeAll} keeps and nobody reads (GameEventHandler.java:84-91, :109-115): the pass
     * goes on, and the event, neither stopped nor counted down again, runs again at the next. It is logged, a
     * deliberate deviation (design §2, U106): upstream logs nothing.
     */
    final void doRun(java.util.function.Consumer<String> log, fastrsc.server.NotBuilt notBuilt) {
        // A scheduled event's visit is counted by the pass itself.
        long left = wheel != null ? ticksBeforeRun() : --ticksBeforeRun;
        if (running && left <= 0) {
            try {
                invoke();
            } catch (UnsupportedOperationException e) {
                notBuilt.contain(e, fastrsc.server.NotBuilt.who(owner), "the event " + name);
                stop();
                return;
            } catch (RuntimeException e) {
                log.accept("Exception while executing GameTickEvent call() " + name + ": " + e);
                stop();
                return;
            } catch (Error e) {
                log.accept("Error while executing GameTickEvent call() " + name + ": " + e);
                return;
            }
            timesRan++;
            countdown(delayTicks);
        }
    }

    private void countdown(long ticks) {
        if (wheel != null) {
            zeroAt = ticks + wheel.visits(this);
            wheel.schedule(this);
        } else {
            ticksBeforeRun = ticks;
        }
    }

    /** Scheduled by {@code s} at {@code seq}, its countdown where it was. */
    void enter(EventStore s, long seq) {
        long left = ticksBeforeRun();
        wheel = null;
        this.seq = seq;
        leaving = false;
        requeue = -1;
        ticksBeforeRun = left;
        wheel = s;
        zeroAt = left + s.visits(this);
        s.schedule(this);
    }

    /** Its own countdown again, from where the store's left it. */
    void leave() {
        long left = ticksBeforeRun();
        wheel = null;
        leaving = false;
        requeue = -1;
        gen++;
        ticksBeforeRun = left;
    }

    public void stop() {
        running = false;
        if (tracker != null) {
            tracker.stopped(this);
        }
    }

    /** {@code running = true}: a stopped event still in the store runs again, its countdown where it was. */
    protected void restart() {
        running = true;
        if (wheel != null) {
            wheel.schedule(this);
        }
    }

    public boolean running() {
        return running;
    }

    public int timesRan() {
        return timesRan;
    }

    /** The de-duplication name; an engine event's is upstream's descriptor for it. */
    public String name() {
        return name;
    }

    public Dedup dedup() {
        return dedup;
    }

    public Mob owner() {
        return owner;
    }

    /** The owner as a player; for an event a player owns. */
    public Player player() {
        return (Player) owner;
    }

    public long delayTicks() {
        return delayTicks;
    }

    /** {@code setDelayTicks}: a new delay, and the countdown from it. */
    public void setDelayTicks(long ticks) {
        delayTicks = ticks;
        countdown(ticks);
    }

    /** {@code resetCountdown} (GameTickEvent.java:85-87): the whole delay again from now. */
    public void resetCountdown() {
        countdown(delayTicks);
    }

    public long ticksBeforeRun() {
        return wheel != null ? zeroAt - wheel.visits(this) : ticksBeforeRun;
    }
}
