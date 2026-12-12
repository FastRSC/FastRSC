// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.locks;

import java.util.IdentityHashMap;
import java.util.Map;

public final class TLockSupport {
    private static final Object MONITOR = new Object();
    private static final Map<Thread, Boolean> PERMITS = new IdentityHashMap<>();

    private TLockSupport() {
    }

    public static void unpark(Thread t) {
        if (t == null) {
            return;
        }
        synchronized (MONITOR) {
            PERMITS.put(t, Boolean.TRUE);
            MONITOR.notifyAll();
        }
    }

    public static void park(Object blocker) {
        await(0);
    }

    public static void park() {
        await(0);
    }

    public static void parkNanos(Object blocker, long nanos) {
        if (nanos > 0) {
            await(Math.max(1, nanos / 1_000_000));
        }
    }

    public static void parkNanos(long nanos) {
        parkNanos(null, nanos);
    }

    private static void await(long millis) {
        Thread me = Thread.currentThread();
        synchronized (MONITOR) {
            if (PERMITS.remove(me) != null) {
                return;
            }
            try {
                MONITOR.wait(millis);
            } catch (InterruptedException e) {
                me.interrupt();
            }
            PERMITS.remove(me);
        }
    }
}
