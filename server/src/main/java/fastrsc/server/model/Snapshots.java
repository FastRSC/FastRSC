package fastrsc.server.model;

import java.util.ArrayDeque;
import java.util.Iterator;

/**
 * {@code World.getSnapshots} (World.java:120, :157-168): who said what, newest first, each stamped on the wall clock as it
 * is added (reference World.java:168-171). Its readers are the abuse report's test of who has spoken in the last minute
 * (ReportHandler.java:36-60) and its row's chat log (GameReport.java:39-50), neither of which reads a line past that
 * minute, so such lines are dropped, a deliberate deviation (design §2, U27): upstream keeps every line until the world
 * unloads (World.java:166-167, :471).
 */
public final class Snapshots {

    private static final long MINUTE = 60000;

    private record Line(String owner, String message, long time) {}

    private final ArrayDeque<Line> lines = new ArrayDeque<>();

    /** {@code addEntryToSnapshots} (World.java:166-168). */
    public void add(String owner, String message, long now) {
        lines.addFirst(new Line(owner, message, now));
        while (now - lines.getLast().time() > MINUTE) {
            lines.removeLast();
        }
    }

    /**
     * ReportHandler.java:38-60: newest first, the first line older than a minute ends the search; a line of the name,
     * ignoring case, before it finds it.
     */
    public boolean spokeWithinAMinute(String name, long now) {
        for (Iterator<Line> i = lines.iterator(); i.hasNext();) {
            Line l = i.next();
            if (now - l.time() > MINUTE) {
                return false;
            }
            if (l.owner().equalsIgnoreCase(name)) {
                return true;
            }
        }
        return false;
    }

    /**
     * GameReport.java:39-50: oldest first, each chat line (a null message is another snapshot) of the last minute whose
     * speaker's name holds {@code reported} (case kept) or is it ignoring case, as "[HH:mm:ss dd-MM-yy] name: line" and a
     * newline (DataConversions.java:43, :517-519).
     */
    public String chatlog(String reported, long now, java.time.ZoneId zone) {
        java.time.format.DateTimeFormatter format = java.time.format.DateTimeFormatter.ofPattern("HH:mm:ss dd-MM-yy").withZone(zone);
        StringBuilder out = new StringBuilder();
        for (Iterator<Line> i = lines.descendingIterator(); i.hasNext();) {
            Line l = i.next();
            if (l.message() != null && (l.owner().contains(reported) || l.owner().equalsIgnoreCase(reported)) && now - l.time() < MINUTE) {
                out.append('[').append(format.format(java.time.Instant.ofEpochMilli(l.time()))).append("] ").append(l.owner()).append(": ")
                        .append(l.message()).append('\n');
            }
        }
        return out.toString();
    }
}
