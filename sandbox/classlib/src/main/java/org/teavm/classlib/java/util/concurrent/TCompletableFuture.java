// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.BiConsumer;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.Supplier;

public class TCompletableFuture<T> implements TFuture<T>, TCompletionStage<T> {
    private boolean done;
    private Object value;
    private Throwable failure;
    private List<Runnable> waiting;

    public TCompletableFuture() {
    }

    @SuppressWarnings("unchecked")
    private static <U> CompletableFuture<U> cast(TCompletableFuture<U> f) {
        return (CompletableFuture<U>) (Object) f;
    }

    @SuppressWarnings("unchecked")
    private static <U> TCompletableFuture<U> of(CompletableFuture<U> f) {
        return (TCompletableFuture<U>) (Object) f;
    }

    public static <U> CompletableFuture<U> completedFuture(U value) {
        TCompletableFuture<U> f = new TCompletableFuture<>();
        f.complete(value);
        return cast(f);
    }

    public static <U> CompletableFuture<U> failedFuture(Throwable ex) {
        TCompletableFuture<U> f = new TCompletableFuture<>();
        f.completeExceptionally(ex);
        return cast(f);
    }

    public static <U> CompletableFuture<U> supplyAsync(Supplier<U> supplier, Executor executor) {
        TCompletableFuture<U> f = new TCompletableFuture<>();
        executor.execute(() -> {
            try {
                f.complete(supplier.get());
            } catch (Throwable e) {
                f.completeExceptionally(e);
            }
        });
        return cast(f);
    }

    public static CompletableFuture<Void> runAsync(Runnable r, Executor executor) {
        return supplyAsync(() -> {
            r.run();
            return null;
        }, executor);
    }

    public boolean complete(T v) {
        return finish(v, null);
    }

    public boolean completeExceptionally(Throwable ex) {
        return finish(null, ex == null ? new NullPointerException() : ex);
    }

    private boolean finish(Object v, Throwable ex) {
        List<Runnable> run;
        synchronized (this) {
            if (done) {
                return false;
            }
            done = true;
            value = v;
            failure = ex;
            run = waiting;
            waiting = null;
            notifyAll();
        }
        if (run != null) {
            for (Runnable r : run) {
                r.run();
            }
        }
        return true;
    }

    private void onDone(Runnable r) {
        synchronized (this) {
            if (!done) {
                if (waiting == null) {
                    waiting = new ArrayList<>();
                }
                waiting.add(r);
                return;
            }
        }
        r.run();
    }

    private static Throwable wrapped(Throwable ex) {
        return ex instanceof CompletionException ? ex : new CompletionException(ex);
    }

    private static Throwable cause(Throwable ex) {
        return ex instanceof CompletionException && ex.getCause() != null ? ex.getCause() : ex;
    }

    public <U> CompletableFuture<U> thenApply(Function<? super T, ? extends U> fn) {
        TCompletableFuture<U> next = new TCompletableFuture<>();
        onDone(() -> {
            if (failure != null) {
                next.completeExceptionally(wrapped(failure));
                return;
            }
            try {
                next.complete(fn.apply(result()));
            } catch (Throwable e) {
                next.completeExceptionally(wrapped(e));
            }
        });
        return cast(next);
    }

    public <U> CompletableFuture<U> thenCompose(Function<? super T, ? extends CompletionStage<U>> fn) {
        TCompletableFuture<U> next = new TCompletableFuture<>();
        onDone(() -> {
            if (failure != null) {
                next.completeExceptionally(wrapped(failure));
                return;
            }
            try {
                TCompletableFuture<U> inner = of(fn.apply(result()).toCompletableFuture());
                inner.onDone(() -> {
                    if (inner.failure != null) {
                        next.completeExceptionally(wrapped(inner.failure));
                    } else {
                        next.complete(inner.result());
                    }
                });
            } catch (Throwable e) {
                next.completeExceptionally(wrapped(e));
            }
        });
        return cast(next);
    }

    public CompletableFuture<Void> thenRun(Runnable r) {
        return thenApply(v -> {
            r.run();
            return null;
        });
    }

    public CompletableFuture<Void> thenAccept(java.util.function.Consumer<? super T> c) {
        return thenApply(v -> {
            c.accept(v);
            return null;
        });
    }

    public CompletableFuture<T> whenComplete(BiConsumer<? super T, ? super Throwable> action) {
        TCompletableFuture<T> next = new TCompletableFuture<>();
        onDone(() -> {
            Throwable ex = failure == null ? null : wrapped(failure);
            try {
                action.accept(failure == null ? result() : null, ex);
            } catch (Throwable e) {
                if (ex == null) {
                    next.completeExceptionally(wrapped(e));
                    return;
                }
            }
            if (ex != null) {
                next.completeExceptionally(ex);
            } else {
                next.complete(result());
            }
        });
        return cast(next);
    }

