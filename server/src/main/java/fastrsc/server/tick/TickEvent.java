package fastrsc.server.tick;

import jdk.jfr.Category;
import jdk.jfr.DataAmount;
import jdk.jfr.Description;
import jdk.jfr.Label;
import jdk.jfr.Name;
import jdk.jfr.StackTrace;
import jdk.jfr.Timespan;

/**
 * One tick on the game thread, for a flight recording (design §5): its duration, each phase's, what the game thread
 * allocated and what the update phase handed to the connections' writers. Nothing in the tick reads it; with no
 * recording on, the tick reads no clock for it.
 */
@Name("fastrsc.Tick")
@Label("Tick")
@Category("fastrsc")
@StackTrace(false)
public final class TickEvent extends jdk.jfr.Event {

    @Label("Tick")
    public long tick;

    @Label("Players")
    public int players;

    @Label("NPCs")
    public int npcs;

    @Label("Between ticks")
    @Description("The custom walk polls, the backbone, the auction house, the pre-login pass, the login executor")
    @Timespan(Timespan.NANOSECONDS)
    public long between;

    @Label("Events")
    @Description("NPC stat restoration, the non-player events, the joins")
    @Timespan(Timespan.NANOSECONDS)
    public long events;

    @Label("NPCs")
    @Timespan(Timespan.NANOSECONDS)
    public long npcAi;

    @Label("Players")
    @Description("Each player's packets, walk-to, events and step, in PID order")
    @Timespan(Timespan.NANOSECONDS)
    public long playerTicks;

    @Label("Pidless and global")
    @Timespan(Timespan.NANOSECONDS)
    public long global;

    @Label("Logouts")
    @Timespan(Timespan.NANOSECONDS)
    public long logouts;

    @Label("Updates")
    @Description("Each player's view update, time-outs and flush")
    @Timespan(Timespan.NANOSECONDS)
    public long updates;

    @Label("Cleanup")
    @Description("The flags' reset, event removal, the combat vacuum, the digest")
    @Timespan(Timespan.NANOSECONDS)
    public long cleanup;

    @Label("Allocated")
    @Description("Bytes the game thread allocated during the tick")
    @DataAmount(DataAmount.BYTES)
    public long allocated;

    @Label("Flushed")
    @Description("Bytes handed to the connections' writers in the update phase")
    @DataAmount(DataAmount.BYTES)
    public long flushed;

    @Label("Scenery settled")
    @Description("Viewers whose scenery and boundary passes were skipped")
    public int scenerySettled;

    @Label("Scenery, cell moved")
    @Description("Viewers whose scenery passes ran because they stood in another 8-tile cell")
    public int sceneryCell;

    @Label("Scenery, regions changed")
    @Description("Viewers in the same cell whose scenery passes ran because their visible regions changed")
    public int sceneryRegions;

    @Label("Scenery, objects changed")
    @Description("Viewers in the same cell and regions whose scenery passes ran because an object nearby was added or removed")
    public int sceneryObjects;

    private static final com.sun.management.ThreadMXBean THREADS =
            (com.sun.management.ThreadMXBean) java.lang.management.ManagementFactory.getThreadMXBean();

    private long mark;
    private long allocatedAtStart;

    /** Starts the event and its first phase. */
    public void start() {
        begin();
        mark = System.nanoTime();
        allocatedAtStart = THREADS.getCurrentThreadAllocatedBytes();
    }

    /** The time since the last split, and the clock moved on to now. */
    public long split() {
        long now = System.nanoTime();
        long d = now - mark;
        mark = now;
        return d;
    }

    /** Ends and commits the event. */
    public void finish() {
        allocated = THREADS.getCurrentThreadAllocatedBytes() - allocatedAtStart;
        commit();
    }
}
