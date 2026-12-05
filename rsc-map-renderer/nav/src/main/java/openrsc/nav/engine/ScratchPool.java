package openrsc.nav.engine;

import java.util.ArrayDeque;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Supplier;

/**
 * Work space lent to one thread at a time for the whole of its outermost call, rather than held by every thread
 * that ever asked: with a virtual thread per caller, a thread-local copy each costs as many copies as callers.
 *
 * <p>A call {@link #open opens} a lease and closes it in a {@code finally}; calls nested inside it, on the same
 * thread, share its value, so the value is the thread's own for the whole outermost call exactly as a thread-local
 * would be. {@link #get} outside any open lease pins a value to the thread for good, as a thread-local does. A value
 * is never touched by two threads at once.
 */
final class ScratchPool<T> {

    /** One thread's hold on a pooled value, open until the call that opened it closes it. */
    static final class Lease<T> implements AutoCloseable {
        private final ScratchPool<T> pool;
        private final T value;
        private final boolean pinned;
        private int depth;

        private Lease(ScratchPool<T> pool, T value, boolean pinned) {
            this.pool = pool;
            this.value = value;
            this.pinned = pinned;
        }

        @Override
        public void close() {
            if (--depth == 0 && !pinned) {
                pool.held.remove();
                pool.give(value);
            }
        }
    }

    private final Supplier<T> make;
    // Last in, first out: the set returned most recently is the likeliest to still hold a search a caller can reuse.
    // Guarded by itself: TeaVM (nav-web) has no concurrent deque.
    private final ArrayDeque<T> idle = new ArrayDeque<>();
    // One pool per engine, so per instance: a static one would mix engines.
    @SuppressWarnings("ThreadLocalUsage")
    private final ThreadLocal<Lease<T>> held = new ThreadLocal<>();

    private final AtomicInteger made = new AtomicInteger();
    private final AtomicInteger pins = new AtomicInteger();

    ScratchPool(Supplier<T> make) {
        this.make = make;
    }

    /** Opens this thread's lease, or enters the one it holds. */
    Lease<T> open() {
        Lease<T> l = held.get();
        if (l == null) {
            l = new Lease<>(this, take(), false);
            held.set(l);
        }
        l.depth++;
        return l;
    }

    /** The value lent to this thread; outside any open lease, one pinned to the thread from now on. */
    T get() {
        Lease<T> l = held.get();
        if (l == null) {
            l = new Lease<>(this, take(), true);
            l.depth = 1;
            held.set(l);
            pins.incrementAndGet();
        }
        return l.value;
    }

    /** How many values were ever made: at most the most threads inside the pool's calls at once, plus pins. */
    int made() {
        return made.get();
    }

    /** How many threads asked outside a lease and keep a value of their own. */
    int pins() {
        return pins.get();
    }

    private void give(T v) {
        synchronized (idle) {
            idle.push(v);
        }
    }

    private T take() {
        T v;
        synchronized (idle) {
            v = idle.pollFirst();
        }
        if (v == null) {
            made.incrementAndGet();
            v = make.get();
        }
        return v;
    }
}
