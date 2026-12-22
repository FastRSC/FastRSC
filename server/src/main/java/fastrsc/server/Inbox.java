package fastrsc.server;

import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.locks.LockSupport;

/**
 * The game thread's inbox: what other threads hand it, taken in the order handed. An item {@link #add added} wakes the
 * game thread; one {@link #addQuietly added quietly} does not, and waits for the next item added, which it still comes
 * before. Many threads add; only the game thread takes.
 */
final class Inbox {

    private final ConcurrentLinkedQueue<Object> items = new ConcurrentLinkedQueue<>();
    /** The game thread while it waits in {@link #take}, else null. */
    private volatile Thread waiting;

    /** Adds {@code item} and wakes the game thread. Any thread. */
    void add(Object item) {
        items.offer(item);
        Thread w = waiting;
        if (w != null) {
            LockSupport.unpark(w);
        }
    }

    /** Adds {@code item}, to be taken with or before the next item {@link #add added}. Any thread. */
    void addQuietly(Object item) {
        items.offer(item);
    }

    /** The next item, waiting for one added; the game thread. */
    Object take() throws InterruptedException {
        for (;;) {
            Object item = items.poll();
            if (item != null) {
                return item;
            }
            waiting = Thread.currentThread();
            // Looked at again once the waiter is set: an add that came before it is seen here, one after it unparks.
            item = items.poll();
            if (item != null) {
                waiting = null;
                return item;
            }
            LockSupport.park(this);
            waiting = null;
            if (Thread.interrupted()) {
                throw new InterruptedException();
            }
        }
    }

    /** How many items waiting are {@code which}. Any thread. */
    long count(java.util.function.Predicate<Object> which) {
        return items.stream().filter(which).count();
    }

    /** The next item, or null for none; the game thread. */
    Object poll() {
        return items.poll();
    }
}
