// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

public interface TExecutorService extends java.util.concurrent.Executor {
    void shutdown();

    java.util.List<Runnable> shutdownNow();

    boolean awaitTermination(long timeout, java.util.concurrent.TimeUnit unit) throws InterruptedException;

    <T> java.util.concurrent.Future<T> submit(java.util.concurrent.Callable<T> task);

    java.util.concurrent.Future<?> submit(Runnable task);

    default void close() {
        shutdown();
    }
}
