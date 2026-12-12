// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ThreadFactory;

public final class TExecutors {
    private TExecutors() {
    }

    @SuppressWarnings("unchecked")
    private static <T> T as(Object o) {
        return (T) o;
    }

    public static ExecutorService newFixedThreadPool(int n, ThreadFactory factory) {
        return as(new TThreadPoolExecutor(n, factory));
    }

    public static ExecutorService newSingleThreadExecutor(ThreadFactory factory) {
        return as(new TThreadPoolExecutor(1, factory));
    }

    public static ExecutorService newThreadPerTaskExecutor(ThreadFactory factory) {
        return as(new TThreadPoolExecutor(0, factory));
    }

    public static ScheduledExecutorService newSingleThreadScheduledExecutor(ThreadFactory factory) {
        return as(new TThreadPoolExecutor(1, factory));
    }
}
