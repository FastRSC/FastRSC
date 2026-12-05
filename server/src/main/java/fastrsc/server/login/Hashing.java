package fastrsc.server.login;

import fastrsc.server.CheckResult;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Supplier;

/**
 * Where bcrypt runs: two platform threads for the whole JVM, whatever its worlds. Upstream checks a password on its
 * login thread (DataConversions.java:150-163); here the checks of every world of the JVM share these two, so a login
 * storm's hashing takes at most two cores and never the carriers the sockets' readers and writers run on.
 */
final class Hashing {

    private static final ExecutorService THREADS = Executors.newFixedThreadPool(2, Thread.ofPlatform().daemon().name("bcrypt ", 0).factory());

    private Hashing() {}

    /** {@code work}, a bcrypt check or hash, on the bcrypt threads. */
    @CheckResult
    static <T> CompletableFuture<T> run(Supplier<T> work) {
        return CompletableFuture.supplyAsync(work, THREADS);
    }
}
