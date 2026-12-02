package fastrsc.content.api.event.custom;

import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code HourlyEvent} (com/openrsc/server/event/custom/HourlyEvent.java): a world event every
 * second that acts once an hour, at {@code minute} past. The clock is the world's wall time in whole
 * seconds, a calendar read: the host's clock live, as upstream's, and the recorded one in lockstep, as the
 * reference's {@code getWorld().now()} (reference HourlyEvent.java:27, :42).
 */
public class HourlyEvent extends DelayedEvent {

    private final int lifeTime;
    private final long started;
    private long timestamp;
    private final int minute;


    /** HourlyEvent.java:21-23: on the hour. */
    HourlyEvent(World world, int lifeTime, String descriptor) {
        this(world, lifeTime, 0, descriptor);
    }

    /**
     * HourlyEvent.java:25-38: the first action is due at the next {@code minute} past the hour, or at once
     * in the minute itself, since the start is set an hour back from it.
     */
    HourlyEvent(World world, int lifeTime, int minute, String descriptor) {
        super(world, null, 1000, descriptor, DuplicationStrategy.ALLOW_MULTIPLE);
        final long now = (long) (getWorld().wallTime() / 1000D);
        if (minute < 0 || minute > 60) {
            world.log("HourlyEvent is trying to create a minute offset that does not lie within an hour.");
        }
        this.lifeTime = lifeTime;
        short currentMinute = (short) ((now % 3600) / 60D);
        short currentSecond = (short) (now % 60);
        this.timestamp = this.started = now - (currentMinute * 60) - ((60 - minute) * 60) - currentSecond + (currentMinute > minute ? 3600 : 0);
        this.minute = minute;
    }

    /** HourlyEvent.java:40-50. */
    @Override
    public void run() {
        if ((long) (getWorld().wallTime() / 1000D) - this.timestamp < 3600) {
            return;
        }
        this.timestamp += 3600;
        this.action();
        if (getLifeTimeLeft() <= 0) {
            stop();
        }
    }

    /** HourlyEvent.java:52-54. */
    public long getLifeTimeLeft() {
        return getLifeTime() - getElapsedHours();
    }

    /** HourlyEvent.java:56-58. */
    public long getElapsedHours() {
        return (this.timestamp - this.started) / 3600;
    }

    /** HourlyEvent.java:60-61. */
    public void action() {
    }

    public int getLifeTime() {
        return lifeTime;
    }

    public int getMinute() {
        return minute;
    }
}