    public <U> CompletableFuture<U> handle(BiFunction<? super T, Throwable, ? extends U> fn) {
        TCompletableFuture<U> next = new TCompletableFuture<>();
        onDone(() -> {
            try {
                next.complete(fn.apply(failure == null ? result() : null, failure == null ? null : wrapped(failure)));
            } catch (Throwable e) {
                next.completeExceptionally(wrapped(e));
            }
        });
        return cast(next);
    }

    public CompletableFuture<T> exceptionally(Function<Throwable, ? extends T> fn) {
        return handle((v, ex) -> ex == null ? v : fn.apply(ex));
    }

    public CompletableFuture<T> exceptionallyCompose(Function<Throwable, ? extends CompletionStage<T>> fn) {
        TCompletableFuture<T> next = new TCompletableFuture<>();
        onDone(() -> {
            if (failure == null) {
                next.complete(result());
                return;
            }
            try {
                TCompletableFuture<T> inner = of(fn.apply(wrapped(failure)).toCompletableFuture());
                inner.onDone(() -> {
                    if (inner.failure != null) {
                        next.completeExceptionally(wrapped(inner.failure));
                    } else {
                        next.complete(inner.result());
                    }
                });
            } catch (Throwable e) {
                next.completeExceptionally(wrapped(e));
            }
        });
        return cast(next);
    }

    public <U, V> CompletableFuture<V> thenCombine(CompletionStage<? extends U> other, BiFunction<? super T, ? super U, ? extends V> fn) {
        @SuppressWarnings("unchecked")
        TCompletableFuture<U> o = (TCompletableFuture<U>) (Object) other.toCompletableFuture();
        return thenCompose(a -> cast(o).thenApply(b -> fn.apply(a, b)));
    }

    public CompletableFuture<T> orTimeout(long timeout, TimeUnit unit) {
        return cast(this);
    }

    @Override
    public CompletableFuture<T> toCompletableFuture() {
        return cast(this);
    }

    @SuppressWarnings("unchecked")
    private T result() {
        return (T) value;
    }

    @Override
    public boolean cancel(boolean mayInterruptIfRunning) {
        return completeExceptionally(new java.util.concurrent.CancellationException());
    }

    @Override
    public boolean isCancelled() {
        return failure instanceof java.util.concurrent.CancellationException;
    }

    @Override
    public synchronized boolean isDone() {
        return done;
    }

    public synchronized boolean isCompletedExceptionally() {
        return done && failure != null;
    }

    public synchronized java.util.concurrent.Future.State state() {
        if (!done) {
            return java.util.concurrent.Future.State.RUNNING;
        }
        if (failure == null) {
            return java.util.concurrent.Future.State.SUCCESS;
        }
        return isCancelled() ? java.util.concurrent.Future.State.CANCELLED : java.util.concurrent.Future.State.FAILED;
    }

    public synchronized Throwable exceptionNow() {
        if (!done || failure == null) {
            throw new IllegalStateException();
        }
        return cause(failure);
    }

    public synchronized T resultNow() {
        if (!done || failure != null) {
            throw new IllegalStateException();
        }
        return result();
    }

    public T getNow(T absent) {
        synchronized (this) {
            if (!done) {
                return absent;
            }
        }
        return join();
    }

    public T join() {
        synchronized (this) {
            while (!done) {
                try {
                    wait();
                } catch (InterruptedException e) {
                    throw new CompletionException(e);
                }
            }
        }
        if (failure != null) {
            if (failure instanceof java.util.concurrent.CancellationException c) {
                throw c;
            }
            throw (RuntimeException) wrapped(failure);
        }
        return result();
    }

    @Override
    public T get() throws InterruptedException, ExecutionException {
        synchronized (this) {
            while (!done) {
                wait();
            }
        }
        if (failure != null) {
            throw new ExecutionException(cause(failure));
        }
        return result();
    }

    @Override
    public T get(long timeout, TimeUnit unit) throws InterruptedException, ExecutionException, TimeoutException {
        long deadline = System.currentTimeMillis() + unit.toMillis(timeout);
        synchronized (this) {
            while (!done) {
                long left = deadline - System.currentTimeMillis();
                if (left <= 0) {
                    throw new TimeoutException();
                }
                wait(left);
            }
        }
        if (failure != null) {
            throw new ExecutionException(cause(failure));
        }
        return result();
    }
}
