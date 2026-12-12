// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Future;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;

/**
 * Every executor fastrsc makes, on TeaVM's green threads: a worker thread per task while under its cap, its tasks in
 * order; scheduled tasks on timers of their own.
 */
public class TThreadPoolExecutor implements TScheduledExecutorService {
    private final int cap;
    private final ThreadFactory factory;
    private final ArrayDeque<Runnable> queue = new ArrayDeque<>();
    private int workers;
    private int idle;
    private boolean shutdown;

    public TThreadPoolExecutor(int cap, ThreadFactory factory) {
        this.cap = cap <= 0 ? Integer.MAX_VALUE : cap;
        this.factory = factory;
    }

    @Override
    public void execute(Runnable task) {
        synchronized (this) {
            if (shutdown) {
                throw new java.util.concurrent.RejectedExecutionException();
            }
            queue.add(task);
            if (idle > 0) {
                notifyAll();
                return;
            }
            if (workers >= cap) {
                return;
            }
            workers++;
        }
        factory.newThread(this::work).start();
    }

    private void work() {
        for (;;) {
            Runnable next;
            synchronized (this) {
                while (queue.isEmpty()) {
                    if (shutdown) {
                        workers--;
                        return;
                    }
                    idle++;
                    try {
                        wait();
                    } catch (InterruptedException e) {
                        workers--;
                        return;
                    } finally {
                        idle--;
                    }
                }
                next = queue.poll();
            }
            try {
                next.run();
            } catch (Throwable e) {
                e.printStackTrace();
            }
        }
    }

    @Override
    public synchronized void shutdown() {
        shutdown = true;
        notifyAll();
    }

    @Override
    public synchronized List<Runnable> shutdownNow() {
        shutdown = true;
        List<Runnable> out = new ArrayList<>(queue);
        queue.clear();
        notifyAll();
        return out;
    }

    public synchronized boolean isShutdown() {
        return shutdown;
    }

    @Override
    public boolean awaitTermination(long timeout, TimeUnit unit) {
        return true;
    }

    @Override
    public <T> Future<T> submit(Callable<T> task) {
        CompletableFuture<T> f = new CompletableFuture<>();
        execute(() -> {
            try {
                f.complete(task.call());
            } catch (Throwable e) {
                f.completeExceptionally(e);
            }
        });
        return f;
    }

    @Override
    public Future<?> submit(Runnable task) {
        return submit(() -> {
            task.run();
            return null;
        });
    }

    public void setRemoveOnCancelPolicy(boolean on) {
    }

    @Override
    public TScheduledFuture<?> schedule(Runnable command, long delay, TimeUnit unit) {
        return new Timed(command, unit.toMillis(delay), -1);
    }

    @Override
    public TScheduledFuture<?> scheduleAtFixedRate(Runnable command, long initialDelay, long period, TimeUnit unit) {
        return new Timed(command, unit.toMillis(initialDelay), unit.toMillis(period));
    }

    private final class Timed implements TScheduledFuture<Object> {
        private boolean cancelled;

        Timed(Runnable command, long delay, long period) {
            factory.newThread(() -> {
                try {
                    Thread.sleep(delay);
                    while (!cancelled && !shutdown) {
                        command.run();
                        if (period < 0) {
                            return;
                        }
                        Thread.sleep(period);
                    }
                } catch (InterruptedException e) {
                    // ended
                }
            }).start();
        }

        @Override
        public boolean cancel(boolean interrupt) {
            cancelled = true;
            return true;
        }

        @Override
        public boolean isCancelled() {
            return cancelled;
        }

        @Override
        public boolean isDone() {
            return cancelled;
        }

        @Override
        public Object get() {
            return null;
        }

        @Override
        public Object get(long timeout, TimeUnit unit) {
            return null;
        }
    }
}
