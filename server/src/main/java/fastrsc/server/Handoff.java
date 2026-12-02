package fastrsc.server;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Supplier;

/**
 * How work off the game thread (the store, bcrypt, RSA) comes back to it (design §5, §7). In lockstep and test
 * mode the game thread waits for it where it asked, so a load or a save lands at the tick boundary it was asked at.
 * Live, the work runs on worker threads and its completion goes through the world's inbound queue, which the game
 * thread drains between ticks. Either way a failure reaches the completion as its value would, the same failure in
 * both, so a store's or a login's failure is answered as live answers it; waiting, a not-built refusal is first
 * {@link NotBuilt#contain contained}, which in stop mode stops the tick there.
 */
public interface Handoff {

    /** Runs {@code then} on the game thread once {@code work} is done, with its value or its failure. */
    <T> void then(CompletableFuture<T> work, BiConsumer<? super T, ? super Throwable> then);

    /** Starts CPU work: on a worker thread, or here and now when the game thread waits for its work. */
    @CheckResult
    <T> CompletableFuture<T> compute(Supplier<T> work);

    /** Whether the game thread waits for its work where it asked (lockstep, test mode). */
    boolean waits();

    /** The game thread waits: every completion is in place before the call that asked for it returns. */
    static Handoff waiting(NotBuilt notBuilt) {
        return new Handoff() {
            @Override
            public <T> void then(CompletableFuture<T> work, BiConsumer<? super T, ? super Throwable> then) {
                Done<T> done = work.handle(Done<T>::new).join();
                Throwable cause = done.failure() instanceof java.util.concurrent.CompletionException c && c.getCause() != null
                        ? c.getCause() : done.failure();
                if (cause instanceof UnsupportedOperationException u) {
                    notBuilt.contain(u, "the world", "work off the game thread");
                }
                then.accept(done.value(), done.failure());
            }

            @Override
            public <T> CompletableFuture<T> compute(Supplier<T> work) {
                return CompletableFuture.supplyAsync(work, Runnable::run);
            }

            @Override
            public boolean waits() {
                return true;
            }
        };
    }

    /** A finished work's value or failure, as {@code whenComplete} hands them over. */
    record Done<T>(T value, Throwable failure) {}

    /** Live: {@code workers} compute, and each completion is handed to {@code inbox} for the game thread to run. */
    static Handoff queued(Consumer<Runnable> inbox, Executor workers) {
        return new Handoff() {
            @Override
            public <T> void then(CompletableFuture<T> work, BiConsumer<? super T, ? super Throwable> then) {
                work.whenComplete((v, e) -> inbox.accept(() -> then.accept(v, e)));
            }

            @Override
            public <T> CompletableFuture<T> compute(Supplier<T> work) {
                return CompletableFuture.supplyAsync(work, workers);
            }

            @Override
            public boolean waits() {
                return false;
            }
        };
    }
}
