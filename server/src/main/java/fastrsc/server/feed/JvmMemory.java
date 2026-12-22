package fastrsc.server.feed;

import com.sun.management.GarbageCollectionNotificationInfo;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.List;
import javax.management.ListenerNotFoundException;
import javax.management.NotificationEmitter;
import javax.management.NotificationListener;
import javax.management.openmbean.CompositeData;

/**
 * The JVM's heap and collections as the feed's memory records give them ({@link FeedTick#MEMORY}), read on the game
 * thread: the heap's used and committed bytes from {@code Runtime}, which allocates nothing (the memory bean's
 * {@code getHeapMemoryUsage} makes an object a read), and the collectors' counts and times, about 0.1 to 0.3 µs a read
 * with ZGC's four beans. A collector named {@code ... Cycles} (ZGC's) runs concurrently, so it counts the collections and
 * the others' times are the pauses; a JVM without one counts every collector's, each collection a pause. The last pause's
 * length comes from the collectors' notifications, on the JMX thread that sends them. One for the JVM, every world's
 * recorder sharing it while any holds it: the collectors' beans live as long as the JVM, so the last to give it back
 * takes the listeners off them, else they would keep this class's loader reachable for good (a replay's own, among many).
 */
final class JvmMemory implements FeedRecorder.Memory {

    private static JvmMemory instance;
    private static int users;

    private final Runtime runtime = Runtime.getRuntime();
    private final GarbageCollectorMXBean[] counted;
    private final GarbageCollectorMXBean[] paused;
    private volatile long lastPauseMs = -1;
    private final List<NotificationEmitter> emitters = new ArrayList<>();
    private final List<NotificationListener> listeners = new ArrayList<>();

    private JvmMemory() {
        List<GarbageCollectorMXBean> cycles = new ArrayList<>();
        List<GarbageCollectorMXBean> pauses = new ArrayList<>();
        for (GarbageCollectorMXBean b : ManagementFactory.getGarbageCollectorMXBeans()) {
            (concurrent(b.getName()) ? cycles : pauses).add(b);
            if (!concurrent(b.getName()) && b instanceof NotificationEmitter e) {
                NotificationListener l = (n, handback) -> {
                    if (GarbageCollectionNotificationInfo.GARBAGE_COLLECTION_NOTIFICATION.equals(n.getType())) {
                        lastPauseMs = GarbageCollectionNotificationInfo.from((CompositeData) n.getUserData()).getGcInfo().getDuration();
                    }
                };
                e.addNotificationListener(l, null, null);
                emitters.add(e);
                listeners.add(l);
            }
        }
        this.counted = array(cycles.isEmpty() ? pauses : cycles);
        this.paused = array(pauses);
    }

    /**
     * {@code beans} as an array, made by hand: the WebAssembly world's class library throws ClassCastException on {@code
     * toArray(GarbageCollectorMXBean[]::new)} (:sandbox's classlib, whose bean type stands in for the JDK's).
     */
    private static GarbageCollectorMXBean[] array(List<GarbageCollectorMXBean> beans) {
        GarbageCollectorMXBean[] out = new GarbageCollectorMXBean[beans.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = beans.get(i);
        }
        return out;
    }

    /** The JVM's reader, made and registered with the collectors by its first user; each {@link #release}s it once. */
    static synchronized JvmMemory acquire() {
        if (instance == null) {
            instance = new JvmMemory();
        }
        users++;
        return instance;
    }

    /** How many hold the reader now. */
    static synchronized int users() {
        return users;
    }

    /** One user is done with it; the last takes the listeners off the collectors' beans. */
    static synchronized void release(JvmMemory m) {
        if (m != instance || users == 0) {
            throw new IllegalStateException("released a JVM memory reader not acquired");
        }
        if (--users == 0) {
            for (int i = 0; i < m.emitters.size(); i++) {
                try {
                    m.emitters.get(i).removeNotificationListener(m.listeners.get(i));
                } catch (ListenerNotFoundException e) {
                    throw new IllegalStateException(e);
                }
            }
            instance = null;
        }
    }

    private static boolean concurrent(String collector) {
        return collector.endsWith(" Cycles");
    }

    @Override
    public void read(long[] into) {
        long committed = runtime.totalMemory();
        into[0] = committed - runtime.freeMemory();
        into[1] = committed;
        long n = 0;
        for (GarbageCollectorMXBean b : counted) {
            n += Math.max(0, b.getCollectionCount());
        }
        into[2] = n;
        long ms = 0;
        for (GarbageCollectorMXBean b : paused) {
            ms += Math.max(0, b.getCollectionTime());
        }
        into[3] = ms;
        into[4] = lastPauseMs;
    }
}
