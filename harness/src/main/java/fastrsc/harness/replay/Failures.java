package fastrsc.harness.replay;

import java.lang.management.ManagementFactory;
import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryUsage;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;

/** A failure as one line: every throwable in its cause chain, and what ran out when one is a VM error. */
public final class Failures {

    private Failures() {}

    /** {@link #chain}, then, when the chain holds a {@link VirtualMachineError}, the resource it ran out of. */
    public static String describe(Throwable t) {
        String chain = chain(t);
        for (Throwable c : causes(t)) {
            if (c instanceof VirtualMachineError e) {
                return chain + "; " + resource(e);
            }
        }
        return chain;
    }

    /**
     * Each throwable's class and message, outermost first, joined by "; caused by". A cause whose
     * {@code toString()} the throwable before it already carries in its message is left out.
     */
    public static String chain(Throwable t) {
        StringBuilder out = new StringBuilder();
        String previous = null;
        for (Throwable c : causes(t)) {
            String s = c.toString();
            if (previous == null) {
                out.append(s);
            } else if (!previous.contains(s)) {
                out.append("; caused by ").append(s);
            }
            previous = s;
        }
        return out.toString();
    }

    private static List<Throwable> causes(Throwable t) {
        List<Throwable> out = new ArrayList<>();
        Map<Throwable, Boolean> seen = new IdentityHashMap<>();
        for (Throwable c = t; c != null && seen.put(c, true) == null; c = c.getCause()) {
            out.add(c);
        }
        return out;
    }

    /** Which resource {@code e} ran out of, and how this JVM's memory, threads and target loaders stand now. */
    static String resource(VirtualMachineError e) {
        String message = String.valueOf(e.getMessage());
        String what;
        if (e instanceof StackOverflowError) {
            what = "a thread's stack";
        } else if (!(e instanceof OutOfMemoryError)) {
            what = "nothing named: " + e;
        } else if (message.contains("Metaspace")) {
            what = "metaspace";
        } else if (message.contains("Compressed class space")) {
            what = "compressed class space";
        } else if (message.contains("native thread")) {
            what = "native threads";
        } else if (message.contains("irect buffer memory")) {
            what = "direct buffer memory";
        } else if (message.contains("heap space") || message.contains("GC overhead") || message.contains("array size")) {
            what = "the Java heap";
        } else {
            what = "\"" + message + "\"";
        }
        String ranOut = "ran out of " + what;
        try {
            MemoryUsage heap = ManagementFactory.getMemoryMXBean().getHeapMemoryUsage();
            StringBuilder state = new StringBuilder(ranOut).append(" (heap ").append(mb(heap));
            for (MemoryPoolMXBean pool : ManagementFactory.getMemoryPoolMXBeans()) {
                if (pool.getName().equals("Metaspace") || pool.getName().equals("Compressed Class Space")) {
                    state.append(", ").append(pool.getName().toLowerCase()).append(' ').append(mb(pool.getUsage()));
                }
            }
            state.append(", ").append(ManagementFactory.getThreadMXBean().getThreadCount()).append(" platform threads; target loaders: ")
                    .append(TargetServer.openLoaders()).append(" open, ").append(TargetServer.closedLoadersInMemory())
                    .append(" closed but still in memory)");
            return state.toString();
        } catch (VirtualMachineError | RuntimeException again) {
            // reading the state ran out too: the resource alone
            return ranOut;
        }
    }

    private static String mb(MemoryUsage u) {
        long max = u.getMax();
        return (u.getUsed() >> 20) + " of " + (max < 0 ? "unbounded" : (max >> 20) + " MB");
    }
}
