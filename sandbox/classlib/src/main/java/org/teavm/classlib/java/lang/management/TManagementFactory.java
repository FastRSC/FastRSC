// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.java.lang.management;

import java.util.List;

public final class TManagementFactory {
    private static final long START = System.currentTimeMillis();

    private TManagementFactory() {
    }

    public static List<TGarbageCollectorMXBean> getGarbageCollectorMXBeans() {
        return List.of();
    }

    public static List<TMemoryPoolMXBean> getMemoryPoolMXBeans() {
        return List.of();
    }

    public static TMemoryMXBean getMemoryMXBean() {
        return new TMemoryMXBean() {
            @Override
            public TMemoryUsage getHeapMemoryUsage() {
                return new TMemoryUsage();
            }

            @Override
            public TMemoryUsage getNonHeapMemoryUsage() {
                return new TMemoryUsage();
            }
        };
    }

    public static TRuntimeMXBean getRuntimeMXBean() {
        return () -> System.currentTimeMillis() - START;
    }

    public static TThreadMXBean getThreadMXBean() {
        return new org.teavm.classlib.com.sun.management.TThreadMXBean() {
            @Override
            public int getThreadCount() {
                return 1;
            }

            @Override
            public long getCurrentThreadAllocatedBytes() {
                return -1;
            }
        };
    }

    public static <T extends TPlatformManagedObject> T getPlatformMXBean(Class<T> type) {
        return null;
    }
}
