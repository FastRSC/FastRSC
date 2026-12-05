package fastrsc.server.ops;

import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryType;
import java.lang.management.MemoryUsage;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * What this JVM's metrics endpoint shows: every source registered (each world booted here, and what its host adds),
 * then the JVM's own heap, memory pools, collections and threads. A scrape reads what the sources keep; it never
 * reaches a game thread or the database.
 */
public final class Metrics {

    /** Something that writes samples at each scrape. */
    public interface Source {
        void write(Exposition out);
    }

    private static final Set<Source> SOURCES = ConcurrentHashMap.newKeySet();

    private Metrics() {}

    public static void add(Source s) {
        SOURCES.add(s);
    }

    public static void remove(Source s) {
        SOURCES.remove(s);
    }

    /** The whole exposition, as {@code GET /metrics} answers it. */
    public static String scrape() {
        Exposition out = new Exposition();
        for (Source s : SOURCES) {
            s.write(out);
        }
        WorldMetrics.writeRealms(out);
        jvm(out);
        return out.text();
    }

    private static void jvm(Exposition out) {
        MemoryUsage heap = ManagementFactory.getMemoryMXBean().getHeapMemoryUsage();
        String[] h = Exposition.labels("area", "heap");
        out.gauge("jvm_memory_used_bytes", "Memory in use, by area.", h, heap.getUsed());
        out.gauge("jvm_memory_committed_bytes", "Memory committed, by area.", h, heap.getCommitted());
        out.gauge("jvm_memory_max_bytes", "The most memory an area may use; -1 for no limit.", h, heap.getMax());
        MemoryUsage nonHeap = ManagementFactory.getMemoryMXBean().getNonHeapMemoryUsage();
        String[] n = Exposition.labels("area", "nonheap");
        out.gauge("jvm_memory_used_bytes", "Memory in use, by area.", n, nonHeap.getUsed());
        out.gauge("jvm_memory_committed_bytes", "Memory committed, by area.", n, nonHeap.getCommitted());
        out.gauge("jvm_memory_max_bytes", "The most memory an area may use; -1 for no limit.", n, nonHeap.getMax());
        for (MemoryPoolMXBean pool : ManagementFactory.getMemoryPoolMXBeans()) {
            if (pool.getType() == MemoryType.HEAP && pool.isValid()) {
                out.gauge("jvm_memory_pool_used_bytes", "A heap pool's memory in use.", Exposition.labels("pool", pool.getName()),
                        pool.getUsage().getUsed());
            }
        }
        for (GarbageCollectorMXBean gc : ManagementFactory.getGarbageCollectorMXBeans()) {
            String[] l = Exposition.labels("gc", gc.getName());
            out.counter("jvm_gc_collection_seconds_count", "Collections (ZGC counts its cycles and its pauses apart).", l,
                    Math.max(0, gc.getCollectionCount()));
            out.counter("jvm_gc_collection_seconds_sum", "Time spent in collections, in seconds.", l,
                    Math.max(0, gc.getCollectionTime()) / 1000.0);
        }
        out.gauge("jvm_threads_current", "Live platform threads.", new String[0], ManagementFactory.getThreadMXBean().getThreadCount());
        out.gauge("process_uptime_seconds", "Seconds since the JVM started.", new String[0],
                ManagementFactory.getRuntimeMXBean().getUptime() / 1000.0);
    }
}
