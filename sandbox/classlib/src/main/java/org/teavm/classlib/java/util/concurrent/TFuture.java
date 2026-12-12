// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

public interface TFuture<V> {
    enum State { RUNNING, SUCCESS, FAILED, CANCELLED }

    boolean cancel(boolean mayInterruptIfRunning);

    boolean isCancelled();

    boolean isDone();

    V get() throws InterruptedException, java.util.concurrent.ExecutionException;

    V get(long timeout, java.util.concurrent.TimeUnit unit) throws InterruptedException, java.util.concurrent.ExecutionException,
            java.util.concurrent.TimeoutException;
}
