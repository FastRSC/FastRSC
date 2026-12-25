package fastrsc.server.login;

import fastrsc.server.CheckResult;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Supplier;

/**
 * Where bcrypt runs: two platform threads for the whole JVM, whatever its worlds. Upstream checks a password on its
 * login thread (DataConversions.java:150-163); here the checks of every world of the JVM share these two, so a login
 * storm's hashing takes at most two cores and never the carriers the sockets' readers and writers run on.
 */
final class Hashing {

    private static final ExecutorService THREADS = Executors.newFixedThreadPool(2, Thread.ofPlatform().daemon().name("bcrypt ", 0).factory());
    /** The checks and hashes of the JVM waiting or running at most: some 6 s of the two threads' work. */
    static final int MOST = 128;
    private static final Bound PROCESS = new Bound(MOST, THREADS);

    private Hashing() {}

    /**
     * {@code work}, a bcrypt check or hash, on the bcrypt threads; failed at once with {@link Busy} while {@link #MOST}
     * are waiting or running.
     */
    @CheckResult
    static <T> CompletableFuture<T> run(Supplier<T> work) {
        return PROCESS.run(work);
    }

    /** The checks and hashes taken on since the JVM started, for a test. */
    static long ran() {
        return PROCESS.taken.get();
    }

    /**
     * The bcrypt threads have {@link #MOST} checks and hashes waiting or running: a login is answered
     * {@code LOGINSERVER_OFFLINE}, to try again, and any other request fails as for a store's failure, so that a storm
     * holds a bounded queue and answers the rest at once. A deliberate deviation (design §2, D-bcrypt-queue).
     */
    static final class Busy extends RuntimeException {
        Busy() {
            super("the bcrypt threads are busy", null, false, false);
        }
    }

    /** At most {@code most} pieces of work waiting on or running on {@code threads}. */
    static final class Bound {
        private final int most;
        private final Executor threads;
        private final AtomicInteger held = new AtomicInteger();
        private final java.util.concurrent.atomic.AtomicLong taken = new java.util.concurrent.atomic.AtomicLong();

        Bound(int most, Executor threads) {
            this.most = most;
            this.threads = threads;
        }

        @CheckResult
        <T> CompletableFuture<T> run(Supplier<T> work) {
            if (held.incrementAndGet() > most) {
                held.decrementAndGet();
                return CompletableFuture.failedFuture(new Busy());
            }
            taken.incrementAndGet();
            try {
                return CompletableFuture.supplyAsync(() -> {
                    try {
                        return work.get();
                    } finally {
                        held.decrementAndGet();
                    }
                }, threads);
            } catch (RuntimeException e) {
                held.decrementAndGet();
                throw e;
            }
        }
    }
}
